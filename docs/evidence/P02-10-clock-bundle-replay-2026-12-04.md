# P02-10 — clock and bundle-bound replay checkpoint

This is a partial implementation checkpoint for [#27](https://github.com/Thomas-Austad/cna-main/issues/27). It is not issue completion, a G2 pass, or acceptance of the engine. The change remains independent of the unpublished phase-machine patch and uses synthetic public fixtures.

## Implemented

- Added a serializable clock snapshot that restores through the existing validated `TimePoint`, `ScenarioWindow`, and `TurnClock` types. An out-of-window clock position is rejected.
- Added the generic `clock.advance` event adapter. It records and replays only the existing clock transition, accepts an empty payload, and rejects unsupported payloads, event types, and attempts to advance a finished clock.
- Bound each event store save to a validated `BundleIdentity` containing the content-bundle schema version, content digest, pinned source commit/tree, and recomputed bundle ID. Loading requires the caller's expected identity and rejects a different or tampered identity.
- Advanced save schema to version 2. The tested migration path is explicitly registered one version at a time; the synthetic v1-to-v2 step attaches the caller-supplied bundle identity. Migration code does not determine rule or content compatibility.
- Added synthetic tests for clock transaction/replay equivalence, finished clocks, malformed clock payloads and snapshots, tampered event records, tampered bundle identity, wrong expected bundle, and the explicit migration path.

`BundleIdentity::from_manifest_json` verifies the canonical identity fields but intentionally does not inspect the manifest file ledger. Callers must first pass the checked-in manifest through `scripts/content_bundle.py --check`; the engine remains file- and network-independent. A separate cloud probe validated the tracked current manifest with that validator and confirmed that the engine identity parser matched the current pointer, without embedding source digests in test fixtures.

## Verification

Baseline remote main: `98cf7145d06702ca87856d93060049a7a9f03f56` (exact-SHA CI run `47369351808` passed before this checkpoint).

Local checks in the clean cloud worktree:

- `cargo fmt --all -- --check` — passed.
- `cargo test --locked` — passed: 2 library tests, 8 clock tests, 3 clock/event-log integration tests, and 11 event-log tests; doctests passed.
- `cargo clippy --locked --all-targets -- -D warnings` — passed.
- `python scripts/content_bundle.py --check` — passed.
- Temporary cloud-only Rust probe — passed: parsed the validated tracked manifest and matched its identity to the current pointer. Probe source and build output were kept outside the repository.
- Root CI-equivalent Python checks — passed: traceability (145 tasks / 1,736 cases), SPI coverage, rights inventory, pinned source verification (1,587 files), backlog validation (145 drafts), content bundle, typed quarantine, Ruff lint/format, and 93 repository tests.
- The CI tamper-rejection test for upstream data — passed (1 test) under the isolated upstream Python environment.
- Pinned UI entry — installed from the lockfile using Node 26.14.0/npm 11.21.3; production build passed and a local-only Vite smoke request returned the expected React root entry. This shell does not invoke the engine module.

## Still pending

- No file-backed persistence or crash durability is implemented.
- The clock adapter is not integrated with the unpublished phase machine, authoritative game state, command validation, or the UI/headless runtime. The UI shell does not call this engine yet.
- Full game save/load/replay, platform acceptance, G2, and issue #27 acceptance remain unverified. Keep #27 open.
- Issues #22 and #24 remain open. The unpublished #24 patch was kept in its separate existing worktree and was not included.
- Rights/title/distribution review remains a human pre-release requirement. This checkpoint does not make a clearance determination.
