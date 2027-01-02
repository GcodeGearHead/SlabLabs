"""Verify folded exports and mode round trips in an isolated SolidCraft session."""

import argparse
import copy
import html
import json
import math
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import xml.etree.ElementTree as ET
import zipfile


def dxf_entities(path):
    lines = path.read_text().splitlines()
    pairs = list(zip(map(int, lines[::2]), lines[1::2]))
    entities, current = [], None
    for code, value in pairs:
        if code == 0:
            if current:
                entities.append(current)
            current = {"kind": value, "pairs": []}
        elif current:
            current["pairs"].append((code, value))
    return entities


def value(entity, code):
    return next(v for k, v in entity["pairs"] if k == code)


def cut_lines(path, layer="OUTLINE"):
    return [e for e in dxf_entities(path) if e["kind"] == "LINE" and
            any(k == 8 and v == layer for k, v in e["pairs"])]


def bounds(points):
    return [max(p[i] for p in points) - min(p[i] for p in points) for i in range(2)]


def close(actual, expected, tolerance=0.001):
    if abs(actual - expected) > tolerance:
        raise AssertionError(f"Expected {expected}, observed {actual}, tolerance {tolerance}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cli", required=True, help="SolidCraft CLI 0.79.0 or newer")
    parser.add_argument("--package", type=Path)
    parser.add_argument("--cases", action="store_true", help="Also run the focused packaged cases and existing-mode regressions")
    parser.add_argument("--review-svg", type=Path, help="Copy the generated octahedron SVG for visual review")
    args = parser.parse_args()
    repo = Path(__file__).resolve().parents[1]
    package = (args.package or repo / "dist/slablabs.zip").resolve()
    version = subprocess.run([args.cli, "--version"], capture_output=True, text=True, check=True).stdout.strip()
    parsed = re.search(r"(\d+)\.(\d+)\.(\d+)", version)
    if not parsed or tuple(map(int, parsed.groups())) < (0, 79, 0):
        raise RuntimeError("Use SolidCraft CLI 0.79.0 or newer.")
    with zipfile.ZipFile(package) as archive:
        package_version = json.loads(archive.read("plugin.json"))["version"]
    receipt = {"host": version, "package_version": package_version}
    with tempfile.TemporaryDirectory(prefix="slablabs-folded-check-") as directory:
        root = Path(directory)
        store, exports, imports = root / "plugins", root / "exports", root / "imports"
        exports.mkdir()
        imports.mkdir()
        limits = root / "limits.json"
        limits.write_text(json.dumps({"max_host_calls": 5000}))
        common = ["--plugins-dir", str(store), "--plugin-limits", str(limits)]

        def cli(*command):
            process = subprocess.run([args.cli, *command, *common], capture_output=True, text=True)
            if process.returncode:
                try:
                    failed = [c for c in json.loads(process.stdout).get("cases", []) if c["status"] != "passed"]
                except (ValueError, AttributeError):
                    failed = []
                raise RuntimeError(json.dumps(failed) if failed else process.stderr[-3000:])
            return json.loads(process.stdout) if process.stdout.strip() else None

        review = cli("exec", "plugin.install", json.dumps({"path": str(package), "dry_run": True}))
        with zipfile.ZipFile(package) as archive:
            manifest = json.loads(archive.read("plugin.json"))
        if manifest["id"] != "slablabs" or review["permissions"]["command_groups"] != ["file"]:
            raise RuntimeError("Unexpected package or permissions; review before adapting this checker.")
        receipt["package_version"] = manifest["version"]
        cli("plugin", "check", str(package), "--json")
        receipt["package_check"] = True
        if args.cases:
            staged = root / "cases/slablabs"
            (staged / "tests").mkdir(parents=True)
            with zipfile.ZipFile(package) as archive:
                for member in archive.namelist():
                    if not (staged / member).resolve().is_relative_to(staged.resolve()):
                        raise RuntimeError("Invalid package member path")
                archive.extractall(staged)
            regression_names = ["box-x8", "box-assembly-guide", "box-vector-exports", "make-radial-ribs",
                                "follow-a-curved-spine", "spline-native-control", "cnc-interlocked",
                                "cnc-radial", "cnc-spline", "radial-save-preset", "curved-save-preset"]
            cases = list((repo / "tests").glob("folded-*.json")) + [repo / "tests/unfold-panels.json"]
            cases += [repo / "tests" / f"{name}.json" for name in regression_names]
            for case in cases:
                data = json.loads(case.read_text(encoding="utf-8-sig"))
                shutil.copyfile(case, staged / "tests" / case.name)
                if data.get("design"):
                    source = (repo / "tests" / data["design"]).resolve()
                    if not source.is_relative_to((repo / "tests").resolve()):
                        raise RuntimeError("Invalid fixture source path")
                    shutil.copyfile(source, staged / "tests" / data["design"])
            report = cli("plugin", "test", str(staged), "--json", "--require-cases")
            receipt["host_cases"] = {key: report[key] for key in ["passed", "failed", "skipped"]}
        install = {"path": str(package), "approval": review["approval"], "archive": review["archive"], "replace": True,
                   "approve": {"command_groups": ["file"], "memory_mib": manifest["runtime"]["limits"]["memory_mib"],
                               "fuel": manifest["runtime"]["limits"]["fuel"], "folders": [
                                   {"name": "exports", "path": str(exports), "read": False, "write": True},
                                   {"name": "imports", "path": str(imports), "read": True, "write": False}]}}

        def run_command(params, preview=False):
            return {"command": "plugin.run", "params": {"path": str(store / "slablabs"),
                    "approval": review["approval"], "entry": "stack", "params": params, "preview": preview}}

        def run_design(commands, source, name, bind=True):
            commands=copy.deepcopy(commands)
            if bind:
                for index,command in enumerate(commands):
                    params=command.get("params",{}).get("params",{})
                    if command["command"]=="plugin.run" and params.get("acknowledge_warnings") and not params.get("review_revision"):
                        probe=copy.deepcopy(command)
                        probe["params"]["preview"]=True
                        probe["params"]["params"]["acknowledge_warnings"]=False
                        reviewed=run_design(commands[:index]+[probe],source,name+f"-review-{index}",False)
                        params["review_revision"]=reviewed[-1]["result"]["job_revision"]
            script, result = root / f"{name}.json", root / f"{name}-result.json"
            script.write_text(json.dumps({"commands": commands}))
            cli("run", str(script), "--in", str(repo / "tests" / source), "--results", "--quiet", "--json-out", str(result))
            return json.loads(result.read_text(encoding="utf-8-sig"))

        all_exports = json.loads((repo / "tests/folded-all-exports.json").read_text())["params"]
        all_exports["body"] = "folded-octahedron"
        # The desktop supplies a scratch design. CLI preview marks the invocation;
        # a disposable process provides the equivalent lifetime here.
        source = repo / "tests/folded-octahedron-mesh.sc"
        original = source.read_bytes()
        hooked=run_design([{"command":"plugin.install","params":install},run_command(all_exports)],source.name,"dialog-hook-contract",False)
        assert hooked[1]["result"]["export_review"]["status"]=="approved", "The real host rejected or did not apply the dialog hook's review stamp"
        assert len(hooked[1]["result"]["files"])==7
        receipt["real_dialog_hook_applied"]=True
        for path in exports.iterdir():
            path.unlink()
        preview_params = dict(all_exports, assembly_step=2)
        result = run_design([{"command": "plugin.install", "params": install}, run_command(preview_params, True)],
                            source.name, "preview")
        assert result[1]["result"]["preview"] is True and result[1]["result"]["files"] == []
        preview_step = result[1]["result"]["assembly"]["current_step"]
        assert preview_step["step"] == 2 and len(preview_step["visible_panels"]) == 2
        assert not list(exports.iterdir()) and source.read_bytes() == original
        inspect_params = dict(all_exports, assembly_step=0, folded_cut_edges="Automatic",
                              folded_edge="E03", folded_apply_edge=True, folded_edge_kind="Cut")
        inspected = run_design([{"command": "plugin.install", "params": install},
                                run_command(inspect_params, True),
                                {"command": "document.inspect", "params": {}}],
                               source.name, "seam-inspection")
        names = [b["name"] for b in inspected[2]["bodies"]]
        seam_result = inspected[1]["result"]
        assert seam_result["panel_count"] == 8
        assert any(edge["id"] == "E03" for edge in seam_result["joins"])
        assert not any(edge["id"] == "E03" for edge in seam_result["folds"])
        assert sum("Folded selected E03" in name for name in names) == 1
        assert sum("Folded flat seam" in name for name in names) == 2
        assert not list(exports.iterdir()) and source.read_bytes() == original
        receipt["seam_inspection"] = {"automatic_with_cut_override": True, "source_marker": 1,
                                      "flat_cut_markers": 2, "files": 0}
        unapproved = run_design([{"command": "plugin.install", "params": install},
                                 run_command(dict(all_exports, acknowledge_warnings=False))],
                                source.name, "warning-review")
        assert unapproved[1]["result"]["files"] == [] and not list(exports.iterdir())
        logs = unapproved[1]["messages"]
        assert "Nominal surface unfolding" in json.dumps(logs), list(unapproved[1])
        assert "No files exported" in json.dumps(logs), logs
        receipt["warning_review"] = {"nominal_logged": True, "withheld_reason_logged": True, "unapproved_files": 0}
        colored_layout = root / "colored-layout.sc"
        result = run_design([{"command": "plugin.install", "params": install}, run_command(all_exports),
                             {"command": "file.save", "params": {"path": str(colored_layout), "cache": False, "preview": False}}],
                            source.name, "octahedron")
        def sketch_color(node):
            if isinstance(node, dict):
                if "color" in node:
                    return node["color"]
                nodes = node.values()
            elif isinstance(node, list):
                nodes = node
            else:
                return None
            return next((color for child in nodes if (color := sketch_color(child)) is not None), None)

        with zipfile.ZipFile(colored_layout) as archive:
            colored_features = json.loads(archive.read("document.json"))["features"]
        for role, expected_color in [("Mountain folds", [0, 255, 0]), ("Tab folds", [255, 136, 0])]:
            sketches = [feature for feature in colored_features if role in feature.get("name", "")]
            assert sketches and all(sketch_color(sketch) == expected_color for sketch in sketches), role
        receipt["fold_sketch_colors"] = {"mountain": "#00ff00", "tab": "#ff8800"}
        folded = result[1]["result"]
        assert folded["export_review"]["status"] == "approved", {"review":folded["export_review"],"findings":folded["findings"]}
        assert len(folded["files"]) == 7
        assert preview_step["description"] == folded["assembly_map"][1]["description"]
        cuts = cut_lines(exports / "folded-sheet-001.dxf")
        labels = [entity for entity in dxf_entities(exports / "folded-sheet-001.dxf") if entity["kind"] == "TEXT"]
        face_heights = [float(value(e, 40)) for e in labels if value(e, 1).startswith("F-")]
        seam_heights = [float(value(e, 40)) for e in labels if value(e, 1).startswith("E")]
        assert len(face_heights) == 8 and min(face_heights) >= 10
        assert seam_heights and min(seam_heights) >= 4
        receipt["label_heights_mm"] = {"face_min": min(face_heights), "seam_min": min(seam_heights),
                                       "seam_max": max(seam_heights)}
        if args.review_svg:
            shutil.copyfile(exports / "folded-layout.svg", args.review_svg)
        cut_area = abs(sum(float(value(e, 10)) * float(value(e, 21)) -
                           float(value(e, 11)) * float(value(e, 20)) for e in cuts)) / 2
        close(cut_area, 69282.03230275509 + 5 * 108)
        folds = cut_lines(exports / "folded-sheet-001.dxf", "FOLD_MOUNTAIN")
        assert len(folds) == 7
        for edge in folds:
            close(math.hypot(float(value(edge, 11)) - float(value(edge, 10)),
                             float(value(edge, 21)) - float(value(edge, 20))), math.sqrt(20000))
        assert len(cut_lines(exports / "folded-sheet-001.dxf", "TAB_FOLD")) == 5
        with zipfile.ZipFile(exports / "folded.zip") as archive:
            assert archive.read("folded-sheet-001.dxf") == (exports / "folded-sheet-001.dxf").read_bytes()
        guide = (exports / "folded-assembly.html").read_text()
        assert guide.count("data-step=") == len(folded["assembly_map"]) == 13
        assert all(html.escape(step["description"], quote=False) in guide for step in folded["assembly_map"])
        receipt["octahedron"] = {"panels": 8, "folds": 7, "joining_pairs": 5, "tab_folds": 5,
                                 "cut_area_mm2": cut_area, "guide_steps": 13,
                                 "preview_disposable_session": True, "preview_files": 0, "source_file_unchanged": True}

        scale = json.loads((repo / "tests/folded-scale-100.json").read_text())["params"]
        scale["body"] = "folded-scale-100"
        result = run_design([{"command": "plugin.install", "params": install}, run_command(scale)],
                            "folded-scale-100.sc", "scale")
        assert result[1]["result"]["export_review"]["status"] == "approved"
        lines = cut_lines(exports / "scale-sheet-001.dxf")
        for edge in lines:
            close(math.hypot(float(value(edge, 11)) - float(value(edge, 10)),
                             float(value(edge, 21)) - float(value(edge, 20))), 100)
        svg = ET.parse(exports / "scale-layout.svg").getroot()
        assert svg.attrib["width"].endswith("mm") and svg.attrib["height"].endswith("mm")
        view = list(map(float, svg.attrib["viewBox"].split()))
        close(float(svg.attrib["width"][:-2]) / view[2], 1, 1e-8)
        polygon = svg.find(".//{http://www.w3.org/2000/svg}polygon")
        points = [list(map(float, point.split(","))) for point in polygon.attrib["points"].split()]
        for size in bounds(points):
            close(size, 100, 0.1)
        pdf = (exports / "scale-all-sheets.pdf").read_text()
        scale_factor = float(re.search(r"q\s*([\d.]+) 0 0 [\d.]+ 0 0 cm", pdf).group(1))
        close(scale_factor, 72 / 25.4, 1e-8)
        path = re.search(r"1 0 0 RG\s*(.*?)h\s*S", pdf, re.S).group(1)
        points = [[float(x), float(y)] for x, y in re.findall(r"([-\d.]+) ([-\d.]+) [ml]", path)]
        for size in bounds(points):
            close(size * scale_factor / (72 / 25.4), 100, 0.1)
        eps = (exports / "scale-sheet-001.eps").read_text()
        scale_factor = float(re.search(r"gsave\s*([\d.]+) [\d.]+ scale", eps).group(1))
        close(scale_factor, 72 / 25.4, 1e-8)
        path = re.search(r"1 0 0 setrgbcolor\s*newpath\s*(.*?)closepath stroke", eps, re.S).group(1)
        points = [[float(x), float(y)] for x, y in re.findall(r"([-\d.]+) ([-\d.]+) (?:moveto|lineto)", path)]
        for size in bounds(points):
            close(size * scale_factor / (72 / 25.4), 100, 0.1)
        receipt["scale_100_mm"] = {"dxf": True, "svg": True, "pdf": True, "eps": True}

        stacked = dict(all_exports)
        stacked.update(slice_mode="Stacked / Interlocked", slice_count=3, distribution="count",
                       material_thickness_mm=3, create_editable_layout=True, acknowledge_warnings=False)
        back_to_folded = dict(all_exports)
        back_to_folded.update(create_editable_layout=False)
        for params in [stacked, back_to_folded]:
            for key in list(params):
                if key.startswith("export_"):
                    params[key] = False
        commands = [{"command": "plugin.install", "params": install}, run_command(all_exports),
                    run_command(stacked), {"command": "component.list", "params": {"bodies": True, "compact": False}},
                    {"command": "document.inspect", "params": {"measure": True}}, run_command(back_to_folded),
                    run_command(stacked), {"command": "component.list", "params": {"bodies": True, "compact": False}},
                    {"command": "document.inspect", "params": {"measure": True}}]
        result = run_design(commands, "folded-octahedron-mesh.sc", "mode-roundtrip")
        first, second = result[2]["result"], result[6]["result"]
        assert first["part_labels"] == second["part_labels"]

        def own_bounds(reply, components, design):
            component = next(c for c in components["components"] if c["name"] == reply["component"])
            names = component["bodies"]
            boxes = [body["bbox"] for body in design["bodies"] if body["name"] in names]
            return sorted(tuple(round(v, 6) for k in ["min", "max"] for v in b[k]) for b in boxes)

        first_bounds = own_bounds(first, result[3], result[4])
        second_bounds = own_bounds(second, result[7], result[8])
        assert first_bounds and first_bounds == second_bounds
        assert result[5]["result"]["fold_count"] == 7 and result[5]["result"]["joining_pairs"] == 5
        assert [f["id"] for f in result[1]["result"]["folds"]] == [f["id"] for f in result[5]["result"]["folds"]]
        receipt["mode_roundtrip"] = {"baseline_parts": first["part_labels"], "dimensions_restored": True,
                                     "folded_settings_reapplied": True}
    receipt["temporary_storage_removed"] = True
    print(json.dumps(receipt, indent=2))


if __name__ == "__main__":
    main()
