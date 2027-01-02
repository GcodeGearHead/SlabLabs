"""Check positioning guides with a private SolidCraft plugin store and disposable designs."""
import argparse
import json
import math
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import zipfile


def entities(path):
    lines = path.read_text().splitlines()
    output, current = [], None
    for code, text in zip(map(int, lines[::2]), lines[1::2]):
        if code == 0:
            if current:
                output.append(current)
            current = {"kind": text, "pairs": []}
        elif current:
            current["pairs"].append((code, text))
    if current:
        output.append(current)
    return output


def value(entity, code):
    return next(v for k, v in entity["pairs"] if k == code)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cli", required=True)
    parser.add_argument("--cases", action="store_true")
    parser.add_argument("--review-svg", type=Path)
    parser.add_argument("--review-underside", type=Path)
    args = parser.parse_args()
    repo = Path(__file__).resolve().parents[1]
    package = repo / "dist/slablabs.zip"
    version = subprocess.run([args.cli, "--version"], capture_output=True, text=True, check=True).stdout.strip()
    if tuple(map(int, re.search(r"(\d+)\.(\d+)\.(\d+)", version).groups())) < (0, 79, 0):
        raise RuntimeError("Use SolidCraft 0.79.0 or newer")
    receipt = {"host": version}
    with tempfile.TemporaryDirectory(prefix="slablabs-positioning-check-") as temporary:
        root = Path(temporary)
        store, exports, imports = [root / name for name in ["plugins", "exports", "imports"]]
        for folder in [store, exports, imports]:
            folder.mkdir()
        limits = root / "limits.json"
        limits.write_text(json.dumps({"max_host_calls": 5000}))
        common = ["--plugins-dir", str(store), "--plugin-limits", str(limits)]

        def cli(*command):
            p = subprocess.run([args.cli, *command, *common], capture_output=True, text=True)
            if p.returncode:
                try:
                    failed=[c for c in json.loads(p.stdout).get("cases",[]) if c["status"]!="passed"]
                except (ValueError,AttributeError):
                    failed=[]
                raise RuntimeError(json.dumps(failed) if failed else p.stderr[-2500:] or p.stdout[-2500:])
            return json.loads(p.stdout) if p.stdout.strip() else None

        cli("plugin", "check", str(package), "--json")
        review = cli("exec", "plugin.install", json.dumps({"path": str(package), "dry_run": True}))
        with zipfile.ZipFile(package) as archive:
            manifest = json.loads(archive.read("plugin.json"))
            if args.cases:
                staged = root / "cases/slablabs"
                archive.extractall(staged)
        install = {"path": str(package), "approval": review["approval"], "archive": review["archive"], "replace": True,
                   "approve": {"command_groups": ["file"], "memory_mib": manifest["runtime"]["limits"]["memory_mib"],
                               "fuel": manifest["runtime"]["limits"]["fuel"], "folders": [
                                   {"name": "exports", "path": str(exports), "read": False, "write": True},
                                   {"name": "imports", "path": str(imports), "read": True, "write": False}]}}
        if args.cases:
            (staged / "tests").mkdir()
            names = [p.stem for p in (repo / "tests").glob("stacked-positioning*.json")]
            names += ["box-x8", "box-assembly-guide", "box-vector-exports", "make-radial-ribs",
                      "follow-a-curved-spine", "cnc-interlocked", "folded-automatic", "stacked-labels-small-islands", "stacked-pitch",
                      "stock-preset-fixed", "stock-preset-no-grow", "stock-auto", "stock-fixed", "stock-grain", "box-stock-presets",
                      "stock-fixed-preset-source", "stock-fixed-manual-source"]
            for name in names:
                source = repo / "tests" / f"{name}.json"
                data = json.loads(source.read_text())
                shutil.copyfile(source, staged / "tests" / source.name)
                if data.get("design"):
                    design = Path(data["design"])
                    if design.name != str(design):
                        raise RuntimeError("Unexpected fixture source path")
                    shutil.copyfile(repo / "tests" / design, staged / "tests" / design)
            report = cli("plugin", "test", str(staged), "--json", "--require-cases")
            receipt["host_cases"] = {key: report[key] for key in ["passed", "failed", "skipped"]}

        base = json.loads((repo / "tests/stacked-positioning.json").read_text())["params"]
        source = repo / "tests/stacked-positioning.sc"
        original = source.read_bytes()

        def run(params, name):
            script, result, saved = [root / f"{name}{ext}" for ext in [".json", "-result.json", ".sc"]]
            script.write_text(json.dumps({"commands": [
                {"command": "plugin.install", "params": install},
                {"command": "plugin.run", "params": {"path": str(store / "slablabs"), "approval": review["approval"], "entry": "stack", "params": params}},
                {"command": "document.inspect", "params": {}},
                {"command": "file.save", "params": {"path": str(saved), "cache": False, "preview": False}}
            ]}))
            cli("run", str(script), "--in", str(source), "--results", "--quiet", "--json-out", str(result))
            return json.loads(result.read_text(encoding="utf-8-sig"))

        off = run(dict(base, positioning_outlines=False, file_prefix="off"), "off")
        on = run(base, "on")
        generated = on[1]["result"]
        assert generated["positioning"]["marked_parts"] == 2
        assert generated["positioning"]["pairs"] == [{"lower": 1, "upper": 2}, {"lower": 2, "upper": 3}]
        assert len(generated["files"]) == 7
        on_entities, off_entities = [entities(exports / f"{name}-sheet-001.dxf") for name in ["positioning", "off"]]

        def cut_geometry(data):
            return [(e["kind"], [(k, v) for k, v in e["pairs"] if k != 5]) for e in data
                    if e["kind"] in ["LINE", "LWPOLYLINE", "CIRCLE", "ARC"] and value(e, 8) in ["OUTLINE", "HOLES"]]

        assert cut_geometry(on_entities) == cut_geometry(off_entities)
        marks = [e for e in on_entities if e["kind"] == "LINE" and value(e, 8) == "POSITIONING"]
        assert len(marks) == generated["positioning"]["segments"] > 0
        lengths = sorted(math.hypot(float(value(e, 11))-float(value(e, 10)), float(value(e, 21))-float(value(e, 20))) for e in marks)
        assert all(0 < length <= 3.00001 for length in lengths)
        assert "POSITIONING" not in (exports / "off-sheet-001.dxf").read_text()
        sketches = on[2]["sketches"]
        positional = [s for s in sketches if "Positioning" in s["name"]]
        assert len(positional) == 1 and positional[0]["curves"] == len(marks)
        off_cut = next(s for s in off[2]["sketches"] if s["name"].endswith(" Cut"))
        on_cut = next(s for s in sketches if s["name"].endswith(" Cut"))
        assert off_cut["curves"] == on_cut["curves"]
        with zipfile.ZipFile(exports / "positioning.zip") as archive:
            assert archive.read("positioning-sheet-001.dxf") == (exports / "positioning-sheet-001.dxf").read_bytes()
        for path in [exports / "positioning-layout.svg", exports / "positioning-all-sheets.pdf", exports / "positioning-sheet-001.eps"]:
            assert b"POSITIONING" in path.read_bytes()
        if args.review_svg:
            shutil.copyfile(exports / "positioning-layout.svg", args.review_svg)
        omitted = run(dict(base, omit_slices_a="2", file_prefix="omitted"), "omitted")
        assert omitted[1]["result"]["positioning"]["pairs"] == [{"lower": 1, "upper": 3}]
        kerf = run(dict(base, kerf_mm=0.2, file_prefix="kerf"), "kerf")
        kerf_marks = [e for e in entities(exports / "kerf-sheet-001.dxf") if e["kind"] == "LINE" and value(e, 8) == "POSITIONING"]
        kerf_lengths = sorted(math.hypot(float(value(e, 11))-float(value(e, 10)), float(value(e, 21))-float(value(e, 20))) for e in kerf_marks)
        assert len(lengths) == len(kerf_lengths) and all(abs(a-b) < 1e-7 for a, b in zip(lengths, kerf_lengths))
        split_params = json.loads((repo / "tests/stacked-positioning-split.json").read_text())["params"]
        split = run(split_params, "split")
        assert split[1]["result"]["positioning"]["marked_parts"] >= 3
        growing = dict(base, rotation_x_deg=180, positioning_underside=True, file_prefix="underside")
        bottom = run(growing, "underside")
        detail = bottom[1]["result"]
        assert detail["positioning"]["segments"] == 0
        assert detail["positioning"]["underside"]["marked_parts"] == 2
        assert detail["stacked_height"]["layers"] == 3 and detail["stacked_height"]["assembled_mm"] == 30
        underside_entities = entities(exports / "underside-sheet-001-underside.dxf")
        assert not cut_geometry(underside_entities)
        bottom_marks = [e for e in underside_entities if e["kind"] == "LINE" and value(e, 8) == "POSITIONING_BOTTOM"]
        assert len(bottom_marks) == detail["positioning"]["underside"]["segments"] > 0
        assert "8\nPOSITIONING_BOTTOM\n" not in (exports / "underside-sheet-001.dxf").read_text()
        assert "8\nPOSITIONING_BOTTOM\n" not in (exports / "underside-all-sheets.dxf").read_text()
        combined_bottom = entities(exports / "underside-underside.dxf")
        assert not cut_geometry(combined_bottom)
        bottom_sketch = next(s for s in bottom[2]["sketches"] if "Underside positioning" in s["name"])
        assert bottom_sketch["curves"] >= len(bottom_marks)
        with zipfile.ZipFile(exports / "underside.zip") as archive:
            assert archive.read("underside-sheet-001-underside.dxf") == (exports / "underside-sheet-001-underside.dxf").read_bytes()
        for suffix in ["underside-layout.svg", "underside-all-sheets.pdf", "sheet-001-underside.eps"]:
            data = (exports / f"underside-{suffix}").read_bytes()
            assert b"POSITIONING_BOTTOM" in data and b"UNDERSIDE" in data
        if args.review_underside:
            shutil.copyfile(exports / "underside-underside-layout.svg",args.review_underside)
        no_bottom = run(dict(growing, positioning_underside=False, file_prefix="growing-off"), "growing-off")
        assert not any("underside" in name for name in no_bottom[1]["result"]["files"])
        pitch_params = json.loads((repo / "tests/stacked-pitch.json").read_text())["params"]
        pitch = run(pitch_params,"pitch")
        height = pitch[1]["result"]["stacked_height"]
        assert height["layers"] == 10 and abs(height["assembled_mm"]-29.9)<1e-8
        assert abs(height["sampled_span_mm"]-29.9)<1e-8
        assert abs(pitch[1]["result"]["effective_spacing_mm"][0]-2.99)<1e-8
        assert height["glue_included"] is False
        assert source.read_bytes() == original
        receipt.update({"package_check": True, "marks": len(marks), "native_positioning_curves": positional[0]["curves"],
                        "cut_geometry_unchanged": True, "kerf_keeps_nominal_marks": True,
                        "omitted_uses_next_retained": True, "split_marked_parts": split[1]["result"]["positioning"]["marked_parts"],
                        "vector_formats_and_zip": True, "source_unchanged": True})
        receipt.update({"underside_segments":len(bottom_marks),"bottom_has_no_cut_paths":True,"bottom_separate_from_top":True,"underside_toggle_off":True,"assembled_height_mm":height["assembled_mm"]})
    receipt["temporary_storage_removed"] = not root.exists()
    print(json.dumps(receipt, indent=2))


if __name__ == "__main__":
    main()
