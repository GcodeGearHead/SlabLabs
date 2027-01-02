# SlabLabs How To Manual

For SlabLabs 1.0.1, verified on SolidCraft 0.80.0. [SolidCraft 0.81.0](https://github.com/tangency-labs/solidcraft/releases/tag/v0.81.0) is published but not yet verified here. All lengths are in millimetres. Angles are in degrees.

[First run](#first-run) · [Saving](#what-do-you-want-to-save) · [Material](#save-a-material) · [Stock](#save-stock) · [Presets](#save-a-fabrication-preset) · [Library controls](#when-library-fields-appear) · [Transfer](#transfer-a-profile) · [Regeneration](#regenerate-after-a-change) · [Export](#export-and-assemble) · [Troubleshooting](#troubleshooting)

## First run

1. Download [slablabs.zip](dist/slablabs.zip). Set **Preferences → Plugins → Max plugin host calls** to at least **5,000**. In SolidCraft open **Preferences → Plugins → Install plugin** and select the ZIP. Review the updated permissions. Use a dedicated read-only folder for **imports** and a separate write-only folder for **exports**. SlabLabs also uses per-user storage for profiles and design storage to identify generated components.
2. Open a copy of the [reference box](tests/box_reference.sc). Confirm the design uses mm.
3. On **Model**, click the **Plugins** group label to open its menu, then select **SlabLabs**. Expand the section headings to find the controls. Leave **Setup → Body name** blank for the single box. Leave **Previous output** at **Generate as new**.
4. Under **The Slabs**, choose **Number of layers** for **Layer placement (A)** and enter **3** layers. Leave the second direction off. Under **Manufacturing method**, choose **Laser-Cut**. Leave **Fabrication preset** at **None (individual settings)**, choose **3 mm** under **Material profile**, then **Stock preset → Fixed → Size source → Preset size → 400 × 400 mm**.
5. Check **Profile management → Library action**. Choose **None (slice normally)**. Under **Export**, enable **Create editable sheet layout** and leave all file formats off.
6. With **Preview** enabled, inspect the stack. Click **Run**. In the Browser look for **SlabLabs Output** with three slices and **Nested Sheet DXF** with the cut and guide sketches. The source remains in the design, hidden. No external files should appear.
7. Save the SolidCraft design to keep the generated components and their ownership information. Use **Undo** to undo model changes. Closing the dialog discards its temporary preview.

## What do you want to save?

| Goal | Where to go | Where the result lives |
|---|---|---|
| Use settings once | Manufacturing, then Run with Library action set to None | Current job. No library record |
| Reuse material or sheet settings in other designs | Profile management → Save profile only | SolidCraft user library |
| Keep a recipe and generate geometry together | Profile management → Save profile and slice | User library plus the open design |
| Keep slices and editable sheet sketches | Run, then save the SolidCraft design | The design file |
| Share a material, stock or preset | Profile management → Export profile | A JSON file in exports |
| Send cut sheets to another application | Export → choose file formats and Run | Files in exports |

**Manufacturing selects what to use. Profile management selects what Run does to the library.** After a library action, check that **Library action** is back on **None (slice normally)** before the next ordinary Run. Saving a profile alone produces no slices. Saving or deleting a profile is independent of model Undo.

## Save a material

This example uses a sample called **6mm Birch**. Enter measured values for your stock and cutter before fabrication.

1. Open **Manufacturing**. Set **Fabrication preset** to **None (individual settings)**. Choose **Custom material**. This reveals the editable thickness and material settings.
2. Set **Material thickness** to **6**. Enter **Birch** under **Material category (optional)**. The category describes the stock. It never creates another profile.
3. Under **Manufacturing**, choose **Kerf compensation**. Select **SlabLabs** for ready-to-cut paths and disable CAM compensation. Select **External** to apply kerf in CAM. Enter the full measured **Laser kerf** and a signed **Joint fit tolerance**. Leave both at zero until calibrated. Positive fit loosens a joint. Negative fit tightens it. For a 6 mm perpendicular slot with −0.10 mm fit, both modes model a 5.90 mm opening. With 0.15 mm kerf, SlabLabs draws a 5.75 mm slot and adds 0.075 mm per outside edge. External draws 5.90 mm and leaves outside edges unchanged. Check the dimensions beside the selector and cut a scrap coupon first.
4. Set known manufacturing limits. **Minimum wall** is the smallest remaining web around joints; zero uses stock thickness as a provisional threshold. **Minimum split-joint feature** limits details such as fingers and puzzle necks. **Minimum split-piece size** limits the shorter bounding-box dimension of a split piece. Zero means unspecified; unverified limits may require acknowledgement before export.
5. **Minimum clearance** limits the gap between nested parts and contributes to clearance around split joints. The larger of it and **Spacing between parts** is used. **Grain direction for timber finger joints** appears only for Solid timber with splitting and possible Finger joints. Choose X/Y in the original section coordinates; it checks finger orientation. Disable **Allow material rotation** for a fixed nesting orientation. Material profiles do not select the split joint.
6. Expand **Profile management**. Set **Library action** to **Save profile only**. **Record to manage** and **Save as** now appear. Choose **material** and enter **6mm Birch** in **Save as**. Click **Run**.
7. Reopen SlabLabs and select **Manufacturing → Material profile → 6mm Birch**. Verify the thickness, category and limits. Leave **Library action** at **None (slice normally)** to slice with this material.

Cut normal to the DXF face. For angled joints, SlabLabs projects the mating edges at both faces onto the sketch and keeps the widest limits before applying fit. Recheck stock margins after changing kerf.

**Upgrading from 0.6.52 or earlier to 0.6.55** — Your v3 materials and stock remain available. Recreate fabrication presets in v4 and export fresh copies. Older presets cannot be imported. Split job settings transfer with the preset. The selected preview seam, overrides and review approval stay local.

The built-in choices marked **thickness only** set one dimension. Select the named material to load its kerf, fit, rotation, category and limits together. If two similar names appear, compare their settings before renaming or deleting either.

## Save stock

1. Under **Manufacturing**, set the fabrication preset to **None**. Select **Stock preset → Fixed → Size source → Manual dimensions**. Width and height become editable.
2. Try **600** for width, **400** for height, **5** for edge margin and **1** for spacing between parts. Set **Allow stock rotation** as appropriate.
3. Under **Profile management**, choose **Save profile only → stock**. Set **Save as** to **Workshop 600** and click **Run**.
4. Reopen and choose **Stock preset → Fixed → Size source → Preset size**, then **Preset size → Workshop 600**. Verify margin, spacing and dimensions. **Sheet sizing** stays Fixed; dimensions are greyed out. Built-in sizes retain your other stock settings. Choose **Stock preset → Custom** to enable Automatic or Fixed sizing.
5. Select **6mm Birch** separately. If the material minimum clearance is 2 and the stock spacing is 1, the layout uses 2. Rotation requires permission from both records.

### Choose sheet sizing

1. Under **Manufacturing**, choose **Stock preset → Custom** for Automatic or Fixed sizing. For preset or manually entered fixed stock, choose **Stock preset → Fixed**. Under **Size source**, **Preset size** enables the size list and greys out dimensions; **Manual dimensions** enables width/height and greys out the size list. Change Size source to switch back. Enter full dimensions including the margin for each edge. A 5 mm margin removes 10 mm from each usable dimension.
2. Choose **Sheet sizing → Fixed** for a real sheet or machine bed. Check the estimate under **Sheet edge margin**. If the actual outline exceeds usable stock, [split the part](#split-an-oversized-part), increase the sheet dimensions, resize the model or switch to Automatic.
3. Choose **Automatic** to treat the entered dimensions as minimums. Both stock and material must allow rotation for a 90° turn. SlabLabs tries allowed orientations before enlarging the sheet. No oversize warning appears. Check the actual dimensions before cutting.
4. Save the stock or fabrication preset to reuse this choice. Choose the sizing mode explicitly when recreating an older record. Model-only runs without layout or file output do not need a sheet.

For a 100 × 60 mm part with 5 mm margins, 80 × 80 mm fixed stock needs splitting. Automatic can grow it to 110 × 80 mm. A 70 × 110 mm sheet can fit the same part with a quarter turn.

## Split an oversized part

1. Under **Manufacturing**, choose **Fixed** sheet sizing and enter the actual sheet dimensions and edge margin. Allow rotation only if the material and machine permit it. SlabLabs tries allowed orientations before splitting. Automatic sheet sizing always grows to fit.
2. Enable **Split oversized parts**. Choose **Automatic** for seam direction or set Horizontal or Vertical in the original section coordinates. A vertical seam divides left and right pieces. Keep **Create editable sheet layout** enabled to get cut and guide sketches.
3. Choose **Split joint**. Automatic considers material category and geometry. A manual selection must fit. Under **Advanced split settings**, choose a limit of 2–10 pieces across the original island. A dimension of zero restores its thickness-based target.

| Choice | What to expect |
|---|---|
| Butt | Straight shared edge with no intentional gap. Stock determines the piece sizes. Support, adhesive or a jig may be necessary. There are no tooth dimensions. |
| Finger | Alternating tabs. Target width and total depth each default to twice the measured thickness. For solid timber set the grain along the projection axis, X or Y. |
| Puzzle | Rounded tabs. Head, neck and reach default to 3, 2 and 4 times thickness. Keep the neck narrower than the head. Seat perpendicular to the face. |

4. Under **Assembly**, set **Assembly preview step** to 0. Under **Manufacturing**, keep **Preview seam number** at 1 for the first seam. This second field always starts at 1. Check the two fitted pieces in 3D and read **Messages** for joint choice, dimensions and alternatives. **Preview seam number** selects a pair across the job and changing it returns to step 0. Two pieces have one seam. To try two seams, split a 100 × 60 mm rectangle on 50 × 80 mm stock with 5 mm margins, Butt and zero kerf. Seam 1 shows S1 and S2. Seam 2 shows S2 and S3. Equal strips can look alike. Check the IDs in Messages. Turn on **List all seams in Messages** for the numbered list. For example, A-1-S1 and A-1-S2 share A-1-J1. A coordinate of 0 mm can be the centre of a section.
5. Use **Override selected seam** for a different joint on the current pair. Return to **Use job** to remove it. Changing the seam number or source geometry resets the override. Recheck all piece sizes and sheet assignments after edits. Reduce the model, change the joint or increase the stock if the planner stops.
6. For Butt, the guide shows alignment arrows wherever both fit. Enable **Engrave Butt arrows in DXF** to include the same marks on the sheets. With engraving off the arrows appear only in the guide. In DXF, assign **ENGRAVE_GUIDES** to an engraving operation only if wanted. The printed guide shows each arrow in orange at its DXF position after turning the piece into assembly orientation. The assembled parent shows both marks. If there is no clear shared position, both marks are omitted. **SEAM_IDS** and **GUIDE** are identification layers. Only **OUTLINE** and **HOLES** are cut geometry.
7. For files, choose the output formats and **Printable assembly guide** if required. Inspect the preview and Messages, then tick **I acknowledge these warnings** under **Export** before Run. Without acknowledgement the editable layout can still be created, but files are withheld. A changed revision needs another review. Critical errors always block files.
8. Increase **Assembly preview step** from 1. For a two-piece split, step 1 shows S1, step 2 shows S1 and S2 together, and step 3 shows the assembled parent. The current child is teal and earlier children are blue-grey. These temporary bodies use the fitted dimensions before kerf compensation. Run still produces the complete job. In the guide, locate each piece by sheet and turn angle. Join children on the bench before placing the assembled parent. For full insertion checks without a printable guide, select **Check insertion paths**. A negative **Joint fit tolerance** triggers an interference check for Finger and Puzzle even when both options are off. Changing the fit keeps your selected seam override and requires a fresh review. Butt seams ignore fit. Stop on a seating warning and check fit on scrap. The sliced model represents assembled parents. The sheet sketches carry the separate cut pieces.

Use the [worked example](tests/split-planning.md) to check dimensions and the [3 mm calibration assets](assets/calibration/README.md) to test physical fit independently. No trial data entry is required.

## Save a fabrication preset

1. Set **Fabrication preset** to **None**. Select material and stock independently. Configure scaling, slice directions, omissions, joints and nesting.
2. Choose **Profile management → Save profile only → preset**. Enter a name such as **Birch cross ribs**, then click **Run**.
3. In a fresh dialog select that name under **Manufacturing → Fabrication preset**. Individual material and stock selectors disappear because the preset contains snapshots of both. Renaming or editing their original records does not rewrite a saved preset.
4. Choose the source for this design. Re-select any hollowing faces and choose the desired output formats. Source references, filenames, permissions and acknowledgements do not travel with a preset.
5. Choose **None (individual settings)** to return to the two independent selectors. To edit saved values, start in a fresh dialog, load the record first, switch to custom values and verify the displayed fields before saving. SolidCraft can retain a value you have already edited in the open form.

## When library fields appear

Open **Profile management**. **Library action** determines the fields below it. A **Saved record** list contains only the selected **Record to manage** type.

| Library action | Fields to use | What Run does |
|---|---|---|
| None (slice normally) | Select profiles under Manufacturing | Slice without changing the library |
| Save profile only | Record to manage, Save as, If name exists | Save the current values without slicing |
| Save profile and slice | Same as above | Save and generate. An unchanged repeat reuses the same record |
| Rename profile | Record to manage, Saved record, New name | Change only the library name |
| Duplicate profile | Record to manage, Saved record, New name | Create a separate copy |
| Delete profile | Record to manage, Saved record, Confirm replacement or deletion | Remove the selected user record |
| Export profile | Record to manage, Saved record, Transfer filename | Write a portable copy |
| Import profile | Record to manage, Transfer filename, If name exists | Read a portable file and save its record locally |

**If name exists** defaults to **Cancel**. **Replace** reveals a confirmation checkbox. **Rename** reveals **New name** and keeps both records. To edit the original, save under its current name, choose **Replace** and confirm. To change only the name, use **Rename profile**. Built-in choices remain available. Export an important record before deleting it.

## Transfer a profile

1. On the first installation choose **Export profile**, the type and **Saved record**. Type a fresh filename with the matching suffix. Use a filename alone, without a drive or folder.
2. Click **Run** and check the approved exports folder. Copy that file to the other installation's approved imports folder.
3. On the destination choose **Import profile**, the same type and exactly the same filename. Choose a collision policy, then **Run**. The name is read from the file.
4. Reopen **Manufacturing** and compare the loaded settings. A denied read, damaged file or unsupported version leaves the library unchanged.

| Record | Example filename |
|---|---|
| material | `Birch.slablabs-material.json` |
| stock | `Workshop.slablabs-stock.json` |
| preset | `Ribs.slablabs-preset.json` |

## Regenerate after a change

Regeneration is manual. There is no mode selector. SolidCraft can notify a read-only listener about changes but cannot use that listener to edit the design. Changing a setting can refresh Preview. Only an explicit Run commits new geometry. No background job writes files.

**Checking a manual edit** — After Run, keep the design tab open. Edit **Nested Sheet DXF → Sheet 001 Cut**, add a short line away from the cuts, and finish the sketch. Return to **Model**. Click the **Plugins** group label to open the menu and choose **SlabLabs** again, just as on the first run. Keep the same design tab open. Cancel the plugin and check that the line remains. If SolidCraft asks to save changes to the named design, choose **Cancel** to keep working. Save before closing the design, or use **Save As** for a test copy. Saving a library profile is unrelated.

1. Keep the dialog open to retain unsaved controls while adjusting values. For work across sessions save a preset. After editing the source in SolidCraft, reopen SlabLabs if needed. A blank **Body name** reuses the tracked source or the only body on a first run. For another source, enter the exact Browser name.
2. Read the hint under **Previous output**. **Edited output detected** means the generated sketch summary changed. **Stale** means the source or settings changed. Both warnings can appear together. A large-design notice means live edit detection was deferred. Review the source and the latest component names. The plugin checks the source, settings and generated components when you use it. It does not mark the Browser continuously. Inspect any manual edits yourself, especially changes that keep the same number of sketch entities.
3. On large designs, SlabLabs may defer ownership and detailed geometry checks to Preview and Run. Inspect manual edits yourself before confirming replacement. If live inspection is unavailable, the dialog keeps replacement disabled. Opening a smaller design or undoing unneeded generations can restore live checks.
   Choose how to handle the previous result. **Generate as new** hides the last verified slice component and its DXF layout for this source. To see the old work again, turn on visibility for those components in the Browser. **Replace previous** appears only for identified output. Review the target and tick **Replace the identified output and discard its edits**. **Cancel** or the dialog's Cancel button leaves existing geometry in place.
4. Review the current preview and any export settings before Run. Clear file options when you only want a new model. A replacement can discard manual changes to the identified components. It never cleans up old external files. Use a fresh output prefix to preserve earlier exports.
5. Check the Browser. The newest generated set becomes the next replacement target. Older sets and outputs created before ownership tracking remain separate. Use Undo to restore a replaced result if needed.

If the source disappeared, restore it or enter another valid body name and generate as new. If an output component was renamed, moved, removed or gained other features, replacement may be unavailable. Never rename unrelated work to imitate a SlabLabs component. A scaling or hollowing job uses a hidden working copy to preserve the source.

Only the last verified slice component and its matching layout are replacement targets. Older or untracked results stay separate. A failed replacement rolls back design edits and ownership data; it cannot undo external files already transferred. Keep both versions when manual edits cannot be verified.

## Adjust the model and slice sets

| Goal | Control and expected change |
|---|---|
| Choose a manufacturing method | Choose **Laser-Cut** or **CNC** under **Manufacturing method**. In CNC, enter the **CNC bit diameter**. |
| Set a repair limit | Expand **Advanced** to change the maximum profile repair gap. The section starts collapsed. |
| Resize the model | **Setup → Final model size**. Uniform reveals Longest dimension. Per axis reveals X, Y and Z. Original preserves scale. |
| Hollow a solid | Enable **Hollow model before slicing** under Setup. Pick faces and set inward wall thickness. This is separate from the material minimum wall. |
| Change layer placement | Under **The Slabs**, choose **Pitch** (centre-to-centre distance) or **Number of layers**. Only the relevant input appears. Pitch defaults to material thickness with 0.01 mm adjustments. Number mode starts at 20 for Stacked, five per set for Interlocked, and shows the feasible maximum. Stacked **Assembled height** is retained layers × stock thickness, excluding glue; the hint compares it with model height. |
| Omit layers | Use one-based numbers such as `2,5-7` in the relevant omission field. Original part numbers remain identifiable. |
| Align a stacked model | In **Stacked / Interlocked**, enable **Connect slices with dowel holes** below **Slice mode**. This reveals **Dowel diameter** and hides the second-direction option. Inspect highlighted islands and hole placement before cutting. |
| Make interlocking ribs | In **The Slabs**, enable **Interlock with a second slice direction**. Set its distribution, rotations and omissions independently. Dowel controls for stacked slices disappear. Keep the directions nonparallel. |
| Inspect assembly | Under **Assembly**, leave **Assembly preview step** at 0 for all parts. Increase it to reveal the sequence. Run still includes every retained part. |

### Section recovery and fit

Lengths are mm. SlabLabs rejects unknown units, invalid numbers and coordinates too far from the origin to resolve 0.001 mm. **Advanced → Maximum profile repair gap** defaults to 0.01 mm, accepts 0–0.2 mm and only joins endpoints with an unambiguous partner. Zero permits coincident endpoints only. Check Messages for closed gaps and skipped or invalid sections. Mesh sections can be reconstructed from their triangles at the same plane; planes coincident with mesh vertices may be nudged.

For Radial planar CAD, an invalid native section can be recovered from closed, straight-edged face boundaries at the exact requested plane. Rib angle and axis position remain unchanged. Curved faces or unverified boundaries block this recovery with a rib-specific error; simplify or repair the source rather than changing the requested angle to hide a failure.

Dowels try to fit two separated holes per island and share locations between neighbouring layers. Islands that cannot meet that rule remain in the output with warnings. Half-laps divide actual shared material, excluding holes, between complementary entries. Slots that remove walls, sever parts or conflict with other joints are rejected. **SlabLabs** compensation offsets external and internal cut paths by half the full kerf; **External** leaves the fitted boundary for CAM. Signed fit is applied once. Check the [compensation measurements](tests/compensation.md) before production.

## Make Radial or Spline slices

- **Radial** spaces vertical ribs around a vertical axis. Set the axis position and rib count under **The Slabs**. One horizontal slice interlocks with the ribs by default. Change **Horizontal slice count** for more supports.
- **Spline** places slices perpendicular to an editable sketch path. Under **Spline path**, pick lines, arcs, or open fit-point or control-point splines in order. Adjacent curves must meet with matching tangents. A planar path gets one centered, slotted support plate by default. Slotted slices leave clearance at the path ends for material around the slots. Change **Support plate count** for more supports or turn off **Interlock with support plates** for a spatial path. Leave **Top of first slice** on **Automatic**, or choose which way is up on the first piece. **Rotate slice layout** turns the profiles on the sheet.
- In **Assembly**, use **Assembly preview step** to watch the support plates appear before the ribs or slices. Turn on **Printable assembly guide** for matching part and slot IDs.

## Engrave stacked positioning outlines

Choose **The Slabs → Positioning outlines** while the second slice direction is
off. Run with an editable layout or DXF exports enabled. Use the dashed cyan
**Positioning** sketch or `POSITIONING` DXF layer for engraving on the face toward
the next slice. Apply glue inside the outer footprint, keeping marked holes clear,
and align the next piece with it. No marks are drawn in holes or missing lower
material, and the top slice remains unmarked. Identical outlines use their existing
cut edges. The option starts off and can be saved in a
fabrication preset. [Reference and desktop test](tests/stacked-positioning.md)

For a larger layer above a smaller one, enable **Mirrored underside guides**.
The previous lower layer's footprint is marked on the underside of the larger
piece, clipped to its material. Separate `*-underside.dxf` files contain
`POSITIONING_BOTTOM` and engraving labels, with no through-cut outlines. Mirror
is already applied: **x = sheet width − x** after nesting, including rotated parts.
Use a registered left/right flip of the whole stock sheet, with its bottom edge
kept in the same orientation. Engrave both faces before cutting parts free; a jig
or stock-edge registration is required. No registration holes are added.
For assembly, place the growing upper piece underside-up and align the existing
lower stack with its marked footprint before bonding and turning the assembly.
Bottom SVG/PDF/EPS files show grey reference contours; use the bottom DXF layer
for engraving. The purple native **Underside positioning (mirrored)** sketch is
initially hidden. The first layer has no underside footprint; the last may have
one. [Digital checks and pending desktop steps](tests/stacked-pitch-underside.md)

Pitch is not an extra gap. Keep it equal to measured stock for a continuous stack.
A greater pitch samples the model farther apart, while glued height remains
layers × stock thickness. Stock dimensions finer than 0.01 mm round pitch upward
to the input grid; the height calculation retains the actual stock thickness.
Manual pitch is retained; pitch below stock thickness is refused.

## Make folded panels

Choose **The Slabs → Slice mode → Folded panels**. Select a planar CAD body or
an already faceted manifold mesh. Open shells are allowed; free boundary edges
are not paired or given joining tabs. Curved CAD faces, non-manifold edges and
panels with holes must be prepared as simple planar panels first. The limit is
128 panels after coplanar mesh facets are merged.

**Inspect or edit seam** is in **The Slabs**; slice, spline, radial and dowel
controls belong to their own modes. Folded panels starts
with **Custom** material at **0.2 mm** on entry or reset. You can edit that thickness
or explicitly load a fabrication preset. Other modes retain their material settings.

1. Leave **Advanced seam IDs** off. Automatic chooses cuts and folds; no edge IDs
   are needed. A cut separates panels into net borders; a fold keeps them connected.
   Open borders already have no neighbouring panel and need no extra seam or tab.
2. With **Inspect or edit seam** at **Automatic layout / tab defaults**, set tab
   width, depth and end taper. Optionally select a connection: its label shows fold
   or joining cut, and step 0 marks it magenta on the assembled model and flat net.
   Face A is teal and Face B is blue. For that seam, set **Connection** and **Tab side**, enter its
   dimensions and enable **Apply to selected edge**. While enabled, selections
   and edits use those settings. Clear it before inspecting another edge.
   **Off** disables that edge's tab. The hint lists its saved settings.
3. CAD sources also offer **Pick CAD cut edges**. Meshes use numbered edges.
   Only use manual edits to relocate a join, split a net or adjust a tab. Geometry
   changes invalidate old edge settings; reset and inspect the new seams. Other
   modes keep their settings. **Advanced seam IDs** exposes a complete cut list
   for reproducing a known layout; it replaces Automatic, and all unlisted shared
   edges must fold. IDs are local to the source, not instructions transferable to
   another model. A saved explicit list remains visible until set to Automatic.
4. Preview the panels and flat nets. **Assembly preview step** follows the printed
   fold/join order. The assembled preview shows nominal panels, not simulated tab
   folding, glue contact or a verified motion path.
5. On Run, **Nested Sheet DXF** contains separate **Cut**, label **Guides**,
   **Mountain folds**, **Valley folds** and **Tab folds** sketches as applicable.
   Mountain folds are bright green (`#00FF00`); tab folds are bright orange
   (`#FF8800`) in the native desktop layout.
   Panel, seam and net labels scale with panel size and fit within their panels
   without crossing cuts or other labels. This changes annotation size, not scale.
   Fold styles are also separate in DXF, SVG, PDF and EPS. Send only the cut sketch
   or cut layers to a through-cut operation.
6. Review the nominal-material warning before acknowledging file exports. Stock
   thickness, glue fit and folding motion need a scrap trial. Kerf compensation
   remains separate from bend allowances; no metal bend rule is inferred.
   The warning appears in Messages and beside the acknowledgement control. Run
   without acknowledgement writes no files and logs the reason.

Portable fabrication profiles save the displayed tab dimensions, not source edge
IDs or seam overrides. Select **Tab defaults** and enter the dimensions intended
for new models before saving. Per-edge choices stay with the matching design.
See the [200 mm octahedron desktop checklist](tests/unfold-panels.md).

## Prepare interlocking slices for CNC

Choose **CNC** under **Manufacturing method**, enter the actual **CNC bit diameter**, and leave **Dogbones at slot corners** on to seat square mating parts. The reliefs apply to interlocking slots in Stacked / Interlocked, Radial and Spline. A slot narrower than the bit or a relief that leaves too little material stops export and identifies the joint. Turn off dogbones to check cutter width alone.

The exported contours describe the finished part. Laser kerf is hidden and treated as zero in CNC mode. Set the cutter and its offset in CAM. With **count** and dogbones enabled, SlabLabs reserves extra stock beside the rounded reliefs. For oversized-sheet subdivision use **Butt** seams or larger stock.

## Export and assemble

1. Set **Profile management → Library action** to **None (slice normally)**. Under **Manufacturing** verify stock dimensions, margins, clearance and rotation. Choose rectangles for the baseline layout or contours for optional compaction.
2. Under **Export**, decide whether to create the editable sheet layout in the design. This option is independent of writing files. Set a fresh **Output file prefix** and select the formats you need. **Printable assembly guide** is under **Assembly**.
3. Enable **Check insertion paths** to inspect assembly without saving a guide. Read **Messages** and the Export hint. Critical findings block files. For advisory warnings, inspect each affected part and only then tick **I acknowledge these warnings**. If an earlier acknowledgement expires, clear the tick, review again and reselect it.
4. Run and inspect the files in exports. Confirm actual stock size, part labels, cut paths and scale before using CAM. SVG is a review preview. Print PDF at actual size. Test kerf and fit on scrap, then dry-fit before cutting the whole job.
5. Open the HTML guide and compare the part label, sheet, approach and mating slots at each step. A blocked insertion requires review. A clear path check cannot verify real-world tool clearance or strength.

| Choice | Example with prefix `sample` |
|---|---|
| Combined DXF with all sheets | `sample-all-sheets.dxf` |
| ZIP of separate DXFs | `sample.zip` with one DXF per sheet |
| Layout preview | `sample-layout.svg` |
| PDF or EPS | `sample-all-sheets.pdf` or `sample-sheet-001.eps` |
| Printable guide | `sample-assembly.html` |

## Printable assembly guide

Select **Assembly → Printable assembly guide** and click **Run**. Open `<prefix>-assembly.html` in a browser. Use the checkboxes during a dry fit, or print a paper copy. Checkmarks last only for the current page. Use the sheets from the same run. Changing nesting settings can change sheet numbers and rotations.

Each card matches one **Assembly preview step**. Split child steps build fitted solids temporarily at the parent station. The parent replaces them on its insertion step. Orange arrows in the diagrams follow the engraving strokes in assembly coordinates. Start at 1 and increase by one. Step 0 shows all parts. Run always generates the full model. Transfer the labels before removing parts from the sheets. For a rotated part, turn the sheet-facing outline clockwise by 90 degrees to match its card.

- **Stacked** — Align the teal outline with the gray previous layer. The guide names overlapping parts and reports gaps between faces. Projected overlap alone does not establish support across a gap.
- **Interlocked** — Fixture the first family at the listed stations. Orange numbers identify the mating part at each slot root. For example, **1 → B-3** means slot 1 on this diagram takes part B-3. Match all listed slots before sliding the moving part. The angle is measured clockwise from the top of its diagram, with 0° up and 90° right. The guide can start with B when the slot directions require it.

Run hides the original body. Restore its visibility in the Browser if needed. The HTML guide follows the same export review as sheet files. The guide uses the opening direction of each confirmed slot.

## Insertion path checks

**Printable assembly guide** checks the sequence automatically. Enable **Check insertion paths** to run the same check in Preview and Run without a guide. Messages identifies the first step needing review. The command result includes `insertion.clear` and a list of issues with step numbers, part labels and obstacles.

Start stacked parts and the first interlocking set on the positive side of their plane normal. Move each part down to its station. For the second set, follow the slide angle printed on its card. The check holds every earlier plate fixed, including non-mating plates. It checks the full straight approach to the seated position, including crossings at oblique angles and other islands in the same layer. Slot checks use the configured stock thickness and laser kerf.

**Stop** means the slide may collide or the geometry did not establish a single direction. Return to the preceding preview step and inspect the named obstacles. Adjust spacing, fit or omitted slices, then regenerate the guide. Uncertain insertion paths require review. A clear step assumes the preceding steps are already seated. It cannot establish that the entire build is possible if an earlier step failed.

The check uses segmented section outlines and rigid stock. It excludes jigs, dowels, hand clearance, material flex and manufacturing variation. The default check uses the chosen order. Alternative-order search is a separate option; neither check establishes a rotating approach or real material strength.

## Interlock checks

For two directions, **Assembly → Interlock checks** reports slice IDs with missing joints, separate assemblies, rejected slots, or thin remaining stock when the live section check is available. Thin-stock warnings measure material at the end of a slot or between slots against a target of one sheet thickness. Dense layouts and hollowed models can require Run for the full check.

Run checks the fitted solids for interference, colors affected bodies red, and reports results in SolidCraft’s Messages panel. The sliced model and enabled editable layout remain available for review. Critical findings withhold all requested files. Weak stock requires acknowledgement.

## Export review

1. Choose a fresh prefix, the required formats and all geometry settings before previewing. Check SolidCraft Messages. Informational omissions need no approval.
2. Repair invalid or missing profiles, unverified or missing joints, disconnected assemblies and solid interference. These failures block files even with the checkbox selected.
3. Under **Export**, review the hint beside **I acknowledge these warnings**. The lightweight check estimates thin sections and unsupported islands on simple stacks of up to four slices. Larger stacks rely on Messages. For interlocked sets it uses the planned joint checks. Inspect Preview and Messages for the full findings, including dowel and insertion warnings. Tick the checkbox only after reviewing the warnings, then Run. Clean jobs need no acknowledgement. The checkbox covers advisories for the current source and settings. The dialog cannot compare the complete Preview and Run warning lists. Run checks critical findings independently.
4. Changing the source or job settings invalidates approval. If the box stays ticked with an expiry notice, clear it, wait for the refreshed preview and review again. Cancel discards the preview without writing files.
5. If a transfer stops, check the completed files, the possibly incomplete file and the remaining files against their part IDs. Keep previous files separate and retry the complete set with an unused prefix. The write-only grant cannot check for existing names or undo prior writes.

## Editable sheets in SolidCraft

**Export → Create editable sheet layout** is enabled by default and works independently of the file format checkboxes.

1. Click **Run**, then expand **Nested Sheet DXF** in the SolidCraft Browser.
2. Open and edit the relevant **Sheet … Cut** sketch. Its matching **Guides** sketch holds labels and other non-cutting annotations.
3. Right-click the cut sketch and choose **Export DXF…** when it is ready. This saves the current edited sketch geometry.

To create just **SlabLabs Output**, clear the editable layout checkbox and all file formats. To write files at Run, enable the desired formats and approve write access to the destination `exports` folder. [Editable sheet regression case](tests/box-editable-sheet-dxf.json)

### File layers and scale

DXF separates red `OUTLINE` exterior cuts, blue `HOLES` and non-cutting labels/annotations in `GUIDE`. Split seams use `SEAM_IDS` and optional Butt arrows use `ENGRAVE_GUIDES`. Stacked engraving uses `POSITIONING` and optional separate mirrored `POSITIONING_BOTTOM` files. Folded exports keep mountain, valley and tab folds separate from cuts. Assign engraving and fold roles explicitly in CAM; never send every layer to through-cut.

SVG is a layout review preview, not the planned production-SVG workflow. PDF and EPS are full scale; print at actual size. PDF sheets are limited to 5,080 mm per side. Confirm scale and operation assignments after import into the destination software.

## Current limits

- Fixed stock shows an estimate beneath Sheet edge margin. It uses projected model bounds and can overestimate a particular slice. The exact Run error still appears at the top of the dialog. Acknowledging export warnings cannot make a part fit.
- Regeneration is manual. On large designs the live edit check can be deferred. Verify manual changes before confirming replacement.

- Interlock checks cover connectivity, rejected slots, thin remaining stock, and solid interference. Straight insertion checks are optional without a guide. Structural strength verification remains open. Parallel directions generate no slots.
- Preview stepping is manual. Tool clearance and support under load remain unverified.
- Contour nesting uses a bounded search and can miss tighter layouts. Open the SVG layout preview in a browser.
- Folded panels is available in 1.0.1 for simple planar CAD and manifold mesh surfaces, including open shells and deliberate multiple nets. It provides numbered seam/tab edits, separate fold guides, editable sheets and labelled assembly steps. It is nominal surface development; thickness allowances and folding motion are unverified. [Workflow and limits](#make-folded-panels) · [Test record](tests/unfold-panels.md).
- Angled 3D slices and sliced STL/OBJ export remain planned. See the [roadmap](ROADMAP.md#next-planned-feature-timeline).
- Physical Radial/Spline dry fits, CNC scrap cutting, Folded fold/glue trials and positioning/underside registration remain pending. A clear preview or export does not certify fabrication safety or strength.
- Desktop 100 mm Folded scale/mode restoration, stacked guide/pitch checks, manual fixed-size Run and saved-stock selection still need recorded outcomes. See the [release checklist](tests/release-evidence.md).

## Troubleshooting

| Symptom | Check first |
|---|---|
| Run finished but no slices appeared | Check Library action. Save profile only, Rename, Duplicate, Delete, Import and Export are library operations. Also check Previous output for Cancel. |
| A profile is missing from exports | A saved profile lives in SolidCraft. Choose Export profile to write JSON. |
| Width, thickness or other values are hidden or locked | Clear the complete fabrication preset first. Select Custom stock or Custom material to edit individual values. |
| Two similar names are listed | They are separate saved records. Compare the category, kerf and limits. Rename a record to distinguish it. |
| The new name field is missing | Choose Rename profile or Duplicate profile, or set If name exists to Rename when saving or importing. |
| The stock fields still require 400 mm or Sheet sizing is missing | Install the current ZIP through Preferences → Plugins. Close and reopen the command and check Manufacturing. |
| Run stops after changing stock size | Read the note under Sheet edge margin and scroll up for the exact error. Check the part size against the sheet minus two margins and review both rotation permissions. |
| No replacement checkbox appears | Select Replace previous. If unavailable, the source or ownership could not be verified. Generate as new. |
| The plugin refuses to write files | Check Messages, review warnings, permissions and the chosen folder. If a transfer failed midway, review completed and missing files by part and retry with a new prefix. |
| The plugin reaches its host-call ceiling | Check the 5,000-call preference, reduce slice counts or simplify the source. Try a model-only run. |

See the [README](README.md) for installation, [release evidence](tests/release-evidence.md) for validation and [roadmap](ROADMAP.md) for planned capabilities.
