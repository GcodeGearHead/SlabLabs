# Sheet and export review

For 0.6.55 split jobs, guide order and v4 preset transfers, see [split job checks](split-planning.md). The earlier results below describe their tested builds.

Use the [reference jobs](reference-jobs.md) with a fresh source copy per run.
Use SolidCraft CLI with a 5,000-call ceiling as in the
[package checks](generate-parts.md). Compare 0.6.37 with the candidate.

1. Run box-x8, sloped-x8, concave-x8 and mesh-gap-y20. Compare the saved
   Stack Set 1 body names and generated labels. Fail on any lost or extra ID.
2. In a scratch copy of box-vector-exports.json remove the old expectations.
   Enable individual, combined and zipped DXF alongside SVG preview, PDF, EPS
   and editable sketches. Repeat with omissions 2,5-6, then on the concave
   model with 36 slices of 1 mm stock in each nesting mode.
3. Use 400 × 400 mm sheets, 5 mm margins and 1 mm spacing. Check each label
   once per format and its sheet, local position and rotation. Subtract
   420 mm per preceding combined DXF sheet. Unzip and compare each DXF
   byte-for-byte. Inspect OUTLINE and HOLES separately from GUIDE. Check
   that each editable pair shares one plane and that Cut has no guide text.
4. Measure the 100 mm box edge in each DXF, EPS and PDF using declared
   units or the page transform (72 points per inch). Fail outside 99.9–100.1 mm.
   Compare SVG screen geometry after reversing the Y axis. SVG is preview-only.
   Compare filled area minus holes to gross sheet area. Reject duplicates,
   overlaps, out-of-bounds placements and insufficient clearance.
5. Run the four stepped polygons in reference-jobs.md. Require four sheets
   in rectangular mode and at most three in contour mode. When compaction
   cannot finish, retain the last complete layout and report why.

## Cancellation and write failures

Use disposable plugin copies and a fresh export location. Cancel a review
before publication with several formats selected. Expect no files or source
changes. Inject a denied second write after a successful first write. Expect
an error identifying the completed count and outstanding filenames. A
success reply, another write after failure or a missing filename fails review.
Record any missing advisory controls separately from simulated cancellation.
Revision-bound approvals and missing-part recovery are Phase 7 checks.

## Measured output

The 0.6.38 ZIP passed package inspection. All 22 Rust tests and all 58 host
cases passed with no skips. All eight controls also passed on the packaged
component. Ordered body names, editable sketch geometry and sketch planes
matched 0.6.37 in each saved design.

Windows, SolidCraft CLI 0.67.0, millimetres. The 0.6.37 design controls
contained 20 box, 17 sloped, 17 concave and 20 small-gap mesh bodies.
The candidate retained all four ordered body-name lists.

| Job | Parts by sheet | Net area (mm²) | Gross stock (mm²) | Utilization |
| --- | --- | ---: | ---: | ---: |
| Box | 15 + 5 | 160,000 | 320,000 | 50% |
| Box omitting 2,5–6 | 15 + 2 | 136,000 | 320,000 | 42.5% |
| Concave, rectangles | 15 + 15 + 6 | 237,169.91 | 480,000 | 49.41% |
| Concave, contours | 15 + 15 + 6 | 237,169.91 | 480,000 | 49.41% |

The CLI retains sketches and logs. Disposable source copies logged serialized
output immediately before writing. Legacy byte capture used 470-byte hex
chunks in batches of 51 per run to stay under host log limits. The preview
step selected the batch during Run. Candidate byte lengths and FNV-1a 64-bit
checksums matched those reference files, including both concave nesting modes.

Independent parsing of DXF group codes, ZIP members, PDF page streams, EPS
paths and SVG coordinates gave matching label inventories, locations,
rotations and cut vertices to five decimal places. Editable text angles were
converted from radians. Cut sketches contained no text links. Guide sketches
on the same plane had one text link per part plus the utilization heading.
The two box jobs measured 100.000 mm in separate, combined and zipped DXF,
PDF and EPS. No margin, clearance, duplicate or missing-part violations were
found. SVG measurements cover preview consistency only.

The stepped-polygon unit test used four sheets with rectangles and two with
contours. The exact 1 mm clearance passed and 0.99 mm failed. This saving
applies to the synthetic polygons. The concave host job saved no sheets.

## Recovery and failure checks

The shared vector path check exposed a problem in the old cat-y20 DXF
geometry. A-4.1 had unmatched ends about 0.756 mm apart, beyond the
0.01 mm repair limit. Three A-4 profiles could not be measured. The new
cat-y20-vector case requires a fresh section of the entire slice so all five
islands keep their sorted labels even if the host returns bodies in a different
order. The original DXF case and the additional PDF case both passed.

Two disposable variants of the box job exercised the write loop. Returning
`Cancelled` at the first checkpoint stopped the job before the writer.
Returning `PermissionDenied` on write two reported one completed write and
named all seven outstanding files in order. Both expected error cases passed.
This tests the publication boundary. An interactive advisory acknowledgement
and cancellation workflow was pending at that baseline. No diagnostic instrumentation
is included in the installable ZIP.

The maintainer passed desktop checks A, B and C on 0.6.38. The first
400 mm box sheet still showed 75% utilization. A rotated 100 mm tall part
sets the row height beside 80 mm tall neighbors, leaving 20 mm of unused
height above those parts in addition to spacing. The contour pass only
commits changes that empty a sheet.

## 0.6.40 follow-up

The box-free-rectangles case reproduces the reported sheet settings.
The new layout fits A-1 through A-16 on sheet 001 and A-17 through
A-20 on sheet 002. Measured from the saved Cut sketches, all 20 rectangles
retained 100 × 80 mm dimensions, respected 5 mm margins and had at least
1 mm clearance. The Guides sketches reported 80% and 20% respectively.
The earlier 15 + 5 inventory above is historical. Regenerate guides and
fabrication files together after upgrading.


## Phase 7 export review (0.6.42)

Use a fresh export folder and reopen the same source between runs. Check actual files as well as Messages. A saved file on any blocked test fails the review.

- Mixed findings. Use cat-interlock-export-warning with both DXF and guide enabled. Inspect thin sections and rejected joints. Even the checked acknowledgement in cat-interlock-export-accepted must leave both outputs disabled. Repeat with guide only.
- Cancel and approve. Use cat-review-cancel. Check A-3.1 and A-3.2 and cancel before Run. Reopen, select the same outputs and tick **I acknowledge these warnings** under Export after review. Compare with cat-assembly-warning. Expect the guide only after approval. Confirm the estimate or review hint appears in the dialog and no code is requested.
- Stale review. Use box-insertion-tight. Review the step 2 obstacle, then change fit while retaining a tight slot. The earlier acknowledgement must expire and withhold files while warnings remain. Change the source and repeat. Clear any stale tick and acknowledge the new warnings. Never treat an approved collision warning as a verified dry fit.
- Interrupted transfer. Run the Rust phase7 tests. Simulate a denied second write after sheet 1, check sheet 2 and its part are flagged incomplete, and verify the untouched archive lists both parts. Retry with a fresh prefix. Any further write after denial, lost prior file, incomplete inventory or success message on failure fails this test.

Historical 0.6.41 results on SolidCraft CLI 0.67.0 at 5,000 host calls per case:
62 passed, none failed or skipped. All 26 Rust tests passed. Package inspection
passed. A disposable build forced preview for the cat warning, mixed cat and
tight box fixtures with a write trap. Both advisory codes matched Run and the
mixed cat was blocked. A fourth probe denied the PDF after the SVG and
returned an incomplete export error. The Rust test checks the exact file and
part inventory. No probe code is included in the ZIP. Interactive cancellation
and desktop Messages still need confirmation.

### 0.6.42 checkbox verification

SolidCraft CLI 0.67.0 passed 62 cases with no skips at 5,000 host calls.
All 26 Rust tests, formatting, the WASM check and package inspection passed.
A disposable preview build with a write trap checked the tight box, mixed
cat and advisory cat. The three-slice cat hint identified thin A-3 and
possible unsupported A-3.1 and A-3.2. The larger concave stack passed after
limiting live stack estimation to four slices. Verify checkbox rendering,
expiry and cancellation in the desktop app. The hook receives current inputs
and cannot compare full advisory lists between Preview and Run.
Desktop follow-up for 0.6.42: the maintainer passed Tests B and C for acknowledgement and expiry.
