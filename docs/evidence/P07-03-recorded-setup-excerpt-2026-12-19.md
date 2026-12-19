# P07-03 — Recorded setup excerpt (2026-12-19 UTC)

## Scope

Issue: [#88](https://github.com/Thomas-Austad/cna-main/issues/88), linked to [#86](https://github.com/Thomas-Austad/cna-main/issues/86).

Baseline public `main`: `7b7e948fc3f03578905adeb9b56000418ceb5154` (exact Windows/Ubuntu CI run `50502996996` passed).

This change makes one read-only local snapshot easier to inspect after a compiled setup save is reopened. It uses existing validated fixed-group, map-hex, and truck-split projections. It adds no map artwork, scenario content, rule behavior, terrain/stacking determination, network behavior, or Start path.

## Behavior

- A fixed group appears in the compact setup excerpt only when its own requirement has a recorded value equal to the verified group hex. Each member is displayed at that recorded hex. Expected but unrecorded groups are labeled as not recorded in the existing list and are not drawn in the excerpt.
- A first-line truck split appears as an allocation only when the saved recorded value resolves to one of the verified offered choices at that same group and hex. While pending, the excerpt explicitly says no allocation is recorded; offered choices remain separate from saved allocation.
- The excerpt is scoped to `snapshot.own`, follows the existing side-switch clear behavior, and keeps the unauthenticated local-file warning. Opponent details are not rendered.
- The panel is a small text tile based on recorded IDs and the verified hex; it is not a full board, a map image, or a legality preview.

## Verification

- `cd client && PATH=/tmp/cna-node-v26.14.0/bin:$PATH npm run test:views` — **13 passed**.
- `cd client && PATH=/tmp/cna-node-v26.14.0/bin:$PATH npm run build` — passed with pinned Node 26.14.0/npm 11.21.3.
- Existing compiled integration `compiled_hotseat_records_and_reopens_a_source_derived_first_line_truck_split` — **1 passed**. For local browser verification only, a temporary test-harness hook captured its compiled pending view and separately reopened post-command view under `/tmp`; the hook was reverted and the captured source-derived files were removed.
- Chromium/Playwright local browser check on the built shell: pending snapshot showed the recorded group/hex and no assigned truck points; reopened snapshot showed the saved offered allocation at that hex; changing sides cleared the excerpt, and loading the previous side's file was rejected with no stale excerpt.
- `git diff --check` — passed. No new source-derived values, screenshots, or generated browser files were committed. No new rule case was implemented, so the rule traceability register is unchanged.

## Limits and remaining work

The snapshot is a local display handoff, not authenticated state. This excerpt does not establish full unit placement coverage, a complete map, terrain or stacking legality, Start eligibility, an active turn, or a playable scenario. Start remains unavailable until the existing full setup contract is completed and verified. The exact pushed-SHA Windows/Ubuntu checks and issue evidence are recorded in the linked #88/#86 comments after publication.
