# Split jobs · SlabLabs 0.6.57

[How To](../HOW_TO.md#split-an-oversized-part) · [Reference box](box_reference.sc) · [Calibration](../assets/calibration/README.md)

## Desktop results

The 0.6.55 follow-up found a blank Butt guide, unclear seam selection and a missing fit warning. On 0.6.56 the maintainer passed A and C. The maintainer passed the [seam-selection retest](follow-assembly-steps.md#desktop-retest) on the rebuilt local 0.6.58 package. Earlier passes below apply to their original cases.

The maintainer passed Test A on 0.6.54, checking joint selection and the numbered pair. Tests B and C passed on 0.6.55 after the fixes to printed arrows and 3D assembly steps. The earlier 19.9 mm stock test also confirmed that jobs needing an eleventh piece are rejected.

## Reproduce the desktop checks

Use a copy of the box. Select Original size, one set, Count 1, X rotation 90°, Y and Z 0°, 3 mm thickness and zero fit and kerf. Use custom Fixed 80 × 80 mm stock with 5 mm margins. Enable **Split oversized parts** and **Create editable sheet layout**. Set Assembly preview step to 0 and keep file exports off initially. These steps use a 100 × 60 mm section.

### A · Preview and override

Select Butt. Check the short explanation, hidden tooth dimensions and fitted pair in the 3D preview. The two pieces should measure 50 × 60 mm each. With seam number 1, override to Finger and then Puzzle. Expect 53 × 60 and 62 × 60 mm respectively. Look for S1, S2 and the common J1. Inspect alternatives in Messages. Use **List all seams in Messages** for the complete list. Reset to Use job. If using a manual Puzzle joint, a 10 mm neck with a 9 mm head must fail.

### B · Review and guides

Enable **Engrave Butt arrows in DXF**, combined DXF and the printable guide. In Preview, inspect the pair and acknowledge warnings under Export. Run to a scratch exports folder. Expect two leaves on two sheets and two arrows made of six lines on ENGRAVE_GUIDES in the combined DXF. SEAM_IDS should identify both mates. Open the newly exported HTML. Expect one orange arrow on step 1, the opposing arrow on step 2, and both on step 3. Turn the option off and export again with a different prefix. Expect the same positions marked Guide only in HTML and no engraving strokes in DXF. The separate Cut sketches must exclude the guides. Change sheet width to 81 mm. Check that old approval clears and files are withheld until another review. Use a fresh prefix or folder to distinguish old output.

### C · Assembly and transfer

Restore 80 mm width. Choose Puzzle. Under Assembly set the preview step to 1 for S1 alone, 2 for both fitted pieces, then 3 for the assembled parent. Step 0 isolates the selected pair in 3D. The second piece should seat perpendicular to its face. Check that the guide matches sheet numbers, turns and IDs. Save a v4 fabrication preset, export it, reopen another design and load the preset. The split settings should return. Approval and design overrides should stay clear. Use [the manual](../HOW_TO.md) for transfer steps.

## Phase 11C verification

See [nesting and calibration](lay-out-sheets.md#phase-11c--split-calibration-and-review) and [assembly, print and desktop retest](follow-assembly-steps.md#phase-11c--split-assembly). The verification suite now has 63 Rust tests. The released plugin is unchanged.

## Automated results

**0.6.56** — All 64 Rust tests passed. SolidCraft CLI 0.75.0 accepted the ZIP and passed 88/96, including the new negative Puzzle fit check with both guide export and insertion checks off. The same eight baseline failures remain. A separate preview build with writes disabled showed only S1/S2 then S2/S3 on 50 × 80 stock. Each visible piece measured 6,000 mm³. With 80 × 80 stock a nominal pair measured 9,000 mm³ each. Both Butt guide exports showed one, one and two arrows in order. Only enabled engraving produced six DXF lines. Finger and Puzzle are checked for negative fit. Straight Butt stays nominal. Independent installations round-tripped v3 material (13 settings), v3 stock (7) and v4 presets (57).

All 60 Rust tests passed. SolidCraft CLI 0.75.0 accepted the 0.6.55 package and passed 87 of 95 cases, including all 13 split-related cases. The eight existing failures are listed below. A separate CLI build forced the scratch preview path with file writing disabled. SolidCraft reported one visible child, then two children, then the parent for Butt, Finger and Puzzle. The 3 mm box sections measured 9,000 mm³ per child and 18,000 mm³ for the parent. The packaged build produced both arrow marks in assembly coordinates matching all six strokes in the rotated sheet DXFs. Arrow-disabled and Puzzle guides had none.

### 0.6.54 baseline

- 57 Rust tests passed. SolidCraft CLI 0.75.0 accepted the ZIP and passed 87 of 95 cases with a 5,000-call ceiling, including all 13 split-related cases. The ten-piece limit holds for 20 mm wide stock with stock rotation locked. At 19.9 mm the same job fails. The maintainer verified this boundary on the 0.6.53 desktop build.
- In an isolated installation, Butt, Finger and Puzzle each withheld unapproved exports, wrote nine requested files after approval, then withheld them again on a width edit. Each combined DXF contained two matching seam IDs. Only the enabled Butt case included engraving marks. The ten-piece Butt run yielded 11 assembly steps.
- Separate installations imported v3 material, v3 stock and v4 preset transfers. After restart and a change of reference design, all three re-exported identically. A retired v3 preset was refused without changing the saved record.

## Known limitations

The bounded planner searches parallel strips and protects previous seams, slots and holes. Complex outlines may need more stock. An interrupted search is inconclusive. The override applies to the selected pair. The assembled model retains whole slice bodies. Cut pieces appear on sheets. Physical joint trials remain pending. Test on scrap before production.

The same eight failures appeared on 0.6.52, 0.6.53, 0.6.54 and 0.6.55 with CLI 0.75.0. The three cat-y20 variants report open or invalid cut paths. The concave contour, two hollow, X8 and Y20 cases report unsupported spline sections. No permissions were added and those cases retain their original expectations.
