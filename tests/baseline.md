# SlabLabs 0.6.35 baseline

Phase 1 T001, 2026-12-17. Clean main commit `7200de99437b66b963a911066bd706a3d583414a331faceea8d44cc242a981a9`.
Used a temporary git archive without dist so the tracked release ZIP and roadmap stayed untouched.

| Environment | Observed |
|---|---|
| Host | Windows x64, SolidCraft CLI 0.66.0 |
| Rust | stable-x86_64-pc-windows-msvc, rustc 1.100.1, cargo 1.100.1 |
| Component | wasm32-unknown-unknown, wasm-tools 1.264.0 |
| Fresh ZIP SHA-256 | `F30F658BF2FE0D71466AA4DE264C2ADCB82B7DB6F20477F7BA77D34A463C4DF2` |
| Rust tests | 11 passed, 0 failed |
| Package check | No problems |
| Host cases | 45 passed, 0 failed, 0 skipped in 134.725 seconds wall time |

Use a short disposable path. The initial deep Windows temporary directory caused LNK1104.
From the clean source copy run the following in PowerShell.

```powershell
cargo test --quiet
./scripts/build.ps1
'{"max_host_calls":5000}' | Set-Content limits.json -Encoding ascii
Get-FileHash dist/slablabs.zip
solidcraft-cli plugin check dist/slablabs.zip --plugin-limits limits.json
solidcraft-cli plugin test dist/slablabs --json --require-cases --plugin-limits limits.json --out results > cases.json
```

The hash identifies this build only. A ZIP repack may change it. The three longest cases were
cat-y20-set2 (11686 ms), cat-interlock-export-accepted (11071 ms) and cat-interlock-export-warning (10136 ms).
Warnings included interlock interference, thin walls, insertion review and withheld exports.
One Wasmtime cache rename was denied. The run completed successfully. Treat timing as a single
observation, not a warm benchmark. Synthetic cases do not establish physical fit or desktop parity.

See [reference jobs](reference-jobs.md) and [host probes](capabilities.md).
