# P07-01 direct opening-attachment projection

## Scope and source basis

Baseline public `main` was `eb2dd9a745cb9e595ea7e70e61be5ea0acc19dbb`, with
`origin/main` matching before edits. This increment extends the partial,
source-bound hotseat setup contract by one narrow row form: a directly authored
fixed-hex row containing one parent and one `attached` child, for Graziani's
Offensive Land-only. The producer accepts it only when the verified OA catalog
contains one matching active attachment relation, both counters are deployed,
and the child's assigned OA parent is present and distinct from the active
parent and child. The resulting contract binds both source locations and
digests to the same verified content bundle.

The projection preserves two different facts: the scenario's active attached
parent and the OA's assigned parent. It does not combine either counter's
strength, infer a value, or recursively add OA descendants. No counter values,
private material, scan text, assets or scenario fixtures were added. The
interpretation source is `vendor/cna/rules/scenarios/00-reading-scenarios.md`
§59.2; this change does not mark that rule as implemented in the trace
register.

## Acceptance evidence

The compiled source-bound integration test derives the contract from the pinned
scenario and OA, confirms the OA provenance pointer resolves to the exact
relation inside its nation file, records the fixed group, and reopens the save
in a separate process. The owning-side view preserves the active and assigned
parent fields; the other side's view contains none of the three identities.
Changed parent/source fields, a duplicate relation, and premature Start are
rejected without changing saved bytes. The Python producer tests also exclude
detached, `alone`, conflicting, and repeated-child forms.

## Checks

- `cargo test --manifest-path runtime/Cargo.toml --locked --offline --jobs 1` —
  32 passed across runtime unit, command, migration, schedule, handoff and
  source-bound integration suites. After tightening that integration's exact
  OA-pointer assertion and deriving the scenario location from the source row,
  the final focused test passed separately (1 passed).
- `cargo fmt --manifest-path runtime/Cargo.toml --all -- --check` — passed.
- `cargo clippy --manifest-path runtime/Cargo.toml --locked --offline --all-targets -- -D warnings` — passed.
- `cargo run --manifest-path runtime/Cargo.toml --locked --offline --bin cna-headless -- --self-test` — passed.
- `python -m pytest -q -p no:cacheprovider scripts/test_setup_contract.py` —
  28 passed; Ruff 0.17.3 lint and format checks passed.
- `node --test client/test/hotseatSideView.test.mjs` — 10 passed; `npm run
  build` passed with the locked package set. The local runtime used Node 24.22.3
  and npm 11.19.1; the project pins Node 26.14.0 and npm 11.21.3, so exact-SHA
  CI is still required for the pinned client toolchain.
- Traceability, SPI trace, rights inventory, pinned source, backlog structure,
  scenario manifest, content bundle and source-quarantine checks passed.

## Limits

The contract and session remain partial and Start-ineligible. This is not a
terrain or stacking check, a complete formation validator, full setup
acceptance, or a playable-scenario claim. The issue evidence is recorded on
#20 and #86 after exact-SHA CI; both remain open.
