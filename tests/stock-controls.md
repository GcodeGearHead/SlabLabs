# Stock selector correction

> **v1.0.1 release checkpoint:** the owner approved publication of this feature set. Earlier candidate versions and no-publish notes below describe historical checkpoints, superseded by this approval. See the [release checklist](release-evidence.md) for current validation and pending work. All physical checks remain pending.

The subsequent [menu audit](menu-audit.md) fixes the atomic dialog-patch rejection
that prevented the stock dropdowns and other computed fields from rendering.
Earlier stock cases verified backend resolution, not live form acceptance.

Approved 2027-01-02 UTC, local unreleased 1.1.0. No push, merge or release.
All physical checks remain pending.

## Accepted controls

| Stock preset | Size source | Enabled inputs | Greyed inputs |
|---|---|---|---|
| Custom | Hidden | Automatic/Fixed sizing and width/height | Fixed-size selectors hidden |
| Fixed | Preset size | Size source and built-in/saved preset list | Automatic sizing and width/height |
| Fixed | Manual dimensions | Size source and width/height | Automatic sizing and preset list |

Sheet sizing always reads Fixed in either Fixed branch. Source selection remains
enabled so users can switch back. Custom's Automatic dimensions are starting
minimums; Fixed dimensions are exact. Choosing Preset size displays its dimensions
in the greyed fields. Switching to Manual dimensions allows their replacement;
the retained inactive preset never overrides manual dimensions.

Built-in sizes remain 400 × 400, 600 × 400, 600 × 600 and 1220 × 2440 mm.
Saved stock appears in the same Preset size list. It supplies dimensions, margins,
spacing and rotation. Switching to manual does not continue resolving that saved
record. Old built-in/saved `sheet_preset` arguments remain accepted and migrate
to the new Fixed/Preset size controls in the dialog. Stock/fabrication snapshots
keep their existing resolved dimensions and sizing payloads.

New parameter IDs: `stock_size_source` and `stock_size_preset`. The existing
`sheet_preset`, `sheet_sizing`, `sheet_width_mm` and `sheet_height_mm` IDs remain.

## Verification

127 Rust tests passed, including source switching, enabled/greyed fields,
all four built-in choices, saved size resolution, legacy selectors, snapshot
round trips, Preview/Run review-revision consistency and stale/missing inactive
saved-preset IDs.

Package validation and **23 focused native cases passed on installed SolidCraft
0.80.0**, with zero failures/skips. Both new source fixtures passed alongside
legacy presets, Custom growth/refusal and existing modes. Independent positioning
checks passed: unchanged cuts, 93 top/native marks, 93 underside marks on two
growing layers, kerf/omission/split behavior, separate no-cut underside DXFs,
vector exports/ZIP parity, 29.90 mm assembled height and unchanged source files.
Independent Folded checks passed colours, seam previews, warning acknowledgement
gating, eight-panel geometry, 100 mm in four export formats and explicit retained
CLI mode settings. This does not substitute for the pending live-dialog checks.

Stock-only checkpoint ZIP SHA256 (superseded by the menu-audit package):
`b69ecc294a9539d14239250957cc3d6a435bb85920a3d77afd15d17a81ef3b8d`.
`git diff --check` passed. Private verification storage was removed. No desktop
installation, push, merge, release or physical trial was performed.

Fixtures: `stock-fixed-preset-source.json` selects 600 × 400 mm through the new
Preset size path. `stock-fixed-manual-source.json` enters 120 × 80 mm while an
inactive 1220 × 2440 mm preset remains selected; output must be exactly 120 × 80.
Existing legacy preset, preset-no-grow, Custom Automatic and Fixed fixtures
cover compatibility, growth and refusal. Use `check-stacked-positioning.py --cases`
with installed SolidCraft 0.80.0 and private temporary storage.

## Desktop confirmation

Live dropdown transitions and greyed fields passed on SolidCraft 0.80.0 during
the owner-authorized [menu audit](menu-audit.md). All four built-in sizes were
listed; 600 × 400 updated the disabled dimensions. Manual dimensions enabled
the numeric fields and disabled the list. Custom restored Automatic. The form
was cancelled without Run. Manual numeric Run and saved-stock selection remain
pending; the steps below retain those checks for resumption.

1. Reinstall `dist/slablabs.zip` in SolidCraft 0.80.0 and review changed-package
   approval. Open a disposable copy of `box_reference.sc`.
2. Under Manufacturing, **Stock preset** must offer Custom and Fixed. Select
   Custom: Sheet sizing offers Automatic/Fixed, width/height are editable and
   the fixed-size selectors are hidden.
3. Select Fixed: Sheet sizing reads Fixed with Automatic unavailable. Size source
   offers Preset size/Manual dimensions. Choose Preset size: the list contains
   all four built-in sizes and any saved stock. Select 600 × 400 mm; width/height
   display 600/400 and are greyed out.
4. Choose Manual dimensions: the preset list stays visible but greyed out;
   width/height become editable. Enter 120 × 80 mm. With one layer, rotations
   X/Y/Z = 90/0/0°, 5 mm margin, Run should retain 120 × 80 mm despite the inactive
   preset. Use a fresh private output prefix if exports are enabled.
5. Switch back to Preset size: the list becomes enabled, dimensions become grey
   and match the selected preset. Choose a saved stock size and confirm its
   dimensions and other saved stock settings. Return to Custom and confirm both
   sizing options are available again. Exit without Run to check cancellation.

Continue the existing pitch/underside and Folded 100 mm scale/mode desktop
checks afterwards. Radial/Spline dry fits, CNC scrap cutting, positioning/gluing,
underside registration and Folded fold/glue checks stay pending throughout.
