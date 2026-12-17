# Phase 1 reference jobs

T003. Use the exact test JSON, designs and manifest defaults at the [baseline commit](baseline.md).
SHA-256 prefixes identify the design files. The dimensions are input bounding extents X × Y × Z
from SolidCraft CLI 0.66.0 in mm. Durations are individual host observations, not deadlines.

| Case in tests/ | Design | SHA-256 prefix | Extents | Generated ordinal range | ms |
|---|---|---|---|---|---|
| box-x8.json | box_reference.sc | cb42f712eb4e | 100 × 80 × 60 | 001–020 | 2004 |
| sloped-x8.json | sloped_reference.sc | 4a5fc7c92908 | 100 × 80 × 40 | 001–017 | 1944 |
| concave-x8.json | concave_reference.sc | cb023fc027f8 | 100 × 80 × 40 | 001–017 | 2411 |
| mesh-gap-y20.json | mesh_profile_gap.sc | a96c4c1b66e3 | 80 × 80.1 × 80 | 001–020 | 1528 |

No explicit omissions. Compare saved body names against Stack Set 1 Slice NNN. The corresponding
part labels follow A-1 onward. Count observed bodies rather than assuming every input yields 20.
The first three rotations are (8,0,90) degrees and the mesh uses (0,20,90).

## Frozen sheet cases

Use the stack entry and box-vector-exports.json params (count distribution, 400 × 400 mm stock,
5 mm margin, 1 mm spacing, SVG preview, PDF and EPS). In temporary cases omit the original
file-count expectations and compare the resulting body names and Sheet NNN Cut/Guides pairs.

| Job | Input and changes | Observed result | ms |
|---|---|---|---|
| Control | Original box-vector-exports.json | 20 slices, two sheets | 2294 |
| Omission | Same box, omit_slices_a = 2,5-6 | 17 slices, ordinals 001, 003–004, 007–020, two sheets | 1524 |
| Concave pair | concave_reference.sc, slice_count 36, material_thickness_mm 1, nesting_method rectangles then contours | 36 slices, three sheets each, zero savings | 3956 / 5737 |

The omission and paired runs used the unchanged component with separate scratch cases.
The concave pair does not establish SC-03 savings.

## Complementary outline control for SC-03

Freeze four planar pieces, two copies each of the following polygons in mm, closed to their
first vertex. Use the same stock and margin, no rotation and 1 mm minimum separation.

- A — (0,0), (360,0), (360,140), (179,140), (179,220), (0,220)
- B — (0,80), (181,80), (181,0), (360,0), (360,220), (0,220)

Each 360 × 220 bounding rectangle fits only once per sheet. For a feasible contour reference,
place A at (5,5) and B at (5,146) on each of two sheets. Horizontal separation at the step
is 2 mm and vertical clearance is 1 mm. Expect four rectangular sheets and target at most
three contour sheets. This is a geometric reference for later nesting validation. No host
time or sheet-saving claim is assigned to these synthetic polygons.
