# Proportional part IDs

> **v1.0.1 release checkpoint:** the owner approved publication of this feature set. Earlier candidate versions and no-publish notes below describe historical checkpoints, superseded by this approval. See the [release checklist](release-evidence.md) for current validation and pending work. All physical checks remain pending.

Owner reported oversized IDs on the open `low_poly_heart_keychain` job on
2027-01-01 UTC. The shared label search grew text from a 5 mm minimum up to 20 mm
to fill the available space. Small unlabelled islands also fell back to 5 mm
external IDs. This follow-up changes annotations, not slicing controls.

## Current behavior

Stacked, Interlocked, Radial and Spline part IDs target 8% of the shorter part
dimension, limited to 0.75–5 mm. The search only shrinks from that target, retaining
the existing clearance checks around contours and holes. Parts too narrow for an
internal ID use the existing reserved exterior-label space at the smaller minimum.
Split-child IDs follow the same target. Folded uses its separate panel label sizing.

## Verification

- Six focused label tests and the full 118-test Rust suite passed. Coverage includes
  proportional sizes, a 5 × 13 mm island with a long ID, tiny fallback cases, concave
  outlines, holes and Folded's separate label checks.
- Original `stacked-labels-small-islands.stl/.sc/.json` is a tapered, forked prism:
  100 × 40 × 60 mm, 20 layers of 3 mm stock, 30 resulting pieces. Native labels
  measured 0.75–3.2 mm, all with their text boxes inside the corresponding cuts.
- Read the owner's live job and source mesh without changing the open design.
  The source has 68 vertices/132 triangles in component-local mm. Its component
  placement was applied; a disposable mesh copy was uniformly normalised to
  100 mm, then sliced into 20 layers of 3 mm stock. All 23 labels fitted inside
  their parts, with heights 0.75–3.1704 mm. This is a source-copy check, not a
  saved/replaced version of the owner's unsaved document.
- 13 focused 0.79.0 cases passed: positioning, the new label fixture and existing
  construction/export regressions. Independent positioning checks still produced
  93 marks with identical on/off cuts, nominal kerf behavior, omissions and split
  clipping. Folded warning, text, colours, seams, exports, scale and mode checks passed.
- Rendered the user's verification SVG at 1400 px and inspected label proportions:
  IDs no longer fill the pieces or spill across adjacent islands. The temporary
  user mesh and review copies were removed; the user model was not added to tests.
- Part-ID fix checkpoint ZIP (later superseded by stacked-pitch-underside.md), SHA256:
  `e8c82c6a813c434064edb2c0766b3e113d51649c256270f61f207634fa7bec34`.

Repeat the generic checks after building:

```powershell
cargo test --lib label --quiet
python scripts/check-part-labels.py --cli "C:\Program Files\SolidCraft\solidcraft-cli.exe"
python scripts/check-stacked-positioning.py --cli "C:\Program Files\SolidCraft\solidcraft-cli.exe" --cases
```

The label checker optionally accepts a temporary `model.mesh` JSON through
`--mesh PATH`, already placed in world mm; it normalises that verification copy
to 100 mm. `--review-svg PATH` retains a caller-chosen review copy. Remove supplied
temporary mesh/review copies after inspection. Private host storage is auto-removed.

## Desktop retest, pending

Reinstall the ZIP and reopen SlabLabs on a working copy of the keychain. Keep the
same slice/material/size settings. Use Generate as new and Run; inspect the new
Guides sketch and exports, including A-1 and the A-18/A-19/A-20 island IDs. Compare
against the previous output: names should be modest, within each part or their
reserved label area. Do not mark the desktop result passed until owner confirmation.

Folded testing remains paused at its confirmed checkpoint. Positioning desktop
checks, remaining Folded scale/mode checks and all physical trials remain pending.
No push, merge or release is authorized.
