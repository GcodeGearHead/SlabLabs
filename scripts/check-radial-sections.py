"""Check exact-plane Radial CAD recovery on the installed SolidCraft CLI."""
import argparse
import json
import math
from pathlib import Path
import shutil
import subprocess
import tempfile
import zipfile


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cli", required=True)
    parser.add_argument("--skip-cases", action="store_true", help="Run only the independent geometry checks")
    args = parser.parse_args()
    repo = Path(__file__).resolve().parents[1]
    package = repo / "dist/slablabs.zip"
    source = repo / "tests/regular_dodecahedron.sc"
    original = source.read_bytes()
    receipt = {"host": subprocess.check_output([args.cli, "--version"], text=True).strip()}
    with tempfile.TemporaryDirectory(prefix="slablabs-radial-check-") as temporary:
        root = Path(temporary)
        store, exports, imports = [root / name for name in ["plugins", "exports", "imports"]]
        for folder in [store, exports, imports]:
            folder.mkdir()
        limits = root / "limits.json"
        limits.write_text(json.dumps({"max_host_calls": 5000}))
        common = ["--plugins-dir", str(store), "--plugin-limits", str(limits)]

        def cli(*command):
            p = subprocess.run([args.cli, *command, *common], capture_output=True, text=True, encoding="utf-8")
            if p.returncode:
                try:
                    failed = [c for c in json.loads(p.stdout).get("cases", []) if c["status"] != "passed"]
                except (ValueError, AttributeError):
                    failed = []
                raise RuntimeError(json.dumps(failed) if failed else p.stderr[-2500:] or p.stdout[-2500:])
            return json.loads(p.stdout) if p.stdout.strip() else None

        cli("plugin", "check", str(package), "--json")
        receipt["package_check"] = True
        staged = root / "cases/slablabs"
        with zipfile.ZipFile(package) as archive:
            manifest = json.loads(archive.read("plugin.json"))
            archive.extractall(staged)
        (staged / "tests").mkdir()
        names = ["radial-edge-aligned", "make-radial-ribs", "radial-center-off", "radial-horizontal-three",
                 "radial-horizontal-overlap", "radial-axis-outside", "radial-missed-rib", "radial-exclude-missed-rib",
                 "cnc-radial-box", "cnc-radial", "cnc-radial-missing-bit", "box-x8", "follow-a-curved-spine", "folded-automatic"]
        for name in names:
            case = repo / "tests" / f"{name}.json"
            data = json.loads(case.read_text(encoding="utf-8-sig"))
            shutil.copyfile(case, staged / "tests" / case.name)
            if data.get("design"):
                design = Path(data["design"])
                assert design.name == str(design)
                shutil.copyfile(repo / "tests" / design, staged / "tests" / design)
        if not args.skip_cases:
            report = cli("plugin", "test", str(staged), "--json", "--require-cases")
            receipt["host_cases"] = {key: report[key] for key in ["passed", "failed", "skipped"]}
        review = cli("exec", "plugin.install", json.dumps({"path": str(package), "dry_run": True}))
        install = {"path": str(package), "approval": review["approval"], "archive": review["archive"], "replace": True,
                   "approve": {"command_groups": ["file"], "memory_mib": manifest["runtime"]["limits"]["memory_mib"],
                               "fuel": manifest["runtime"]["limits"]["fuel"], "folders": [
                                   {"name": "exports", "path": str(exports), "read": False, "write": True},
                                   {"name": "imports", "path": str(imports), "read": True, "write": False}]}}
        base = json.loads((repo / "tests/radial-edge-aligned.json").read_text())["params"]

        def run(params, name, preview=False, inspect=False):
            commands = [{"command": "plugin.install", "params": install},
                        {"command": "plugin.run", "params": {"path": str(store / "slablabs"), "approval": review["approval"],
                         "entry": "stack", "params": params, "preview": preview}}]
            if inspect:
                commands += [{"command": "model.faces", "params": {"body": f"Radial R-{i}"}} for i in range(1, 5)]
                commands.append({"command": "document.inspect", "params": {"bodies": True, "measure": True}})
            script, result = root / f"{name}.json", root / f"{name}-result.json"
            script.write_text(json.dumps({"commands": commands}), encoding="utf-8")
            cli("run", str(script), "--in", str(source), "--results", "--quiet", "--json-out", str(result))
            return json.loads(result.read_text(encoding="utf-8-sig"))

        preview = run(base, "preview", preview=True)[1]["result"]
        assert preview["preview"] and not preview.get("files") and not list(exports.iterdir())
        result = run(dict(base, export_combined=True, export_preview_svg=True, file_prefix="aligned"), "exact", inspect=True)
        generated = result[1]["result"]
        assert generated["part_labels"] == ["R-1", "R-2", "R-3", "R-4", "C-1", "C-2"]
        assert generated["warning"] == "", generated["warning"]
        assert len(generated["files"]) == 2, {k:generated[k] for k in generated if any(s in k for s in ["review","block","warning","file","manufactur","findings"])}
        recovered = [d for d in generated["slice_diagnostics"] if d["kind"] == "section_recovered"]
        assert [d["slice"] for d in recovered] == [1, 2, 3, 4], recovered
        for i, angle in enumerate([0, 90, 180, 270]):
            assert generated["radial"]["ribs"][i]["angle_deg"] == angle
            normal = [math.sin(math.radians(angle)), -math.cos(math.radians(angle)), 0]
            faces = result[i+2]["faces"]
            skins = [f for f in faces if "plane_normal" in f and abs(sum(a*b for a,b in zip(normal,f["plane_normal"]))) > 1-1e-10]
            assert len(skins) == 2, (angle, skins)
            offsets = sorted(sum(a*b for a,b in zip(normal,f["point"])) for f in skins)
            assert all(abs(a-b) < 1e-6 for a,b in zip(offsets, [-1.5, 1.5])), (angle, offsets)
        ribs = [b for b in result[-1]["bodies"] if b["name"].startswith("Radial R-")]
        assert len(ribs) == 4 and all(b["closed"] for b in ribs)
        assert all(b["bbox"]["max"][2]-b["bbox"]["min"][2] > 480 for b in ribs)
        receipt["edge_aligned"] = {"angles_deg": [0,90,180,270], "recovered_ribs": 4, "parts": 6,
                                   "exact_plane_skin_offsets_mm": [-1.5,1.5], "exports_without_warning_ack": 2}
        rotated = run(dict(base, radial_start_deg=1), "rotated")[1]["result"]
        assert [r["angle_deg"] for r in rotated["radial"]["ribs"]] == [1,91,181,271]
        assert not any(d["kind"] == "section_recovered" for d in rotated["slice_diagnostics"])
        receipt["ordinary_host_section_unchanged"] = True
        assert source.read_bytes() == original
        receipt["source_unchanged"] = True
    assert not root.exists()
    receipt["temporary_storage_removed"] = True
    print(json.dumps(receipt, indent=2))


if __name__ == "__main__":
    main()
