# Stacked pitch, height and underside positioning

> **v1.0.1 release checkpoint:** the owner approved publication of this feature set. Earlier candidate versions and no-publish notes below describe historical checkpoints, superseded by this approval. See the [release checklist](release-evidence.md) for current validation and pending work. All physical checks remain pending.

Approved maintainer follow-up, 2027-01-02 UTC, local unreleased 1.1.0 candidate.
No push, merge or release. Folded stays at its confirmed warning/text/export
checkpoint; all physical checks remain pending.

## Behavior

- **Layer placement → Pitch** shows only **Pitch**, in mm. **Number of layers**
  shows only its quantity input, independently for A/B. Internal `spacing`/`count`
  values and saved parameter names remain compatible.
- Automatic pitch follows measured stock, independent of hidden count. Adjust by
  0.01 mm; manual pitch is retained and values below stock are refused. The host
  uses schema `multipleOf` for the step, so finer-than-0.01 mm stock rounds the
  default upward (3.175 → 3.18). Height retains the exact stock value. Legacy
  saved finer pitch rounds upward on load; this limitation is stated in the hint.
- Stacked **Assembled height** is retained layers × stock thickness, not number
  of separate islands or split pieces. The dialog gives a planned estimate with
  target/difference; Run accounts for omitted/empty planes. Glue is excluded.
  Larger pitch changes sampling span, not the thickness of glued material.
- **Positioning outlines → Mirrored underside guides** is optional and off by
  default. Project the previous retained layer's footprint onto the upper piece,
  clipping to nominal material/holes. First layer has no underside marks. Last
  layer may have underside marks even though it has no top marks.
- Mirror after nesting/rotation across the full stock width: `x = width - x`.
  `*-sheet-NNN-underside.dxf`, combined `*-underside.dxf` and zipped sheet DXFs
  contain `POSITIONING_BOTTOM` and engraving labels, without through-cut paths.
  Top files/Cut sketches exclude underside marks. Bottom SVG/PDF/EPS are separate
  review documents with grey reference contours and explicit underside captions.
- The purple **Underside positioning (mirrored)** native sketch starts hidden.
  Flip the whole sheet left/right with registration against a jig or known stock
  edges. Keep the bottom edge orientation, engrave both faces before cutting
  loose, and map only the appropriate engraving layers in CAM. No registration
  holes are added. Physical registration accuracy is unverified.

## Digital checkpoint

Initial checks used installed 0.79.0 while the owner needed to close Codex for
the update. The owner has since installed 0.80.0. No temporary host was used for
execution; the downloaded copy and downloader were removed. Latest results are
tracked in [manufacturing controls](manufacturing-controls.md).

On installed 0.79.0, 15 focused cases passed, zero failures/skips. Independent
checks found 93 top marks/native curves, identical on/off cuts, nominal guides
under kerf, omission linking, four marked split pieces, and 93 underside marks on
two growing layers. Bottom DXFs contain no cut paths and stay out of top files;
the underside toggle disables extra output. Vector formats and zipped DXF bytes
match. The 2.99 mm pitch case ignores a hidden count of one, produces ten layers,
and reports 29.90 mm assembled height. Private test storage was removed and
fixture source bytes were unchanged.

Final verification: **122 Rust tests passed**; package check and the 15 focused
native cases passed on installed **0.79.0**, with no failures/skips. Independent
Folded checks passed warning acknowledgement gating, sketch colours, seam edits,
eight-panel geometry, 100 mm DXF/SVG/PDF/EPS and mode restoration. The underside
SVG was rendered at 1100 px and visually inspected: A-1 unmarked, A-2/A-3 carry
smaller purple footprints inside grey references, with a clear flip caption and
readable IDs. Review SVG/PNG and all private test stores were removed.

Rebuilt `dist/slablabs.zip` SHA256:
`25e2260c1d639480b7da6de44c79d06b04433bbb26e7b8e8b681bec268dba0e3`.
`git diff --check` passed. No installation into the owner's plugin store, push,
merge or release was performed.

Original fixture: `stacked-positioning.sc`, three 10 mm layers. Use X rotation
180° for the growing direction (build along −Z); the same tapered source now
grows from its small end. No additional mesh asset is needed.

Latest stock-control follow-up: 127 Rust tests and 23 focused cases passed on installed 0.80.0,
plus independent Folded checks. Desktop and all physical checks remain pending.

## Repeat digital checks on SolidCraft 0.80.0

1. Reopen Codex in this workspace. Check installed CLI is 0.80.0 or later.
2. Run these focused checks, using private temporary stores as the scripts do:

   ```powershell
   cargo test --lib --quiet
   python scripts/check-stacked-positioning.py --cli "C:\Program Files\SolidCraft\solidcraft-cli.exe" --cases
   python scripts/check-folded-panels.py --cli "C:\Program Files\SolidCraft\solidcraft-cli.exe"
   ```

3. Record results here and in the Spec Kit tasks. Do not mark desktop or physical
   checks complete from CLI results.

## Desktop test, pending

1. Install the rebuilt `dist/slablabs.zip`, accepting its changed-package approval.
   Open a disposable copy of `stacked-positioning.sc`; use **Stacked / Interlocked**
   with the second direction off, Custom material, 10 mm thickness, 200 × 200 mm
   fixed stock, margin 5 mm and stock/material rotation off.
2. Choose **Layer placement (A) → Pitch**. Verify count is hidden and pitch defaults
   to 10 mm. Change stock to 9.99 mm while pitch is automatic: pitch follows.
   Change pitch by one spinner step: it moves 0.01 mm. Choose **Number of layers**:
   pitch disappears and quantity appears. Return to Pitch; quantity is hidden.
3. With the 30 mm-tall source, stock/pitch 2.99 mm gives ten layers and assembled
   height 29.90 mm, difference −0.10 mm, glue excluded. Set pitch to 3.01 mm while
   stock is 3 mm: nine layers, 27.00 mm assembled height, target 30 mm. Restore
   10 mm stock and pitch, giving three layers and 30.00 mm. A pitch below stock
   must explain the overlap and refuse Run. Revert it.
4. Enable Positioning outlines. With X/Y/Z rotations 0/0/90°, shrinking pieces
   have top marks on A-1/A-2 and none on A-3. Enable **Mirrored underside guides**
   and change X to 180°. Now top marks are absent; A-2/A-3 have underside marks,
   A-1 has none. Keep assembly step 0. Do not change the user's original model.
5. Enable editable layout and all file formats, use a fresh output prefix and
   acknowledge warnings if any. Run. Cut, Guides and the hidden purple underside
   sketch stay separate. Show only the underside sketch: it matches the mirrored
   bottom SVG. Its placement is mirrored over the whole 200 mm stock width.
6. Import `*-sheet-001-underside.dxf` into CAM for review only. Check separate
   `POSITIONING_BOTTOM`, no OUTLINE/HOLES entities and clear underside caption.
   Confirm the same sheet DXF appears in the ZIP and the combined bottom DXF;
   bottom PDF/EPS show purple dashes and grey reference contours. Top DXFs have
   no underside marks. Disable underside guides and regenerate under a new
   prefix: no extra underside files/sketch. Save/load a fabrication preset and
   check the optional flag; old presets load with it off.
7. Cancel a preview and Exit without Run; existing output remains. Verify A/B
   Pitch/Number visibility in Interlocked and mode round trips without running.

Physical underside registration, engraving, gluing and assembled-height measures
stay pending, along with Radial/Spline dry fits, CNC scrap cutting and Folded
fold/glue checks.

## Resume Folded panels next

The owner confirmed cancellation/Run, separate sketch roles and colours, seam
markers, Face A/B/Off, Cut → Fold → Automatic, all eight nonoverlapping panels,
warning visibility, readable exported text, acknowledgement gating and guide
agreement. Continue with the **100 mm scale check**, then mode round trips, in
`unfold-panels.md`. Keep physical checks pending. Do not push, merge or release.
