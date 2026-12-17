# Phase 2 validation — unreleased

Tested against the [Phase 1 baseline](baseline.md) on SolidCraft CLI 0.66.0 with the
same Rust toolchain and 5,000-call manifest. Build in an isolated copy using the baseline
commands. Start with `cargo test --quiet phase_two_tests`. The two additional host cases
are [zero gap](box-no-gap-repair.json) and [stale review](box-stale-review.json).

## Results

Five focused Rust tests and all 16 Rust tests passed. The clean component package
passed plugin check. All 47 host cases passed with no skips, including the original 45.
Temporary test ZIP SHA-256 was
`e8692c7a7b57c2d15aec46d19843159a03278b45828f2b77503b19176d4f5b53`.
The checked-in release has not been replaced.

| Case | Expected and observed |
|---|---|
| Revision | Changing body, document revision, scale, angle, second set or regeneration setting changes identity. Approval alone does not. A stale token produces invalid input. |
| Units | Unknown units rejected. Metric and degree fields reject null and malformed numbers. Negative angles and signed fit remain valid. |
| Linear and angular boundaries | 0.001 mm and 0.01° included. 0.001001 mm and 0.0101° outside. |
| Extreme scale | At 10⁹ mm a local difference of 0.0009 mm passes. At 10¹⁵ mm the precision check fails. A 10¹⁰ mm extent with 0.1 mm spacing is refused before allocation. |
| Endpoint candidates | Unique pairs at 0.0099 and 0.01 mm accepted, 0.0101 rejected. Competing partners rejected. 0.1 mm requires an increased limit. A clean two-slice box succeeds with the limit at zero. |
| Fit signs | 3 mm nominal and 0.05 mm kerf give 3.05 mm with +0.1 allowance and 2.85 mm with −0.1. Dowel and angle-adjusted slot widths both add allowance then subtract kerf once. |
| Cleanup | Missing or malformed preview state fails closed. Simulated cancellation returned Cancelled. At 4,984 counted calls the local guard refused further work. The host can impose tighter limits. |

Reference body ordinals matched Phase 1. Box X8 produced 20 (1383 ms), slope X8 17
(1340 ms), concave X8 17 (2066 ms) and mesh gap Y20 20 (1096 ms). Single observations
do not establish a performance improvement. Host logs include repairs of 0.002589,
0.002096 and 0.001384 mm on one profile.

Applying the nominal 0.001 mm threshold to triangle reconstruction lost B-4 in
cat-y20-set2. Retaining the stricter 0.00001 mm mesh threshold recovered the cut.
The host computes dialog defaults before applying explicit case parameters. Binding
only an active review after automatic spacing updates restored cat-interlock-export-accepted.

## Isolation and outstanding checks

In a disposable instrumented build, use box_reference.sc, two slices and combined
export requested. Substitute preview=true for one case and inject cancellation at the
pre-publication source visibility checkpoint for the other. Replace the write call with
a failure sentinel. The preview returned [2,0] and cancellation returned the expected
error. Neither case reached the sentinel. This probe was separate from the 47 cases.

Desktop follow-up on a disposable design with existing output: change settings during
preview, cancel, then interrupt generation. Compare source, previous output and export
directory against the pre-run snapshot. Check that revising the source clears approval.
Test a denied write after one successful file and inspect the outstanding file list.
Desktop rollback and partial-write recovery have not been independently observed.

Physical coupons remain pending. Record material, measured thickness, kerf, machine,
allowance and measured hole and slot widths for the three allowance signs. Compare
actual fit and the 100 mm uncompensated reference before freezing defaults. The
0.01 mm repair threshold remains provisional.
