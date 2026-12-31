# Phase 13 alternative assembly order

## Desktop test

Install the rebuilt `dist/slablabs.zip` and approve the updated package. Use disposable copies of both designs. Open SlabLabs, restore defaults, leave **Preview** and **Laser-Cut** on, and turn off **Create editable sheet layout** and sheet file exports.

1. Open [assembly-reorder.sc](assembly-reorder.sc) and select **Reorder fixture**. Leave **Final model size** at **Original** and use **Automatic** sheet sizing. Enable **Interlock with a second slice direction**. Use **spacing** with **11 mm** for A and **8.33333333333333 mm** for B, and omit **1,4** in both sets. Set X/Y/Z rotations to **0/0/90°** for A and **−90/0/0°** for B. Use custom **3 mm** material, **0 mm** laser kerf and **0 mm** joint fit tolerance.
2. Expand **Assembly**. Enable **Check insertion paths** and **Printable assembly guide**. Start with **Find another assembly order** clear. The original order is **A-2 → A-3 → B-2.1 → B-2.2 → B-3**, with B-2.2 blocked by B-2.1 at step 4. In a separate Run with warning acknowledgement, the initial guide should identify the blocked step as review only. Use a fresh file prefix for each Run.
3. On a fresh copy, repeat those settings and turn on **Find another assembly order**. Set **Assembly preview step** from **1** to **5**. The order should be **A-2 → A-3 → B-2.2 → B-2.1 → B-3**. Click **Run**, open `<prefix>-assembly.html` from the plugin's exports, and compare the five steps, part labels, mate labels and sheet numbers with the preview. All five steps should be clear.
4. Open [box_reference.sc](box_reference.sc) for the blocked case. Use **Original** size, both sets in **count** mode at **1** with no omissions, rotations A **0/0/90°** and B **90/0/0°**, **3 mm** material, **0.25 mm** laser kerf and **−0.20 mm** joint fit tolerance. Enable **Find another assembly order** and **Check insertion paths**. With exports off, Run and verify **A-1 → B-1** remains, with B-1 blocked by A-1. The result should report that no clear straight-insertion order was found with one set placed first.
5. On another copy of `assembly-reorder.sc`, repeat steps 1 and 3 with **Final model size → Uniform**, **Longest dimension** at **82 mm**, **Fixed** custom stock **70 × 85 mm** and a **5 mm** margin. Turn off material and stock rotation. Enable **Split oversized parts**, choose **Vertical** and **Butt**, and leave **Override selected seam** at **Use job**. Preview steps **5, 6 and 7**. They should show **B-3-S1 → B-3-S2 → B-3** after the four reordered whole parts. Review the split advisory, acknowledge it at the final settings, and Run with the printable guide enabled and a fresh prefix.

## Acceptance checks

- Start with a blocked order and an independently known clear order. Request another order, then compare the numbered preview with the HTML guide. Every step must be clear and the same part IDs, mates and sheet references must appear. Repeat with a split parent and check that all leaves are seated before parent insertion.
- For an impossible case, use [box_reference.sc](box_reference.sc) at original size, A and B in count mode with one part each, A rotation 0/0/90°, B rotation 90/0/0°, 3 mm stock, 0.25 mm laser kerf and −0.20 mm joint fit tolerance. Enable insertion checks. The baseline flags B-1 against A-1. Request another order and verify that the original sequence is retained with a reason.
- Run `cargo test --quiet assembly::insertion_tests::alternate_prefix_replays_insertion_and_split_dependencies` for the one-unit search budget and replay checks. Budget termination keeps the original order. A fully budgeted candidate passes at zero split fit and fails replay with an interfering split seam.

The search tries each choice of fixture set. It places that set first, then checks the other set along the existing straight slot approaches. The fixture is an original joined solid created from two offset rectangular blocks and a bridge. Both slice sets retain stations 2 and 3.

## Verification record

The rebuilt local 0.6.58 package passed checks on SolidCraft CLI 0.75.0 and 0.77.0. All 69 Rust tests and all nine focused host cases on each CLI passed. The maintainer reported that the Phase 13 desktop checks passed with the rebuilt package.

| Check | Observed on both CLI versions |
| --- | --- |
| Recoverable fixture | B-2.2 was blocked by B-2.1 in the starting order. The rechecked order placed B-2.2 first. All five preview steps matched the exported HTML in order, labels, mates and sheet references. |
| Tight box | No clear straight-insertion order was found with one set placed first. A-1 → B-1 and the original warning were retained. |
| Split B-3 | The step map and HTML both placed B-3-S1 and B-3-S2 before B-3. Every insertion was clear. |

The Rust test separately verified early budget termination and rejected an interfering split replay. The insertion tolerance is 0.00001 mm.
