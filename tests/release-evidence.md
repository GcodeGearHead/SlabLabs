# SlabLabs v1.0.1 release checklist

This is the current release and resume record. Historical candidate versions,
hashes and no-publish notes in individual test records describe earlier checkpoints.
The owner approved documentation consolidation, push, PR merge and publication of
v1.0.1. This release does not close the six-mode parity programme or physical trials.

## Package and host

- Version: **1.0.1**, matching Cargo, manifest and ZIP.
- Baseline: v1.0.0, commit `f6841db`.
- Verified host: **SolidCraft CLI 0.80.0**, Windows desktop evidence as linked below.
- Latest published host at release preparation: **0.81.0**, not installed or tested here.
- ZIP SHA256: `1d36ea35b5dc7dabefc7f3a1cd22dd33e8b186afdb55ca350c622daf4419b0ea` (714,983 bytes).

## Digital release checks

- [x] New README introduction; user instructions consolidated into `HOW_TO.md`;
  duplicate functionality document removed and references redirected.
- [x] Roadmap and local Spec Kit tasks reconciled with recorded evidence.
  Requirements-review approvals retain their existing meaning; physical delivery
  tasks remain open.
- [x] Workshop correction: `solidcraft-workshop.json` on main declares `1.0.1`,
  matching `plugin.json`, the published tag and the ZIP manifest. Check this
  separately on every release before refreshing Workshop. The stale `0.6.58`
  catalog version prevented listing; the published ZIP was already correct.
- [x] 132 Rust tests passed after the version bump.
- [x] Formatting, wasm target check and final package/source parity. The compiled component is newer than all Rust sources; manifest/component bytes match staging, and no source/tests are included in the ZIP.
- [x] Full packaged native regression suite on installed 0.80.0: **160 passed,
  zero failed, zero skipped**, using the final v1.0.1 ZIP in disposable storage.
- [x] Independent Folded geometry/export/review checks: 31 focused native cases passed, zero failed/skipped. Host accepted the dialog hook; review gating, colours, eight-panel geometry, 13-step guide, four-format 100 mm scale and explicit CLI settings round trip passed.
- [x] Independent top/underside positioning and part-label checks: 23 focused native cases passed, zero failed/skipped; 93 top/native and 93 underside segments, unchanged cuts, kerf/omission/split handling and separate no-cut underside files passed. Synthetic 30-part labels ranged from 0.75 to 3.2 mm and stayed within their pieces.
- [x] Independent exact-plane Radial recovery checks: 14 focused native cases passed, zero failed/skipped; cardinal normals and ±1.5 mm skins, six closed parts, unacknowledged clean exports, ordinary 1° path and unchanged source passed.
- [x] Final diff whitespace review. All 57 Markdown files were checked for missing local link targets and obsolete functionality-document references; none found.
- [x] Native verification storage removed; only the installable ZIP is committed from dist. Unrelated owner model files are excluded.

Commands (from the repository root):

```powershell
cargo fmt --all -- --check
cargo test --lib --quiet
cargo check --target wasm32-unknown-unknown --quiet
powershell -ExecutionPolicy Bypass -File scripts/build.ps1
python scripts/check-folded-panels.py --cli "C:\Program Files\SolidCraft\solidcraft-cli.exe" --cases
python scripts/check-stacked-positioning.py --cli "C:\Program Files\SolidCraft\solidcraft-cli.exe" --cases
python scripts/check-part-labels.py --cli "C:\Program Files\SolidCraft\solidcraft-cli.exe"
python scripts/check-radial-sections.py --cli "C:\Program Files\SolidCraft\solidcraft-cli.exe"
git diff --check
```

Checkers use temporary plugin stores, grants, designs and exports. The full-suite
run also uses disposable storage. No release check operates on the owner's open
design or installs a replacement into the desktop plugin store.

## Recorded desktop checks passed

- [x] [Folded 200 mm octahedron](unfold-panels.md): eight panels without overlap,
  cancellation and Run, separate cut/fold sketches, green mountain/orange tab
  colours, visual seam markers, Face A/B/Off tabs, Cut/Fold/Automatic, visible
  nominal warning, readable export text, no files before acknowledgement, all
  requested documents after it, and guide matching Preview.
- [x] [Menu audit](menu-audit.md): four modes, both methods, Laser-Cut default,
  dropdowns, hidden internal state and relevant-only controls; separate Run/Exit.
- [x] [Stock selector](stock-controls.md): Custom/Fixed, all four built-in sizes,
  600 × 400 selection, Preset size/Manual dimensions and greyed inactive inputs.
- [x] [Radial repair](radial-edge-aligned.md): 500 mm dodecahedron, four ribs and
  two supports at 0°, then 0° → 1° → 0°, cancelled without Run. Source and
  undo/redo state retained.

## Resume here — not yet performed

- [ ] Verify on SolidCraft 0.81.0 after the owner updates the installed host.
- [ ] Folded desktop 100 mm four-format scale, profile and mode restoration.
  Digital scale checks do not substitute for the live dialog comparison.
- [ ] Stacked small-island label retest, pitch/assembled-height comparison,
  positioning guide desktop/CAM import and mirrored underside flip review.
- [ ] Material-limit hints and conditional grain selector desktop follow-up;
  manual fixed-size numeric Run and saved-stock selection.
- [ ] Physical stacked/interlocked dry fits, joint measurements and strength.
- [ ] Physical Radial and Spline dry fits.
- [ ] CNC scrap cut and measured cutter/slot fit.
- [ ] Folded octahedron physical fold/glue/closure trial.
- [ ] Positioning engraving/gluing and underside sheet-registration trial.

Physical checks remain pending. Do not mark the corresponding Spec Kit tasks
T027, T080, T088, T097, T137, T147 or T153 complete from digital results alone.
Angled sections, production SVG and the full six-mode parity/usability/performance
acceptance programme remain planned.
