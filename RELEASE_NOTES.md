# SlabLabs 0.6.54 (pending release)

SlabLabs can now split oversized sections across fixed sheets and carry the pieces through nesting, export and assembly.

- Preview numbered Butt, Finger and Puzzle joints, inspect alternatives and override the selected seam.
- Nest up to ten pieces per original island. Automatic stock sizing continues to grow the sheet without splitting.
- Match piece and seam IDs across DXFs and the assembly guide. Optional paired Butt arrows use the separate ENGRAVE_GUIDES layer.
- Join pieces before inserting their parent. Puzzle joints seat perpendicular to the sheet face.
- Review split jobs before exporting. Changes to the design or fabrication settings require a fresh review.

**Upgrading** — Recreate fabrication presets in v4. Existing v3 material and stock records remain supported.

**Known limitations** — SolidCraft CLI 0.75.0 still reports invalid paths in three angled Cat cases and unsupported splines in five concave cases. Check the preview and test-fit scrap before cutting. Interactive desktop and physical joint validation remain pending.

See [How To](https://github.com/GcodeGearHead/SlabLabs/blob/main/HOW_TO.md#split-an-oversized-part) and [calibration assets](https://github.com/GcodeGearHead/SlabLabs/tree/main/assets/calibration).

# SlabLabs 0.6.52

Choose **SlabLabs** or **External** under **Manufacturing → Kerf compensation**. Both use the widest projections through the stock for angled slots and apply signed fit once. SlabLabs offsets outside edges, holes and slot walls for the measured laser kerf. Disable kerf in CAM for these files. With External, set the kerf in CAM instead. Uncalibrated kerf and fit default to zero.

**Profile change** — Recreate material, stock and preset records in the separate v3 library. Previous versions cannot be imported. See the [manual](HOW_TO.md) and [verification record](tests/compensation.md). Physical fit still needs a scrap coupon.

**Fixed stock** — The warning under **Sheet edge margin** compares the estimated part size with usable stock. Run checks the final cut paths and suggests a larger sheet if needed. Switching to Automatic clears the warning.

**Install** — Download [slablabs.zip](dist/slablabs.zip) and follow the [installation guide](HOW_TO.md). Verify the compensation setting on a scrap coupon before cutting a full sheet.

## SlabLabs 0.6.51

Included in 0.6.52. With Fixed selected, check the estimate under **Sheet edge margin** before running. Run checks actual parts and reports the affected ID and a sufficient stock size. Automatic clears the estimate. [Desktop checks A–C](tests/stock-sizing.md) passed on SolidCraft 0.68.0.

## SlabLabs 0.6.50

[Tagged build](https://github.com/GcodeGearHead/SlabLabs/tree/v0.6.50) for SolidCraft. [Installation instructions](README.md#download-and-install) · [How To Manual](HOW_TO.md) · [Test evidence](tests/README.md)

## Changes since 0.6.40

| Workflow | What changed |
| --- | --- |
| [Export review](Functionality.md#export-review) | Critical findings block file output. A checkbox acknowledges warnings for the current revision. Changing the job can require a new review. |
| [Profiles](HOW_TO.md#what-do-you-want-to-save) | Select saved material, stock or a full fabrication preset in Manufacturing. Save and manage records separately from slicing. Import and export JSON through approved folders. |
| [Regeneration](HOW_TO.md#regenerate-after-a-change) | Generate as new hides the previous verified output and layout. Confirm replacement to discard the tracked pair. The dialog can show stale settings and edited output together. Large designs defer detailed checks to reduce dialog work. |
| [Sheet sizing](HOW_TO.md#choose-sheet-sizing) | Fixed rejects parts that cannot fit. Automatic checks both rotation permissions before growing either dimension. Custom dimensions can be smaller than 400 mm. |

## Upgrading and testing

Install the [0.6.50 ZIP](https://github.com/GcodeGearHead/SlabLabs/raw/v0.6.50/dist/slablabs.zip) in SolidCraft and confirm the version is **0.6.50**. Changing the ZIP on disk leaves the installed copy unchanged. Under **Preferences → Plugins**, allow at least 5,000 host calls. Review the requested folders and permissions during installation. Older stock records without a sizing mode load as Automatic.

All 40 Rust tests and 77 packaged host cases passed. SolidCraft CLI 0.67.1 validated the package with a 5,000-call ceiling. The maintainer passed the desktop checks for export review, profiles, manual regeneration and sheet sizing across the interim builds.

## Known limits

- A fixed-stock error can appear above the visible fields. Scroll to the top of the dialog if Run stops. The [stock test record](tests/stock-sizing.md) includes the observed behavior.
- Part splitting and automatic regeneration remain unavailable. Review edits before replacement, especially when sketch entity counts have stayed the same.
- Software checks do not establish physical joint fit or strength. Test on scrap before production.

---

## SlabLabs 0.6.40

Earlier interim candidate for SolidCraft. [Install the ZIP](README.md#download-and-install)
from this revision. Review the updated package when SolidCraft prompts.

### What changed

- Select a source by name, check feasible counts and omit numbered layers
  without renumbering the remaining parts.
- Inspect interlocking pairs, rejected crossings and material usage.
  Printable assembly cards and numbered previews share the assembly order.
  Check insertion paths with all file outputs disabled.
- Compare free-rectangle packing with the existing row layout. Re-export
  the entire job together because sheet numbers and rotations may change.
- Numbered axis-aligned box previews reuse the first matching profile and
  skip hidden solids. Run still creates the full job.

### Reference results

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

### Scope and limits

The maintainer passed stacked, interlocked and blocked-path desktop checks
on 0.6.39. Physical dry fits, including fixture and dowel interference,
remain unverified. Review insertion warnings before fabrication. SVG
remains preview-only. Revision-bound export approvals are future work.
See the [roadmap](ROADMAP.md) and [operating limits](Functionality.md#current-limits).
