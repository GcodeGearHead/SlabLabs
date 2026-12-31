# Phase 16 Spline

## Fixtures

- **Arc-5** uses a quarter arc of radius 100 mm in the XY plane and a solid tube of radius 10 mm. Five slices are evenly spaced along the arc and perpendicular to it. With support enabled, the first and last slices leave clearance for the slots. By default a slotted plate in the XY midplane supports all five.
- **Break spine** has a 2 mm gap near the middle. Select both arcs in order and verify fabrication stops with the join and the measured gap.
- **Kink spine** has two connected lines with different tangents. Select both in order and verify fabrication stops before generating sections.
- **Collision case** uses Arc-5 with 42 mm stock, five slices and interlocking off. Verify that the result names interfering slices and withholds the files.

## Selection evidence

Spline mode resolves the current editable sketch curves in their world sketch planes. It supports lines, circular arcs and open fit-point and control-point splines, including edited tangent handles and control splines with default or explicit clamped knots. Pick a continuous path with matching tangents at each join.

## Desktop test

1. In SolidCraft, open **Preferences → Plugins → Install plugin** and replace SlabLabs with the local `dist/slablabs.zip`. Keep the usual 5,000 host-call ceiling and a write-enabled exports folder.
2. Open `arc-5.sc`. In the Browser, show **Sketches → Arc spine**. If the solid hides the arc, hide **Bodies → Arc-5** before opening SlabLabs. Open SlabLabs, restore defaults, and enter `Arc-5` in **Setup → Body name**. Leave **Final model size** at **Original**.
3. Under **The Slabs**, choose **Slice mode → Spline** and pick the quarter-circle arc under **Spline path**. Set **Slices along spline** to `5`. Leave **Interlock with support plates** on, **Support plate count** at `1`, **Top of first slice** at **Automatic**, and **Rotate slice layout** at `0°`. Use `3 mm` material with zero kerf and fit tolerance.
4. With **Preview** on, set **Assembly → Assembly preview step** to `1` for C-1 alone, then `2` for S-1 seated into C-1. Set it to `0` to see all six parts. S-3 is halfway along the arc.
5. Enable **Assembly → Printable assembly guide**, **Export → Combined DXF with all sheets**, and **PDF sheets**. Set **Output file prefix** to `arc-5` and click **Run**. Check six closed slotted outlines in the DXF and PDF. In `arc-5-assembly.html`, verify C-1 comes first and each S part has one slot mating with C-1.
6. To test multiple supports, reopen the source and use `2 mm` material and **Support plate count** `3`. Preview step `3` shows C-1 through C-3. Step `4` adds S-1 seated in all three. Export with a new prefix and check eight closed slotted outlines in each format.
7. In a fresh copy, hide **Arc spine** and show **Break spine**. Pick both arcs in order from the +X end. Preview or Run should report a `2.000 mm` gap. Repeat for **Kink spine**, selecting both lines from the +X end. Expect a tangent discontinuity at join 1.
8. Re-select **Arc spine**, turn off **Interlock with support plates**, keep five slices and set **Material thickness** to `42 mm`. Preview should name interfering slices and Run should block fabrication. Restore `3 mm` and verify the paths clear.
9. In a disposable copy, move **Arc spine** 1 mm along X and finish editing the sketch. Reopen SlabLabs and pick the edited arc. The slices should follow the edited path. A Spline fabrication preset saves count, support and orientation settings. Pick the spline in the current document when applying the preset.

Support plates run parallel to the plane of the spline. Turn off interlocking for a spatial path. **Top of first slice** defaults to **Automatic**. Select a manual direction to choose which way is up on the first piece. **Rotate slice layout** turns the cut profiles on the sheet without moving the slices in the model.

## Physical trial

Lay C-1 flat and slide the five slotted slices into it in guide order. If trying multiple supports, hold the plates at the guide spacing with a temporary jig. Record measured stock thickness, fit allowance, part IDs and any interference. The physical dry fit is pending.

## Desktop retest for 1.0.0

1. Install the rebuilt ZIP. In a copy of the swept `Body1` design, show **Sketch1**, open SlabLabs, restore defaults and enter `Body1` as **Body name**.
2. Select **Spline** and pick the line from Z 0 to Z 20, the control spline, then the line ending at Z 70. Leave **Top of first slice** on **Automatic**. Leave **Slices along spline** at 5, **Interlock with support plates** on and **Support plate count** at 1. Use **Laser-Cut**, 3 mm material, zero kerf and zero fit tolerance. Switch to **Vertical (Z)** to check the error points you back to **Automatic**, then restore **Automatic**.
3. Use **Assembly preview step** 1 to see C-1 alone, then 2 to see S-1 seat into it. Step 0 shows all six parts. Enable **Combined DXF with all sheets** and **PDF sheets**, then **Run**. Check both exports for five slotted slices and one matching support.
4. For the other path types, use [spline-paths.sc](spline-paths.sc) with 2 mm material and **Automatic**. Show one sketch at a time. Select the single curve in **Control path** or **Fit path**. In **Mixed path**, select the line, the straight fit spline and the curved control spline from left to right. Each preview should show five slices and a support.

## Verification record

The 1.0.0 candidate passed three focused Rust spline checks and 20 SolidCraft CLI 0.78.0 cases. Native STEP reference points and tangents matched for implicit control knots and for fit splines with and without edited handles. The host checks covered control-point, fit-point and mixed paths, gap and tangent-break refusals, CNC, plus five angled Cat and five concave export regressions. A disposable replay of the maintainer's swept `Body1` produced S-1 through S-5 and C-1, cleared all six insertion steps and wrote the combined DXF and PDF. The maintainer passed the desktop retest with **Horizontal (Y)**, displayed as **World Y** in that build. The physical dry fit remains pending.

The follow-up candidate passed three focused Rust checks and ten SolidCraft CLI 0.78.0 cases. A vertical spline generated with **Automatic**, and the incompatible manual **Vertical (Z)** choice displayed the instruction to switch back. Combined and separate sheet DXFs passed the layer and color checks. Desktop confirmation of these two changes remains pending.

The rebuilt local package passed package checks and ten focused cases on each of SolidCraft CLI 0.75.0 and 0.77.0. Arc-5 produced five stations including both endpoints. Positions and distances matched the analytical quarter arc within 0.001 mm. The station normals matched the local tangent, and the 30° roll and single-station midpoint were verified. Preview and the printed guide agreed on placement and insertion order. The gap, tangent break and 42 mm collision cases blocked fabrication. Edits to the spine changed the preview stations, and switching to the baseline reproduced its part IDs and spacing.

Both hosts exported five closed Ø20 mm DXF circles and five closed PDF outlines. The resulting design retained five Curved plates and no insertion-test geometry. All 76 Rust tests passed, including a Curved preset export and decode round trip that preserves the station settings and leaves the spine reference local to the design.

The initial desktop check showed five tangent slices and identified the missing support. The rebuilt Spline package passed 12 focused cases on SolidCraft CLI 0.75.0 and 0.78.0, plus all 76 Rust tests. Arc-5 with one support exported six closed slotted paths in each format. Three supports with 2 mm stock exported eight. Both hosts agreed on the assembly order and reciprocal slot IDs. The five-slice result with interlocking turned off and the stacked mode round trip still passed.

The maintainer confirmed the interlocking Spline desktop retest passed.
