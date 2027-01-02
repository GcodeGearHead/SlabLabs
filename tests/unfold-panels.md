# Folded panels — Phase 17

> **v1.0.1 release checkpoint:** the owner approved publication of this feature set. Earlier candidate versions and no-publish notes below describe historical checkpoints, superseded by this approval. See the [release checklist](release-evidence.md) for current validation and pending work. All physical checks remain pending.

## Resume checkpoint

Implementation approved on 2026-12-31. Branch: `feat/phase17-folded-panels`.
Baseline: released v1.0.0, commit f6841db. Do not push, merge or release.
Implementation and digital verification are complete in the local 1.1.0 ZIP.
On 2027-01-01 UTC, 101 Rust tests, package validation and 31 focused host cases
passed (20 Folded cases and 11 existing-mode regressions; zero failed/skipped).
The independent checker passed octahedron geometry, four-format 100 mm scale,
preview step/guide correspondence and a mode round trip. The same eleven
existing-mode cases passed on released v1.0.0 using CLI 0.79.0, which was
reconfirmed as the latest stable host after the final checks.

T089–T096 are checked. T097 stays open for live desktop and physical outcomes.

Paused by the owner on 2027-01-01 UTC to work on Stacked positioning outlines.
Latest desktop confirmation: warning visible, exported text readable, no files
before acknowledgement and all requested documents after acknowledgement. Those
corrections are passed. Resume with desktop 100 mm scale and mode round trips;
all physical checks (including Radial/Spline dry fits and CNC scrap cut) stay pending.

Owner confirmation, 2027-01-01 UTC: setup and baseline preview through walkthrough
step 6 passed: 200 mm octahedron, eight panels, one net, seven mountain folds,
five paired joining seams/tabs, no overlapping panels, assembled and flat previews.
The owner subsequently confirmed preview cancellation and Run both worked. All four
native sketch roles (Cut, Guides, Mountain folds, Tab folds) are present and folds
are separate from Cut. On 2027-01-01 UTC the owner also confirmed the green/orange
colours, seam markers, tab switching between Face A and Face B, Off leaving four
tabs, and Exit without Run. The owner then confirmed Cut → Fold → Automatic worked,
all eight panels remained present without overlap, and Exit without Run succeeded.
The owner next confirmed no files before acknowledgement, all requested documents
after acknowledgement, and the guide matching Preview. The nominal warning was
initially not visible and exported labels were too small; the owner subsequently confirmed both corrections passed. Desktop scale and mode round trips still need recorded outcomes.
All physical checks remain pending.
During implementation no desktop plugin was installed or updated. The owner later
installed the candidate and reported a disabled desktop form (see launch fix below).
Reinstall the corrected candidate and follow the checklist below; record outcomes
before marking the remaining task complete. No push, merge or release is authorized.

Current v1.0.1 ZIP SHA256: `1d36ea35b5dc7dabefc7f3a1cd22dd33e8b186afdb55ca350c622daf4419b0ea`.

After the approved manufacturing follow-up, independent Folded checks pass on
installed 0.80.0, including acknowledgement-gated exports and four-format 100 mm
scale. CLI mode comparisons explicitly reapply retained settings; live dialog
restoration remains pending. [Latest record](manufacturing-controls.md)
The archive contains only its manifest, component and runtime assets.
The main temporary verification directory was removed after verification; cleanup was confirmed.

The base fixture is a regular octahedron with vertices at ±100 mm on the X,
Y and Z axes: 200 × 200 × 200 mm overall, eight equilateral triangles,
six vertices, twelve edges, edge length 141.421356237 mm and surface area
69282.032302755 mm². Removing the +X,+Y,+Z face leaves seven panels,
three boundary edges and 60621.778264911 mm². Open boundaries are intentional.

## Verified host capabilities before implementation

SolidCraft CLI 0.79.0; official portable x64 archive SHA256
`e3c198e964eaa03907f24e25593064f6b584795d13dc6a438cb12a83c18e50f7`.
The installed desktop was still 0.78.0. No live desktop check is claimed.

- Raw closed/open STL imports and `model.mesh` preserve 8/7 triangles and six
  shared vertices. Open meshes need no repair. `model.edges` exposes no mesh
  edges; numbered controls are required. CAD edge picking succeeds.
- Exact closed/open CAD variants expose 8/7 planar faces and twelve edges.
- Native seam editing and restoring reproduced flat dimensions exactly.
- Native `sheet.tab` rejected all ten tested cut-edge placements on the folded
  octahedron. Use plugin-owned nominal flat tabs, not metal bend allowances.
- An editable flat tab rebuilt width/depth/taper 20/6/2 → 16/4/3 mm with one
  closed profile and zero remaining degrees of freedom.
- A temporary read-only plugin passed ten field/geometry cases across closed
  and open CAD and meshes, including invalid choices and negative dimensions.
- Host mesh reads are capped at 8192 vertices and 16384 triangles. Bounded
  processing must refuse incomplete results. Temporary verification files were removed.

## Acceptance and desktop retest

### Desktop launch fix

The owner's first launch displayed “This entry needs to be run from the agent or
CLI.” SolidCraft 0.79.0's `plugin_menu::selection_field` rejects `default` on a
selection property, including an empty array. The new `folded_cad_edges` field
declared `default: []`, disabling the entire form before its dialog hook ran.
Removed that keyword; the host already initializes selections empty. The focused
`desktop_selection_fields_omit_defaults` regression passed. Rebuilt and inspected
the ZIP, then reran package validation, octahedron/export/100 mm scale checks and
the mode round trip on CLI 0.79.0; all passed and temporary storage was removed.
The earlier CLI cases did not exercise desktop schema rendering. Reinstallation
and the rest of the live desktop checklist remain pending; physical checks remain pending.

### Mode visibility and thickness correction

The owner's next screenshots confirm the desktop form opens and show an assembled
preview and flat net. They also show unrelated Spline/Radial/slice/dowel fields and
internal fields in Folded panels with Reset checked. Reset used the absent selection
default as `null`, invalidating the hook reply. Reset now uses an empty array and
handles a held checkbox once rather than resetting every edit. Mode-owned controls
also have declarative visibility, and shared visibility runs before the Folded branch.
Folded hides all split-joint controls, uses Custom 0.2 mm stock on entry/reset and
restores the other modes' material settings on leaving. Explicit edits and loaded
fabrication presets remain supported. Errors during geometry review retain the
visibility patches and appear at Cut edges, immediately below the mode selector.

Desktop retest: reinstall the corrected ZIP, cycle Stacked, Interlocked, Radial,
Spline and Folded. Verify only the active family's controls appear and no internal
state fields appear. In Folded, verify Inspect or edit seam is visible and Custom
thickness starts at 0.2 mm. Checking Reset leaves the CAD selection empty. Enable
Advanced seam IDs and edit the complete list while Reset stays checked; the edit
must remain. Clear Reset before requesting another reset.
Check an explicit thickness edit survives other edits, then switch away/back and
confirm the mode's default is 0.2 mm. All physical checks stay pending.

Corrective verification: 17 focused profile tests passed, then all 104 Rust tests
passed. The existing export-review regression now changes 0.2 mm to 0.3 mm, since
0.2 mm is the new fallback. All 31 focused 0.79.0 host cases passed, as did ZIP
validation, octahedron/export/100 mm/mode-round-trip checks. Formatting and diff
checks passed; temporary checker storage was removed. The corrected desktop
visibility/reset/thickness behavior still needs confirmation in the live dialog.

### Seam workflow correction

The E10 boundary error was reproduced against the owner's active design using
read-only inspection: `Imports/folded-octahedron-open-cad.sc` has seven CAD faces.
The complete cut list supplied earlier belongs to the closed eight-face fixture;
edge IDs must not be copied between sources. Automatic worked on the open source.

The normal workflow now needs no typed IDs. Advanced seam IDs hides the complete
list unless enabled or a legacy explicit list is active. Inspect or edit seam
lists only shared connections with current fold/joining-cut roles. Step 0 adds a
magenta marker on the assembled seam and its one fold/two cut copies on the flat
net; Face A is teal and Face B is blue. Open borders are counted and explained,
and cannot be chosen as joining seams. Selection only inspects; applying a Cut or
Fold overrides Automatic for that connection. Explicit complete lists still work
for controlled fixtures. The boundary error now explains the actual panel count,
that the edge is already open and how to return to Automatic.

All 106 Rust tests and 31 focused 0.79.0 cases passed. The independent native-host
checker verified one assembled seam marker and two flat cut markers, no preview
files, unchanged source bytes, package/exports/scale/mode round trips and cleanup.
Desktop confirmation of marker visibility and controls remains pending.

Native sketch colour follow-up: the owner confirmed cancellation, Run and all
four separate sketch roles. At their request, Mountain folds now receives
`#00FF00` and Tab folds `#FF8800` through `sketch.set_color` after sketch creation.
The two existing sketches in the owner's open design were recoloured; the test
fixture was not saved over. The rebuilt ZIP passed package validation and the
focused 0.79.0 checker, including exact RGB colours in a saved temporary `.sc`,
octahedron/seam previews, exports, four-format scale and mode round trips. Temporary
verification storage was removed. Next desktop check: inspect a joining cut at
step 0, apply tab Face A then Face B then Off, confirm the magenta/teal/blue mapping
and one fewer tab with Off, then Exit without Run. Physical checks stay pending.

Desktop retest: set any legacy complete list back to Automatic and disable
Advanced seam IDs. Check the source panel/open-border counts for both closed and
open fixtures. At assembly step 0, select a connection, locate its magenta marker
on both views and check the teal/blue tab-side correspondence. Apply Cut to one
shared connection while the complete list remains Automatic, then clear Apply
before inspecting others. Verify every face remains present and paired cut edges
match. No physical checks are complete; Radial/Spline/CNC checks remain pending.

The baseline desktop preview is owner-confirmed; the remaining desktop retest is
pending. Use SolidCraft 0.79.0 or newer; the installed
desktop during implementation was 0.78.0. Install the released 1.0.1 ZIP through
Preferences → Plugins, review its package permissions and set the host-call ceiling
to at least 5000. Use disposable designs and an empty exports folder.

1. Open `folded-octahedron-cad.sc` and choose **Folded panels** under **The Slabs**.
   Use Custom material, 0.2 mm stock, Laser-Cut, zero kerf/fit, Custom Fixed
   600 × 600 mm sheets, 5 mm margins and no stock rotation. Confirm the source
   measures 200 mm in each axis and an edge measures 141.421356 mm.
2. For the closed fixture only, enable **Advanced seam IDs** and set **Complete
   cut-edge list (advanced)** to `E03,E05,E08,E10,E11`. These are midpoints
   (-50,0,50), (0,-50,-50), (0,50,-50), (0,50,50), (50,0,50).
   Expect eight panels, one net, seven mountain folds and five paired joining
   seams/tabs. Preview step 0 shows all nominal panels and the flat net.
3. Add `E12` (50,50,0) to the cut list. Expect two nets, six folds and six
   joining pairs. Select **Inspect or edit seam → E12**, set Cut, Face A and width/depth/taper
   16/4/3 mm; enable **Apply to selected edge**. Switch to Face B, then Off.
   Expect six tabs on either side, five with Off. Clear Apply before inspecting
   another edge. Remove E12 from the list and restore its connection to Automatic
   to recover the original net; the explicit edge override must not remain Cut.
4. With **Inspect or edit seam → Automatic layout / tab defaults**, enter width 180 mm. Expect an actionable
   size error; acknowledgement must not allow files. Restore width 20 and enter
   global depth 200 mm to exercise `folded-tab-clash.json`; expect an overlap
   refusal. A single E03 tab at depth 200 mm is a valid separate positive case;
   per-edge dimensions must not leak into defaults. Restore 20/6/2 before continuing.
5. Repeat on `folded-octahedron-mesh.sc`: use numbered edges; CAD edge picking
   is absent. Open `folded-octahedron-open-mesh.sc` and the open CAD variant.
   Use cuts `E03,E05,E08`: expect seven panels, six folds, three joining pairs
   and three free boundary edges. Nothing closes or tabs those boundaries.
6. Open `folded-valley.sc`; use Automatic cuts. Expect two panels and one valley
   fold. `folded-nonmanifold.sc` must be rejected before production output.
7. Cancel and replace previews and confirm the source survives. Run the closed
   octahedron with editable layout enabled. Under **Nested Sheet DXF**, inspect
   separate Cut, label Guides, Mountain folds and Tab folds sketches; the valley
   fixture instead has a Valley folds sketch. Cut sketches contain no folds.
   Native DXF imports expose editable curves without layer/style information,
   which is why fold roles have separate named sketches.
8. Enable the printable guide and formats. Run once without acknowledgement:
   no files. Review the nominal-material warning, acknowledge and Run: seven
   enabled output files. Compare all thirteen desktop steps with the printed
   prepare/fold/join checklist and edge IDs. The 3D preview shows nominal panels,
   not simulated tab folding or a certified motion path.
9. Switch to Stacked, generate three layers, return to Folded, then back to the
   same Stacked settings. Compare part IDs and dimensions. Folded seams and tabs
   remain design-bound. Save a fabrication profile explicitly, reload it and
   confirm its three tab dimensions transfer without edge IDs or seam overrides.
10. Use `folded-scale-100.sc` at zero kerf. Measure 100 mm in DXF, SVG, PDF and
    EPS within 0.1 mm. Verify SVG imports at mm scale, fold styles stay separate
    from through-cuts, and the zipped DXF matches the individual sheet.

Physical fit and strength are not established by any digital check.

## Repeatable digital checks

From the SlabLabs repository after building:

```powershell
cargo test --lib --quiet
python scripts/check-folded-panels.py --cli "C:\Program Files\SolidCraft\solidcraft-cli.exe" --cases
```

The checker validates the ZIP, stages only the folded cases and eleven existing
mode cases, then uses a private temporary plugin store for exports. It measures
cut area and fold edges, checks the thirteen-step guide, compares ZIP bytes,
checks 100 mm in all four formats and compares Stacked part labels/bounds across
a Folded round trip. It verifies restoration of the actual fold-edge IDs, not
just their count. All temporary packages, grants and exports are removed.

CLI `plugin.run` with `preview: true` marks the invocation but does not restore
its session. The checker uses a fresh disposable process to match the desktop's
scratch-design lifetime, verifies no preview files and unchanged source bytes.
Live desktop cancellation/replacement remains a separate check.

Current measured octahedron output: 30 closed cut segments,
69822.032302755 mm² including five 108 mm² tabs, seven 141.421356237 mm
mountain folds, five tab folds and thirteen guide steps. The 100 mm reference
passed DXF/SVG/PDF/EPS checks. No thickness allowance or verified tab/glue motion
is implied. Limits: 128 simple planar panels, no per-panel holes/multiple loops,
bounded geometry work and the existing 5000-call/64 MiB/30-second invocation budget.

The final saved design was rendered with the 0.79.0 offscreen renderer and
inspected: an assembled octahedron and its tabbed triangular net. Native sketch
inspection confirmed Cut: 30 curves; label Guides: 1222 curves; Mountain folds:
7 curves; Tab folds: 5 curves. The valley case verified its separate Valley folds
sketch. This is not a live dialog or physical-fit test. SVG numeric scale is
verified; external cutting-software import remains part of desktop/release review.

## Outstanding evidence

Warning/label follow-up: the owner confirmed acknowledgement gates the files and
the exported guide matches Preview, but saw no nominal warning and found labels
too small. Fixed the absent warning log and added an explicit withheld-export
message plus the full warning beside acknowledgement. Folded labels now use panel
area, interior clearance and occupied label boxes instead of fixed 2/3 mm heights.
Face, seam and net annotations share the same fitted geometry across exports and
editable sketches. Cut and fold paths remain unchanged.

Verification: 22 focused Folded tests and all 108 Rust tests passed, including
50/200/800 mm proportional sizing, concave-panel containment and label separation.
All 31 focused 0.79.0 cases passed. The independent checker verified warning log
messages and zero unacknowledged files, 13.028 mm face and 9.771 mm seam heights on
the 200 mm octahedron, seven exports, sketch colours, seam markers, 100 mm scale
in all four vector formats and mode round trips. The owner confirmed desktop
readability and warning visibility passed. Physical checks remain pending.

Rendered the generated SVG at 1200 px and visually inspected the larger face,
edge and net IDs: readable and separated from cuts and one another. The temporary
SVG/PNG review copies and private host-check storage were removed. The checker's
optional `--review-svg PATH` retains a caller-chosen copy for this review; remove
that copy after inspection. The default checker leaves no review artifact.

- Final package, named guide sketches and automated checks: passed.
- Live desktop setup/baseline preview: owner-confirmed through walkthrough step 6.
- Live desktop preview cancellation, Run, all four sketch roles and fold/Cut
  separation: owner-confirmed on 2027-01-01 UTC.
- Live desktop sketch colours, seam markers, tab Face A/B/Off (four tabs remain)
  and Exit without Run: owner-confirmed on 2027-01-01 UTC.
- Live desktop Cut → Fold → Automatic, all eight panels retained without overlap
  and Exit without Run: owner-confirmed on 2027-01-01 UTC.
- Live desktop export gating, all requested documents after acknowledgement and
  guide/Preview correspondence: owner-confirmed on 2027-01-01 UTC; warning visibility
  and larger-label corrections are owner-confirmed passed.
- Remaining live desktop retest: pending.
- SC-04 octahedron physical fold/glue trial: pending.
- Radial and Spline physical dry fits: pending, unchanged.
- CNC scrap cut: pending, unchanged.
