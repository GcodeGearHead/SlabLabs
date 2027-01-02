<div align="center">

![SlabLabs banner](assets/images/SlabLabs-Banner.png)

# SlabLabs

**Turn 3D models into parts you can cut, stack, slot and fold.**

</div>

SlabLabs brings your SolidCraft models onto the workbench. Build layered sculptures from stacked slices, create interlocking rib structures, or unfold faceted forms into panels you can fold and glue.

Explore the construction in SolidCraft before committing to material. Preview the assembly, arrange labelled parts on your stock, and create editable cutting layouts for laser and CNC projects. Positioning guides help you place stacked layers, while numbered parts and printable assembly instructions help you put everything together.

## How to use SlabLabs

Start with the **[How To Manual](HOW_TO.md)**. It walks through the first run, [where each library field appears](HOW_TO.md#when-library-fields-appear), [saving and transferring profiles](HOW_TO.md#what-do-you-want-to-save), [manual regeneration](HOW_TO.md#regenerate-after-a-change) and [troubleshooting](HOW_TO.md#troubleshooting).

## Project status

**SlabLabs 1.0.1** adds Folded panels, stacked positioning and optional underside guides, finer pitch controls, clearer stock and manufacturing menus, and exact-plane Radial section recovery. See the [release notes](RELEASE_NOTES.md) for the changes and [release checklist](tests/release-evidence.md) for verification and remaining checks.

Verified on SolidCraft 0.80.0. SolidCraft 0.81.0 is the latest published host and has not yet been tested here. Folded unfolding is nominal: it does not compensate thickness or simulate folding motion. Physical fit, engraving registration and strength checks remain pending.

[How To Manual](HOW_TO.md) · [Roadmap](ROADMAP.md) · [Regression cases](tests/README.md) · [Support](SUPPORT.md)

## Download and install

Use the latest SolidCraft release. When upgrading, install the new ZIP in SolidCraft even if you have already updated the repository.

1. Download the [latest published SlabLabs package](https://github.com/GcodeGearHead/SlabLabs/releases/latest/download/slablabs.zip).
2. Set **Max plugin host calls** to at least 5,000 in **Preferences → Plugins**.
3. In SolidCraft, open **Preferences → Plugins → Install plugin**, select the ZIP, and review the requested permissions. The file-command grant creates editable sheet sketches. Select separate folders for read-only `imports` and write-only `exports`. SolidCraft stores explicitly saved profiles in your user settings. Design storage tracks the most recent generated components. Replacement uses component deletion only when confirmed.

## What it does

- Slice a model into a single stack with optional dowels or two interlocking sets with half-lap joints.
- Build Radial ribs or Spline slices with optional slotted supports.
- Unfold up to 128 simple planar panels, including open manifold shells and intentional separate pieces. Keep mountain, valley and tab folds out of cuts. Nominal unfolding does not compensate thickness or prove folding motion.
- Choose **Laser-Cut** or **CNC**. CNC checks slot widths against the bit diameter and can add dogbones to interlocking slots. [CNC setup](HOW_TO.md#prepare-interlocking-slices-for-cnc)
- Preview the parts, check for assembly issues, and generate the sliced model in SolidCraft.
- Nest the parts on stock sheets and create editable cut sketches in SolidCraft. Optionally write DXF, SVG, PDF, or EPS files.

[Follow the How To Manual](HOW_TO.md).

## Use the plugin

1. Open **SlabLabs** and choose the body in **Setup**. Adjust **Final model size** in the same section if needed.
2. Choose **Pitch** or **Number of layers** under **The Slabs → Layer placement**. Pitch defaults to stock thickness, with 0.01 mm adjustments. In **Stacked / Interlocked**, choose dowel holes or a second slice direction directly below **Slice mode**. Turn off the active option to switch to the other. Choose the manufacturing method, stock and fit settings under **Manufacturing**. If Run stops, scroll to the top of the dialog to read the error.
3. Under **Assembly**, increase **Assembly preview step** to reveal parts in order. Set it to **0** for the whole model. Select **Printable assembly guide** and check Messages. If only warnings remain, review them and tick **I acknowledge these warnings** under **Export**. Click **Run**. Open `<prefix>-assembly.html` in the exports folder to follow the [illustrated checklist](HOW_TO.md#printable-assembly-guide) or print it to PDF.
4. Run hides the source body. Toggle its visibility in the Browser to restore it. If a guide step says **Stop**, review the [insertion checks](HOW_TO.md#insertion-path-checks). Critical errors block every file, including the guide.
5. To edit the generated sheets, expand **Nested Sheet DXF** in the Browser. Edit a **Sheet … Cut** sketch and use **Export DXF…**. [Editable sheet workflow](HOW_TO.md#editable-sheets-in-solidcraft)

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

The Phase 17 octahedron, valley, invalid-topology and stacked-guide/label fixtures are original regression geometry. The regular dodecahedron is the maintainer's mathematical reference model used for the Radial repair. These fixtures are included under the repository's MIT license and are excluded from the plugin ZIP.
