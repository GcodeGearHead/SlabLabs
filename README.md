<div align="center">

![SlabLabs banner](assets/images/SlabLabs-Banner.png)

# SlabLabs

**Stacked and interlocked slicing for SolidCraft**

</div>

SlabLabs brings stacked and interlocked slicing from Autodesk 123D Make to SolidCraft. It turns a solid or mesh into flat parts for fabrication.

## Project status

**0.6.40 interim release candidate.** Numbered previews reuse identical sections on supported box stacks. The new free-rectangle layout fits 16 of the reference box parts on the first sheet, up from 15. See the [release notes and measurements](RELEASE_NOTES.md).

Enable **Assembly → Check insertion paths** to check straight paths without exporting a guide. Printable guides include the check automatically. The package requests up to 5,000 host calls per invocation. [Desktop assembly checks](tests/follow-assembly-steps.md) passed on 0.6.39. Physical dry fits remain open.

[Functionality guide](Functionality.md) · [Roadmap](ROADMAP.md) · [Regression cases](tests/README.md) · [Support](SUPPORT.md)

## Download and install

SolidCraft 0.55.0 or later is required. The test build passed all 61 host cases on SolidCraft CLI 0.67.0 and all 24 Rust tests.

Upgrading from the previous plugin? SolidCraft treats `slablabs` as a new plugin ID. Install this ZIP and select the exports folder again.

1. Download the [SlabLabs 0.6.40 package](dist/slablabs.zip).
2. In SolidCraft, open **Preferences → Plugins → Install plugin**, select the ZIP, and review the requested permissions. The file-command grant creates editable sheet sketches. The `exports` folder grant enables file exports.
3. Set **Max plugin host calls** to at least 5,000 in **Preferences → Plugins**.

## What it does

- Slice a model into a single stack with optional dowels or two interlocking sets with half-lap joints.
- Preview the parts, check for assembly issues, and generate the sliced model in SolidCraft.
- Nest the parts on stock sheets and create editable cut sketches in SolidCraft. Optionally write DXF, SVG, PDF, or EPS files.

[Read the full functionality guide](Functionality.md).

## Use the plugin

1. Open **SlabLabs** and choose the body in **Setup**. Set the finished size under **Scaling** if needed.
2. Set the count or spacing under **Slice Direction 1**. Enable **Slice Direction 2** for interlocking. Choose stock and fit settings under **Manufacturing**.
3. Under **Assembly**, increase **Assembly preview step** to reveal parts in order. Set it to **0** for the whole model. Select **Printable assembly guide** and click **Run**. Open `<prefix>-assembly.html` in the exports folder to follow the [illustrated checklist](Functionality.md#printable-assembly-guide) or print it to PDF.
4. Run hides the source body. Toggle its visibility in the Browser to restore it. If a guide step says **Stop**, review the [insertion checks](Functionality.md#insertion-path-checks). Interlock errors withhold sheet files by default. The guide remains available for review.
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

[LICENSE](LICENSE) for the MIT license.

## Test model attribution

`assets/test_files/Low_Poly_Cat.stl` is a noncommercial test/reference model under CC BY-NC 4.0. See its [attribution and license details](assets/test_files/README.md). It is not covered by the repository's MIT license and is not included in the plugin ZIP.
