# P02-10 — file-backed persistence boundary checkpoint

This is a partial implementation record for [#27](https://github.com/Thomas-Austad/cna-main/issues/27), not issue completion or a G2 pass. It is independent of the unpublished phase-machine patch and uses only synthetic clock and bundle fixtures. It changes no game rules, source data, or rule values; the rule traceability register therefore remains unchanged.

## Implementation

- Added `runtime/` as a small file-backed adapter outside the pure `engine/` crate. It consumes the existing event-store JSON envelope and delegates replay, schema migration, state invariants, and bundle-identity validation to the engine.
- A save is written to a newly created staging directory. The JSON snapshot and commit marker are written with `create_new`, fully written, and `sync_all`ed before their temporary names are renamed. The staging directory is then renamed to a previously unused, version-and-digest generation name. Readers ignore staging directories, verify the generation name, marker, canonical JSON SHA-256 and envelope version, and reject a corrupt newest generation rather than silently rolling back. Symlinked generation members fail closed.
- Save generations are immutable. An interrupted pre-publication write leaves the prior generation readable. Same-version divergent snapshots are reported as ambiguous; no arbitrary branch is selected.
- Added `cna-headless --self-test` as the runnable boundary check. It creates a synthetic clock event store, writes it, reloads it, and compares replayed state, transaction history, and bundle identity. It does not load game content or source-derived fixtures.
- The runtime crate adds no new third-party package beyond the already locked `serde_json` dependency; its separate lockfile pins the complete resolved graph. The crate remains project-authored code with no project-wide code license selected. `docs/planning/Rights_Inventory.csv` records this component and does not grant rights or title clearance.
- CI now runs formatting, tests, clippy, and the headless self-test for this crate on the existing Ubuntu and Windows matrix. The only workflow remains repository validation; no build artifacts are uploaded and no deployment workflow was added.

## Local verification

Baseline remote `main`: `5270c32e098f263c2486c55d20701f0b5115b508`; prior exact-SHA Windows and Ubuntu CI: [run 47375182624](https://github.com/Thomas-Austad/cna-main/actions/runs/47375182624), passed before this checkpoint. Implementation commit: `43c83f21fcb434e4b33d04ccb66923ddc9a5be1f`; exact-SHA Windows and Ubuntu CI: [run 47380380345](https://github.com/Thomas-Austad/cna-main/actions/runs/47380380345), passed.

Root repository validation also passed locally: traceability and SPI audits, rights inventory (28 components / 7 tracked assets), pinned source verification (1,587 files), backlog validation (145 drafts), content bundle and typed-quarantine checks, the 93 selected Python tests, and Ruff lint/format for the touched validation configuration. The repository CI tool pins were installed into an isolated `/tmp` virtual environment.

Commands run from `runtime/` using the repository-pinned Rust 1.100.1 toolchain:

- `cargo fmt --all -- --check` — passed.
- `cargo test --locked` — passed: 6 persistence unit tests, 1 compiled-entrypoint integration test, and doctests. Coverage includes save/replay equivalence, old-save recovery after an injected pre-publication interruption, malformed/tampered input, bundle/schema mismatch, conflicting same-version generations, and symlink rejection (Unix-only test).
- `cargo clippy --locked --all-targets -- -D warnings` — passed.
- `cargo run --locked --bin cna-headless -- --self-test` — passed: `headless synthetic save/replay passed`.
- Compared `runtime/Cargo.lock` against `engine/Cargo.lock` — all 22 existing locked packages and checksums match; no registry package was added.

These local runs exercised Linux only; the passing exact-SHA CI above additionally verified the runtime step on Windows and Ubuntu. The workflow produced no artifacts.

The interruption test injects an error after a complete staging generation is synced but before publication; it confirms the prior save still replays and a later retry publishes the new state. It is a process-level fault injection, not a power-loss simulation.

## Durability and scope limits

The implementation relies on publication by renaming a same-filesystem staging directory to a fresh generation path. File contents are synced before publication. On Unix the containing directories are also synced; the stable standard-library path used here does not flush directory handles on Windows, so metadata durability across abrupt power loss is not established there. Rust documents that `rename` requires the same mounted filesystem and that replacement behavior differs by platform ([`std::fs::rename`](https://doc.rust-lang.org/std/fs/fn.rename.html)); `File::sync_all` attempts to synchronize file contents and metadata ([`File::sync_all`](https://doc.rust-lang.org/std/fs/struct.File.html)). No claim is made for network, removable, unusual, or target-PC filesystems. CI can exercise the Windows code path but cannot substitute for a power-failure test on Thomas's device.

This boundary does not yet make command application and disk publication one transaction. It does not integrate phase state, resource deductions, authoritative game state, request deduplication, optimistic command versions, backup/restore policy, or the UI. It cannot prove the full P02-10 acceptance that a rejected/crashed game command never partially changes game state. P02-11's UI/runtime integration is not complete. Keep #27, #22, #24, and G2 open.

No human rights/title or distribution review is inferred from these code and CI checks. The personal-use repository scope and mandatory pre-release human review remain unchanged.
