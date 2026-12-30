# Phase 16 Spline

## Fixtures

- **Arc-5** uses a quarter arc of radius 100 mm in the XY plane and a solid tube of radius 10 mm. The five slices include both ends of the arc, about 39.270 mm apart along the spline. Each is perpendicular to the spline at its location. By default a slotted plate in the XY midplane supports all five.
- **Break spine** has a 2 mm gap near the middle. Select both arcs in order and verify fabrication stops with the join and the measured gap.
- **Kink spine** has two connected lines with different tangents. Select both in order and verify fabrication stops before generating sections.
- **Collision case** uses Arc-5 with 42 mm stock, five slices and interlocking off. Verify that the result names interfering slices and withholds the files.

## Selection evidence

SolidCraft CLI 0.75.0 and 0.77.0 both selected `Arc spine` as a native `external_sketch_curve` reference and resolved its curve ID and world sketch plane. Moving the arc 1 mm in a disposable copy kept the same reference and returned the edited geometry. The viewport click sequence is part of the desktop retest. Supported inputs are lines, circular arcs and open polynomial control splines of degree 1–3 with explicit clamped knots. The hosts expose fit points for ordinary fit-point splines without the exact curve data needed here.

## Desktop test

1. In SolidCraft, open **Preferences → Plugins → Install plugin** and replace SlabLabs with the local `dist/slablabs.zip`. Keep the usual 5,000 host-call ceiling and a write-enabled exports folder.
2. Open `arc-5.sc`. In the Browser, show **Sketches → Arc spine**. If the solid hides the arc, hide **Bodies → Arc-5** before opening SlabLabs. Open SlabLabs, restore defaults, and enter `Arc-5` in **Setup → Body name**. Leave **Final model size** at **Original**.
3. Under **The Slabs**, choose **Slice mode → Spline** and pick the quarter-circle arc under **Spline path**. Set **Slices along spline** to `5`. Leave **Interlock with support plates** on, **Support plate count** at `1`, **Top of first slice** at `World Z`, and **Rotate slice layout** at `0°`. Use `3 mm` material with zero kerf and fit tolerance.
4. With **Preview** on, set **Assembly → Assembly preview step** to `1` for C-1 alone, then `2` for S-1 seated into C-1. Set it to `0` to see all six parts. S-3 is halfway along the arc.
5. Enable **Assembly → Printable assembly guide**, **Export → Combined DXF with all sheets**, and **PDF sheets**. Set **Output file prefix** to `arc-5` and click **Run**. Check six closed slotted outlines in the DXF and PDF. In `arc-5-assembly.html`, verify C-1 comes first and each S part has one slot mating with C-1.
6. To test multiple supports, reopen the source and use `2 mm` material and **Support plate count** `3`. Preview step `3` shows C-1 through C-3. Step `4` adds S-1 seated in all three. Export with a new prefix and check eight closed slotted outlines in each format.
7. In a fresh copy, hide **Arc spine** and show **Break spine**. Pick both arcs in order from the +X end. Preview or Run should report a `2.000 mm` gap. Repeat for **Kink spine**, selecting both lines from the +X end. Expect a tangent discontinuity at join 1.
8. Re-select **Arc spine**, turn off **Interlock with support plates**, keep five slices and set **Material thickness** to `42 mm`. Preview should name interfering slices and Run should block fabrication. Restore `3 mm` and verify the paths clear.
9. In a disposable copy, move **Arc spine** 1 mm along X and finish editing the sketch. Reopen SlabLabs and pick the edited arc. The slices should follow the edited path. A Spline fabrication preset saves count, support and orientation settings. Pick the spline in the current document when applying the preset.

Support plates run parallel to the plane of the spline. Turn off interlocking for a spatial path. **Top of first slice** sets which model direction points to the top of the first cut profile. **Rotate slice layout** turns the cut profiles on the sheet without moving the slices in the model.

## Physical trial

Lay C-1 flat and slide the five slotted slices into it in guide order. If trying multiple supports, hold the plates at the guide spacing with a temporary jig. Record measured stock thickness, fit allowance, part IDs and any interference. The physical dry fit is pending.

## Verification record

The rebuilt local package passed package checks and ten focused cases on each of SolidCraft CLI 0.75.0 and 0.77.0. Arc-5 produced five stations including both endpoints. Positions and distances matched the analytical quarter arc within 0.001 mm. The station normals matched the local tangent, and the 30° roll and single-station midpoint were verified. Preview and the printed guide agreed on placement and insertion order. The gap, tangent break and 42 mm collision cases blocked fabrication. Edits to the spine changed the preview stations, and switching to the baseline reproduced its part IDs and spacing.

Both hosts exported five closed Ø20 mm DXF circles and five closed PDF outlines. The resulting design retained five Curved plates and no insertion-test geometry. All 76 Rust tests passed, including a Curved preset export and decode round trip that preserves the station settings and leaves the spine reference local to the design.

The initial desktop check showed five tangent slices and identified the missing support. The rebuilt Spline package passed 12 focused cases on SolidCraft CLI 0.75.0 and 0.78.0, plus all 76 Rust tests. Arc-5 with one support exported six closed slotted paths in each format. Three supports with 2 mm stock exported eight. Both hosts agreed on the assembly order and reciprocal slot IDs. The five-slice result with interlocking turned off and the stacked mode round trip still passed.

The maintainer confirmed the interlocking Spline desktop retest passed.
