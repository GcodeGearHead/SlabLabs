# Phase 14 joint inspection

## Desktop test

Install the rebuilt `dist/slablabs.zip` and approve the updated package. Use disposable copies of both designs. Restore defaults, leave **Preview** on, set **Assembly preview step** to **0**, and turn off **Create editable sheet layout** and file exports.

1. Open [assembly-reorder.sc](assembly-reorder.sc) and select **Reorder fixture**. Use **Original** size and **3 mm** material with **0 mm** kerf and fit. Enable **Interlock with a second slice direction**. Set both sets to **count 4**, with **1,4** omitted in each. Set A rotation X/Y/Z to **0/0/90°** and B to **−90/0/0°**.
2. Expand **Assembly → Inspect joint**. Choose **1 · A-2 / B-2.2**, then **2 · A-2 / B-3**. Each choice should show a half-lap at **0.000 mm** fit. The active pair should highlight in blue. In the second choice B-2.2 should return to its regular appearance.
3. Choose **None**. The blue highlight should disappear. Select **2 · A-2 / B-3** again, then change **Omit slices (B)** to **1,3,4**. The selection should clear and the highlight should disappear. Verify the inspector does not jump to another joint.
4. On [box_reference.sc](box_reference.sc), use **Original** size, both sets at **count 1**, no omissions, A rotation **0/0/90°**, B **90/0/0°**, **3 mm** material, **0 mm** kerf and **100 mm** joint fit tolerance. Select **1 · A-1 / B-1**. The inspector should show the rejected crossing and explain that there is insufficient stock at the slot walls. No inspection highlight should appear.

If the live section check cannot populate the dropdown, type **List** in **Inspect joint** and click **Run**. Read the verified joint numbers in **Help → Messages**, reopen SlabLabs with the same settings, and enter a number or pair ID. Direct viewport picking of joints is pending host support.

## Verification record

The rebuilt local 0.6.58 package passed checks on SolidCraft CLI 0.75.0 and 0.77.0. All 70 Rust tests passed. Each CLI passed seven focused cases. The maintainer reported that the Phase 14 desktop checks passed.

| Check | Observed on both CLI versions |
| --- | --- |
| Numbered choices | The live dialog hook offered all four pairs in order. The returned choice for A-2 / B-3 selected the corresponding verified pair. |
| Pair change and fallback | Preview highlighted only A-2 / B-2.2, then only A-2 / B-3. Number **2** selected the same second pair. Both sides included reciprocal slot IDs and root coordinates in mm. |
| Clear and source settings | None cleared the highlight. Omitting B-3 invalidated its previous selection and left both surviving pairs in the list. |
| Rejected mate | The oversized box slot reported insufficient stock at the slot walls and had no inspection highlight. |
