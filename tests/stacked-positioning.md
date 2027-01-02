# Stacked positioning outlines

> **v1.0.1 release checkpoint:** the owner approved publication of this feature set. Earlier candidate versions and no-publish notes below describe historical checkpoints, superseded by this approval. See the [release checklist](release-evidence.md) for current validation and pending work. All physical checks remain pending.

Maintainer priority requested 2027-01-01 UTC. Folded testing is paused at its
[confirmed export/warning/text checkpoint](unfold-panels.md). No push, merge or
release is authorized. All physical checks stay pending.

## Scope and expected behavior

- Stacked-only **Positioning outlines**, off by default. Other modes ignore it.
- The next retained slice's nominal outer and hole outlines are projected onto
  each lower piece in the shared assembly frame, before nesting/rotation.
- Real 3 mm mark / 2 mm gap geometry goes on `POSITIONING`. Curves are sampled to
  0.01 mm chord error; kerf changes cuts, not the positioning footprint.
- Marks are clipped to nominal lower material, including source/dowel holes and
  fitted split-piece geometry. Coincident cut edges are not engraved again;
  overhanging edges cannot be engraved where the lower piece has no material.
- Omitted/empty slices are skipped. The last retained slice has no marks. An
  upper slice's separate islands are all included.
- Nesting moves/rotates marks with their lower piece. Cut geometry and stock area
  remain unchanged. Single/combined/zipped DXF, vector previews and editable
  native **Positioning** sketches keep the marks separate from through-cuts.
- The native sketch uses cyan and actual line gaps, since imported DXF line styles
  are not retained by the host. Map `POSITIONING` to engraving in CAM.
- Existing fabrication profiles load with this option off; new profiles retain
  the chosen flag. Work/mark limits fail explicitly rather than truncate output.

## Original reference

`stacked-positioning.stl` and `.sc` are original synthetic fixtures. A closed
100 × 80 × 30 mm tapered prism has a 40 × 40 mm top at x=30..70, y=20..60.
Use three 10 mm slices, count distribution, rotations 0/0/90°, zero kerf/fit,
200 × 200 mm fixed stock, 5 mm margin and no rotation. Nominal section planes are
z=5, 15, 25 mm. A-1 carries A-2's outline; A-2 carries A-3's; A-3 has none.
Omitting slice 2 gives A-1 the A-3 outline directly. Small stock exercises splits.

## Verification checkpoint

Implemented in the local unreleased 1.1.0 ZIP on `feat/phase17-folded-panels`.
Eight focused Rust checks and the full 116-test library suite passed: dash/gap
geometry including circles, clipping through holes and overhangs, coincident
edges, omissions/top slice, upper islands/holes, split clipping, limits, layer/Cut
separation and preset compatibility. Latest stable host reconfirmed as 0.79.0.

Native 0.79.0 verification: 12 focused cases (five positioning, seven regressions)
passed with zero failures/skips. The reference produced 93 positioning segments
and exactly 93 native Positioning curves. On/off cut geometry matched; kerf kept
the nominal mark lengths; omission linked A-1 directly to A-3; four split pieces
received marks. Individual/zipped DXFs matched, and SVG/PDF/EPS contained the
separate guides. Source bytes were unchanged and private test storage was removed.
The generated SVG was rendered at 1100 px and visually inspected: A-1/A-2 carry
the next piece's dashed cyan footprint, and A-3 has none. Review copies were removed.
Folded's warning/export/label/colour/seam/scale/mode checks still passed on this ZIP.

Current v1.0.1 ZIP SHA256: `1d36ea35b5dc7dabefc7f3a1cd22dd33e8b186afdb55ca350c622daf4419b0ea`.
The later [part-ID sizing fix](stacked-labels.md) passed 118 Rust tests and 13 host
cases; the independent positioning checks above still pass on that package.

Superseded by the approved [pitch/height and optional underside follow-up](stacked-pitch-underside.md):
122 Rust tests and 15 installed-host 0.79.0 cases passed at that checkpoint.
The subsequent [manufacturing follow-up](manufacturing-controls.md) passed 125
Rust tests and 21 focused cases on installed 0.80.0. Top-face behavior remains;
optional bottom marks reverse the projection and use separate mirrored files.

Repeat the focused check after building:

```powershell
python scripts/check-stacked-positioning.py --cli "C:\Program Files\SolidCraft\solidcraft-cli.exe" --cases
```

The checker uses private plugin/folder grants and temporary designs. Optional
`--review-svg PATH` retains a caller-chosen review copy; remove it after inspection.

## Desktop test, pending

1. Reinstall the rebuilt local ZIP, then open a temporary working copy of
   `stacked-positioning.sc`. Select Stacked, three 10 mm layers and the reference
   settings above. Enable **Positioning outlines** under **The Slabs**.
2. Enable editable layout and separate DXF/SVG output with a fresh prefix. Run.
3. Expect Cut, Guides and a separate cyan Positioning sketch. Verify dashed marks
   on A-1 and A-2, none on A-3. Match each footprint to the next part, not to the
   lower piece's own outline. Confirm Cut contains no positioning marks.
4. Inspect the exported DXF layer `POSITIONING` and SVG. Marks must stay aligned
   after nesting or stock rotation. Assign engraving to that layer in CAM.
5. Disable the option and compare cuts/holes/part labels. Re-enable, omit slice 2,
   and confirm A-1 now shows A-3. Repeat with split stock 60 × 90 mm and Butt seams;
   marks must stay on the material of each split child.
6. Save/reload a fabrication preset. Check the option survives and is hidden in
   Interlocked, Radial, Spline and Folded. Exit/cancel still preserves the source.

Desktop confirmation, CAM import and physical engraving/gluing trials are pending.
Radial/Spline physical dry fits and CNC scrap cutting remain pending.
