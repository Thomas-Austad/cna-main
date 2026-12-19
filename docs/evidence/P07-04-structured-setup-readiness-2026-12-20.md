# P07-04 — Structured source-bound setup readiness

## Scope

Public baseline: `47f2064c424320146fc72a6d610a89af56cf0bda`.

This increment adds an authoritative, side-scoped readiness projection to the existing compiled hotseat view. It does not make the partial setup contract Start-eligible.

## Behavior

- The compiled `source-hotseat-view` output advances to v6. It derives readiness from the freshly verified hotseat contract and replayed session records.
- The selected side receives typed reason codes for an unrecorded modeled opening choice, an unresolved verified source choice, and incomplete source coverage. The opening-choice reason clears only after its corresponding accepted record is in the durable replay.
- Coverage reports the selected side's single-unit rows, supported and uninterpreted counts, and separately verified fixed-group count. It remains explicitly incomplete and Start-ineligible; the counts do not imply that unhandled rows are ready.
- The other side continues to receive only aggregate requirement counts and a complete/incomplete flag. No opponent reason references or setup details are included.
- The local shell strictly validates the v6 shape and reason consistency, renders own-side readiness, keeps the prior v5 command handoff working, and retains v1–v5 snapshot compatibility.

## Verification

- Compiled runtime integration: `compiled_hotseat_records_and_reopens_a_source_derived_first_line_truck_split` exercises a dynamically verified source contract, normal compiled save commands, a pending opening-choice reason, accepted choice, separate-process reopen, clearing only the recorded-choice blocker, continued incomplete coverage, unresolved source-choice status where present, side redaction, and Start rejection without changing saved bytes.
- Full `cna-runtime` locked offline suite: 29 passed, 0 failed.
- `cargo fmt --all -- --check`: passed.
- `cargo clippy --locked --offline --all-targets -- -D warnings`: passed.
- Client view tests: 13 passed; pinned Node/npm `npm run build`: passed.
- Traceability, SPI trace, rights inventory, and source-quarantine checks: passed.

## Limits

This is a structured partial-readiness report, not a complete setup matrix. Any source-bound choice not represented by a verified runtime model remains a blocker; Start remains unavailable. Exact-SHA hosted Windows and Ubuntu checks are required after publication.
