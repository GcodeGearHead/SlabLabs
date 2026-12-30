# Phase 12 structural diagnostics

## Desktop test

Install the rebuilt `dist/slablabs.zip` in SolidCraft and approve the updated package when prompted. Use disposable copies of the reference designs. In SlabLabs, restore defaults and leave **Laser-Cut** and **Preview** on. Turn off **Create editable sheet layout** and leave file exports off until the export check.

1. Open [box_reference.sc](box_reference.sc) and select the box. In **Setup**, set **Final model size** to **Per axis** and X, Y and Z to **60 mm**. In **The Slabs**, choose **count**, request **1** slice in A and enable **Interlock with a second slice direction**. Choose **count** and **1** in B. Set A rotation X/Y/Z to **0/0/0°** and B to **90/0/0°**. In **Manufacturing**, use **Custom** material, **3 mm** thickness, **0 mm** laser kerf and **0 mm** joint fit tolerance. Leave sheet sizing **Automatic**.
2. Set **Minimum wall** to **28.400 mm**, **28.500 mm**, then **28.600 mm**. Expand **Assembly** and read the **Structural checks** hint after each change. The two slot root walls are **28.500 mm**. The first two thresholds should pass. **28.600 mm** should flag both slot roots and identify **A-1/B-1**. A warning at equality or a missing warning above the wall width is a failure. Click **Run** at **28.600 mm** and check that both parts are highlighted for review.
3. On a fresh copy of the box, repeat **28.600 mm** with **Combined DXF with all sheets** checked and a fresh output prefix. Run with **I acknowledge these warnings** clear and confirm the DXF is withheld. Repeat from the original box and approve the warning for the current settings. Confirm the DXF is written. A file written without approval is a failure.
4. Open [cat_model.sc](cat_model.sc) and select the cat. Restore defaults, use **Original** size, keep only set A and request **3** slices in **count** mode. Set A rotation X/Y/Z to **0/0/90°**. Keep dowels and file exports off. Read the estimate under **Assembly** if SolidCraft supplies a usable live section. Click **Run** and check that **A-3.1** and **A-3.2** are highlighted for no overlap with the preceding retained layer. A missing island ID or a discarded island is a failure.
5. On another copy of the 60 mm box, disable the second direction, keep A at **count 1**, enable **Connect slices with dowel holes** and set **Dowel diameter** to **3 mm**. Leave kerf and fit at **0 mm** and set **Minimum wall** to **40 mm**. Click **Run**. Expect A-1 to be retained and highlighted, with zero holes and a clearance warning. Any drilled hole fails the check.

The dialog estimates geometry from the live section. Run checks generated geometry. The minimum wall comparison uses a 0.000001 mm numerical tolerance. Material limits and physical calibration come from the maker.

## Verification record

The rebuilt local 0.6.58 archive passed package checks and all 11 focused cases on SolidCraft CLI 0.75.0 and 0.77.0. All 68 Rust tests passed. The maintainer reported that the Phase 12 desktop checks passed with the rebuilt package. Physical calibration is pending.

| Check | Expected and observed on both CLI versions |
| --- | --- |
| Box boundary | Both A-1/B-1 slot roots measured 28.500 mm. Minimums of 28.400 and 28.500 mm cleared review. 28.600 mm flagged both parts. |
| Fit and kerf | +0.50 mm fit and 0.25 mm kerf left a 28.250 mm wall at the fitted slot, below the 28.300 mm minimum. |
| Export review | The 28.600 mm minimum withheld the combined DXF until acknowledged. A severing slot was rejected. |
| Cat contacts | The result retained A-3.1 and A-3.2 and reported missing overlap with the preceding retained layer. |
| Dowel clearance | The 40 mm minimum prevented all holes in A-1. The existing dowel fit fixture still produced two aligned holes. |
| Existing interlocks | The box fit and concave wall-warning fixtures passed. |
