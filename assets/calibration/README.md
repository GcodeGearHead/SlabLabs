# SlabLabs joint calibration • 3 mm stock

[DXF for CAM](SlabLabs-joints-3mm.dxf) · [Scalable preview](preview.svg) · [Trial log](trials.csv)

![Reference layout of the seven mating pairs](preview.png)

This independent reference sheet tests mating clearance. It is not output from the Phase 11 plugin. No material or process has been physically validated by these files.

## Set up the job

1. Measure the stock. This sample assumes 3 mm material, with a 300 × 160 mm layout. Each part is 60 mm tall. For other thicknesses generate a new coupon with the correct feature sizes. Scaling this DXF also scales the fit allowances.
2. Import the DXF at 1:1 in millimetres. Check that the **CUT layer alone** spans 286 × 142 mm, and that each butt piece measures 30 × 60 mm. Preserve the pairs if you rearrange the parts. The outermost cuts start 7 mm from the left and 9 mm from the bottom in the original coordinates.
3. This is **External** geometry with no kerf offset. Apply the measured kerf once in CAM. Use an outside offset of half the measured cut width for each closed piece, including the recesses along its boundary. Check the preview for lost details. Keep sheet margins and spacing appropriate for your equipment.
4. Assign the layers explicitly. If your importer flattens layers, resolve that before cutting. Do not send the preview to the cutter.

| DXF layer | Contents | Operation |
| --- | --- | --- |
| CUT | 14 closed part outlines | Cut once |
| ENGRAVE_GUIDES | Two opposing butt arrows, three strokes each | Optional line engraving before cutting, or disable |
| LABELS | Piece ID and fit text on each piece | Optional marking or disable. Some importers omit text |

Keep the marked faces up. Pair matching F1 and F2 or P1 and P2 with the **same signed number**. Without labels, keep the columns in order from tight to loose.

## Compare the fits

All dimensions below are in millimetres before kerf offset. The allowance is the total change across a receiving feature. Start at +0.10, then try zero and −0.10. Stop if the parts bind or the material starts to split.

| Fit | Interior finger socket | Puzzle head socket | Puzzle neck socket |
| --- | ---: | ---: | ---: |
| −0.10 | 5.90 | 8.90 | 5.90 |
| 0.00 | 6.00 | 9.00 | 6.00 |
| +0.10 | 6.10 | 9.10 | 6.10 |

- **Finger.** Slide together in the plane of the sheet. Ten alternating segments span 60 mm with 6 mm engagement. Interior projecting fingers stay 6 mm wide. On this reference sheet the two terminal segments share the residual length, with half the allowance at the single mating edge of each end. Measure an interior slot. For this 60 mm seam the terminal projection is 6 − 2.25 × fit and its mating socket is 6 − 1.75 × fit, in mm.
- **Puzzle.** Lower one piece onto its mate from above. Each side has one projecting tab. The nominal head is 9 mm across with a 6 mm neck and 12 mm reach. The head centres are 18 and 42 mm along the seam. Rounded edges are approximated with short straight segments.
- **Butt.** Align B1 and B2 with both arrow tips facing each other at the same height. A 4 mm shaft ends 2 mm from each mating edge. This pair checks alignment at zero gap and needs suitable bonding or support for use.

The trial log is for developer verification only. SlabLabs does not request or import it. Record results in a copy of the log. Record actual dimensions, material and process settings, insertion, looseness, damage and repeatability. Keep any selected fit specific to the tested material, thickness, machine and settings. This coupon does not establish joint strength or validate a full assembly.

## Digital verification

An independent read-back of DXF coordinates found 14 closed, non-self-intersecting outlines with disjoint bounding boxes, 28 separate text entities and six arrow strokes. The dimensions above matched to 0.001 mm in the file. The tolerance describes the drawing only. CAM import, physical measurements and dry fit are pending.
