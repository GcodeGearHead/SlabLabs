# Plugin regression cases

See the [v1.0.1 release checklist](release-evidence.md) for current results and pending desktop, CAM and physical checks. Older sections below are historical evidence.

## Edge-aligned Radial sections

[Exact-plane recovery](radial-edge-aligned.md) uses the 500 mm CAD dodecahedron,
captured face/edge topology and an independent checker for requested angles,
closed solids, preview and exports. Keep physical checks pending.

## Phase 17 — included in 1.0.1

[Folded panels](unfold-panels.md) uses original 200 mm octahedron mesh/CAD/open
fixtures, seam/tab failures, a valley fold and a 100 mm scale reference. The
reusable checker stages only these cases and eleven existing-mode regressions,
uses a temporary plugin store, measures files and checks mode round trips:

```powershell
python scripts/check-folded-panels.py --cli "C:\Program Files\SolidCraft\solidcraft-cli.exe" --cases
```

It removes temporary packages, grants, designs and exports. The live desktop
comparison and physical trials remain separate, pending checks.

## 0.6.58 dialog checks

- Start with a box. Expand Setup to check Final model size. In The Slabs, turn on the second direction. Set B should appear and the dowel option should disappear. Switch back to one direction to see dowels again.
- In the 0.6.58 package, unchecking Laser-Cut displayed a CNC notice and Run stopped before edits or file writes. For the new CNC behavior, see [CNC slot relief](cnc-slot-relief.md).
- Reopen the command and check that Advanced starts folded. Export should offer Combined DXF with all sheets and ZIP of separate DXFs. With both on, expect a combined file and a ZIP with one DXF per sheet.
- Use [manufacturing-laser.json](manufacturing-laser.json) for the laser check. The [full export case](lay-out-sheets.json) also exercises explicit per-sheet output for scripts.

See [split job checks](split-planning.md) for the 0.6.55 desktop results and walkthrough, transfer results and known SolidCraft 0.75.0 failures. The 3 mm digital reference and trial log are in [calibration](../assets/calibration/README.md).

## 0.6.52 verification

- [x] Pass 44 Rust tests and 83 host cases on SolidCraft CLI 0.68.0.
- [x] Verify [inline stock feedback](stock-sizing.md) on the 0.6.51 desktop build.
- [x] Measure [cut paths and fitted dimensions](compensation.md) for both compensation modes and check invalid exports.
- [x] Transfer v3 profiles between isolated installations, restart and verify earlier imports leave the library intact.
- [ ] In the 0.6.52 desktop dialog, switch compensation modes with 3 mm stock, 0.20 mm kerf and +0.10 mm fit. Check that the 90° slot path changes from 2.90 to 3.10 mm and the fitted width stays 3.10 mm.
- [ ] Cut and measure a coupon and dry-fit the joint before production.

## 0.6.51 verification

All 42 Rust tests and 77 SolidCraft CLI 0.67.1 host cases passed with the same 5,000-call ceiling. See [inline stock feedback](stock-sizing.md) for dialog probe results and the completed desktop checks.

## 0.6.50 verification

All 40 Rust tests and 77 host cases passed with no skipped host cases. Use SolidCraft CLI 0.67.1 and the [5,000-call configuration](../README.md#build-from-source). The CLI default of 256 host calls is too low for this package.

- [Export review and approval expiry](lay-out-sheets.md#phase-7-export-review-0642)
- [Saved records and transfers](prepare-a-model.md#phase-8-profile-review)
- [Regeneration, cancellation and Undo](prepare-a-model.md#phase-9-regeneration-review)
- [Fixed and automatic stock sizing](stock-sizing.md)

## Fixtures

The JSON files exercise the plugin through `solidcraft-cli plugin test` on scratch designs. The box, sloped prism, curved concave prism, and small-gap mesh are copied from `assets/test_files` so the cases can run independently. `cat_model.sc` was imported from `../assets/test_files/Low_Poly_Cat.stl`; its attribution and CC BY-NC 4.0 terms are documented in [the test-file README](../assets/test_files/README.md).

`box-coincident-sets.json` checks coincident-slice reuse through the output body count. `box-partial-coincident-sets.json` checks partial overlap between differently spaced sets.

The 6 mm cat case uses the existing attributed cat mesh, uniformly scaled 3× and converted to a solid in SolidCraft. It checks that all 30 requested layers are generated.

The hollowing cases cover a box and a curved concave solid, including Z-only and combined slice rotations so cavity profiles remain present.

The interlocking box cases check perpendicular slot width and removed area, angled grids with multiple joints, and invalid fit settings. The concave cases check 42 half-laps with zero kerf, no remaining interference and an export with weak-wall warnings. The cat cases exercise tilted interlocking, writing a review guide with or without the editable layout while interlock errors block sheet files, and explicitly accepting those errors to write files. The model-only cases check that Run keeps slices and ignores sheet settings when the layout and file exports are off. The editable-sheet case checks that the default layout creates cut and guide sketches with no files. The hollow-box case checks explicit DXF export with the layout off. Rust tests check independent island splits, gaps in shared material, and rejection of slots that sever stock.

The regression cases also cover stock presets, uniform and per-axis sizing, fit tolerance, material utilization, and the contour nesting export mode. Contour clearance and interior label placement have focused Rust tests in `src/lib.rs`. The two-sheet vector export and preview-only cases check optional outputs and filenames. The writer test in `src/sheet_export.rs` checks page dimensions, closed paths, and rotated labels in SVG, PDF, and EPS. See the [build instructions](../README.md#build-from-source) and [roadmap](../ROADMAP.md).

Run from the repository root after building:

```powershell
'{"max_host_calls":5000}' | Set-Content -Encoding ascii "$env:TEMP/solidcraft-plugin-limits.json"
solidcraft-cli plugin test dist\slablabs --require-cases --plugin-limits "$env:TEMP/solidcraft-plugin-limits.json"
```

`cat_model_moved.sc` shifts the imported cat occurrence to exercise the component-local to world transform used by section prechecks.

The maintainer manually verified closed outlines, DXF layers, and every DXF output mode in representative CAD and laser/CAM software, and verified PDF and EPS import in CAM software.

## Desktop assembly check

Approved Stacked follow-up: [pitch, assembled height and mirrored underside guides](stacked-pitch-underside.md).
SolidCraft 0.80.0 digital checks passed (127 Rust tests, 23 focused host cases and
independent Folded checks). [Corrected stock controls](stock-controls.md),
pitch/underside desktop checks and Folded scale/mode confirmation are pending.
All physical checks remain pending.

Check the [tight slot](box-insertion-tight.json) with **Printable assembly guide** enabled. Step 2 should flag B-1 against A-1, retain the review HTML and withhold the combined DXF. The [angled box](box-interlock-oblique.json) exercises path checks without exporting a guide.

After Run, verify the original body is hidden and can be shown again in the Browser. Check that the generated slices and any enabled sheet sketches remain visible. With [interlock errors](cat-interlock-export-warning.json), verify the HTML guide reads **Review only** and no new sheet files are written.

For the [interlocked box](box-assembly-guide.json), enable **Printable assembly guide**. Confirm that step 1 shows A-1, step 2 adds B-1 and step 0 shows both. Run at step 1. Open `slice-assembly.html` and check for two outlines, reciprocal slot numbers and a slide direction on B-1. Compare both drawings with the sheets.


1. Open [cat_model.sc](cat_model.sc) in SolidCraft. Use one slice direction with **Slice distribution** set to **count**, **Requested slice count** set to **3**, 3 mm material, and the default rotation (X 0°, Y 0°, Z 90°).
2. With live **Preview** on, set **Assembly preview step** to **1** to show the first part. Increase the step to add one part at a time. Set it to **0** for the full stack.
3. Click **Run**. The final two islands, `A-3.1` and `A-3.2`, should be bright red under **SlabLabs Output**. The preview tint may mask the body colors.

The [host fixture](cat-assembly-warning.json) checks both warning IDs and verifies that a nonzero preview step still exports all six parts. A focused Rust test checks that edge contact and overlap through an opening do not count as material overlap.
