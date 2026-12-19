# P07-01 directly detached opening counter

## Scope and source basis

Baseline public `main` was `f82e9cda9160845d8e4ffb78bcd920baf0e029ed`,
with `origin/main` matching before edits. This increment extends the existing
partial source-bound Graziani's Offensive Land-only setup projection by one
additional directly authored fixed attachment row. It does not expand an OA
subtree or derive combat strength, terrain legality, stacking capacity or full
setup readiness.

The pinned scenario makes both sides of the relationship explicit. Its Axis
deployment row at `/sides/axis/deployments/1` places the Cirene HQ at C4120 and
lists LXIII(L) directly as attached. The OA record assigns that counter to the
Aresca HQ, whose scenario row at `/sides/axis/deployments/4` is at C3919 and
lists LXIII(L) as detached. The OA attachment table independently links the
counter to Cirene. The producer now requires exactly one matching nominal
parent detachment in the same side's opening scenario source before it emits
this type of attachment group; absent or ambiguous detachment evidence is
rejected. The output preserves the actual active parent, nominal assigned
parent, unit identity and active group's authored location separately. It does
not represent the counter as a resident of Aresca's detached source row.

The existing I(M) attachment remains supported. To keep this deliverable
bounded, the partial projection admits at most the first two qualifying
source-ordered
rows of this exact type. This is an implementation coverage boundary, not a
game rule and not a claim that other directly authored attachments are absent.
`fixed_groups.complete` and `start_eligible` remain false. No source data,
scan, artwork, private ancestry or new force table was added.

## Acceptance evidence

The compiled source-bound integration derives the actual contract and verifies
the OA provenance pointer against the pinned OA file. It checks the scenario's
unique detached-parent entry and distinct authored locations, confirms the
counter appears in exactly one active group, records the group in a disposable
save, and reopens it in a separate process. The owning-side view retains active
and assigned parent identities; the opposing-side view contains neither. A
wrong-side command, second placement, altered active or assigned parent, source
pointer/hash, owner or location, duplicate relationship and premature Start
are rejected without changing saved bytes. Python producer tests reject
missing and ambiguous detachment entries as well as detached, `alone`,
conflicting and repeated-child forms.

## Checks

- `cargo test --manifest-path runtime/Cargo.toml --locked --offline --jobs 1` —
  **32 passed** across the runtime unit, command, migration, schedule, handoff
  and source-bound integration suites.
- Focused compiled test
  `compiled_hotseat_reopens_detached_counter_with_roles_and_redaction`
  — **1 passed**.
- `cargo fmt --manifest-path runtime/Cargo.toml --all -- --check` — passed.
- `cargo clippy --manifest-path runtime/Cargo.toml --locked --offline --all-targets -- -D warnings` — passed.
- `cargo run --manifest-path runtime/Cargo.toml --locked --offline --bin cna-headless -- --self-test` — passed.
- `pytest -q -p no:cacheprovider scripts/test_setup_contract.py` — **28 passed**;
  Ruff lint and format checks passed.
- Backlog/source verification, traceability, SPI trace, rights inventory,
  content bundle, scenario manifest, OA manifest and source quarantine checks
  passed.
- Exact-SHA Windows/Ubuntu CI and issue evidence are pending until push.

## Limits

This remains a partial opening-state projection, not a complete formation
validator or implementation of all §59.2 behavior. The rule trace is not marked
complete. No actual strength, subordinate expansion, terrain/stacking
acceptance, complete setup, Start, active turn or playability is claimed.
Issues #20 and #86 remain open; see the final evidence comment after CI.
