# CNC bit fit and slot relief

## Desktop test

1. Replace SlabLabs with the rebuilt `dist/slablabs.zip` on the latest SolidCraft. Open `box_reference.sc`. Under **The Slabs**, choose **Stacked / Interlocked**, enable the second slice direction and set A and B to **count**, one slice each. Use 3 mm material and zero joint fit tolerance.
2. Leave **Manufacturing method** set to **Laser-Cut**. Preview should show square slot roots and the laser controls. Choose **CNC** and enter a **CNC bit diameter** of 4 mm. Preview or Run should identify `A-1/B-1` and the 3 mm slot and withhold files.
3. Enter a 2 mm bit and leave **Dogbones at slot corners** on. Preview should show two round reliefs per slot. Enable combined DXF, PDF and the printable assembly guide, then Run. Check that the DXF and PDF show the same closed outlines and the pieces seat fully in Preview. For a width-only check, turn dogbones off and verify the slots return to square.
4. Repeat with `rib-8.sc`, body **Rib-8**, **Radial** axis X = 10 mm, eight ribs and one horizontal slice. Use a 2 mm bit. At assembly step 2, check that R-1 seats into C-1 and both mates have reliefs.
5. Repeat with `arc-5.sc`, body **Arc-5**, mode **Spline**, **Arc spine** selected, five slices and one support plate. At step 2, check that S-1 seats in C-1 and both have reliefs.
6. Switch **Manufacturing method** to **Laser-Cut**. The CNC fields should hide and the laser settings and square slots should return.
7. Restore defaults and confirm that the single direction starts at 20. Enable the second direction and verify that both counts start at five. Set both distributions to **count**. On the Box, verify five slices per direction and 25 valid joints. Repeat with a 2 mm CNC bit and dogbones on. The outer slices should move in slightly farther and the laser kerf controls should be hidden.
8. On the Box, select **Radial**, set X and Y to `0`, and use four ribs and one horizontal slice. Choose **CNC** with a `0 mm` bit and check that Preview identifies the missing bit diameter. Enter `2 mm` and check for four ribs interlocking with C-1.

The first scrap cut should compare a matching pair with and without reliefs using the same actual stock thickness and bit. Record whether both plates seat fully and whether remaining walls meet the selected material minimum. Physical trials remain pending.

## Verification record

The rebuilt package passed one focused Rust test and eight fixture checks on SolidCraft 0.78.0. With a 2 mm bit, both export formats contained matching closed contours and 4, 32 and 20 rounded reliefs for Interlocked, Radial and Spline. A 4 mm bit was rejected for a 3 mm slot. Disabling dogbones retained the width check. Insufficient remaining stock blocked export. The laser comparison produced byte-identical DXF and PDF against the published v0.6.59 package.

The count-mode retest on SolidCraft 0.78.0 produced five slices per direction and 25 valid joints in both Laser-Cut and CNC. The CNC case exported 100 reliefs and applied zero kerf with 0.25 mm saved in the laser setting.

The maintainer confirmed the CNC desktop checks passed. The CNC scrap cut remains pending.

The four-rib Box reproduced the desktop error with a 0 mm bit. The rebuilt package identifies the missing diameter. The 2 mm case exported all five parts and passed insertion checks on SolidCraft 0.78.0.

For the 1.0.0 dialog check, choose **Stacked / Interlocked**. Both join options should appear just below **Slice mode** when clear. Enable dowels to hide the second direction. Clear dowels and enable the second direction to hide dowels. Both options should hide in **Radial** and **Spline**.
