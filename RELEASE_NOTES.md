# SlabLabs 1.0.1

### Changes since v1.0.0

- **Folded panels:** unfold planar CAD or faceted manifold meshes, including open shells and separate nets. Inspect seams visually, choose Cut/Fold/Automatic, move tabs between faces or turn them off. Separate cut, mountain, valley and tab-fold roles stay editable; numbered guides match the preview. Folded mode starts with 0.2 mm material. Nominal unfolding does not compensate thickness or simulate folding motion.
- **Stacked assembly aids:** optional dashed `POSITIONING` engraving shows the next layer's footprint. Optional mirrored underside files help align an overhanging upper layer after a registered sheet flip. Pitch defaults to material thickness, adjusts by 0.01 mm and shows assembled height excluding glue. Inactive count/pitch controls are hidden; labels fit small parts.
- **Clearer setup:** Custom/Fixed stock with Preset size/Manual dimensions, greyed inactive inputs, material/split explanations and a conditional X/Y timber-grain selector. Laser-Cut is the default; CNC and slice-mode controls appear only where relevant. Run and Exit remain separate.
- **Radial reliability:** recover edge-aligned planar CAD sections at the exact requested rib angle and axis. Invalid or curved boundaries retain a clear blocking error.
- **Documentation:** a new introduction, one consolidated How To Manual, updated roadmap and evidence-based release checklist replace the duplicate functionality guide.

### Install and verify

Install the attached **slablabs.zip** through SolidCraft's plugin installer and review its permissions. Set the host-call ceiling to at least 5,000. See the [manual](HOW_TO.md) and [release evidence](tests/release-evidence.md).

Verified on installed SolidCraft 0.80.0: **132 Rust tests and all 160 packaged native cases passed**, with zero native failures/skips. Independent geometry, scale, export, positioning and exact-plane recovery checks also passed. The latest published SolidCraft, 0.81.0, has not yet been verified here. Physical Radial/Spline dry fits, CNC scrap cutting, Folded fold/glue and positioning/underside registration remain pending. Desktop scale/mode and remaining stacked/CAM checks are listed in the release evidence. SVG remains a layout preview; Angled sections and production SVG remain planned.

---

# SlabLabs 1.0.0

### Changes since v0.6.59

- **CNC** checks the selected bit against slot widths and can add dogbones to interlocked, Radial and Spline parts. The finished geometry is shared by preview, insertion checks and export. Cutter compensation stays in CAM.
- **Spline** accepts native open fit-point and control-point splines, including paths joined to lines and arcs. Slotted slices leave stock at the path ends, and section export handles closed, weighted splines returned by SolidCraft.
- **Spline** chooses the first slice's orientation automatically by default. DXF part numbers use a separate yellow layer so the green sheet guide can be turned off.
- **Assembly preview** reports build progress, explains the wait under the step control, and does less geometry work for numbered stacked steps and Radial and Spline support slots.
- **Interlocked count mode** sets outer slices back from the edge and reserves extra room for CNC reliefs. Single-direction jobs start at 20 slices. Two-direction jobs start at five per direction.
- **The Slabs** puts the dowel and interlock controls directly below **Slice mode**. In **Stacked / Interlocked**, either option hides the other while active.

The maintainer passed the CNC, Spline and assembly preview desktop checks. The CNC scrap cut and Radial and Spline physical dry fits are pending. Folded panels (Phase 17) is on hold.

# SlabLabs 0.6.59

### Changes since v0.6.58

- **Radial and Spline** add ribs around a vertical axis and slices along an editable sketch path. Radial and planar Spline jobs start with one slotted support, with an option for more.
- **Assembly** adds numbered joint inspection, material-specific weak-connection and dowel checks, and alternative assembly ordering when the original insertion sequence is blocked.
- **Export** repairs closed paths for the angled Cat and spline fixtures. Stock width and height appear for **Fixed** sheet sizing. **Preview seam number** identifies the active pair.

### Installation

Install **slablabs.zip** in the latest SolidCraft release. [How to use SlabLabs](HOW_TO.md)

Desktop checks passed for the new assembly tools, Radial and Spline, and seam selection. Radial and Spline physical dry fits are pending.

# SlabLabs 0.6.58

### Changes since v0.6.55

- Set model size in Setup. Find slicing, interlocking and dowels in The Slabs. Advanced starts collapsed.
- Leave Laser-Cut checked. CNC is planned and produces no output.
- Choose one joint and preview the fitted pair in 3D at assembly step 0. Negative Finger and Puzzle fits trigger interference warnings.
- See Butt alignment arrows in the assembly guide with optional DXF engraving. Export a combined DXF or a ZIP of separate sheets.

### Installation

Install the attached **slablabs.zip** in SolidCraft. [How to use SlabLabs](https://github.com/GcodeGearHead/SlabLabs/blob/v0.6.58/HOW_TO.md)

### Verification

65 Rust tests passed. SolidCraft CLI 0.75.0 passed 90 of 98 cases. Angled Cat profiles and concave spline sections still have [known export issues](https://github.com/GcodeGearHead/SlabLabs/blob/v0.6.58/ROADMAP.md#export-repairs). Physical joint trials remain pending.

# SlabLabs 0.6.55

Split oversized slices across fixed sheets and follow each piece from the cutting layout to the assembled model.

### What’s new since v0.6.52

- Choose Butt, Finger or Puzzle joints, or let SlabLabs select a feasible joint for the material. Preview numbered pairs and override a selected seam.
- Nest up to ten pieces per original island. Automatic stock sizing still grows the sheet without splitting.
- Step through assembly in 3D. Each piece appears in place before the completed parent is inserted.
- Match the orange arrows in the printable guide to the optional Butt alignment marks on the DXF `ENGRAVE_GUIDES` layer. Piece and seam IDs link the guide to the sheets.
- Review split jobs before export. Changing the design or fabrication settings clears approval.

### Install and upgrade

Download **slablabs.zip** from Assets and install it through **SolidCraft → Preferences → Plugins**. Recreate fabrication presets in v4. Existing v3 material and stock records remain available.

### Validation and limitations

Desktop checks passed for joint selection, alignment marks and numbered assembly steps. All 60 Rust tests and 87 of 95 SolidCraft CLI cases passed. The eight existing failures on CLI 0.75.0 involve open paths on angled Cat sections and unsupported spline sections on concave models.

Splitting uses parallel seams. If neither span fits the usable sheet, choose larger stock or change the slice angle. Check joint fit on scrap before cutting a full job.

[How to split a part](https://github.com/GcodeGearHead/SlabLabs/blob/v0.6.55/HOW_TO.md#split-an-oversized-part) · [Calibration files](https://github.com/GcodeGearHead/SlabLabs/tree/v0.6.55/assets/calibration) · [Test results](https://github.com/GcodeGearHead/SlabLabs/blob/v0.6.55/tests/split-planning.md)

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
| [Export review](HOW_TO.md#export-review) | Critical findings block file output. A checkbox acknowledges warnings for the current revision. Changing the job can require a new review. |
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
See the [roadmap](ROADMAP.md) and [operating limits](HOW_TO.md#current-limits).
