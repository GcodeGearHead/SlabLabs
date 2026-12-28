# Support and questions

For [split jobs](HOW_TO.md#split-an-oversized-part), include the sheet size, margins, rotation permissions, material limits, fit, kerf mode and numbered seam summary from Messages. Remove private names before sharing. [Known CLI compatibility cases](tests/split-planning.md#known-limitations).

Use the channel that best matches what you need. This repository is a volunteer-maintained project, so response times may vary.

## I need help using the plugin

Before opening an issue:

1. Check the [How To Manual](HOW_TO.md#troubleshooting), [Use the plugin](README.md#use-the-plugin) and [limits and detailed functionality](Functionality.md#current-limits).
2. Confirm that you are using SolidCraft 0.55.0 or later and note your plugin version.
3. For assembly warnings, try the [desktop assembly check](tests/README.md#desktop-assembly-check). Include the step, moving part, obstacle IDs, stock thickness, kerf and fit tolerance when reporting a blocked path.
4. If the guide is missing, enable **Printable assembly guide**, run again and look for `<prefix>-assembly.html` in the folder granted to `exports`. Check Messages for the filename and warnings.

If the documentation does not answer your question, open a GitHub issue and select the `question` label if it is available. If no suitable label exists, include **Question** at the start of the title.

Include your SolidCraft version, plugin version, operating system, what you are trying to do, and what happened. Avoid attaching private designs or sensitive information.

## I found a bug

[Open a GitHub issue](https://github.com/GcodeGearHead/SlabLabs/issues/new).

Include steps to reproduce the problem, expected and actual behavior, relevant error messages, and a minimal example design if you can safely share one.

## I have an idea or feature request

Open an issue describing the problem the idea would solve and the users or workflows it would help. For substantial proposals, discuss the scope before starting implementation.

Feature requests are proposals for discussion, not guarantees of implementation.

## I want to contribute

Read [CONTRIBUTING.md](CONTRIBUTING.md) for contribution types, development requirements, testing guidance, and the pull request process.

Contributions are welcome from plugin users, CAD designers, fabricators, testers, documentation writers, and developers.

## Where not to ask for support

Please do not use pull requests to ask general usage questions. Do not include passwords, access tokens, private customer designs, or other sensitive information in issues or pull requests.

## Response expectations

The project is maintained on a best-effort basis. There is no guaranteed response time or support service-level agreement. If a report needs more information, the maintainer may ask follow-up questions before investigating.
