# Roadmap

## Available in 1.0.1

SlabLabs 1.0.1 adds nominal Folded panels for planar CAD and faceted manifold meshes, including open shells and deliberate multiple nets. Seam/tab editing, labelled layouts and separate fold roles are included. The 200 mm octahedron desktop preview, Run/Cancel, seam/tab edits, warning acknowledgement and guide checks passed. Desktop 100 mm scale/mode restoration and physical fold/glue trials remain pending.

Stacked slices gain dashed top positioning outlines, optional mirrored underside files, stock-based pitch with 0.01 mm adjustments, assembled height and proportionate labels. Stock controls distinguish Custom/Fixed and Preset size/Manual dimensions. Menus show mode/method-relevant controls, default to Laser-Cut and explain reset and material limits. Radial CAD recovery retains the exact requested angle and axis.

See the [1.0.1 release notes](RELEASE_NOTES.md), [manual](HOW_TO.md) and [release checklist](tests/release-evidence.md). Digital checks target installed SolidCraft 0.80.0; the latest published host, 0.81.0, is unverified. All physical checks remain pending.

### Export repairs

These repairs cover the angled Cat and concave spline cases found in 0.6.58.

- [x] **Angled Cat sections** — Implemented closed-path recovery and verified all three fixtures on SolidCraft CLI 0.76.0. Both single-set cases exported 25 parts with matching DXF and PDF paths. Set 2 verified 55 editable layout parts including B-4.3. Critical interlock findings withheld files. On CLI 0.75.0 the published package reproduced the A-4.4 failure and the rebuilt package exported all five A-4 islands as closed DXF and PDF paths.
- [x] **Spline conversion** — The local build flattens supported control splines within 0.005 mm and recovers ambiguous hollow sections from the source shell. All five concave fixtures passed DXF/PDF closure, dimension and inventory checks on CLI 0.76.0. Unsupported geometry still blocks output.

See the [How To Manual](HOW_TO.md) for the controls, output formats, and [current limits](HOW_TO.md#current-limits).

## Next Planned Feature Timeline

- Resume Folded desktop 100 mm scale, profile and mode-restoration checks, then record fold/glue trials. Keep Radial/Spline dry fits and the CNC scrap cut pending.
- Finish stacked label, pitch/height, top/underside desktop checks and CAM flip review, plus manual fixed-size Run and saved-stock checks. Verify on SolidCraft 0.81.0 after the owner updates the host.
- Continue with Angled sections (Phase 18), production SVG (Phase 19), then six-mode parity and usability/performance review (Phase 20). These remain planned.

> [!NOTE]
> The completed items below track package manifests and matching implementations. Keep the package, README, and this roadmap in sync for each release.

### Step-by-step implementation checklist for 123D Make parity

Keep the current workflow stable while new algorithms are developed behind separate options. A feature is complete only after its preview, export, and assembly behavior have been checked.

#### Phase 1 — Stabilize slicing and preview

- [x] Create repeatable reference designs for a box, a sloped form, a concave form, and a mesh with small profile gaps.
- [x] Avoid a redundant `sketch.loose_ends.tie` host call when a fitted section profile is already tied (included in 0.6.13).
- [x] Transform mesh prechecks from component-local into world coordinates so moved/scaled components do not pass empty planes to section fitting (0.6.14).
- [x] Reuse coincident slice planes across matching direction sets to avoid duplicate section, sketch, repair, and extrusion host calls (0.6.15).
- [x] Confirm preview cleanup follows SolidCraft's dialog contract: previews run in disposable scratch sessions that are discarded on cancellation or replaced inputs; errors roll back the run. [Host preview contract](https://github.com/tangency-labs/solidcraft/blob/main/docs/plugins.md#preview). Use the desktop dialog to check cancellation and preview replacement.
- [x] Validate one and two slice directions across the reference designs at practical counts; maintainer validated both directions for every model, and all 17 regression cases pass under the standard 256-call limit (0.6.15).
- [x] Report empty and invalid sections, flag potentially thin profiles using a conservative bounding-box estimate, and allow individual slices to be omitted by 1-based number or range per direction.

#### Phase 2 — Model and material setup

- [x] Use SolidCraft solid/mesh bodies and allow a body name when a design contains multiple bodies.
- [x] Support [fixed and automatic sheet sizing](tests/stock-sizing.md), with 400 × 400 mm defaults, margins and rotation limits. Oversized parts can be checked in the split planner.
- [x] Apply kerf compensation to dowel-hole diameter.
- [x] Add reusable stock-sheet presets and material-thickness profiles.
- [x] Add final-size controls for uniform and per-axis scaling where SolidCraft's API permits safe body resizing.
- [x] Apply signed fit once to the modeled opening. Choose SlabLabs or External for kerf compensation.
- [x] Check [outside edges, holes and projected slot widths](tests/compensation.md) in both modes. Confirm stock fit after compensation.
- [x] Verify v3 materials and stock and v4 fabrication presets across restarts and transfers. Reject retired preset versions.
- [ ] Verify the new compensation selector and its dimension hints in the SolidCraft desktop dialog.
- [x] Offer mesh simplification or repair only when supported by SolidCraft, or link to host tools.
- [x] Add an optional first-step hollowing operation that removes picked face(s), shells the selected solid, and preserves hollow section profiles; prompt to convert mesh bodies first (0.6.17).

#### Phase 3 — Slice controls

- [x] Configure layer count/pitch and Euler rotation independently for two slice sets; the second set is optional. Euler Z rotates the section plane within its normal direction.
- [x] Default pitch to stock thickness at 0.01 mm resolution, hide inactive count/pitch controls, and report assembled height. Number mode derives sampling pitch from body extent and reports the feasible maximum.
- [x] Add optional dashed next-layer positioning outlines and separate mirrored underside engraving, clipped to nominal material without changing cuts. [Digital checks](tests/stacked-pitch-underside.md).
- [ ] Complete stacked pitch/height, label and positioning desktop/CAM checks and physical engraving/gluing/underside registration trials.
- [x] Preview disconnected section islands as separate bodies and highlight/name islands that cannot satisfy dowel-placement checks.
- [ ] Add a draggable slice-plane gizmo when SolidCraft exposes plugin viewport drag events and lets them update command dialog fields. The plugin currently uses numeric Euler controls and live preview for both sets. [SolidCraft plugin API](https://github.com/tangency-labs/solidcraft/blob/main/docs/plugins.md#computed-fields-with-an-optional-dialog-hook)
- [x] Allow users to omit individual slices by 1-based number or range independently for each direction.
- [x] Report empty/invalid sections and flag potentially thin slices using a conservative bounding-box estimate; structural support analysis remains future work.

#### Phase 4 — Nesting and 2D production files

- [x] Pack bounding rectangles on custom sheets with margins, spacing, and 90-degree rotation.
- [x] Compare row and free-rectangle placement, including alternating groups of four matching parts. Verify the 400 mm reference sheet at 80% utilization.
- [x] In Automatic mode, check allowed orientations and grow stock only as needed for every part plus margins.
- [x] Confirm 0.6.51 fixed-stock hints remain visible with Manufacturing expanded and the general error offscreen.
- [x] Plan optional split joints for oversized fixed-stock parts and verify compensated bounds before nesting.
- [x] Compare stock usage, calibrated joint paths and printed guides against the assembly map.
- [ ] Repeat the desktop interference check and record physical trials separately.
- [x] Offer separate per-sheet DXFs, a combined model-space DXF, and a ZIP of per-sheet DXFs as independent options.
- [x] Create an editable **Nested Sheet DXF** component in SolidCraft with separate cut and guide sketches per sheet. Enable it by default and let users edit and save a sketch as DXF independently of file export. [Editable sheet workflow](HOW_TO.md#editable-sheets-in-solidcraft) · [Regression case](tests/box-editable-sheet-dxf.json)
- [x] Place cut contours, openings/dowel holes, and non-cutting guides on separate DXF layers.
- [x] Add centered part and assembly labels, island subassembly suffixes, and a combined-DXF sheet-to-model map.
- [x] Report material utilization per sheet and across all exported sheets.
- [x] Implement optional contour-aware nesting with clearance checks and rectangular fallback.
- [x] Add an SVG layout preview with part labels, stock margins, and utilization.
- [x] Verify DXF scale and units in LightBurn (maintainer verified).
- [x] Verify closed outlines, DXF layers, and the remaining output modes in representative CAD and laser/CAM software (maintainer verified).
- [x] Add full-scale vector PDF and EPS output. Confirmed page dimensions and rendering with Poppler and Ghostscript.
- [x] Verify PDF and EPS imports in LightBurn or equivalent CAM software (maintainer verified).

#### Phase 5 — Assembly guidance and diagnostics

- [x] Generate stable identifiers such as `A-1`, `B-1`, and island suffixes such as `A-1.1`.
- [x] Include sheet-to-model mapping and slice-axis direction in the combined DXF.
- [x] Keep islands with unsafe/incomplete dowel layouts and name/highlight them in preview warnings.
- [x] Add an ordered single-direction assembly preview that reveals one part at a time. Shipped in 0.6.25 and verified on the headless host.
- [x] Add matching steps for interlocked sets and printable assembly guides with sheet locations, slot maps and review warnings.
- [ ] Validate stacked and interlocked stepping in the desktop dialog against the printed guide.
- [x] Report stacked parts whose profiles have no material overlap with the preceding generated layer. [Regression case](tests/cat-assembly-warning.json)
- [x] Extend the structural diagnostics for stacked pieces and ambiguous assemblies. The local Phase 12 package passed host and maintainer desktop checks. [Test record](tests/diagnose-weak-connections.md#verification-record).

#### Phase 6 — Interlocked slices

- [x] Use two non-parallel slice directions with opposite slot entry sides along their shared intersection.
- [x] Split shared material length equally along each crossing and size slots using the widest projection through both faces and the signed fit allowance.
- [x] Reject slots that sever stock, lack slot walls, or interfere with another joint. Check connectivity and interference in the finished solids.
- [x] Report interlock issues under **Assembly** when live section checks are available. Measure thin slot walls and webs, highlight affected bodies after Run, and require acceptance before writing sheet files with unresolved errors. Review guides remain available. [Interlock checks](HOW_TO.md#interlock-checks)
- [x] Check straight insertion against earlier plates, including angled crossings. [Tight fit](tests/box-insertion-tight.json) · [Oblique fit](tests/box-interlock-oblique.json)
- [x] Find an alternative assembly order when a straight slide is blocked and replay it before updating both guides. [Host and desktop test record](tests/find-another-assembly-order.md#verification-record).
- [x] Inspect interlock joints by number and highlight the selected pair. [Desktop checks passed](tests/inspect-a-joint.md#verification-record).
- [ ] Verify material-dependent ligament strength and physical dry fits including fixture and dowel clearance.
- [ ] Highlight individual slots and their mating parts in the viewport preview.
- [x] Verify box and tilted mesh reference designs on the headless host before enabling slot cutting in the plugin.

#### Phase 7 — Other 123D Make construction modes

- [ ] Complete the physical dry fit for Radial. The one- and three-slice desktop retests passed. [Test record](tests/make-radial-ribs.md#verification-record).
- [ ] Complete the physical dry fit for Spline. Desktop verification passed. [Test record](tests/follow-a-curved-spine.md#verification-record).
- [x] Implement nominal Folded panels for simple planar CAD and manifold meshes, including open shells, seam/tab editing, separate cut/fold output and labelled assembly guides. Digital checks and the recorded 200 mm octahedron desktop walkthrough passed.
- [ ] Complete Folded panels desktop and physical review. Version 1.0.1 includes editable seams/tabs, open shells, multiple nets and separate cut/fold output. [Verification and remaining checks](tests/unfold-panels.md).
- [ ] Implement angled 3D slices and validate stock thickness and export geometry.
- [x] Keep implemented modes independently selectable and reject unsupported/non-manifold input. The four-mode menu matrix and Folded negative fixtures passed. Angled remains planned.

#### Phase 8 — Parity and release review

- [ ] Compare implemented modes against 123D Make behavior and document intentional differences or host limitations.
- [ ] Review remaining unit support, material profiles, kerf/tolerance, preview cleanup, assembly steps, and export formats.
- [ ] Confirm responsiveness and host-call use on small, typical, and large reference designs.
- [ ] Update screenshots, installation instructions, known limitations, and the completed checklist for each release.

## Regeneration follow-up

- [ ] Automatic regeneration requires an edit-capable change event, coalescing, recursion protection and safe replacement tests. SolidCraft 0.67.1 accepts read-only listeners. Use manual Run.

## Completed

**1.0.1**

- Corrected the Workshop catalog version on main to match v1.0.1. Added an explicit catalog-version check to the release checklist; the published ZIP is unchanged.
- Added stacked positioning/underside guides, 0.01 mm stock-based pitch, assembled height and fitted part labels. [Positioning](tests/stacked-positioning.md) · [Pitch/underside](tests/stacked-pitch-underside.md) · [Labels](tests/stacked-labels.md).
- Corrected stock selectors, restored dropdown and visibility updates, defaulted Laser-Cut and clarified material/split/reset controls. [Stock](tests/stock-controls.md) · [Menu audit](tests/menu-audit.md) · [Manufacturing](tests/manufacturing-controls.md).
- Consolidated the user documentation into the How To Manual and reconciled the release checklist without closing pending physical work.

- Recovered edge-aligned Radial sections from exact planar CAD boundaries without changing rib planes, with clearer blocking errors and dodecahedron regressions. [Verification and desktop retest](tests/radial-edge-aligned.md). Physical checks remain pending.

- Implemented nominal folded-panel fabrication for planar CAD and bounded manifold meshes, with source-bound edge edits, glue tabs, labelled nesting, separate mountain/valley/tab sketches and files, and numbered fold/join instructions. [Phase 17 evidence and limitations](tests/unfold-panels.md). Remaining desktop scale/mode checks and all physical trials stay open.

**1.0.0**

- Added [CNC cutter checks and dogbones](tests/cnc-slot-relief.md), count-mode edge setbacks and mutually exclusive dowel and second-direction controls.
- Added [native Spline paths and automatic orientation](tests/follow-a-curved-spine.md#verification-record), separated DXF part IDs from sheet guides, and completed the [assembly preview desktop checks](tests/follow-assembly-steps.md#phase-16c--preview-performance).

**0.6.59**

- Added [Spline](tests/follow-a-curved-spine.md#verification-record) and [Radial](tests/make-radial-ribs.md#verification-record) with slotted supports. Desktop checks passed. Physical dry fits remain pending.
- Added [numbered joint inspection](tests/inspect-a-joint.md#verification-record), [alternative assembly ordering](tests/find-another-assembly-order.md#verification-record), and [weak-connection and dowel diagnostics](tests/diagnose-weak-connections.md#verification-record).
- Repaired [angled Cat and spline exports](tests/lay-out-sheets.md#pre-phase-12-export-repair-checks) and limited stock dimension fields to Fixed sizing.

**0.6.55** — Preview fitted pieces in 3D before inserting the assembled parent. Printed Butt alignment arrows match the rotated DXF marks. Fixed-stock guidance recognises when splitting is enabled. [Verification results](tests/split-planning.md).

**0.6.54 changes included in 0.6.55.** Fixed-stock splitting now includes numbered mate preview, job and seam choices, separate DXF guide layers, split inventory, assembly steps and v4 presets. [Validation status](tests/split-planning.md).

**0.6.52 released.** Added SlabLabs and External compensation, projected slot widths, fitted solids and stock checks on offset paths.

**0.6.51 included in 0.6.52.** Added projected stock feedback by the margin control and exact dimensions on rejection. [Desktop checks A–C](tests/stock-sizing.md) passed on SolidCraft 0.68.0.

**0.6.50 tagged.** Added Fixed and Automatic sheet sizing, smaller custom sizes, preset migration and rotation-aware fit checks. The [desktop stock checks](tests/stock-sizing.md) passed. Splitting remains disabled.

**0.6.47–0.6.49 included in 0.6.50.** Reduced dialog work on large designs, hid previous components on Generate as new and displayed edit and stale warnings together.

**0.6.46 included in 0.6.50.** Manual regeneration, source protection, generate-as-new, confirmed replacement and cancellation. See the [How To Manual](HOW_TO.md) and [regeneration tests](tests/prepare-a-model.md#phase-9-regeneration-review).

**0.6.45 included in 0.6.50.** Manufacturing now lists saved records alongside the built-in choices. Profile management supports rename without changing the record ID, category or measurements.

**0.6.44 included in 0.6.50.** Added a preferred joint menu, named the slicing and profile-only actions explicitly and made Save profile and slice repeatable after Undo.

**0.6.43 included in 0.6.50.** Saved material and stock profiles, self-contained fabrication presets, scoped JSON transfers and explicit collision handling. See [profile verification](tests/prepare-a-model.md#phase-8-profile-review).

**0.6.42 included in 0.6.50.** Added critical export blocks, a revision-bound acknowledgement checkbox, live warning estimates and file and part inventories for interrupted transfers. These safeguards supersede the earlier guide exception and interlock override.

**0.6.40 interim candidate.** Added bounded free-rectangle nesting and
section reuse in numbered box previews. Desktop checks A–C passed on
0.6.39. Recheck preview latency and the new sheet layout on the desktop.
See the [benchmarks and release limits](RELEASE_NOTES.md). Pending release.

**0.6.39 test build — assembly steps.** Implemented matching step details
for numbered preview and printable guides, with model-only collision reports.
See the [assembly review](tests/follow-assembly-steps.md). Physical trials remain pending.

**0.6.38 test build — sheet layout and export.** Implemented shared layout
checks, contour fallback reporting and reuse of the individual DXFs in ZIPs.
The [sheet review](tests/lay-out-sheets.md) includes measured dimensions,
inventory checks and the complementary contour example. Pending release.

**0.6.37 test build — interlocking sections.** Implemented validation for both
sets, paired slot checks, joint IDs and common part labels for preview and Run.
The [verification record](tests/generate-parts.md) covers fit and rejection cases.
Pending release.

**0.6.36 test build — stacked slicing.** Added unique body selection, feasible counts,
stack labels and deterministic island ordering. Verified source features and control
body dimensions on the two-body fixture. The maintainer passed all three
[desktop checks](tests/prepare-a-model.md#maintainer-desktop-results--0636), including
preview cancellation and stacked slicing on Low_Poly_Cat.sc.

**0.6.36 test build — Phase 2 validation.** Added millimetre and revision checks, stale review
handling, cancellation checkpoints, a host-call reserve and bounded section repair.
See [tolerance evidence](tests/tolerances.md) for thresholds and pending desktop and
physical checks.

Physical joint dry fits remain pending.

- [x] Check straight insertion against earlier plates in guide order, identify suspect steps and obstacles, and withhold sheet exports for unresolved interlocked paths in 0.6.35.

- [x] Save the requested review guide when interlock errors block sheet files and hide the source body after Run in 0.6.34.

- [x] Implement stacked and interlocked assembly checklists, slot maps and matching preview steps in 0.6.33.

- [x] Report interlock issues under Assembly before Run. Check connection to the main assembly and report measured weak slot walls and webs. Keep the model editable and require acceptance to export files with unresolved errors in 0.6.32.

- [x] Plan independent entry sides for disconnected slice bodies in 0.6.31.

- [x] Make the editable SolidCraft sheet layout independent of file exports in 0.6.30. Check the finished solids for interlock interference.

- [x] Package editable SolidCraft sketches for separate DXF sheets in 0.6.29. Keep labels in corresponding guide sketches.

- [x] Package model-only runs and non-blocking interlock warnings in 0.6.28. Show warning guidance in Assembly and list affected bodies in the run result.

- [x] Package island-level joint planning and explicit acceptance of unresolved interlocks in 0.6.27.

- [x] Package two-direction interlocking in 0.6.26. Balance half-lap slots across shared section material and use the cut profiles for preview and export.

- [x] Package single-direction assembly stepping, bright red overlap warnings after Run, and the regrouped dialog in 0.6.25. Verify the warning fixture and headless preview.

- [x] Add an SVG sheet layout preview and full-scale PDF/EPS cut paths (implemented in 0.6.23).

- [x] Find off-center DXF label positions around concave edges and holes, and rotate labels with their nested parts (included in the 0.6.22 repository package).

- [x] Recover all 30 sections on the scaled, converted cat at 6 mm spacing and thickness (introduced in 0.6.21, included in 0.6.22).

- [x] Add optional contour-aware nesting with clearance checks, rectangular fallback, and sheet-savings reporting (introduced in 0.6.20, included in 0.6.22).

- [x] Report net material utilization in the export result and DXF guides. Exclude cavity regions from hollow DXF part lists so the exported parts match the generated solids (introduced in 0.6.19, included in 0.6.22).

- [x] Add stock and thickness presets, solid final-size controls, dowel fit tolerance, and mesh preparation guidance (introduced in 0.6.18, included in 0.6.22).

- [x] Reuse coincident slice planes across matching direction sets to reduce duplicate geometry work and host calls (0.6.15).
- [x] Preserve hollow cavities in generated slices, including Z-only rotation; guide mesh users to convert to solid; replace icon with supplied SVG-derived artwork (implemented and packaged in 0.6.17).
- [x] Single- and two-direction stacked slicing, preview, and DXF export (0.5.0).
- [x] Optional kerf-compensated, round dowel-hole connections with per-island placement, adjacent-slice indexing, and safety warnings (0.6.6–0.6.13).
- [x] Three independently selectable DXF output modes, DXF layers, part/assembly labels, and combined-DXF sheet mapping (0.6.13).
- [x] 400 mm minimum stock dimensions with automatic fit expansion and 90-degree rectangle packing (0.6.13).
- [x] Per-direction slice omission by 1-based numbers/ranges, plus empty/invalid-section reporting and estimated thin-profile warnings (0.6.13).
- [x] Skip the no-op endpoint-tie command for already-tied section profiles to reduce host calls (0.6.13).


# Original 123D Make goals and current status

Status is noted inline. SolidCraft handles model import; this plugin starts from a selected SolidCraft body.

1. **Model import and mesh preparation**
   - **Host-provided:** Import STL/OBJ using SolidCraft, then select the body in the plugin.
   - **Available:** Scale a solid uniformly or per axis.
   - **Partial:** Face-selected inward hollowing is available before slicing. Mesh simplification, thickening, and shrinkwrapping remain planned, where SolidCraft supports them.

2. **Manufacturing and material settings**
   - **Available:** Stock presets, custom dimensions, margins, part spacing, and fixed and automatic sizing.
   - **Complete:** Apply kerf and signed fit compensation to dowel-hole diameters and interlocking slot widths.

3. **Slicing and construction algorithms**
   - **Complete:** Single-direction stacked slices and two-direction interlocked half-lap slices.
   - **Local build:** Radial slices around a vertical axis and Curved slices along an editable spine. Folded panels and angled 3D slices are planned.

4. **Slice manipulation and structural analysis**
   - **Partial:** Numeric Euler controls, count/spacing settings, preview, and omission by 1-based slice number/range are available. A draggable viewport gizmo, reordering, and arbitrary individual slice editing are not.
   - **Partial:** Round dowel holes are planned per disconnected island for the first slice set only. Safe placement and neighboring-slice indexing are checked; alternate pin shapes and support while the second direction is enabled are not implemented.
   - **Partial:** Dowel placement failures name and highlight affected islands; empty/invalid sections are reported and potentially thin profiles are flagged by a bounding-box estimate. Single-direction stacks also flag parts with no projected material overlap in the preceding generated layer.
   - **Planned:** Folded-panel seam editing and additional joint types.

5. **2D nesting and assembly visualization**
   - **Partial:** Bounding-rectangle nesting with 90-degree rotation is available. Material-utilization reporting is available. Optional contour-aware packing can reduce sheet count. The SVG preview shows all packed sheets.
   - **Complete:** DXF part labels, assembly identifiers, island suffixes, and a sheet-to-model map in the combined DXF.
   - **Partial:** Manual preview steps and printable assembly guides cover both construction modes. Animation remains planned.

6. **Vector and 3D export**
   - **Complete:** Editable per-sheet cut and guide sketches in SolidCraft. DXF supports separate per-sheet files, one combined model-space file, or a ZIP of per-sheet files, with separate cut, hole, and guide layers. Full-scale vector PDF and EPS exports contain closed cut paths.
