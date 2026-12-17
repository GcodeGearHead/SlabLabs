# Interlocking parts review

Use fresh copies of the fixtures in this directory. Keep document units in mm.
From the repository root run `cargo test --offline interlock`, then build with
`./scripts/build.ps1`. Check the ZIP and run the cases from the unpacked folder.

```powershell
$review = New-Item -ItemType Directory -Path (Join-Path $env:TEMP ([guid]::NewGuid().ToString()))
$limits = Join-Path $review.FullName 'limits.json'
'{"max_host_calls":5000}' | Set-Content -Encoding ascii $limits
solidcraft-cli plugin check dist/slablabs.zip --plugin-limits $limits
solidcraft-cli plugin test dist/slablabs --require-cases --plugin-limits $limits --out (Join-Path $review.FullName 'results')
```

| Case | Expected outcome | Failure |
| --- | --- | --- |
| `box-interlock-fit` | One perpendicular A-1/B-1 pair. Both slots enter from opposite ends and meet at the same depth. 3 mm stock + 0.5 mm fit − 0.25 mm kerf gives 3.25 mm. | Same-side entries, a missing mate or residual interference. |
| `box-interlock-oblique` | At 60° retain A-2, A-3 and B-2. Two joints, three clear insertion steps. Width is 3 × (1 + abs(cos θ)) / sin θ + 0.5 − 0.25 = 5.446152 mm. | Renumbered omissions, perpendicular width or a blocked step. |
| `box-interlock-fit-invalid` | Reject nonpositive compensated width before cutting. | Any generated joint. |
| `concave-interlock-islands` | Six A and five B sections, 42 pairs, no rejected or unchecked crossings. | Lost islands or mismatched pairs. |
| Missing wall | Place a slot flush with the outside edge of a rectangular part. Identify both parts and reject both slots. | One-sided cut or accepted joint. |
| Severed stock | Extend a 2 mm notch from halfway to across a 10 × 6 mm rectangle. The half cut stays connected and the through cut fails. | Both cuts pass or both fail. |

For desktop review open `box_reference.sc` and use the counts, rotations and
omissions in `box-interlock-oblique.json`. Compare preview with Run, then
repeat from a clean copy. Check labels, section counts, opposing entries and
widths within 0.001 mm. Cancel a preview and check the source is unchanged.
Omit all of B and confirm the warning identifies B before any slot is cut.

## Results for 0.6.37

Windows, SolidCraft CLI 0.67.0, 5,000 host calls. Package inspection passed.
The ZIP contained the manifest, plugin and icon, each identical to its unpacked
counterpart. All 20 Rust tests and 56 host cases passed with zero skips.
The comparison used 0.6.36 on the same host. The five successful reference
designs retained their exact generated body names and counts. The sixth
reference case rejected invalid fit in both builds.

| Check | Observed |
| --- | --- |
| Perpendicular and oblique boxes | 2 and 3 parts respectively. Both expected widths matched within 0.001 mm. The oblique job retained both A labels, B-2 and all four omission diagnostics. Both mates shared a root depth in the planner test. |
| Concave and parallel references | Both concave jobs retained 13 parts and 42 joints. Four coincident slices still yielded four distinct bodies. Parallel directions within 0.01° produce no slots. |
| Empty sets | 0.6.36 allowed all of A or B to be omitted. Both new cases rejected the input and named the missing set. |
| Missing wall | With 100 mm fit on the box, both builds rejected the crossing. 0.6.37 identified A-1/B-1, reported zero joints and wrote no sheet files. The flush-wall unit case also rejected both slots. |
| Severed stock | The half notch passed and the through notch failed connectivity. The overlapping-slot test rejected a shared wall. A simulated extra body after the first cut stopped A-1/B-1 before file output. |

Three preview cases ran on one disposable copy of the source with the
preview flag forced on and a failure guard at file output. The perpendicular,
oblique and missing-wall cases matched the expected labels, counts and joint
results. The oblique omissions matched Run. A separate disposable build
simulated the split by substituting a nonempty `created_bodies` response.
The source fixture hash matched after testing. No probe code is in the ZIP.

The maintainer reported desktop tests A, B and C passed on 0.6.37
(perpendicular fit, oblique fit and omitting all of B). These checks did
not separately verify interactive cancellation or live preview replacement.
