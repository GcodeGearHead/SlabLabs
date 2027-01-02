# Contributing to SlabLabs

Thank you for considering a contribution. Contributions of many kinds are welcome, including bug reports, reproducible examples, reference designs, testing, documentation, usability feedback, and code.

You do not need to be a Rust developer to help. People who use SolidCraft, design physical objects, work with sheet materials, or fabricate assemblies can provide valuable feedback.

## Before you start

- Start with the [README](README.md) for installation and the [How To Manual](HOW_TO.md) for supported workflows and limits.
- Check the [roadmap](ROADMAP.md) to see the project's current direction.
- Search existing issues before opening a new one, so related reports and proposals can be discussed together.
- For substantial changes, open an issue first and describe the problem or opportunity. Wait for maintainer feedback before investing significant effort. This helps avoid duplicated work and confirms that the proposed direction fits the project.

Small corrections, such as spelling fixes or clarifications to existing documentation, generally do not need prior discussion.

The roadmap describes priorities and dependencies; it is not intended to prevent independent documentation, testing, reference-model, or usability contributions. If a change affects a roadmap commitment or feature status, coordinate the appropriate update with the maintainer.

## Ways to contribute

### Report a bug

Include as much of the following as you can:

- SolidCraft version and operating system.
- Plugin version.
- A short description of what you expected and what happened.
- Steps to reproduce the problem.
- A small example design or model, if you can share one.
- Relevant diagnostics, error messages, screenshots, or exported files.

Please remove private or sensitive design information before attaching files.

### Suggest an improvement

Explain the user problem first, then describe the proposed solution. Helpful context includes:

- Who would benefit and in what workflow.
- A practical example.
- Expected behavior and any important edge cases.
- Possible trade-offs or compatibility concerns.

A proposal is a starting point for discussion, not a commitment that the feature will be implemented.

### Contribute testing or reference designs

Reproducible test cases are especially useful for geometry-related software. If possible, include:

- The source design or a minimal model that demonstrates the behavior.
- The settings used.
- The expected result.
- The actual result.
- Whether the issue is repeatable.

Only contribute models and assets that you created or are permitted to redistribute. Document their source and license. Note that `assets/test_files/Low_Poly_Cat.stl` has separate CC BY-NC 4.0 terms and is not covered by the repository's MIT license.

### Contribute code or documentation

1. Discuss substantial changes in an issue before implementation.
2. Fork the repository and create a focused topic branch.
3. Make the smallest coherent change that addresses the agreed problem.
4. Add or update tests when behavior changes and the available test tooling supports it.
5. Update user-facing documentation when behavior, requirements, limitations, or workflows change.
6. Open a pull request with a clear explanation and validation results.

## Development setup

The current build requires:

- Rust stable with the `wasm32-unknown-unknown` target.
- [`wasm-tools`](https://github.com/bytecodealliance/wasm-tools).
- `solidcraft-cli` from the SolidCraft release targeted by the plugin.

On Windows, from the repository root:

```powershell
powershell -ExecutionPolicy Bypass -File scripts\build.ps1
'{"max_host_calls":5000}' | Set-Content -Encoding ascii "$env:TEMP/solidcraft-plugin-limits.json"
solidcraft-cli plugin check dist\slablabs.zip --plugin-limits "$env:TEMP/solidcraft-plugin-limits.json"
solidcraft-cli plugin test dist\slablabs --require-cases --plugin-limits "$env:TEMP/solidcraft-plugin-limits.json"
```

On Linux or macOS, use the provided shell build script:

```sh
./scripts/build.sh
printf '%s\n' '{"max_host_calls":5000}' > "${TMPDIR:-/tmp}/solidcraft-plugin-limits.json"
solidcraft-cli plugin check dist/slablabs.zip --plugin-limits "${TMPDIR:-/tmp}/solidcraft-plugin-limits.json"
solidcraft-cli plugin test dist/slablabs --require-cases --plugin-limits "${TMPDIR:-/tmp}/solidcraft-plugin-limits.json"
```

The SolidCraft-specific CLI checks require the relevant CLI version and runtime. If you cannot run them, say so in your pull request; do not claim checks passed when they were not run.

For changes to assembly order, compare preview and guide steps, test both a clear and an obstructed slide, and verify that a blocked sheet export still produces the requested review guide.

See the [regression cases](tests/README.md) and [desktop assembly check](tests/README.md#desktop-assembly-check).

## Pull request expectations

A good pull request should:

- Address one focused problem or a small set of closely related changes.
- Explain the problem and why the change is useful.
- Describe the behavior before and after the change.
- List the tests and checks actually performed.
- Mention known limitations, risks, or follow-up work.
- Include screenshots or sample output when they help reviewers understand a visual or geometry change.
- Keep unrelated formatting or refactoring out of the change where practical.

Draft pull requests are welcome when you want early feedback or are not yet sure about the best approach. Mark the pull request as a draft and describe what kind of feedback would be useful.

Do not include generated build artifacts unless the change specifically requires them. Do not change plugin permissions, publish releases, or install/run the plugin against another person's design without authorization.

## Review and communication

Review is a collaborative process. Maintainers may ask questions, request changes, suggest a different approach, or decide that a proposal does not fit the project's current direction.

When responding to review:

- Ask for clarification when feedback is unclear.
- Explain the reasoning behind an alternative when you disagree.
- Keep discussion focused on the code, design, evidence, and user impact.
- Treat review comments as discussion about the work, not the contributor.

Contributors are encouraged to challenge technical decisions respectfully and propose better alternatives. Not every proposal can be accepted, but constructive contributions should receive a thoughtful response when practical.

## What happens next

The maintainer will review the proposal or pull request, clarify scope where needed, and explain any requested changes or decision not to proceed. Review time can vary depending on availability and the complexity of the change. Please avoid treating an unanswered proposal as approval to begin substantial implementation.

Accepted contributions may be acknowledged in the relevant release notes or project history.

## Questions

For project support and guidance, see [SUPPORT.md](SUPPORT.md). Please follow the expectations in [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md).

Thank you for helping improve SlabLabs.

## Implementation and regression reference

The [How To Manual](HOW_TO.md) is the user-facing source for behavior and limits. Keep developer details here and measured outcomes in `tests/`; do not recreate a second user manual.

### Settings and ownership

Profiles use SolidCraft per-user storage across projects: at most 65,000 compact JSON bytes and 250 records per type. Missing storage falls back to custom session values, never an export-file database. Material and stock transfers use independent v3 records; fabrication presets use v4 snapshots. Unsupported transfer versions are rejected before changing the library. Source references, output paths, grants and acknowledgements stay local. Per-seam edits are design-bound.

Run stores the latest generated component IDs, membership, feature identities and comparison data in design storage. Replacement must match that ownership and the current revision. Entity counts are only a change indicator; equal-count edits may be invisible. Preview uses scratch state; failed design changes rely on host transaction rollback. File transfers are independent and cannot be rolled back by a write-only grant.

Automated export calls should supply `acknowledge_warnings: true` and the reviewed preview's `job_revision` as `review_revision`. A mismatch is rejected. An explicit approval without a revision remains a one-call compatibility decision. Revisions are session/build-local.

### Geometry, nesting and diagnostics

**Rectangles** compares row packing with free-rectangle placements at 0°
or 90°. It also tries groups of four matching parts with alternate rotations.
It prefers fewer sheets, then more parts on earlier sheets, then smaller
occupied bounding areas. Above 256 parts or when a search reaches its
work limit, the row layout remains available. These heuristics do not
guarantee an optimal layout.

**Contours** starts from the selected rectangular layout and tries to empty
sheets using exterior cut profiles. It respects margins and spacing, treats
holes as occupied and retains a change only when it saves a sheet. The
reported savings are relative to the selected rectangular layout.

The result includes the margin, spacing, original rectangular sheet count and
number of sheets saved. `nesting_rectangular_parts` lists parts that used their
bounding rectangles for contour checks. A `nesting_fallback` value of
`no_clear_placement` means the search found no further complete move.
`search_budget_exhausted` means the search reached its work limit. Both
keep the last complete layout, including any earlier savings.

Material utilization divides net part area, with openings and dowel holes deducted, by the full stock area including margins. It appears per sheet and for the full job in the export result and on each sheet’s DXF guide.

If a fitted outline cannot be measured on a stack without dowels, SlabLabs
takes a fresh section of the generated solids and reports the affected labels
in `recovered_sheet_parts`. The island count must match. Unresolved open
paths and missing, duplicated or mismatched part labels stop sheet output.
The SVG option remains a preview.

For more than 36 possible interlock island pairs, the lightweight dialog defers full checks to Preview/Run. Numbered previews may reuse a section within a single axis-aligned rectangular-box preview; hollow, dowelled, interlocked and nonuniform cuts use the standard path. Run regenerates every retained layer.

Results include `units`, `max_slices`, `planned_slices`, `slice_sets`, `part_labels`, and `stack_labels` for stacked jobs. `interlocking.joint_ids` identifies verified pairs; rejected crossings include their ID and reason. `assembly_steps` and `assembly_map` carry step status, station, sheet, rotation, direction and slot roots in mm. `insertion.clear` and issue lists report the straight-path result. Preserve label identity across omissions; geometry edits can change island suffixes.

See [release evidence](tests/release-evidence.md) for the tested host, reusable commands and remaining acceptance checks.
