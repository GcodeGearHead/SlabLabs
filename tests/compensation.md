# Phase 10B manufacturing checks

For 0.6.55 split jobs, guide order and v4 preset transfers, see [split job checks](split-planning.md). The earlier results below describe their tested builds.

Use the 100 × 80 × 60 mm reference box, 3 mm stock, 0.20 mm kerf and +0.10 mm fit. Measure DXF path coordinates to 0.001 mm and check the uncompensated 100 mm edge to ±0.1 mm. Keep all tool offsets off while measuring.

| Test | SlabLabs | External |
| --- | --- | --- |
| 100 mm external width | 100.20 | 100.00 |
| 3 mm dowel path | 2.90 | 3.10 |
| Perpendicular mating slot | 2.90 | 3.10 |
| 60° crossing slot, both faces projected | 5.096 | 5.296 |

Check the two outer limits of the mating plate after normal projection onto the sketch plane. A full-thickness 3 mm plate at 60° requires a nominal span of 5.196152 mm. Fitted solids must agree between both modes. External CAM must apply kerf once, and SlabLabs paths need zero further offset.

Reject a collapsed bore or slot, an invalid offset and a nominal part that fits fixed stock only before compensation. Verify v3 material, stock and preset transfer and rejection of older records without modifying the current library. Physical fit and assembly trials remain separate under T027.

## Results for 0.6.52 on SolidCraft 0.68.0

Package check passed. All 44 Rust tests and 83 host cases passed with a 5,000 host-call ceiling. The ZIP matched the unpacked manifest and WebAssembly component.

The measurements below come from exported coordinates in separate CLI runs. For each mode run the hole and slot cases, then the angle case with the second set rotated 60° about X. Check the outside span, twice each circle radius and the distance between the parallel slot walls on both parts. PDF and EPS use 72/25.4 points per millimetre.

| Measured feature (mm) | SlabLabs | External |
| --- | ---: | ---: |
| 100 mm outside span | 100.200 | 100.000 |
| Dowel path diameter | 2.900 | 3.100 |
| 90° slot | 2.900 | 3.100 |
| 60° slot | 5.096 | 5.296 |
| Clearance between adjacent paths | 1.000 | 1.000 |

Both modes reported 3.100 mm fitted bores and perpendicular slots, and 5.296 mm fitted angled slots. Combined DXF, separate DXF, PDF and EPS agreed on the angled slot and outside span. The 100.000 mm External edge is the SC-02 scale reference. The 0.200 mm increase in the SlabLabs outside path is intentional. SVG remains a preview.

A 3.100 mm kerf closed the fitted 3.100 mm bore and perpendicular slot. Each run was rejected. With 5 mm margins, a 110 × 90 mm fixed sheet failed the compensated box check and the message recommended 110.2 × 90.2 mm. These three failures wrote no files. The offset tests also reject a collapsed polygon. Very sharp corners, reversed edges and self-intersecting offsets can require a geometry change or External compensation.

Three utilization cases previously measured cutter geometry. The fitted 3.5 mm slots remove 350 mm² from 14,000 mm². Eight fitted bores of diameter 3.5 mm leave 31,923.031 mm² of the 32,000 mm² box stack. The corresponding 3.25 mm paths remain correct for 0.25 mm kerf.

SC-06 passed for version 3 material, stock and preset data. Separate CLI installations imported the records. After a restart in the concave reference design, each re-export matched its source JSON. Replacing with version 2 was rejected and the records remained unchanged.

These checks cover digital dimensions. Before production, measure the material, cut a coupon on the intended machine and record the dry fit under T027. The new selector still needs a desktop walkthrough.
