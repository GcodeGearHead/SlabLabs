# Edge-aligned Radial CAD sections

> **v1.0.1 release checkpoint:** the owner approved publication of this feature set. Earlier candidate versions and no-publish notes below describe historical checkpoints, superseded by this approval. See the [release checklist](release-evidence.md) for current validation and pending work. All physical checks remain pending.

Maintainer repair, local unreleased 1.1.0. No push, merge or release. All physical
checks remain pending, including Radial/Spline fits, CNC scrap cutting, Folded
fold/glue and positioning/underside registration.

## Reproduction and correction

`regular_dodecahedron.sc` contains one closed, twelve-face CAD dodecahedron
scaled to 500 × 500 × 500 mm. At axis X/Y 0/0, four ribs, start angle 0°,
two horizontal supports and 3 mm stock, SolidCraft 0.80.0 returns only two
disconnected section lines for the first rib. At 1° it returns a closed
six-sided section. The 0° section is missing whole sides; increasing the
0.01 mm endpoint repair distance cannot repair it.

Radial now tries exact CAD face-boundary recovery when native section fitting
returns an invalid/open section or misses a crossing. It intersects straight
boundaries of planar faces at the original normal and offset, handles coincident
edges, and applies face parity to preserve holes and disconnected material.
Shared import endpoints are welded within 0.00001 mm before containment tests.
Only closed, unbranched contour graphs are accepted. Topology is read at most
once per invocation and adds two host calls when recovery is needed. Ordinary
successful native fits retain their existing path.

Recovery requires exact planar faces, straight edges and closed edge ownership.
Unsupported or unclosed recovery blocks output with the rib number, requested
angle, original failure, and a closure/curved-geometry explanation. It never
rotates or translates the requested rib plane. Successful recovery is retained
in `slice_diagnostics` as `section_recovered` and does not create an advisory
warning requiring acknowledgement.

## Regression checks

`radial-edge-aligned.json` exercises all four requested cardinal angles and six
parts on the native host. `radial-dodecahedron.topology` captures the public
`model.faces`/`model.edges` results for that same fixture, including sub-nanometre
endpoint differences. Rust checks cover imported topology, an offset axis,
coincident boundaries, holes, concave/disconnected material, open/curved source
rejection and the actionable error text.

```powershell
cargo test --lib radial::tests --quiet
python scripts/check-radial-sections.py --cli "C:\Program Files\SolidCraft\solidcraft-cli.exe"
```

The checker uses private temporary packages, grants and exports. It checks
native Radial/CNC and existing-mode cases, disposable Preview, all four measured
rib normals, symmetric stock skin offsets ±1.5 mm about each unchanged requested
plane, closed solids and full-height silhouettes, six-part inventory, automatic
DXF/SVG export without spurious warning acknowledgement, ordinary 1° sections,
unchanged source bytes and cleanup.

## Desktop retest

1. Cancel the currently open form. Install the rebuilt `dist/slablabs.zip`;
   retain existing imports/exports grants. Open the Plugins group menu to refresh
   the installed manifest, then open SlabLabs again.
2. Keep the existing `regular_dodecahedron.sc` source. Select Radial, Original
   model size, axis X/Y 0/0, four ribs, start 0°, two horizontal supports and
   Laser-Cut with 3 mm material.
3. Wait for Preview: expect four cardinal ribs and C-1/C-2, with no open-endpoint
   error. Start angle must still read 0°. Check assembly steps, then return to 0.
4. Change start to 1°, confirm ordinary Preview, then return to 0°. Cancel/Exit
   without Run; the source model should be restored. Keep physical checks pending.

## Verification record

132 Rust tests passed, including six focused Radial tests. On installed
SolidCraft CLI 0.80.0, package validation and 14 native cases passed with zero
failures/skips. The independent checker verified four recovered ribs, six parts,
closed solids with full-height silhouettes, exact requested cardinal normals and
stock skin offsets −1.5/+1.5 mm within 0.000001 mm. Preview wrote no files;
DXF/SVG exported without acknowledgement for successful recovery. The ordinary
1° fit used the native path. Source bytes were unchanged and temporary storage
was removed.

Independent Folded checks also passed: real dialog hook, warning gate, colours,
eight panels/seven folds/five joins, 100 mm in four export formats and explicit
retained CLI mode settings. Remaining Folded desktop scale/mode-restoration
checks and all physical trials stay pending.

The rebuilt ZIP was installed using the existing owner authorization, retaining
the imports/exports grants. The Plugins menu was refreshed. In the live 0.80.0
desktop form on the open dodecahedron, four ribs/two supports previewed at 0°
without an endpoint error; 0° → 1° → 0° also passed. Start angle remained exactly
as requested. The form was cancelled without Run. The original single body and
two-feature timeline remained, dirty was false, and undo/redo counts remained
4/1. This repair did not repeat the assembly animation or physical fit trials.

Final `dist/slablabs.zip` SHA256:
`25e2260c1d639480b7da6de44c79d06b04433bbb26e7b8e8b681bec268dba0e3`.
Manifest/component parity passed; tests and source are excluded from the ZIP.
`git diff --check` passed. The topology capture workspace was removed; reusable
fixtures remain under tests. No push, merge, release or physical trial occurred.
