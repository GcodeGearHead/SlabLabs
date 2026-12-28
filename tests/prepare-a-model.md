# Stacked slicing — 0.6.36 test build

For 0.6.54 split jobs, guide order and v4 preset transfers, see [split job checks](split-planning.md). The earlier results below describe their tested builds.

Phase 3, T009–T014. SolidCraft CLI 0.66.0 on Windows, 5,000 host calls. The focused
Rust tests (`cargo test stacked_tests`) passed 3/3. All 19 Rust tests passed. The ZIP
passed package inspection and all 53 host cases passed with no skips. Follow the
[baseline protocol](baseline.md) using the current source and a fresh output directory.

## Preparation and source preservation

Open a copy of [two-body.sc](two-body.sc). The two solid.box source features are
Control at (−60,0,0), size 20 × 20 × 10 mm, and Target at (0,0,0), size 100 × 80 × 60 mm.
Source SHA-256 is `ab09b39b067e945035758afa4c00b0061820b9fcc8e786d0e63f46ef661695bc`.

| Input | Expected and observed |
|---|---|
| [Named target](prepare-a-model.json) | Per-axis 60 × 70 × 24 mm around the same centre. Control retained its original bounds. At 3 mm thickness, 12 requested planes clamped to 8. Omitting 2 and 5–6 left 001, 003, 004, 007 and 008. |
| [No body name](prepare-ambiguous-body.json) | Ambiguity reported before editing. Duplicate-name and missing-name paths also passed unit checks. |
| [Invalid omission](prepare-invalid-omission.json) | Omitting 9 rejected against the feasible range 1–8. |
| [Empty stack](prepare-empty-stack.json) and [thick stock](prepare-thick-stock.json) | All four omissions and a 61 mm layer in 60 mm depth each returned a corrective error. |
| [Uniform scale](box-size-uniform.json) | Longest edge 80 mm yielded 80 × 64 × 48 mm. The existing hollow box also passed. |
| [Compensated dowels](generate-parts.json) | A-1, A-3, A-4 and A-6 only. Disabled B omission 99 ignored. Two holes, cut diameter 3 + 0.5 − 0.25 = 3.25 mm. |

Both original feature definitions matched the named target result. The committed model
contains a new scale operation, so the resulting Target measures (20,5,18) to
(80,75,42) mm. Control still measures (−60,0,0) to (−40,20,10) mm. The input file was
unchanged. Reference counts for box, slope, concave and gap mesh remained 20, 17, 17, 20.

## Cancellation and preview

Separate disposable builds used the [Phase 2 fault injection method](tolerances.md)
with the named target settings and combined export requested. The forced preview returned
five correctly numbered slices and zero B slices. Injected cancellation before publication
returned cancelled. Neither reached the file-write sentinel. The fixture hash matched.
The packaged plugin contains no fault injection.

## Maintainer desktop results — 0.6.36

| Test | Result | Scope |
|---|---|---|
| A | Passed | Two-body selection, Target resizing and omissions produced the expected five slices with Control unaffected. |
| B | Passed | After changing dimensions in preview and cancelling, the source remained intact with no committed slices or exports. |
| C | Passed | Stacked slicing on Low_Poly_Cat.sc passed the maintainer's usual workflow. |

Physical hole fit remains unverified.

## Phase 8 profile review

Use two isolated plugin folders A and B, separate per-user settings and disposable
imports and exports. Start with a box in A. Confirm the default library is empty.
Change temporary thickness and cancel. Reopen and verify no saved record.
For each kind use Save with a new name, then restart in another project and
compare all payload fields. Use 6 mm plywood, 0.15 mm kerf, -0.1 mm fit,
2 mm minimum clearance and rotation off. Use 600 by 400 stock with 5 mm
margins and 1 mm clearance. Apply material alone and check unchanged stock,
then stock alone and check unchanged material. Expect 2 mm effective spacing
and no rotation when both apply. Save a preset with two sets and contour nesting.
Change source and file prefix. Applying it must leave both untouched.

Duplicate and edit the copy. Cancel deletion, confirm deletion and verify only
the copy disappears. Saving from a built-in must leave its original selectable.
Export each kind and move only the JSON to B's imports folder. Import and
compare payloads after restart. Check cancel, rename and confirmed replacement
on name collisions. Reject damaged JSON, an unknown version, injected approval,
invalid sheet margins and infeasible fit. Deny the read and write grants in
turn. After every failure compare the entire library against its prior state.
Any changed unrelated value, silent overwrite or missing field fails review.

### 0.6.43 verification

SolidCraft CLI 0.67.0 passed 66 cases with no skips at 5,000 host calls.
All 30 Rust tests, formatting, WASM check and package inspection passed.
ZIP SHA-256 5438fee52cbc022960eafad437edddf76add733dd03c1fe3fe874971b6902d45.

For SC-06 use a separate --plugins-dir and SOLIDCRAFT_SETTINGS_DIR per
installation. Approve only the disposable imports and exports folders.
Invoke plugin.run with a new CLI process per step. Save on box_reference.sc,
then List on cat_model.sc. Export on A and Import on B. Compare the full
payload with List and inspect Load for editing. On B apply each to a fresh box.

| Applied in B | Thickness | Sheet | Clearance | Rotation | Loaded fields |
|---|---:|---|---:|---|---:|
| Stock only | 3 mm | 600 x 400 | 1 mm | allowed | 6 |
| Material only | 6 mm | 400 x 400 | 2 mm | off | 13 |
| Preset | 6 mm | 600 x 400 | 2 mm | off | 46 |

All three payloads matched after restart and transfer. Preset planned two
A slices and one B slice. Copying 6 mm then replacing with 9 mm worked.
Rename, duplicate, confirmed deletion and refusal without confirmation passed.
Malformed input, unknown version, approval injection, infeasible fit and
collision cancellation preserved the library. A third isolated installation
denied both folder operations and preserved its saved record. A calibrated v1
combined fixture reproduced the original v2 payload including -0.1 mm fit.
This was a synthetic migration check. Physical calibration and interactive
desktop dialog review were not part of this CLI run.

### 0.6.44 Manufacturing and Undo

The 0.6.43 action Save is now labelled Save profile only. In an isolated
0.6.43 CLI session, slicing a box, saving a material, undoing the model
change and repeating Save stopped at the duplicate name check.

For 0.6.44 open box_reference.sc. Under Manufacturing choose Save profile
and slice, material, a new name, 6 mm and Finger. Set direction A to count
3, disable the editable layout and file outputs, then Run. Undo once and
repeat with identical values. SolidCraft CLI 0.67.0 generated three slices
both times, restored one source body at Undo and kept one Finger record.
Switching to Puzzle under the same name without replacement confirmation
was refused. Check desktop grouping, labels and dropdown rendering separately.


### 0.6.45 saved selectors

Use isolated SolidCraft settings. Save two 6 mm materials with different
names, categories and wall limits. Set one to Birch with no wall limit and
the other to Wood with a 6 mm limit. Reopen Manufacturing and choose each
material from the list. Verify its name stays selected and the first reports
minimum wall not set. A category must never create a second named record.

Save 600 by 400 mm stock with an 8 mm margin. Choose this stock and the first
material together, then separately. Save their combination as a fabrication
preset. Rename each source through Profile management. Verify unchanged
record IDs and payloads, and check that the combined preset still slices with
the original values. A stale selection must fail before generating geometry.

SolidCraft CLI 0.67.1 passed the isolated selection, rename and preset tests.
The combined case used 6 mm material, 600 by 400 mm stock, 8 mm margins,
2 mm effective clearance and no rotation. Stock alone kept 3 mm thickness.
Material alone kept 400 by 400 mm stock. All three dropdowns rejected
unknown IDs. Desktop rendering and changes within one open dialog still
need visual confirmation.


## Phase 9 regeneration review

Use a disposable box_reference.sc. Generate three slices and editable sheets.
Record the source size, component IDs and sheet sketches. Scale the source
by 1.1 twice before the next Run. Expect stale status on review, no additional
components or files until Run, then a 121 x 96.8 x 72.6 mm model within 0.001 mm.
Check the latest revision. No second update should follow the plugin edit.

- Change settings in one dialog. Preview, then cancel. Confirm no committed
  changes. Reopen, regenerate as new and compare both component pairs.
- Edit the existing sheet and inspect the conflict state. Cancel first.
  Replace only with a verified target and explicit confirmation. Unknown
  membership or a deleted source must block replacement.
- Force a failure after starting replacement. Check the last good layout,
  source and unrelated geometry remain. Undo a successful replacement and
  check design storage follows the restored components.
- Request automatic regeneration on a disposable manifest. Accept only a
  proven edit-capable change event. A read-only listener requires manual mode.

### Phase 9 results on 0.6.46

The maintainer passed 0.6.45 desktop profile tests A, B and C. The new
[How To Manual](../HOW_TO.md) documents saving and conditional fields.

SolidCraft CLI 0.67.1 on Windows, isolated plugin and settings folders,
5,000 host calls. The package passed inspection, 71 host cases with no
skips, 34 Rust tests, formatting and the WASM check. ZIP SHA-256
d7cfa1b7a2d5d5f1732823e9200242624ceb1a38183af0c67df9562bce775886.

| Scenario | Expected | Observed |
|---|---|---|
| Two source scales before manual Run | No autonomous regeneration. Use 1.21 times original size | 121 x 96.8 x 72.6 mm within 0.001 mm. One replacement, no recursive output. Unchanged next Run reported current |
| Generate as new | Preserve old pair | Output (2) and DXF (2) had distinct IDs and sketch names. Two pairs remained |
| Add one line to Sheet 001 Cut | Identify edit, preserve on Cancel and new output | 13 curves retained. Cancel left revision unchanged. Generate as new reported edited output |
| Confirm replace and Undo | Restore edited sheet and ownership | Restored 13 curves and IDs 8 and 10. Replacement after reopening the design succeeded |
| Missing body, renamed component, absent or expired confirmation | Refuse replacement | Each refused. Missing source named Box Reference |
| Fail after starting replacement | Roll back all design edits | In one live headless session, omit 1-3 of three layers. The failure left component.list, document.inspect including sketch counts, and storage.get identical |
| Scale and hollow | Keep the 100 x 80 x 60 mm source | 80 x 64 x 48 mm working model. Hollow copy 56,832 cubic mm and source unchanged at 480,000 cubic mm |
| Automatic event capability | Require an authorized edit transaction | Disposable design.changed listener targeting stack refused by plugin check. Only read entries accepted. Automatic refresh, coalescing and recursion tests remain open |

### Desktop follow-up through 0.6.49

The maintainer passed Generate as new, confirmed replacement and Undo, then passed the manual edit and cancellation retest after the combined warnings change. The 0.6.48 host check also verified that the previous component pair was hidden and Undo restored visibility. On a large design, live edit detection may be deferred. Review the output before confirming replacement.

Additional desktop checks include untracked output, temporary preview and expired confirmation handling. Sketch summaries cannot
identify every same-count geometry edit. Replacement always requires consent.
