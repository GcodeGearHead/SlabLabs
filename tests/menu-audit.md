# Menu contract and visibility audit

> **v1.0.1 release checkpoint:** the owner approved publication of this feature set. Earlier candidate versions and no-publish notes below describe historical checkpoints, superseded by this approval. See the [release checklist](release-evidence.md) for current validation and pending work. All physical checks remain pending.

Maintainer repair requested 2027-01-02 UTC, local unreleased 1.1.0.
Keep Run and Cancel/Exit separate. No push, merge or release. All physical
checks remain pending.

## Cause

The host validates the complete dialog patch atomically. SlabLabs supplied a
`choices` patch for Sheet sizing while its schema used `enum`; SolidCraft 0.80.0
requires ordered `oneOf` constants for narrowed choices. The entire patch was
therefore ignored. Dynamic stock/profile dropdowns fell back to text boxes,
internal fields leaked into the form, and computed defaults did not apply.
Earlier backend cases did not establish that the real form patch was accepted.

The failure was reproduced in the installed desktop form on the owner's open
model. That form was cancelled without Run; no design changes were kept.
Reference: [0.80.0 dialog-patch validation](https://github.com/tangency-labs/solidcraft/blob/v0.80.0/crates/craft-plugin/src/dialog.rs).

## Corrections

- Sheet sizing uses `oneOf`, with Automatic unavailable in the new Fixed branch.
  The redundant narrowing patch is removed. Legacy stock aliases remain accepted
  by the dynamic stock list; the normal menu lists Custom and Fixed.
- Laser-Cut is the explicit default; CNC remains the other dropdown choice.
  Existing legacy CNC arguments receive the matching conditional default unless
  the caller explicitly chooses a manufacturing method.
- CNC tooling has declarative method/mode visibility and stays hidden for
  Laser-Cut and Folded. Laser kerf/compensation follow the selected method.
  The repeated Manufacturing section starts were removed.
- Final-size dimensions and optional Spline/Radial support counts have matching
  declarative visibility. Folded internal state is also declaratively excluded
  from other modes. Hook-held internal values retain their data while remaining
  hidden; they are not user settings.
- Folded hides split-joint grain, section-profile repair gap and minimum wall/feature/piece settings because
  that mode does not implement those checks. Minimum clearance remains relevant
  to its sheet layout.
- Reset active slice settings now explains what resets, that Preview changes
  first, what Run does, preservation of other modes/stock, and Folded's Custom
  0.2 mm material exception. An active fabrication preset must be cleared first.

## Audited menu matrix

| Slice mode | Relevant slice controls | Excluded families |
|---|---|---|
| Stacked / Interlocked | A pitch/count/orientation; B only when enabled; dowel diameter only with dowels; positioning/height for single-direction Stacked | Radial, Spline and Folded controls/state |
| Radial | Axis, ribs, start/exclusions; horizontal count with support enabled | Standard A/B, dowels, positioning and Folded/Spline controls |
| Spline | Path, count, reference/roll; plate count with support enabled | Standard A/B, dowels, positioning and Folded/Radial controls |
| Folded panels | Seam inspection, tab defaults/selected-edge edits; optional advanced complete list; CAD edge picker only for CAD sources | Slices, dowels, ribs, splines, hollowing, insertion, split controls and unused material limits |

Laser-Cut shows laser compensation inputs and hides CNC tooling. CNC in the
section-based modes shows cutter/dogbone settings and hides laser compensation.
Internal state, legacy manufacturing flag, scope and revision fields stay hidden
in every mode. Profile-management and advanced fields remain conditional on
their corresponding actions/toggles. Stock retains the approved Custom/Fixed
and Preset size/Manual dimensions flow.

## Verification

128 Rust tests passed. The new combined menu-contract matrix covers four modes,
both methods, Custom/Fixed/legacy stock and both size sources: 48 combinations.
It checks declared keys, patch types, ordered choice contracts, hints, visibility
constraints, internal fields and method-specific tooling.

The independent Folded checker now includes a raw real-host call without a
pre-seeded review revision. It requires the actual dialog hook to supply the
current stamp and approve seven acknowledged exports. This would fail on the
previous rejected-patch package. Unacknowledged exports are still withheld.
Native results and final package identity are recorded below.

Final SolidCraft CLI 0.80.0 checks passed: package validation, 23 focused cases
(zero failures/skips), 93 top positioning curves and 93 separate underside
segments, omission/split/kerf/vector parity, assembled height and unchanged
source bytes. Independent Folded checks passed the real dialog hook, warning
gate, sketch colours, eight panels/seven folds/five joining seams, four-format
100 mm scaling and explicit retained CLI mode settings. Private output storage
was removed by both checkers. `git diff --check` passed.

Menu-audit checkpoint ZIP SHA256 (superseded by the [Radial repair](radial-edge-aligned.md)):
`6bcd5199f63f0fe57119c1e074244ef8d735ed51c4201a062a953ec2e945416b`.
Package manifest/component parity passed; tests and Rust source are excluded
from the ZIP. Existing imports/exports grants were retained. No push, merge,
release or physical trial was performed.

## Desktop confirmation

Owner-authorized installation and live inspection completed on SolidCraft 0.80.0.
Export/import grants were preserved. All four modes and both manufacturing
methods were inspected on the 200 mm CAD octahedron. Laser-Cut was the initial
default. CNC tooling appeared only in the section modes; Folded had no cutter
or dogbone inputs. Internal/legacy rows stayed hidden and the Manufacturing
heading appeared once.

Custom/Fixed, all four preset sizes and Preset size/Manual dimensions were real
dropdowns. Selecting 600 × 400 updated the disabled dimensions; Manual dimensions
disabled the preset list and enabled dimensions. Returning to Custom restored
Automatic. No manual dimension Run or saved-stock selection was performed.
Spline support counts, standard A/B and dowel controls followed their toggles.
The full Reset explanation was visible on hover; Folded reset to Custom 0.2 mm.
Clear the reset checkbox after using it before editing further slice settings.
Invalid CNC bit zero produced its expected preview warning; switching back to
Laser-Cut recovered the preview. The form was cancelled without Run, preview
geometry disappeared, and the original low_poly_heart tab was restored.

The final package was reinstalled after hiding the unused Folded repair-gap
field. The Plugins menu was refreshed to load the new manifest. Folded still
defaulted to Custom 0.2 mm, showed no Advanced repair section or internal rows,
and the final form was cancelled without Run.

Repeatable steps:

After installing the rebuilt ZIP, open SlabLabs with a known source and allow
the hook to finish. Confirm:

1. Manufacturing opens at Laser-Cut. Its dropdown also offers CNC. CNC bit and
   dogbones are absent in Laser-Cut; switching to CNC reveals them in section
   modes. There is one Manufacturing heading.
2. Stock preset is a dropdown, not a text box. Custom/Fixed and the nested size
   source controls follow [the stock test](stock-controls.md). No typing Fixed.
3. Cycle Stacked / Interlocked, Radial, Spline and Folded panels. Check the matrix
   above, including support toggles, A/B pitch/count and seam selection. Internal
   fields never appear after the accepted hook reply.
4. Hover Reset active slice settings and read the complete explanation. With a
   disposable example, edit a setting, tick reset, and check only the active
   mode resets. Folded returns to Custom 0.2 mm. Cancel/Exit without Run restores
   the original design.

Keep the remaining physical Radial/Spline fits, CNC scrap cut, positioning/gluing,
underside registration and Folded fold/glue trials pending. Resume Folded's
desktop 100 mm scale and mode-restoration checkpoints afterwards.
