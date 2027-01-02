# Manufacturing controls checkpoint

> **v1.0.1 release checkpoint:** the owner approved publication of this feature set. Earlier candidate versions and no-publish notes below describe historical checkpoints, superseded by this approval. See the [release checklist](release-evidence.md) for current validation and pending work. All physical checks remain pending.

The stock UI described below is superseded by the approved
[Custom/Fixed and size-source correction](stock-controls.md). Grain and material
limit behavior remains as recorded here. Follow the newer desktop stock steps.

Approved 2027-01-02 UTC, local unreleased 1.1.0. No push, merge or release.
Physical checks remain pending. The installed CLI now reports SolidCraft 0.80.0.

## Changes

- Material limits have specific descriptions. Split-only fields are labelled
  **Minimum split-joint feature** and **Minimum split-piece size**. Their meaning
  is joint-detail dimensions and the shorter split-child bounding-box dimension.
  Clearance explains the larger-of-two nesting gap and split-joint use.
- **Split joint** identifies the oversized-part joint. Grain is an unset/X/Y
  selector, visible only with Fixed stock, splitting enabled, a Solid timber
  category (including Timber/Solid wood aliases), and possible Finger joints
  through Automatic, Finger or a Finger seam override. Original section axes
  apply before nesting; grain does not automate stock-grain alignment.
- Horizontal/vertical/along-X/along-Y saved aliases normalize to X/Y. Unknown
  legacy grain text becomes unset. Existing missing-grain behavior still refuses
  a timber Finger joint when its required orientation cannot be established.
- Built-in and saved stock presets lock sizing to Fixed, including Preview/Run
  with an incoming Automatic value. Existing saved Automatic stock resolves to
  Fixed when selected; its stored payload is not rewritten. Load for editing
  produces Custom stock with the original setting. Custom stock offers both
  Automatic and Fixed; its width/height remain visible as starting minimums in
  Automatic and exact dimensions in Fixed. Fabrication snapshots retain their
  own custom sizing. Run also applies the stock-thickness pitch default when the
  host supplies the schema's initial pitch, matching the dialog's behavior.

## Verification

125 Rust tests passed, including three new cases covering conditional grain,
legacy aliases, saved stock and both Custom-stock choices.

Package validation and **21 focused native cases passed on installed 0.80.0**,
zero failures/skips. These include preset Fixed resolution and oversize refusal,
Custom Automatic growth to 110 × 80 mm, Custom Fixed refusal, fixed-orientation
stock, existing modes, pitch and positioning. Independent checks verified 93
top marks/native curves, 93 underside marks on two growing layers, unchanged
cuts, kerf/omission/split behavior, separate no-cut bottom DXFs, vector formats,
ZIP parity, 29.90 mm assembled height, unchanged sources and temporary cleanup.

Independent Folded checks passed on installed 0.80.0: acknowledgement gating,
colours, seam previews, eight panels, seven folds, five joining pairs/tabs,
thirteen guide steps and 100 mm DXF/SVG/PDF/EPS. CLI mode comparisons reapply
retained settings explicitly; live dialog restoration remains a desktop check.
The checker now obtains a current review revision from a disposable preview
before acknowledged Run. Export protection was not weakened.

Rebuilt ZIP SHA256:
`f7310cdf77e6c7db0960babe331cd990ee0e0ccab3a24194965360726b260e1a`.
`git diff --check` passed. No push, merge, release or desktop installation.

## Desktop checks, pending

1. Reinstall `dist/slablabs.zip` in SolidCraft 0.80.0. Review the changed package
   approval. Use disposable model/output copies and a fresh export prefix.
2. Under Manufacturing, read the hints for wall, split-joint feature, split-piece
   size and clearance. Their zero/unset meaning and split scope should be clear.
3. Choose 400 × 400 mm stock: Sheet sizing reads Fixed and is locked. Choose
   another built-in size and then saved stock: each stays Fixed. Choose Custom
   stock: both Automatic and Fixed are available. With an oversized piece,
   preset stock must split (if enabled/feasible) or refuse; it must not grow.
4. With Custom stock at 80 × 80 mm, open `box_reference.sc`, one layer, rotations
   X/Y/Z = 90/0/0°, 5 mm margin. Automatic grows to 110 × 80 mm; Fixed refuses.
   Return to valid stock before further checks.
5. Use Custom material, category Solid timber, Fixed stock, and enable splitting.
   With Split joint = Automatic or Finger, grain offers Not specified/X/Y.
   Butt/Puzzle hides it; a Finger seam override reveals it. Disable splitting,
   choose Automatic custom sizing, or change category to Plywood: it hides.
6. Save/load a timber material with Y grain and a stock profile. Confirm Y
   restores when relevant and the stock selection remains Fixed. Load stock for
   custom editing to change its sizing setting. Exit without Run to check cancel.

After digital checks, resume the pending pitch/underside desktop checks and
Folded 100 mm scale/mode round trips. Radial/Spline dry fits, CNC scrap cutting,
positioning/gluing/underside registration and Folded physical checks remain
pending throughout.
