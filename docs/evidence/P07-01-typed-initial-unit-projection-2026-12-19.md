# Typed initial-unit projection — 2026-12-19

## Scope and source boundary

The source-bound hotseat adapter previously retained placement requirements
and verified map-cell identities, but it did not retain a typed initial unit.
The v5 producer now derives a narrow projection at runtime from the verified
content bundle, organization catalog, characteristics table, and existing
fixed-location resolution. It adds no scenario data, derived source values,
or source-specific checked-in fixture.

The supported shape is intentionally limited to one unique deployed row with
an explicit positive understrength mark, a single filled organization slot,
and no parent, children, equipment rows, assignment/replacement/shift state,
special classification, or weapon references. The mark supplies the current
TOE separately from the characteristics maximum. A source row with a missing,
ambiguous, or unsupported state is not projected; no maximum is substituted
for a current value. The runtime binds the result to the current scenario,
mode, bundle, source row, fixed requirement, and typed map cell.

Weapon-system points are explicitly marked `not-derived`; the empty list does
not mean the counter has no weapon equipment. Rows with explicit equipment
remain outside this projection until those points can be resolved safely.

## Durable runtime behavior

The compiler-side adapter turns the verified projection into an internal
typed `UnitState` plus separate organization, current-strength, maximum,
characteristic, and source-provenance fields. That value is retained in the
immutable source-bound session policy. Paired hotseat status reports coarse
side counts and map-cell count but does not print unit identities, locations,
or starting strengths for either side. A fresh process reruns the source and
map verifier and reconstructs the policy before reopening the save, so a
conflicting saved unit is rejected without rewriting the save. The CLI does
not print the initial-unit projection or its strength values. Legacy v3/v4
contracts still verify with no initial-unit state; v5 sessions remain partial
and Start-ineligible.

This is an initial-state projection only. It does not calculate terrain
legality, stacking, combat effects, other organization shapes, or complete
setup readiness. No rule-trace entry is marked implemented by this data
adapter.

## Verification

- `uv run --no-project --with pytest==9.1.1 --python 3.12 python -m pytest scripts/test_setup_contract.py -q -p no:cacheprovider` — **21 passed**.
- `python3 -m py_compile scripts/setup_contract.py scripts/test_setup_contract.py` — passed.
- Pinned scenario contract production and `verify-hotseat --json --resolve-map-cells` smoke — passed; the verified result included one supported initial-unit projection and typed map cells. The generated contract and resolver output remained in `/tmp` and are not committed.
- Ruff check and format on the changed Python files — passed.
- `content_bundle.py --check`, `scenario_manifest.py --check`, `oa_manifest.py --check`, upstream map build/seam/render checks, upstream data validation, rights inventory, traceability, SPI trace audit, backlog source verification/validation, and `git diff --check` — passed.
- The local environment has no Rust compiler. The pinned `rustfmt` component could not run by itself because the required LLVM runtime component was too large for the remaining temporary storage. Rust compilation, runtime integration, Rust formatting, and Clippy remain gated on exact-SHA Windows/Ubuntu Actions; report their result in the #86 issue follow-up.

The compiled integration test exercises initialization and separate-process
reopen, verifies that a source-derived current value remains distinct from the
maximum and corresponds to a map cell in the same verified bundle, checks
that CLI output does not expose those fields, and rejects a semantically
changed saved unit without mutating the rejected save. The test chooses from
the public validated catalog at runtime; it does not embed source-specific
values.
