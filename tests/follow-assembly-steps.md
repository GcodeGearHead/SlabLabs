# Assembly review

For 0.6.55 split jobs, guide order and v4 preset transfers, see [split job checks](split-planning.md). The earlier results below describe their tested builds.

## Phase 11C · Split assembly

Use [the same host and package](lay-out-sheets.md#phase-11c--split-calibration-and-review). Run `cargo test --lib split_island_matches_guide_and_reassembles_before_insertion` for the two-island case. Print the guides from [Butt](split-butt.json), [Puzzle](split-puzzle.json) and [interference](split-blocked-insertion.json) with assembly export enabled in a disposable folder. Keep the interference case digital.

| Check | Expected | Observed |
| --- | --- | --- |
| Split island, 3 mm stock, zero fit | Rebuild A-3.1 before inserting it. Leave A-3.2 separate. | Both Puzzle paths matched in reverse along the entire seam within 0.000001 mm. The sum of both fitted areas matched 6,000 mm² within 0.000001 mm². A-3.1-S1 and S2 joined at A-3.1-J1, then A-3.1, then A-3.2. Each sheet ID agreed with placement. |
| Box at zero fit | Place the first piece, seat its mate, then insert the parent. | The host step map, HTML and Chrome 159 print-to-PDF all showed A-1-S1 on sheet 001, A-1-S2 on 002, A-1-J1 on both, then A-1 at step 3. Both Butt and Puzzle reported clear. The Butt guide showed one arrow per child and both on the parent. |
| Butt job, seam 1 overridden to Puzzle, −0.10 mm fit | Flag the interfering mate before insertion. | Step 2 identified A-1-S2 against A-1-S1 at A-1-J1. The host returned `clear: false` and the print included the interference warning. Review can still permit file export. Never fabricate this example. |

Chrome put all three steps on page 1 and the final reminder on page 2. In the Puzzle print the reminder's heading stayed on page 1. Check both pages.

The maintainer's [desktop results](split-planning.md#desktop-results) cover joint selection on 0.6.54 and arrow and preview checks on the identical 0.6.55 release used here. This run compared host results and actual print output. See the desktop results below for the follow-up. No physical assembly was performed.

### Desktop retest

The maintainer passed A (arrows) and C (interference) on 0.6.56. The maintainer passed desktop Test B with the rebuilt local 0.6.58 package. The hint below **Preview seam number** switched from S1/S2 to S2/S3 when the selector changed from 1 to 2. Use a disposable [box](box_reference.sc). Set original size, one slice, X 90°, Z 0°, 3 mm material, zero kerf and fit, Fixed stock, 5 mm margins and splitting on. Reset the override to Use job. Use a fresh export prefix for each run.

1. **Arrows** — Choose Butt on 80 × 80 mm stock. Export a guide and combined DXF with **Engrave Butt arrows in DXF** off. Expect one orange arrow on each child and two on the assembled parent. Turn engraving on and reapprove. The same arrows should appear in both guides, with six ENGRAVE_GUIDES strokes only in the second DXF.
2. **Seam selection** — With the rebuilt local ZIP, set stock to 50 × 80 mm and choose Butt. In **Assembly**, set **Assembly preview step** to 0. In **Manufacturing**, switch **Preview seam number** from 1 to 2. Read the hint below the selector. It should show A-1-S1 and A-1-S2 (A-1-J1), then A-1-S2 and A-1-S3 (A-1-J2). Equal strips can look alike. Return to seam 1 before restoring 80 × 80 mm stock.
3. **Fit** — Choose Puzzle directly under Joint. Turn off assembly export and insertion checks. Enter −0.10 mm fit. Expect a warning beside the fit field and step 2 interference at A-1-J1 in Messages. Never fabricate the interference example. Restore zero fit to clear the warning.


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

## Phase 16C · Preview performance

SolidCraft 0.78.0 discards each dialog preview's scratch design. SlabLabs reports its build stages through the host progress interface, skips solids for later hidden stacked parts with verified outlines, and groups disjoint slot cuts on the same Radial or Spline plate. [Host preview contract](https://github.com/tangency-labs/solidcraft/blob/main/docs/plugins.md#preview)

Windows headless timings in milliseconds. First build is the median of three fresh CLI runs. The other columns are medians of five alternating runs per package with the source restored between previews. Desktop debounce and rendering are excluded.

| Fixture | First build | Step 1 | Step 2 | Later step |
| --- | ---: | ---: | ---: | ---: |
| Box, 5 parts | 480 → 490 | 461 → 467 | 463 → 455 | 443 → 456 (5) |
| Spline, 8 parts | 1,672 → 1,257 | 1,200 → 931 | 1,193 → 969 | 1,170 → 931 (8) |
| Angled Cat, 30 parts | 945 → 859 | 753 → 465 | 736 → 465 | 736 → 562 (12) |

Twelve before/after preview comparisons preserved visible body bounds and volume, visible part IDs, assembly order and warnings. Twelve packaged cases, the focused Rust budget check and the rebuilt ZIP check passed. The maintainer passed the desktop retest. The building message appeared and steps were faster, with a noticeable wait remaining. An inline note below **Assembly preview step** now explains the wait. The Radial and Spline physical dry fits remain pending.

### Desktop retest

1. Install the rebuilt ZIP and open a fresh copy of [arc-5.sc](arc-5.sc). Show **Arc spine**, then open SlabLabs and enter `Arc-5` as **Body name**.
2. Select **Spline** and pick **Arc spine**. Use **Automatic** orientation, five slices, three support plates, **Laser-Cut**, and 2 mm material. Keep **Preview** on and start at assembly step 0. Watch the operation status at the bottom right for **Building assembly preview…** and time until all eight parts appear.
3. Time steps 2, 4 and 8 separately. Step 2 should show C-1 and C-2, step 4 should add S-1 to the three supports, and step 8 should show all eight parts. Return to step 2 and verify only those two supports remain visible.
4. Change **Support plate count** to 1. Confirm step 2 now shows C-1 and S-1. Close the dialog and confirm the source design has no preview parts.
5. To time a stacked model, open [cat_model.sc](cat_model.sc). Use one direction, 20 requested planes in **count** mode, 3 mm material, and X/Y/Z rotations of 8°/0°/90°. Preview steps 0, 1, 2 and 12. This case has 30 parts across its 20 planes.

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
