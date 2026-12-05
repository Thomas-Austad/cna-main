# P02-10 cross-system transaction checkpoint

This is a partial, source-neutral implementation checkpoint for [issue #27](https://github.com/Thomas-Austad/cna-main/issues/27). It does not complete the issue or pass G2. It uses only opaque synthetic inventory, resource, actor, and phase identifiers; it introduces no game rules, source-derived values, map data, or third-party text.

## Baseline and scope

- Baseline: public default `main` at `9715d9e09199c898aba68425cc310a61711dfa10`; exact-SHA Actions [run 47557472490](https://github.com/Thomas-Austad/cna-main/actions/runs/47557472490) passed on Windows and Ubuntu before this change.
- The P01-07A, P01-09A, and P01-10A stage evidence required by #27 is recorded in `docs/evidence/P01-staged-prerequisite-readiness-2026-12-04.md`. This does not claim completion of the open parent issues #14, #16, or #17.
- The prior runtime exposed inventory transfer and phase advancement through the same durable store independently, but had no cross-system transaction combining them. This checkpoint adds reusable event builders/reducers and exercises both event types in one `DurableEventStore::transact` call. It changes no dependency edge, parent acceptance, gate, or issue state.

## Reproduction and results

From `runtime/`:

```sh
cargo fmt --all -- --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo run --locked --bin cna-headless -- --self-test
```

All commands passed locally on Linux. The locked runtime suite reported 12 passing tests across the library, compiled headless entrypoint, migration, and schedule-application tests. The compiled entrypoint printed:

```text
headless command/phase/inventory/cross-system/save/replay transaction boundary passed
```

The integrated synthetic transaction moves 3 tokens from balance 9 to 1 and advances `start` to `middle`; the independently asserted committed result is balances 6 and 4 at `middle`. A pre-publication interruption on the next transfer-plus-phase batch leaves state, event history, versions, sequence, serialized save, and save generations unchanged. Retrying that request commits balances 4 and 6 at `end`. A later batch that first transfers resources and then requests an illegal backward phase transition is rejected atomically, with no state or save generation change. Repeating the first request is deduplicated; a stale-version request is rejected. Reopening the committed save reconstructs the exact state, events, version, sequence, canonical hash, and canonical save JSON.

## Limits and remaining acceptance

- Hosted CI on the implementation commit must still pass on Windows and Ubuntu; record its exact SHA and run before treating this checkpoint as remotely verified.
- The pre-publication interruption is a deterministic in-process fault injection, not a process-kill or power-loss test. Existing evidence also documents single-writer behavior and the unsupported Windows parent-directory sync boundary; neither is upgraded here.
- All combined-state values and policies are synthetic. This does not exercise an authoritative game command, resource rule, real phase effect, game save migration, or source-mapped rule case. No player-facing or scenario acceptance is claimed.
- The original #27 acceptance and required issue evidence are broader than this slice. Keep #27 open; likewise do not claim #22, #24, #17, or G2 complete. The existing mandatory pre-release rights/title review remains unchanged.
