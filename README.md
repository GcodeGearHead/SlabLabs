<div align="center">

![SlabLabs banner](assets/images/SlabLabs-Banner.png)

# SlabLabs

**Stacked and interlocked slicing for SolidCraft**

</div>

SlabLabs brings stacked and interlocked slicing from Autodesk 123D Make to SolidCraft. It turns a solid or mesh into flat parts for fabrication.

## How to use SlabLabs

Start with the **[How To Manual](HOW_TO.md)**. It walks through the first run, [where each library field appears](HOW_TO.md#when-library-fields-appear), [saving and transferring profiles](HOW_TO.md#what-do-you-want-to-save), [manual regeneration](HOW_TO.md#regenerate-after-a-change) and [troubleshooting](HOW_TO.md#troubleshooting).

## Project status

**SlabLabs 0.6.55** shows fitted 3D pieces in numbered assembly steps and marks alignment arrows in the guide. It includes [oversized part splitting](HOW_TO.md#split-an-oversized-part) for fixed stock. Preview numbered Butt, Finger and Puzzle joints, nest the pieces and follow the assembly guide. When upgrading from 0.6.52, recreate fabrication presets in v4. Material and stock records remain v3. See [test results and limitations](tests/split-planning.md), [compensation checks](tests/compensation.md) and [release notes](RELEASE_NOTES.md).

- Choose [Fixed or Automatic sheet sizing](HOW_TO.md#choose-sheet-sizing) under **Manufacturing**. Fixed keeps the dimensions you enter. Automatic tries permitted rotations before enlarging the sheet.
- Reuse [materials, stock and fabrication presets](Functionality.md#saved-profiles). Save a profile in SolidCraft or export a separate JSON file.
- [Regenerate manually](HOW_TO.md#regenerate-after-a-change). Generate as new hides the previous verified components. Replacing them requires confirmation.
- [Review exports](Functionality.md#export-review) before writing files. Critical errors block output. Acknowledgement applies only to the reviewed revision.

Enable **Assembly → Check insertion paths** to check straight paths without exporting a guide. Printable guides include the check automatically. The package requests up to 5,000 host calls per invocation. [Desktop assembly checks](tests/follow-assembly-steps.md) passed on 0.6.39. Physical dry fits remain open.

[Functionality guide](Functionality.md) · [Roadmap](ROADMAP.md) · [Regression cases](tests/README.md) · [Support](SUPPORT.md)

## Download and install

The manifest requires SolidCraft 0.55.0 or later. All 44 Rust tests and 83 SolidCraft CLI 0.68.0 cases passed with a 5,000 host-call ceiling. See [test results](tests/compensation.md).

**Upgrading an existing installation?** Install the new ZIP in SolidCraft even if you have already updated the repository. Verify that **Manufacturing → Sheet sizing** offers **Automatic** and **Fixed**. A 400 mm minimum tooltip indicates an older build.

1. Download the [SlabLabs 0.6.55 package](https://github.com/GcodeGearHead/SlabLabs/releases/download/v0.6.55/slablabs.zip).
2. Set **Max plugin host calls** to at least 5,000 in **Preferences → Plugins**.
3. In SolidCraft, open **Preferences → Plugins → Install plugin**, select the ZIP, and review the requested permissions. The file-command grant creates editable sheet sketches. Select separate folders for read-only `imports` and write-only `exports`. SolidCraft stores explicitly saved profiles in your user settings. Design storage tracks the most recent generated components. Replacement uses component deletion only when confirmed.

## What it does

- Slice a model into a single stack with optional dowels or two interlocking sets with half-lap joints.
- Preview the parts, check for assembly issues, and generate the sliced model in SolidCraft.
- Nest the parts on stock sheets and create editable cut sketches in SolidCraft. Optionally write DXF, SVG, PDF, or EPS files.

[Read the full functionality guide](Functionality.md).

## Use the plugin

1. Open **SlabLabs** and choose the body in **Setup**. Set the finished size under **Scaling** if needed.
2. Set the count or spacing under **Slice Direction 1**. Enable **Slice Direction 2** for interlocking. Choose stock and fit settings under **Manufacturing**. If Run stops, scroll to the top of the dialog to read the error.
3. Under **Assembly**, increase **Assembly preview step** to reveal parts in order. Set it to **0** for the whole model. Select **Printable assembly guide** and check Messages. If only warnings remain, review them and tick **I acknowledge these warnings** under **Export**. Click **Run**. Open `<prefix>-assembly.html` in the exports folder to follow the [illustrated checklist](Functionality.md#printable-assembly-guide) or print it to PDF.
4. Run hides the source body. Toggle its visibility in the Browser to restore it. If a guide step says **Stop**, review the [insertion checks](Functionality.md#insertion-path-checks). Critical errors block every file, including the guide.
5. To edit the generated sheets, expand **Nested Sheet DXF** in the Browser. Edit a **Sheet … Cut** sketch and use **Save As DXF**. [Editable sheet workflow](Functionality.md#editable-sheets-in-solidcraft)

## Build from source

Requirements:

- Rust stable with the `wasm32-unknown-unknown` target
- [`wasm-tools`](https://github.com/bytecodealliance/wasm-tools)
- `solidcraft-cli` from the target SolidCraft release

From the repository root, build and check the package:

```powershell
powershell -ExecutionPolicy Bypass -File scripts\build.ps1
'{"max_host_calls":5000}' | Set-Content -Encoding ascii "$env:TEMP/solidcraft-plugin-limits.json"
solidcraft-cli plugin check dist\slablabs.zip --plugin-limits "$env:TEMP/solidcraft-plugin-limits.json"
```

The installable archive is written to `dist/slablabs.zip`. The manifest and WIT component format are checked by `solidcraft-cli plugin check` before installation. After a successful build, the build script updates the `Available in` heading in `ROADMAP.md` from the version in the packaged `plugin.json`.

Run the plugin regressions against the package folder after building:

```powershell
solidcraft-cli plugin test dist\slablabs --require-cases --plugin-limits "$env:TEMP/solidcraft-plugin-limits.json"
```

The [regression cases](tests/README.md) include both slice directions, coincident-plane reuse, and the overlap warning. The same 5,000-call ceiling applies to both CLI commands.

## Star History

<a href="https://www.star-history.com/?repos=gcodegearhead%2Fslablabs&type=date&releases=&legend=bottom-right">
 <picture>
   <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=gcodegearhead/slablabs&type=date&theme=dark&legend=bottom-right" />
   <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/chart?repos=gcodegearhead/slablabs&type=date&legend=bottom-right" />
   <img alt="Star History Chart" src="https://api.star-history.com/chart?repos=gcodegearhead/slablabs&type=date&legend=bottom-right" />
 </picture>
</a>

## License

[license](LICENSE) for the MIT license.

## Test model attribution

`assets/test_files/Low_Poly_Cat.stl` is a noncommercial test/reference model under CC BY-NC 4.0. See its [attribution and license details](assets/test_files/README.md). It is not covered by the repository's MIT license and is not included in the plugin ZIP.
