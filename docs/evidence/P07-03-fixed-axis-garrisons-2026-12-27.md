# P07-03 / #88 and #86 — fixed Axis garrison batch

Baseline: public `main` `6418638a71778ef7682323544282eb9c2e05e95e`.

The Graziani's Offensive Land-only source rows 11, 13, 15 and 17 now
produce four source-verified, forced single-hex confirmations. Three whole
OA garrisons contain four, four and six deployed independent members;
the remaining row is one directly listed deployed counter. In all, 15
unique member IDs resolve without overlapping other opening rows. Their
ordered command membership is the canonical OA catalogue order, which
is deterministic and independently checked against the complete source
formation. No new command or view version is needed: v4 fixed group and
v5 typed fixed unit confirmations already work with v16 owner snapshots.

- Benghazi: canonical A4827, four members. The scenario annotation explicitly
  records the printed B4827 discrepancy and identifies the canonical place
  at A4827; the named place catalogue and formation identity agree, and
  accepted R-136 independently uses A4827 for Benghazi.
- Derna: B5925, four members.
- Giarabub: C1014, six members.
- Fort Maddalena: C3019, one member, with the source spelling annotation.
  Its existing initial-unit projection now uses the explicitly authored OA
  understrength mark of two TOE points, not an inferred value.

Sources: `vendor/cna/data/scenarios/grazianis-offensive.json`,
`vendor/cna/data/oa/it.json`, `vendor/cna/data/map/places.json`,
`vendor/cna/data/map/hexes.json`,
`vendor/cna/rules/scenarios/00-reading-scenarios.md` (§59.2),
`vendor/cna/rulings/R-189.md` and `vendor/cna/rulings/R-136.md`.
Rule §59.2 places an explicitly named garrison sheet without a single HQ
whole. The accepted R-189 distinguishes forced single-cell placements from
player-selected hexes. This scope records only what the source forces; it
does not calculate total stacking points or a future stacking allowance,
guess any missing garrison markers, strength or supply data, or weaken the
full setup/Start fence.

## Actual private browser-to-save acceptance

Rust 1.100.1; locked Python 3.12; Node 26.14.0 and Chrome for Testing
headless shell 151.0.7922.34 via Playwright. A disposable compiled
Graziani Land-only save loaded the selected Axis view. Each of the three
fixed group confirmations and the fixed single-counter confirmation was
submitted by its browser control; all four returned HTTP 200 with exact
source-bound location and membership. The saved store advanced from version
0 to 4. A separate compiled process reopened the records; stale and
wrong-side commands returned 409 and 400 with byte-identical saved trees.
Explicit handoff cleared the previous owner's details, and the opposing
compiled view contained none of the 15 member identities. No command
download or browser script error occurred. Start remained unavailable.

The immediately preceding actual producer was extracted from the baseline
commit and independently produced its own previous contract. The changed
verifier accepted it and the compiled runtime initialized/reopened the
unchanged earlier v16 view without the new requirements.

Focused compiled integration passed (381.97 seconds), covering all four
confirmations, full-group and wrong-hex rejection, prior Tripoli commands,
save/reopen and side isolation. The unchanged remaining full locked runtime
suite passed 20/20 source-bound cases (740.68 seconds), including the actual
historical 6ec producer and both-side bundle; other runtime targets passed.
All 21 source-bound cases passed on the same exact patch. The 38 Python source-contract cases
passed across the suite and historical-object rerun; 20 client tests,
production build, nine bridge tests, 29 CI/project guards, source
verification, rights inventory, traceability, SPI and self-test passed.

#86 and #88 remain open; complete setup, the first legal turn and scenario
play remain unverified. No release or public playable artifact was made.
