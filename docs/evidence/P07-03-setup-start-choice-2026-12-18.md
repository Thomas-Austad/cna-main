# Generic setup-to-Start-to-first-choice handoff

## Scope

Tracked by [#88](https://github.com/Thomas-Austad/cna-main/issues/88), with the specific slice in the referenced issue comment. This adds a source-neutral command path to the existing compiled `cna-headless` executable and file-backed `DurableEventStore`. It defines no scenario, game rule, unit, location, game-data value, or player default. The only IDs and values in the acceptance fixture are synthetic.

The setup policy is immutable in a save: it declares two opaque sides, one side eligible for the first-order decision, and the exact required setup record IDs, owners, and allowed values. Its canonical fingerprint is bound to the save identity. Each accepted setup-record command stores an owned, allowed value as an event. Start checks the saved requirements and records during the same durable transaction. It reports missing IDs and publishes no generation if any are absent. A successful Start transitions exactly once to the choice state.

After Start, only the policy-designated side can choose `first` or `second`. The command derives the two-side acting order from that choice, records it and transitions to the active state in one durable transaction. Reopen replays the event log under the same policy and validates the resulting phase, records, chooser, preference, and acting order.

## Compiled interface

Every command repeats the same policy. Example (all IDs and values are invented):

```text
cna-headless session init --save-dir ./session-save --side side-a --side side-b --choice-side side-a --need placement.alpha:side-a:west,east --need placement.beta:side-b:north,south
cna-headless session record --save-dir ./session-save --side side-a --side side-b --choice-side side-a --need placement.alpha:side-a:west,east --need placement.beta:side-b:north,south --request-id record-alpha --expected-version 0 --actor side-a --record placement.alpha --value west
cna-headless session record --save-dir ./session-save --side side-a --side side-b --choice-side side-a --need placement.alpha:side-a:west,east --need placement.beta:side-b:north,south --request-id record-beta --expected-version 1 --actor side-b --record placement.beta --value north
cna-headless session start --save-dir ./session-save --side side-a --side side-b --choice-side side-a --need placement.alpha:side-a:west,east --need placement.beta:side-b:north,south --request-id start --expected-version 2
cna-headless session choose-order --save-dir ./session-save --side side-a --side side-b --choice-side side-a --need placement.alpha:side-a:west,east --need placement.beta:side-b:north,south --request-id choose-order --expected-version 3 --actor side-a --order second
cna-headless session open --save-dir ./session-save --side side-a --side side-b --choice-side side-a --need placement.alpha:side-a:west,east --need placement.beta:side-b:north,south
```

The resulting order is `side-b,side-a`. The alternate preference is independently exercised in a different disposable save.

## Local verification

Using Rust 1.100.1, a single build job, locked offline dependencies, and a separate Cargo target directory:

- `cargo test --manifest-path runtime/Cargo.toml --locked --offline` — **23 passed** (16 library, 2 headless-entry, 3 save-migration, 1 schedule-application, 1 setup/Start/choice subprocess test).
- `cargo test --manifest-path engine/Cargo.toml --locked --offline` — **34 passed**.
- Runtime and engine `cargo clippy --locked --offline --all-targets -- -D warnings` — passed.
- Runtime and engine `cargo fmt --all -- --check` — passed.
- Compiled `cna-headless --self-test` — passed with its existing output unchanged.
- Rights inventory, traceability, SPI trace audit, backlog structure validation, and `git diff --check` — passed.

## Acceptance coverage

`runtime/tests/session_handoff.rs` launches the compiled binary in separate processes and proves:

- incomplete Start identifies the missing setup requirement(s) and leaves the save directory byte-for-byte unchanged;
- before-Start, wrong-owner, disallowed value, changed-policy, stale-version, wrong-choice-side, repeated Start, repeated first-order commands, and a reused request ID reject without mutation;
- only complete, owner-validated setup records permit Start;
- Start records the transition once;
- both first/second preferences produce and persist their exact expected acting order;
- a new process reopens each save and reproduces the accepted state and save hashes.

## Provenance and limitations

This is a generic integration contract, so source/rule cases are not applicable: the acceptance fixture uses invented identifiers and values and does not assert a game rule. It does not provide a setup wizard UI, scenario-specific requirements, real scenario startup, or further turn actions. It does not close #88 or #27 and does not establish G2 or playability. The storage layer remains single-writer; this change does not add concurrent compare-and-swap or physical power-loss guarantees. The exact public commit and hosted Windows/Ubuntu run are recorded in the #88 issue comment after push.
