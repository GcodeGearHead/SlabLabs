# Host capability evidence

T002 and T004, 2026-12-17. Target SolidCraft CLI 0.66.0. See [baseline](baseline.md).
Evidence applies only to this tested CLI and the bundled command-dialog interface.

| Capability | Interface and outcome | Release decision |
|---|---|---|
| User presets | wit/plugin.wit lines 77–86, user-storage@0.1. Same-call set/get succeeded. Two separate scratch runs both started without the key. | Keep session values available. Require a persistent-profile desktop restart before claiming durable storage. |
| Scoped files | WIT files.read-file/write-file. The shipping manifest grants exports write only. Scratch read/write grant returned the five bytes of phase.txt exactly. | Request a separate user-selected read scope for import. Desktop picker, denial and transfer remain unverified. |
| Source changes | design@0.1 get-token returned the same document ID and a different revision after two slices. WIT mentions read listeners. | Revision comparison works. Neither an external change callback nor safe write-back from listeners was demonstrated. Keep manual refresh. |
| Replacement | Manifest declares component creation, movement, visibility and selection deletion. No ownership or rollback guarantee follows from these commands. | Require safe ownership and conflict recovery before automatic replacement. Preserve manual edits. |
| Selection | Manifest open_faces accepts faces. The CLI registry lists selection.get. An explicitly declared scratch query succeeded. | Provide numbered joint lookup. An empty headless query does not establish interactive slot picking or paired highlighting. |

## Probe protocol

After packaging the untouched baseline, use a separate disposable component ID slabphaseprobe.
Keep the stack edit entry, add user-storage@0.1, design@0.1 and selection.get, and replace file
permissions with a scratch read/write grant named probe. Use box_reference.sc, two slices and
individual, combined and ZIP export disabled. No user design or installed plugin was modified.

Read key probe before setting JSON number 42, then read it back. Write ASCII phase to phase.txt
and compare the bytes. Compare document tokens around stack generation and query selection.get.
The first diagnostic run deliberately returned an error carrying observations and cannot establish
persistence. Two subsequent successful plugin test processes asserted absent prior key, correct
round trip, matching bytes, changed token and successful selection query. Both passed (633 and
608 ms). Each test uses isolated host storage. A missing prior key in another sandbox does not
demonstrate a persistence defect. The scratch check warned only about the folder name differing
from the ID. These experiments were separate from all 45 baseline cases.
