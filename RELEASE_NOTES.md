# SlabLabs 0.6.40

Interim release candidate for SolidCraft. [Install the ZIP](README.md#download-and-install)
from this revision. Review the updated package when SolidCraft prompts.

## What changed

- Select a source by name, check feasible counts and omit numbered layers
  without renumbering the remaining parts.
- Inspect interlocking pairs, rejected crossings and material usage.
  Printable assembly cards and numbered previews share the assembly order.
  Check insertion paths with all file outputs disabled.
- Compare free-rectangle packing with the existing row layout. Re-export
  the entire job together because sheet numbers and rotations may change.
- Numbered axis-aligned box previews reuse the first matching profile and
  skip hidden solids. Run still creates the full job.

## Reference results

Package inspection, Rust formatting and WebAssembly compilation passed.
All 24 Rust tests and 61 host cases passed with no skips. The packaged ZIP
has SHA-256 `b36b6555776f449ccc64dc1485774bac9f605e7362cfa0457ae3e887b2ee07b3`.

On the 100 × 80 mm box layers with 400 × 400 mm stock, 5 mm margins
and 1 mm clearance, sheet one gained a part. The 20-part job now packs
16 + 4 instead of 15 + 5. First-sheet utilization rose from 75% to 80%.
Total usage remains two sheets at 50% overall. The four-part pattern
leaves small central openings and more continuous offcut space.

Median elapsed milliseconds for three runs per case, Windows, SolidCraft
CLI 0.67.0. Disposable builds forced preview with the guide option on.
The installed component contains no benchmark override.

| Box preview | 0.6.39 | 0.6.40 |
| --- | ---: | ---: |
| Four planned, omit 2, step 1 | 435 | 401 |
| Twenty layers, step 1 | 820 | 592 |
| Twenty layers, step 10 | 1,178 | 940 |
| Twenty layers, step 20 | 1,558 | 1,117 |

These are host timings. Desktop redraw and dialog latency can vary.
Use [the assembly review](tests/follow-assembly-steps.md) to repeat the
desktop checks. For nesting, run [the box case](tests/box-free-rectangles.json)
and verify sheet 001 ends at A-16.

## Scope and limits

The maintainer passed stacked, interlocked and blocked-path desktop checks
on 0.6.39. Physical dry fits, including fixture and dowel interference,
remain unverified. Review insertion warnings before fabrication. SVG
remains preview-only. Revision-bound export approvals are future work.
See the [roadmap](ROADMAP.md) and [operating limits](Functionality.md#current-limits).
