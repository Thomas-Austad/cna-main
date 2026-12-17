# Persistent headless phase command — 2026-12-17

## Scope and provenance

- Issue: [#27](https://github.com/Thomas-Austad/cna-main/issues/27), bounded delivery slice in the issue comment ending `7807977630`.
- Baseline: public `main` at `f59148a3250b735e0dc1c99f5b4eb0c598dc2669`.
- This adds a CLI path to the existing `phase_command` and `DurableEventStore` APIs. It adds no phase sequence, game effect, scenario, game data, rule interpretation, dependency, or third-party source. Phase IDs and edges are caller-supplied synthetic policy; no SPI case is claimed.

## Command path

The compiled `cna-headless` binary retains `--self-test` and adds `phase init`, `phase open`, and `phase advance`.

Example synthetic policy (repeat the `--phase` and `--transition` options for every invocation):

```text
cna-headless phase init --save-dir ./phase-save --initial phase-a --phase phase-a --phase phase-b --phase phase-c --transition phase-a:phase-b
cna-headless phase advance --save-dir ./phase-save --request-id request-1 --expected-version 0 --from phase-a --to phase-b --phase phase-a --phase phase-b --phase phase-c --transition phase-a:phase-b
cna-headless phase open --save-dir ./phase-save --phase phase-a --phase phase-b --phase phase-c --transition phase-a:phase-b
```

`init` requires a new save-directory path and writes the initial version-zero generation. `advance` requires an explicit request ID and expected version and calls `apply_phase_command`; `open` replays the latest generation with `load_phase_state`. The policy's canonical fingerprint is bound to the synthetic save identity, so a changed policy cannot replay that save. The caller supplies the policy again on every invocation. CLI IDs are limited to ASCII letters, digits, `.`, `_`, and `-`; the runtime `OpaquePhaseId` API is unchanged.

This command uses only a synthetic bundle identity for the caller-defined phase policy. Its zeroed source-pin fields do not identify or validate a game content bundle.

## Compiled subprocess acceptance

`runtime/tests/headless_entry.rs::compiled_phase_cli_persists_rejects_stale_and_out_of_order_and_reopens` launches the compiled binary in separate processes and checks:

1. Initialize a new directory at version 0 / `phase-a`, then open it in another process.
2. Publish the allowed `phase-a -> phase-b` command at expected version 0; another process opens version 1 / `phase-b`, and its state/save hashes exactly match the accepted command's output.
3. Reject a stale version-0 request and an unlisted `phase-b -> phase-c` edge. Each leaves all save-directory entry names and file bytes identical to the accepted generation.
4. Reject replay under a changed transition policy and reject reinitializing the existing directory, both without save mutation.

## Local verification

Using pinned Rust 1.100.1, locked dependencies, offline mode, one build job, and a separate `/tmp` target:

- `cargo test --manifest-path runtime/Cargo.toml --locked --offline` — **22 passed** (16 library, 2 compiled-entry, 3 migration, 1 schedule-application).
- `cargo test --manifest-path engine/Cargo.toml --locked --offline` — **34 passed**.
- `cargo clippy --manifest-path runtime/Cargo.toml --locked --offline --all-targets -- -D warnings` — passed.
- `cargo clippy --manifest-path engine/Cargo.toml --locked --offline --all-targets -- -D warnings` — passed.
- `cargo fmt --manifest-path runtime/Cargo.toml --all -- --check` — passed.
- `cargo fmt --manifest-path engine/Cargo.toml -- --check` — passed.
- `cargo run --manifest-path runtime/Cargo.toml --locked --offline --bin cna-headless -- --self-test` — passed with the existing output unchanged.
- `python3 scripts/rights_inventory.py validate` — valid (28 components, 7 tracked/proposed assets reviewed).
- `python3 scripts/traceability.py validate` — valid (145 task/issue links, 1,736 source cases).
- `python3 scripts/spi_trace_audit.py --check` — valid (1,736 cases, 0 unclassified).
- `git diff --check` — passed.

The new command accepts only the caller-supplied phase policy. It does not apply authoritative game phases or resource effects, and it does not close #27, complete P02-07, establish G2, or make a scenario playable. The existing store remains single-writer; simultaneous multi-process compare-and-swap and physical power-loss guarantees are not established by this CLI test. Exact-SHA hosted CI will be recorded in the #27 delivery comment after push.
