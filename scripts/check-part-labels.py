"""Measure label proportions on a synthetic fixture and an optional temporary user mesh."""
import argparse
import json
import math
from pathlib import Path
import shutil
import subprocess
import tempfile
import zipfile


def dxf_parts(path):
    lines = path.read_text().splitlines()
    entities, current = [], None
    for code, text in zip(map(int, lines[::2]), lines[1::2]):
        if code == 0:
            if current:
                entities.append(current)
            current = {"kind": text, "pairs": []}
        elif current:
            current["pairs"].append((code, text))
    pending = []
    def value(e, code, default=None):
        return next((v for k, v in e["pairs"] if k == code), default)
    def point(e, x, y):
        return [float(value(e, x)), float(value(e, y))]
    for e in entities:
        if value(e, 8) in ["OUTLINE", "HOLES"]:
            if e["kind"] == "LINE":
                pending.append((point(e, 10, 20), point(e, 11, 21)))
            elif e["kind"] == "LWPOLYLINE":
                points, x = [], None
                for code, text in e["pairs"]:
                    if code == 10:
                        x = float(text)
                    elif code == 20:
                        points.append([x, float(text)])
                pending.extend(zip(points, points[1:] + points[:1]))
            elif e["kind"] == "CIRCLE":
                cx, cy = point(e, 10, 20)
                r = float(value(e, 40))
                points = [[cx+r*math.cos(i*math.tau/180), cy+r*math.sin(i*math.tau/180)] for i in range(180)]
                pending.extend(zip(points, points[1:] + points[:1]))
            else:
                raise AssertionError(f"Unhandled test outline: {e['kind']}")
        elif e["kind"] == "TEXT" and value(e, 8) == "PART_IDS":
            yield value(e, 1), point(e, 10, 20), float(value(e, 40)), float(value(e, 50, 0)), pending
            pending = []


def inside(point, edges):
    x, y = point
    hits = 0
    for (x1, y1), (x2, y2) in edges:
        if (y1 > y) != (y2 > y) and x < (x2-x1)*(y-y1)/(y2-y1)+x1:
            hits += 1
    return hits % 2 == 1


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cli", required=True)
    parser.add_argument("--mesh", type=Path, help="Optional model.mesh JSON, transformed to world mm; never copied to the repository")
    parser.add_argument("--review-svg", type=Path)
    args = parser.parse_args()
    repo = Path(__file__).resolve().parents[1]
    package = repo / "dist/slablabs.zip"
    receipt = {}
    with tempfile.TemporaryDirectory(prefix="slablabs-label-check-") as temporary:
        root = Path(temporary)
        store, exports, imports = [root / p for p in ["plugins", "exports", "imports"]]
        for folder in [store, exports, imports]:
            folder.mkdir()
        limits = root / "limits.json"
        limits.write_text(json.dumps({"max_host_calls": 5000}))
        common = ["--plugins-dir", str(store), "--plugin-limits", str(limits)]
        def cli(*command):
            p = subprocess.run([args.cli, *command, *common], capture_output=True, text=True)
            if p.returncode:
                raise RuntimeError(p.stderr[-2500:] or p.stdout[-2500:])
            return json.loads(p.stdout) if p.stdout.strip() else None
        cli("plugin", "check", str(package), "--json")
        review = cli("exec", "plugin.install", json.dumps({"path": str(package), "dry_run": True}))
        with zipfile.ZipFile(package) as archive:
            manifest = json.loads(archive.read("plugin.json"))
        install = {"path": str(package), "approval": review["approval"], "archive": review["archive"], "replace": True,
                   "approve": {"command_groups": ["file"], "memory_mib": manifest["runtime"]["limits"]["memory_mib"],
                               "fuel": manifest["runtime"]["limits"]["fuel"], "folders": [
                                   {"name": "exports", "path": str(exports), "read": False, "write": True},
                                   {"name": "imports", "path": str(imports), "read": True, "write": False}]}}
        cases = [("synthetic", repo / "tests/stacked-labels-small-islands.sc", False)]
        if args.mesh:
            mesh = json.loads(args.mesh.read_text())
            low = [min(v[i] for v in mesh["positions"]) for i in range(3)]
            high = [max(v[i] for v in mesh["positions"]) for i in range(3)]
            center = [(a+b)/2 for a, b in zip(low, high)]
            scale = 100 / max(b-a for a, b in zip(low, high))
            mesh["positions"] = [[center[i]+(v[i]-center[i])*scale for i in range(3)] for v in mesh["positions"]]
            stl = root / "user-source.stl"
            text = ["solid user_verification"]
            for triangle in mesh["triangles"]:
                text += ["facet normal 0 0 0", "outer loop"] + ["vertex " + " ".join(map(str, mesh["positions"][i])) for i in triangle] + ["endloop", "endfacet"]
            stl.write_text("\n".join(text + ["endsolid user_verification"]))
            source = root / "user-source.sc"
            script = root / "import.json"
            script.write_text(json.dumps({"commands": [{"command": "file.insert_mesh", "params": {"path": str(stl)}},
                                                       {"command": "file.save", "params": {"path": str(source), "cache": False, "preview": False}}]}))
            cli("run", str(script), "--quiet")
            cases.append(("user_mesh", source, True))
        base = json.loads((repo / "tests/stacked-labels-small-islands.json").read_text())["params"]
        for name, source, resized in cases:
            original = source.read_bytes()
            params = dict(base, file_prefix=name)
            if resized:
                params.update(size_mode="Original")
            script, result = root / f"{name}.json", root / f"{name}-result.json"
            script.write_text(json.dumps({"commands": [{"command": "plugin.install", "params": install},
                {"command": "plugin.run", "params": {"path": str(store / "slablabs"), "approval": review["approval"], "entry": "stack", "params": params}}]}))
            cli("run", str(script), "--in", str(source), "--quiet", "--results", "--json-out", str(result))
            generated = json.loads(result.read_text(encoding="utf-8-sig"))[1]["result"]
            measured = []
            outside = []
            for sheet in exports.glob(f"{name}-sheet-*.dxf"):
                for label, center, height, angle, edges in dxf_parts(sheet):
                    points = [p for edge in edges for p in edge]
                    short_side = min(max(p[i] for p in points)-min(p[i] for p in points) for i in range(2))
                    assert height <= max(0.75, min(5, short_side*0.08)) + 1e-5, (label, height, short_side)
                    assert 0.75 <= height <= 5
                    a = math.radians(angle)
                    hw, hh = len(label)*height*0.65/2, height/2
                    corners = [[center[0]+x*math.cos(a)-y*math.sin(a), center[1]+x*math.sin(a)+y*math.cos(a)] for x, y in [(-hw,-hh),(-hw,hh),(hw,hh),(hw,-hh)]]
                    if not all(inside(p, edges) for p in corners):
                        outside.append(label)
                    measured.append(height)
            assert len(measured) == len(generated["part_labels"]) and measured
            assert not outside, outside
            assert source.read_bytes() == original
            receipt[name] = {"parts": len(measured), "label_min_mm": min(measured), "label_max_mm": max(measured), "outside_labels": outside, "source_unchanged": True}
            if args.review_svg and (name == "user_mesh" or not args.mesh):
                shutil.copyfile(exports / f"{name}-layout.svg", args.review_svg)
    receipt["temporary_storage_removed"] = not root.exists()
    print(json.dumps(receipt, indent=2))


if __name__ == "__main__":
    main()
