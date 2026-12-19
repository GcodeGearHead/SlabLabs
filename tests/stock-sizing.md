# Sheet sizing checks

SlabLabs 0.6.50, SolidCraft CLI 0.67.1, millimetres. Use the packaged test folder with a 5,000 host-call limit. Run the Rust tests with `cargo test --offline --lib stock`. The maintainer passed all three desktop checks on 0.6.50.

## Desktop results

| Check | Result |
| --- | --- |
| A · Oversized part on fixed stock | Passed. The error appears at the top of the dialog. When scrolled down, a slight shift in the controls may be the only visible cue. |
| B · Automatic growth | Passed. No oversize warning appeared. |
| C · Rotation permissions | Passed. Fit succeeded when both permissions allowed rotation and failed when rotation was locked. |

Before repeating these checks, verify the installed version in Preferences → Plugins. The first attempt used an older installation that still enforced a 400 mm minimum. Installing 0.6.50 resolved it.

## Reproduce in SolidCraft

Open `tests/box_reference.sc`. Select one count-based slice, X rotation 90°, Y and Z rotations 0°, 3 mm material, no second set, and editable layout. Use individual settings and custom stock. Set the margin to 5 mm. The cut is 100 × 60 mm. Turn on both material and stock rotation unless the row says otherwise. Repeat from the original box for each check.

| Case | Expected | Observed on the host |
| --- | --- | --- |
| Fixed 80 × 80, combined DXF requested, warnings acknowledged | Reject before export | A-1 rejected with 70 × 70 usable and resize advice. No generated design or DXF in the case output |
| Automatic 80 × 80 | Grow without an oversize warning | 110 × 80, one sheet. Cut sketch X 5–105, Y 5–65 |
| Fixed 70 × 110 | Quarter turn without growth | 70 × 110, one sheet. Cut sketch X 5–65, Y 5–105 |
| Same fixed sheet, either rotation permission off | Reject | Both lock cases refused with 60 × 100 usable |
| Automatic 70 × 110 | Keep dimensions when allowed, grow width when locked | 70 × 110 allowed, 110 × 110 locked |
| Fixed 110 × 70, contour nesting | Accept exact fit | One sheet, unchanged |
| Fixed 70 × 110, two slices, contour nesting | Preserve size and use two sheets | Two sheets, unchanged |
| Request splitting directly | Reject unsupported setting | Invalid input. The dialog disables splitting |

The first four lines of each single-part cut sketch were measured independently with `sketch.inspect` on **Sheet 001 Cut**. Compare endpoints to 0.001 mm. A missing part, a margin violation or growth of either fixed dimension fails the check. Automatic sizing reports dimensions in the job result. It does not change the stored minimums.

## Competing extents and saved settings

The Rust fixture compares 150 × 20 and 80 × 120 bounding boxes on an 80 × 80 minimum sheet. Both axes matter. With 5 mm margins the locked result was 160 × 130. With rotation the result was 160 × 90. Both placements stayed within margins. The sizing rule compares both orientations of the common required envelope by sheet area. Equal areas prefer the longer edge along the width.

The isolated host saved a 70 × 110 fixed stock record and reloaded it over 80 × 80 automatic settings. The result stayed 70 × 110 and locked material rotation blocked the same job. Rust tests also covered fabrication snapshots, absent sizing in older records and migration of calibrated version 1 presets.
