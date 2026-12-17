# Stacked slicing — 0.6.36 test build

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
