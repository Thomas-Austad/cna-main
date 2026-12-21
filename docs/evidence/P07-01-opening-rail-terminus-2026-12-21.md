# P07-01/#86 — opening rail terminus fact

## Scope and source basis

Baseline: public `main` at `4e0bb15d105836591587b7847faf6dc1168e2484`.

The Graziani's Offensive scenario directly pins `construction.railroad_ends` to
`D3714`. The pinned Group One rule source, §60.7, identifies Mersa Matruh
(D3714) as the railway's end; §60.9 identifies the Land-only abstraction.
The bundle-bound map and place catalogs resolve the ID, place name, Map D cell,
clear terrain, and village classification uniquely. The implementation accepts
this fact only for that scenario in Land-only mode and carries the source paths
and hashes into the compiled contract.

## Delivered behavior

The compiled side view exposes the endpoint as a fixed operational setup fact.
The local React view labels it separately from unit deployments and says that
it does not show a route or movement. A prior v10 contract lacking this field
continues to verify and reopens without gaining the endpoint. A changed endpoint
is rejected without rewriting the save. The contract remains partial and
Start-ineligible.

No rail routing, movement, capacity, construction, or full-scenario setup is
implemented or claimed. The rule trace marks §60.7 partial for this fact only.

## Verification

- `python -m pytest scripts/test_setup_contract.py -q -p no:cacheprovider` —
  32 passed (pinned local Python environment).
- `cargo test --manifest-path runtime/Cargo.toml --locked --offline --test source_bound_session compiled_hotseat_records_and_reopens_three_nonspendable_dummy_markers_after_real_supply -- --exact --nocapture`
  — 1 passed; compiled producer, save/reopen, legacy replay, both side views,
  and tampered terminal rejection were exercised.
- `npm run test:views` — 17 passed. `npm run build` passed with Node 24.22.3;
  the repository specifies Node 26.14.0, so the hosted platform jobs remain the
  exact-toolchain check.
- Ruff lint and formatting, Rust formatting, Rust Clippy with warnings denied,
  source verification, backlog validation, traceability validation, SPI trace
  audit, rights-inventory validation, and `git diff --check` passed.

Exact-SHA hosted Windows and Ubuntu CI must still be checked after publication.
No issue was closed.
