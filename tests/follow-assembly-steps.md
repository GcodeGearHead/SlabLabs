# Assembly review

For 0.6.54 split jobs, guide order and v4 preset transfers, see [split job checks](split-planning.md). The earlier results below describe their tested builds.

Use fresh copies of box_reference.sc and the case parameters below with
3 mm stock. Follow the [package checks](generate-parts.md). Compare step 0
(all parts), then each numbered preview with the same numbered article
in the exported HTML and its print preview. Check the sheet, turn from
sheet, approach vector in model XYZ, numbered slot mates and path status.
Run must include every part even with a preview step selected.

| Case | Expected | Failure |
| --- | --- | --- |
| assembly-stack | A-1, A-3, A-4 in order. All on sheet 001, no slots. | Omission renumbered, unsupported rotation or mismatched order. |
| box-assembly-guide | A-1 then B-1. Each slot 1 names the other part. Fit +0.5 mm and kerf 0.25 mm give a 3.25 mm clear slot. | Missing map, missing sheet or collision. |
| box-insertion-tight | Fit −0.2 mm gives a 2.55 mm slot. Step 2 B-1 flags A-1. Review guide only. | Clear status, wrong obstacle or sheet export. |
| assembly-tight-model | Same collision with insertion checks enabled and all outputs disabled. | No warning, different step or any file. |

For a physical trial dry-fit each clear job in order. Record measured stock,
kerf, fit, fixture or dowel interference and guide discrepancies. Stop on
resistance. Do not fabricate the deliberately blocked case.

## 0.6.39 digital dry fits

Windows, SolidCraft CLI 0.67.0, 5,000 host calls. A disposable build
forced preview for each case at zero and every numbered step, checked
the visible prefix and current ID, and guarded against file writes.
Separate Run cases captured the HTML bytes immediately before output.
The three guides contained seven cards. All matched the preview labels,
sheet 001, zero turn, XYZ approaches and applicable slot numbers.
All 13 previews and four Run checks passed. The ZIP contains no probes.

| Case | Observed step order and approach | Interference |
| --- | --- | --- |
| Stack | A-1, A-3, A-4 along −Z | Clear against earlier plates. Maintain station gaps with supports. |
| Interlocked | A-1 along −Z, B-1 along +X. Slot 1 on each points to the other. | Clear with +0.5 mm fit. |
| Tight with guide | Same IDs and slot map. Step 2 carries a stop warning. | Possible collision with A-1. Review HTML only. |
| Tight without output | Same IDs and obstacle. Sheet and turn unavailable by design. | Same step 2 warning. Zero files. |

### Outstanding SC-04 evidence

The CLI checks cover simulated rigid plates and HTML content. A live
desktop comparison with print output and physical trials of the stack and
clear interlock remain open. Record actual stock, fit, kerf and any fixture
or dowel interference before marking T027 complete.

The maintainer passed desktop tests A, B and C on 0.6.39. The numbered
stack preview was slow to load. See the [0.6.40 release notes](../RELEASE_NOTES.md)
for the follow-up benchmark. No physical trial was reported.
