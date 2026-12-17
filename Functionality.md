# Functionality

This guide covers SlabLabs 0.6.40. For installation and a quick start, see the [README](README.md#download-and-install). For planned work, see the [roadmap](ROADMAP.md#next-planned-feature-timeline).

## Model setup and scaling

In **Setup**, choose a SolidCraft body. When the design contains multiple bodies, enter the intended body’s name. The plugin sections solids and meshes. For dense meshes, use SolidCraft’s **Reduce Mesh** and select the reduced copy. For an open or invalid mesh, try **Convert Mesh** with **Repair** if your host version offers that option. [SolidCraft mesh commands](https://github.com/tangency-labs/solidcraft/blob/main/docs/features.md#mesh)

To hollow a solid, enable **Hollow model before slicing**, pick the faces to remove, and set the inward wall thickness. The resulting section profiles preserve cavity openings. Convert a mesh to a solid before hollowing. Under **Scaling**, choose **Uniform** to set the solid’s longest dimension or **Per axis** to set X, Y, and Z independently. Scaling uses the original bounding-box center and runs after hollowing, so it also changes the wall thickness.

## Slice directions and section recovery

**0.6.40 interim build.** Confirm the document is in millimetres. SlabLabs rejects
unknown units, malformed numeric settings and bounds too far from the origin to resolve
0.001 mm. The advanced **Maximum profile repair gap** defaults to 0.01 mm, with a range of
0–0.2 mm. Zero allows only coincident endpoints. A pair must have no competing partner
within that distance. The log identifies the sketch, touching ends and closed gaps in mm.
Mesh reconstruction uses a separate, tighter matching threshold for triangle intersections.

The dialog clears interlock approval when the source or relevant settings change.
For automated calls, pass the previous result's `job_revision` as `review_revision` when
reusing an approval. A mismatched approval is rejected. An explicit approval without a
revision remains a one-call decision for compatibility. Revision values are local to the
current session and build. Preview and failed edits rely on SolidCraft's scratch and
transaction handling. If file output is interrupted, review any files already written.

**Stacked** slicing uses one direction. Enable **Interlock with a second slice direction** for two angled sets, perpendicular by default. Each direction has independent count or spacing and Euler controls. Rotations apply about world X, Y, and Z in that order. The Z setting also orients the section plane’s 2D frame.

The plugin derives automatic spacing from the body’s extent along the slice direction and displays the maximum count for the selected stock thickness. Spacing is at least one material thickness. To omit planes, enter 1-based numbers or inclusive ranges in either direction, such as `2,5-7`. Separate pieces on the same plane become separate bodies and receive island suffixes such as `A-1.1`.

Mesh prechecks use world coordinates so moved component instances are sliced in place. The plugin skips planes that miss the surface and nudges planes that coincide with mesh vertices. If section fitting fails, it retries at the same plane using closed contours from the intersecting triangles. It reports empty and invalid sections and estimates thin profiles from their projected bounding boxes.

For designs with multiple bodies, enter the exact unique body name. In a stacked job,
disable the second direction. Its omission list is then ignored. Omission numbers apply
to the feasible sequence after scaling and thickness limits. Leaving no slices is an error.
Preview and run replies report `units`, `max_slices` (thickness capacity), `planned_slices`
(before omissions), `slice_sets` (generated counts) and `stack_labels` (stacked jobs only).
Stacked islands are numbered by their slice-plane bounding boxes, starting at minimum
X then minimum Y. Editing geometry can change suffixes. See the [two-body example](tests/prepare-a-model.md).

## Dowels, half-laps, and fit

Keep at least one usable section in each enabled set. Preview and Run report
`part_labels` in set order and preserve the original numbers after omissions.
For crossing sets, `interlocking.joint_ids` lists verified pairs such as
`A-2/B-2`. Each rejected crossing includes its `joint_id` and reason.
If a slot would remove a wall, overlap another slot or sever a part, the
planner skips both cuts. If SolidCraft reports a split or removed body during
cutting, the operation stops. Adjust spacing, angles or fit before retrying.

- **Dowels.** With only one direction active, enable dowel connections in **Setup**. The planner tries to fit two spaced round holes per island and shares indexing locations across neighboring slices where possible. If an island cannot meet those conditions, it remains in the output and is identified in the warnings.
- **Half-laps.** For each mating island pair, the plugin divides the shared material along the intersection line into equal lengths, excluding holes and gaps. It cuts complementary slots from opposite ends to the split. The planner tests both entry orientations and can choose separate entry sides for disconnected bodies. Slots on one body keep a common entry side. A valid slot needs walls at its end, must leave its island connected, and must preserve stock needed by other joints.
- **Kerf and fit.** Enter the full cut width as **Laser kerf** and a signed **Joint fit tolerance** under **Manufacturing**. The programmed dowel diameter or slot width is the nominal dimension plus the fit offset minus the kerf. Positive fit loosens the joint and negative fit tightens it. For perpendicular half-laps, the nominal width equals stock thickness. Oblique crossings need wider slots to clear the mating slice across its thickness.

## Preview and assembly

Numbered previews of axis-aligned rectangular boxes can reuse the first
section within one preview. Only visible layers need solids. The full
sequence still determines numbering and sheet placement. Hollow, dowelled,
interlocked and nonuniform cuts use the standard path. Run regenerates
every retained layer. No preview geometry persists across edits.

For a numbered preview, check **Messages** for the current label, approach
in model XYZ and slot mates. When a layout or guide is requested, the
preview also computes the sheet number and clockwise turn without writing
files. Select **Check insertion paths** to check a model with export off.
An unchecked step still needs review. A printable guide always checks paths.
The result includes the ordered `assembly_steps` and an `assembly_map`
with step status, station, sheet, rotation, direction and slot roots in mm.
Model-only jobs have no sheet or turn. Step 0 shows all parts.

Enable **Preview** to see how the current inputs slice the design. **Run** creates the **SlabLabs Output** component, with generated slices, slots, and dowel features in their world positions. Part identifiers correspond to the cutting layouts. Direction 1 uses the `A` prefix and Direction 2 uses `B`.

For a single-direction stack, set **Assembly preview step** to `0` for the whole stack or increase it to reveal one labeled part at a time. Run includes every retained part regardless of the preview step. The first generated layer is the base. For each later layer, the plugin checks whether each part overlaps actual material in any part of the preceding generated layer. The check accounts for openings and skips omitted and empty layers. After Run, affected bodies are bright red. SolidCraft’s viewport tint can obscure warning colors during live preview. [Desktop assembly check](tests/README.md#desktop-assembly-check)

### Printable assembly guide

Select **Assembly → Printable assembly guide** and click **Run**. Open `<prefix>-assembly.html` in a browser. Use the checkboxes during a dry fit, or print a paper copy. Checkmarks last only for the current page. Use the sheets from the same run. Changing nesting settings can change sheet numbers and rotations.

Each card matches one **Assembly preview step**. Start at 1 and increase by one. Step 0 shows all parts. Run always generates the full model. Transfer the labels before removing parts from the sheets. For a rotated part, turn the sheet-facing outline clockwise by 90 degrees to match its card.

- **Stacked** — Align the teal outline with the gray previous layer. The guide names overlapping parts and reports gaps between faces. Projected overlap alone does not establish support across a gap.
- **Interlocked** — Fixture the first family at the listed stations. Orange numbers identify the mating part at each slot root. For example, **1 → B-3** means slot 1 on this diagram takes part B-3. Match all listed slots before sliding the moving part. The angle is measured clockwise from the top of its diagram, with 0° up and 90° right. The guide can start with B when the slot directions require it.

Run hides the original body. Restore its visibility in the Browser if needed. The selected HTML guide is saved even when interlock errors block sheet exports. In that case it is marked **Review only**. The guide uses the opening direction of each confirmed slot.

### Insertion path checks

**Printable assembly guide** checks the sequence automatically. Enable **Check insertion paths** to run the same check in Preview and Run without a guide. Messages identifies the first step needing review. The command result includes `insertion.clear` and a list of issues with step numbers, part labels and obstacles.

Start stacked parts and the first interlocking set on the positive side of their plane normal. Move each part down to its station. For the second set, follow the slide angle printed on its card. The check holds every earlier plate fixed, including non-mating plates. It checks the full straight approach to the seated position, including crossings at oblique angles and other islands in the same layer. Slot checks use the configured stock thickness and laser kerf.

**Stop** means the slide may collide or the geometry did not establish a single direction. Return to the preceding preview step and inspect the named obstacles. Adjust spacing, fit or omitted slices, then regenerate the guide. Unresolved interlocked steps block sheet exports by default. A clear step assumes the preceding steps are already seated. It cannot establish that the entire build is possible if an earlier step failed.

The check uses segmented section outlines and rigid stock. It excludes jigs, dowels, hand clearance, material flex and manufacturing variation. It does not search for a different order or a rotating approach.

### Interlock checks

For two directions, **Assembly → Interlock checks** reports slice IDs with missing joints, separate assemblies, rejected slots, or thin remaining stock when the live section check is available. Thin-stock warnings measure material at the end of a slot or between slots against a target of one sheet thickness. Dense layouts and hollowed models can require Run for the full check.

Run checks the cut solids for interference beyond the kerf and fit allowance, colors affected bodies red, and reports results in SolidCraft’s Messages panel. The sliced model and enabled editable layout remain available for review. Selected sheet files are withheld while unresolved interlock errors remain unless **Allow export with interlock errors** is checked. Weak-stock warnings alone allow export.

## Stock and nesting

Choose a material-thickness profile and stock-sheet preset or enter custom dimensions. Custom stock width and height start at a minimum of 400 mm. If a part exceeds the available area, the sheet grows to fit it plus margins. Part spacing and edge margins apply during packing.

**Rectangles** compares row packing with free-rectangle placements at 0°
or 90°. It also tries groups of four matching parts with alternate rotations.
It prefers fewer sheets, then more parts on earlier sheets, then smaller
occupied bounding areas. Above 256 parts or when a search reaches its
work limit, the row layout remains available. These heuristics do not
guarantee an optimal layout.

**Contours** starts from the selected rectangular layout and tries to empty
sheets using exterior cut profiles. It respects margins and spacing, treats
holes as occupied and retains a change only when it saves a sheet. The
reported savings are relative to the selected rectangular layout.

The result includes the margin, spacing, original rectangular sheet count and
number of sheets saved. `nesting_rectangular_parts` lists parts that used their
bounding rectangles for contour checks. A `nesting_fallback` value of
`no_clear_placement` means the search found no further complete move.
`search_budget_exhausted` means the search reached its work limit. Both
keep the last complete layout, including any earlier savings.

Material utilization divides net part area, with openings and dowel holes deducted, by the full stock area including margins. It appears per sheet and for the full job in the export result and on each sheet’s DXF guide.

If a fitted outline cannot be measured on a stack without dowels, SlabLabs
takes a fresh section of the generated solids and reports the affected labels
in `recovered_sheet_parts`. The island count must match. Unresolved open
paths and missing, duplicated or mismatched part labels stop sheet output.
The SVG option remains a preview.

## Editable sheets in SolidCraft

**Export → Create editable sheet layout** is enabled by default and works independently of the file format checkboxes.

1. Click **Run**, then expand **Nested Sheet DXF** in the SolidCraft Browser.
2. Open and edit the relevant **Sheet … Cut** sketch. Its matching **Guides** sketch holds labels and other non-cutting annotations.
3. Use SolidCraft’s **Save As DXF** on the cut sketch when it is ready. This saves the current edited sketch geometry.

To create just **SlabLabs Output**, clear the editable layout checkbox and all file formats. To write files at Run, enable the desired formats and approve write access to the destination `exports` folder. [Editable sheet regression case](tests/box-editable-sheet-dxf.json)

## Export formats

File export options start off and can be selected independently. The filenames use the output prefix set in **Export**.

| Option | Output |
|---|---|
| Separate DXF files | One `<prefix>-sheet-NNN.dxf` per stock sheet. |
| Combined DXF with all sheets | `<prefix>-all-sheets.dxf`, with the sheets laid out side by side in model space and a sheet-to-model map. |
| ZIP of separate DXFs | `<prefix>.zip`, containing the per-sheet DXFs. |
| 2D layout preview (SVG) | `<prefix>-layout.svg`, a browser-viewable layout with sheet margins, part labels, and utilization. Enable only this file option to write just the SVG. |
| PDF sheets | `<prefix>-all-sheets.pdf`, with one full-scale page per sheet. Print at actual size. PDF supports stock up to 5,080 mm per side. |
| EPS sheets | One full-scale `<prefix>-sheet-NNN.eps` per sheet. |

DXF uses red `OUTLINE` for exterior cuts, blue `HOLES` for openings and dowel holes, and `GUIDE` for non-cutting labels and annotations. PDF and EPS use red outlines, blue holes, and green part labels. The maintainer verified DXF scale in LightBurn, closed outlines and layers in representative CAD and CAM software, and PDF and EPS import in CAM software. [Roadmap verification](ROADMAP.md)

## Current limits

- Interlock checks cover connectivity, rejected slots, thin remaining stock, and solid interference. Straight insertion checks are optional without a guide. Structural strength verification remains open. Parallel directions generate no slots.
- Preview stepping is manual. Tool clearance and support under load remain unverified.
- Contour nesting uses a bounded search and can miss tighter layouts. Open the SVG layout preview in a browser.
- Radial slicing around a configurable vertical axis is the next construction mode. Curved slicing, folded panels, angled 3D slices, and sliced STL/OBJ export remain planned. See the [roadmap](ROADMAP.md#next-planned-feature-timeline).
