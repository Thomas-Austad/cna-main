# The Campaign for North Africa — Video Game Development Roadmap

**Version:** 1.0 | **Date:** November 26, 2026 | **Target:** faithful, unofficial, rules-enforced operational wargame

## 1. Executive direction

Build a 2D, turn-based, deterministic simulation in which the computer handles state, bookkeeping, phase enforcement, tables, calculations and validation, while players still make the same meaningful decisions required by the tabletop rules. A digital game is not a map viewer, a PDF browser, or an AI that narrates plausible outcomes. Every movement, supply expenditure, aircraft assignment, organizational change, combat result and victory condition must be backed by an executable, testable rule.

Recommended release: Windows and Linux desktop-friendly local web application, offline hotseat and private network multiplayer, solo play against a rules-constrained computer opponent. Default game mode is the complete Land + Air + Logistics game; optional original abstract combinations are retained. Start with private, noncommercial development. Public title, rights and distribution review are mandatory before any external release; the owner's 2026-12-04 decision places that review at the pre-release gate. Do not add real-time gameplay, 3D graphics, monetization, fictional campaigns, or an LLM dependency to the first release. These are proposed product decisions, not requirements the user explicitly supplied. AI and network play are separate deliverables and must not delay a playable hotseat prototype.

### Owner gate decision (2026-12-04)

The owner selected **“Continue privately; require review before release”** in response to the explicit question of when public title and distribution review is required. See [P00-05 owner gate decision evidence](../evidence/P00-05-owner-gate-decision.md). Private, noncommercial engineering may proceed once the remaining applicable private-development checks are satisfied: approved scope, verified pinned source, completed reuse assessment, current component/provenance/notice inventory, exclusion of unresolved assets from game packages, and private repository controls. This decision does not clear rights, title, marks, distribution, playtests, or any asset for external use. Human review and explicit clearance remain a release prerequisite.

On 2026-12-04 the owner also directed: “Bypass the benchmark and resume the autonomous development of this game.” The target-PC renderer benchmark and performance-budget measurement are deferred from private implementation to P11-10/G11. No target measurement or performance acceptance is inferred. The rest of the approved scope, source, reuse, private inventory/notice, excluded-asset, repository and software-quality gates continue to apply. P00-05 remains the mandatory human pre-release gate.

## 2. Source audit and authority

Reviewed archives: `Campaign_for_North_Africa_Print_and_Play.zip` and `cna-main.zip` (source snapshot `c8769224721feb252cef530a2099cb44efbd6f28`, dated 2026-11-09). The first contains 23 PDFs, 988 pages including optional references; the second contains the machine-readable data and written specifications. The print adaptation is not executable and is not itself evidence of original-box fidelity. The upstream `README.md` explicitly excludes engine, server and UI from that repository's scope; `AGENTS.md` describes a separate `cna-engine` Rust project consuming the repository. Its code and licensing were not supplied or independently verified. A separate public project, CNA Agent Sim, also merits evaluation: https://tangled.org/glassparency.bsky.social/cna-agent-sim/tree/main. Its existence does not establish completeness or reusability.

### 2.1 Component migration inventory

| Print package (filenames shortened) | Machine-readable authority | Digital implementation |
|---|---|---|
| 00 START HERE, 19 Source and Coverage | README, LICENSE*, ATTRIBUTION.md, EXTRACTION.md, rules/coverage.md | Credits, version manifest, in-game handbook, fidelity policy |
| 01 full map, 02 tiled map, 03 Malta, 04 legend | data/map/{hexes,hexsides,seams,sheets,places,regions}.json; tools/map_geom.py; tools/map_render.py | Interactive hex graph, independent art, terrain overlays, geographical search |
| 05–07 named counters; 13–14 organization; 21 ID index | data/oa/{cw,de,it}.json; unit-characteristics, weapon-systems, formation-organisation, max-attachments | Stable unit definitions, dynamic TOE, HQ organization, sprites and roster UI |
| 08 and 08b auxiliary, aircraft, fleet and SGSUs | aircraft-characteristics, cw-fleet-schedule, axis-coastal-ships, printed-flak, truck-characteristics; air rules | Runtime-generated entities, ship and aircraft registries, state badges |
| 09 Land Rules | rules/*.md, relevant table schemas | Land rule modules and ordered turn state machine |
| 10 Air Rules | rules/air/*.md | Mission planning, air combat, bases, pilot and aircraft maintenance |
| 11 Logistics Rules | rules/logistics/*.md | Four-resource ledger, truck loads, convoys, ports and water system |
| 12 Reference Tables | data/tables/*.json, data/errata/*.json | Typed lookup API, post-errata table viewer, auditable calculations |
| 15 Scenarios | data/scenarios/*.json; rules/scenarios/*.md | Inheritance, legal placement solver, setup workflow, victory and campaign end |
| 16 Reinforcement and Calendar | calendar, reinforcement-schedule, air-reinforcement-schedule, axis-air-reinforcement-schedule, pilot-arrival | Dated event queue, arrivals, withdrawals, production and replacement pools |
| 17 Errata and Rulings | rulings/, data/errata/, rules/changes.md | Immutable, selectable ruleset profiles and interpretation traceability |
| 18 Off-map boards and trackers | off-map-distances, air-off-map-distances, fixed-air-facilities, convoy-lanes; rules | Typed off-map locations and transit queues; turn and phase UI |
| 20 Player Record Sheets | Rules plus ledger field requirements | State projections, reports, queues, hidden information, exportable records |

Validated source facts: 7,073 hexes; 4,365 stored hexside records (not the entire adjacency graph); 1,024 named unit records; 78 table JSON files (79 generated table pages including the index); nine scenario files; 111 game turns, each with three operations stages; 52 rows in the logistics sequence table; 81 weapon-system table rows. Reran `python tools/check_data.py` (0 errors) and `python tools/check_coverage.py --sections 1-65` (1,736 accounted for, 1,572 primary, 164 omitted, 0 uncovered). These are source-data/documentation checks, not engine conformance results. The print counter IDs and the one-sided marker artwork are adaptation conveniences, not canonical identifiers. Print guide states unresolved unit ID codes, Axis BR20 reinforcement count, provisional rulings, some unverified naval/AA ratings, and physical marker quantities that do not reproduce the original inventory. A full scenario playtest has not been completed.

### 2.2 Authority and fidelity contract

Use pinned source JSON plus validated overlays and the corresponding restated rule text as the first executable specification. Never silently infer a rule from a printable chart layout. Distinguish source facts, official errata, accepted community rulings, variants, new design conveniences, and unresolved questions. In particular, a source rule omitted as a heading is not a missing mechanic; a rule omitted because it concerns physical bookkeeping might still represent an observable requirement. Review all 164 omissions individually. Do not treat accepted community rulings as official errata. If an unresolved issue changes a legal action or result, make it a blocking fidelity issue or an explicit, clearly labeled experimental ruleset option. Do not fabricate statistics or silently fill nulls.

Retain each rule case reference (`CNA1979:8.37`), data ID, source hash, applicable E-/R-/V- identifiers and linked tests. The included Rule_Traceability_Register.csv is an initial list of case badges extracted from the exact uploaded Markdown. It deliberately marks implementation unassessed; it is not an implementation checklist that has already passed. Populate the owner, code, tests and disposition as work progresses.

Source licensing: rules/rulings/docs CC BY-SA 4.0; data CC0; code/tools/site/tests MIT, to the extent rights are held, per supplied LICENSE. Retain attributions, license texts and modification notices when redistributing. Source states no legal review has occurred. Use original graphics and neutral UI; don't copy the 1979 trade dress or unlicensed scans or art. Complete human rights/title and distribution review before any external release; no review or clearance is implied by private development.

## 3. Product architecture

### 3.1 Recommended technology choices (proposed, not installed or tested)

First perform a reuse spike. If the referenced Rust engine is accessible, licensed and passes conformance tests against the pinned source, prefer extending it rather than reimplementing rules. If not, a sensible baseline is a Rust simulation core, JSON Schema validation/import utilities (reuse Python source tooling), a local Rust service using a typed HTTP + WebSocket API, React/TypeScript UI with a Canvas/WebGL hex renderer, and SQLite for local single-host games. Package the UI as a Tauri desktop shell only after the browser build works, with a separate self-hosted server mode. Select exact stable versions and dependencies at implementation time and lock them. This is a proposed stack, not a claim that upstream has these UI/server components. A TypeScript-only stack is acceptable if the reuse audit demonstrates materially better fit; don't combine multiple competing simulation engines.

Keep the core deterministic and independent of UI, database, filesystem, network, wall clock and ML. Use typed domain IDs, checked integer or exact rational/fixed-point quantities where required; specify rounding per rule. Avoid floating-point drift in supply or combat. Make a single authoritative rules engine resolve every command, including commands issued by AI or remote clients. A server is authoritative even in local play; one process can host local matches. Clients never calculate final results or receive hidden information they are not entitled to see.

### 3.2 Proposed repository layout

```text
cna-video-game/
  AGENTS.md                    # development constraints and definition of done
  README.md                    # bootstrap, launch, test and release instructions
  LICENSES/                    # code, source text, data, graphics and notices
  vendor/cna/                  # pinned source snapshot, immutable by default
  docs/architecture/           # ADRs, state machine, protocol, threat model
  docs/rules/                  # rule traceability, gaps, decisions, examples
  docs/product/                # UX flows, scenarios, tutorial and release gates
  crates/cna-data/             # validation, overlay application, typed import
  crates/cna-domain/           # IDs, quantities, entities, state/invariants
  crates/cna-rules/            # pure legal actions and resolution modules
  crates/cna-engine/           # command dispatch, state transitions, RNG/replay
  crates/cna-ai/               # policy via the same legal command surface
  crates/cna-server/           # auth, persistence, multiplayer projections
  apps/client/                 # map, orders, ledgers, handbook, menus
  apps/desktop/                # optional installable local wrapper
  tests/fixtures/              # validated scenario snapshots, dice, expected events
  tests/conformance/           # rule case, scenario and campaign tests
  tests/e2e/                   # real player journeys and security/visibility
  tools/                       # import, compare, test reports, release builds
  assets/                      # original art, icons, fonts under suitable licences
```

### 3.3 State and transaction contract

Separate static definitions (hex, edges, units, weapons, aircraft, tables, scenarios) from mutable state (location, parent, current TOE, morale, cohesion, CPA/CP spent, reserve, training, damage, supplies, visibility, prisoners, pilot readiness, orders, objectives). Units can be on map, off map, in transit, awaiting arrival, withdrawn, captured or destroyed as appropriate. Preserve source IDs; use separate unique runtime entity IDs for multiple trucks, aircraft, pools or detachments. Do not use print serials as database primary keys.

`GameState` owns scenario ID, immutable content/ruleset hashes, calendar, stage/phase/substep, acting seats, initiative, weather, private orders, ledgers, map changes, events, RNG state and victory. `Command` has game ID, authenticated actor, unique request ID, expected version, type and typed payload. Resolve against a snapshot: authenticate -> legal phase/seat check -> entity/target validation -> costs and preconditions -> dice if required -> produce ordered events -> apply atomically -> invariants -> persist -> send redacted updates. Rejected commands do not mutate state or consume random numbers. Commands needing simultaneous commitments are locked until legal reveal; commit privately, then resolve when all required submissions arrive. Allow undo only before commitment or explicitly as a shared adjudicated action, never to reroll outcomes.

Event log examples: `UnitMoved`, `CPSpent`, `SupplyTransferred`, `BreakdownResolved`, `AircraftAssigned`, `BarrageCommitted`, `DiceRolled`, `LossAllocated`, `PhaseAdvanced`. Include rule references and a calculation trace without leaking hidden values. Save snapshots plus append-only event history, schema version and content hashes; reproduce canonical state using snapshot/replay. A seeded RNG and fixed ordering guarantee reproducibility across platforms. Store dice details privately until the rules permit visibility. Separate UI draft orders from committed game actions.

## 4. Implementation work breakdown

Execute phases in dependency order. Every numbered work item is a candidate GitHub issue or epic, split further if it cannot be independently tested. “Done” means implemented, peer-reviewed or independently checked, tested with an applicable rule fixture, and documented; it does not mean a placeholder screen or passing compilation. Each issue should identify inputs, outputs, relevant cases, dependencies, edge cases and acceptance criteria. Gate numbers refer to the end of each phase. Do not advance beyond a blocked gate by reducing fidelity.

### Phase 0 — establish product scope, reuse and licensing (no dependencies)

- **P00-01** Create a private repository, record project goals, non-goals, supported platforms, player counts to verify, all nine scenarios and the four module combinations. Define full-fidelity release separately from a land-only alpha. Acceptance: a signed-off scope matrix distinguishes required, staged and deferred capabilities.
- **P00-02** Pin both reviewed archives by SHA-256; unpack the source into a vendor directory without modifications. Keep printable PDFs as reference/test artifacts only. Record provenance and file hashes. Acceptance: reproducible import from exact snapshot on a fresh machine.
- **P00-03** Locate the separate `cna-engine` repository referenced by `AGENTS.md`, inspect license, dependency lock, source pin, architecture, supported rules and issues. Build offline if possible; run tests and inspect actual behavior, not just README claims. Check whether its ruling switch values correspond to current R-number options. If unavailable, record that and move to the fallback stack.
- **P00-04** Evaluate CNA Agent Sim separately; check license, data provenance, dependencies, unfinished historical scenario tests, user interfaces and determinism. Run a small legal-turn demo only if authorized code is accessible; compare rules and source provenance. No code merging without permission and license compatibility. Acceptance: reuse decision ADR with measured evidence, reject/extend/fork decision and fallback.
- **P00-05** Inventory licenses and trademarks; track all source and generated art, fonts, sounds, libraries, documentation and assets. Preserve source license texts and attribution. Decide private working title and require review before publishing. Acceptance: per-component rights manifest; no original copyrighted art or text copied outside applicable licenses. The owner's 2026-12-04 gate decision permits private work after technical private-development checks; external rights/title and distribution review remains mandatory before release and does not become an engineering clearance.
- **P00-06** Create GitHub milestones and labels (`rules`, `data`, `engine`, `UI`, `network`, `AI`, `QA`, `blocked-fidelity`, `licensing`). Import the traceability register and use issue IDs in tests and commit messages. Enable CI and required review/merge checks, or equivalent controlled direct-to-main gates if a solo workflow is chosen. Acceptance: any issue can be traced to a rule or product requirement.
- **P00-07** Decide exact stack, versions and target hardware. Select one architecture and measure a hex-map renderer prototype on the user's target PC. Define local-only default network posture, supported resolutions and memory budgets. Acceptance: ADR and runnable hello-world skeleton. **Owner amendment (2026-12-04):** target-PC renderer measurement and performance-budget measurement are deferred to P11-10/G11, are explicitly unverified, and are not a prerequisite for private engineering. This is not a waiver; no target-performance result or memory budget may be claimed. The selected versions, local-only shell, and design viewport are recorded in `P00-07-architecture-proposal.md`.

**Gate G0:** approved product baseline, evidence-based reuse decision, pinned sources, technical private-use component/provenance/notice inventory, and repository ready. These checks can authorize bounded private, noncommercial engineering only; they do not clear external use. Human rights/title and distribution clearance is a separate mandatory pre-release gate. P00-07's selected stack, local-only posture and runnable private shell are technical prerequisites. The target-PC benchmark and performance budget remain deferred and do not block private G1 implementation; the P00-07 tracking issue stays open until its pending measurement evidence is actually produced. Do not claim target performance or a memory budget. No speculative full-engine rewrite before the reuse audit.

### Phase 1 — data ingestion and fidelity inventory (G0)

- **P01-01** Run upstream data/schema validation, map checks and coverage checks in clean CI. Preserve command logs and expected counts. Run upstream pytest with required dependencies; document tests needing external scans rather than faking successful results. Acceptance: data validator returns zero errors, coverage totals match snapshot, all locally runnable tests pass.
- **P01-02** Create a manifest of all 78 tables, schema paths, keys, row counts, types, sources, overlay targets and consuming modules. Generate typed loaders with strict enum handling; reject unknown or incompatible fields with actionable paths. Acceptance: every JSON table has a tested reader and a named consumer or explicit documented non-runtime disposition.
- **P01-03** Apply RFC 6902 errata overlays once to original base tables; retain the unmodified base for audit. Reproduce expected post-errata outputs and fail on missing paths, double application or contradictory patches. Acceptance: snapshot comparison for each E-item and table viewer displays effective values.
- **P01-04** Verify generated map records against raw sheet extracts and correction patches. Rebuild in upstream order (`map_build`, `map_seams`, `map_render`; relevant site artifacts as needed). Never apply corrections a second time to already built JSON. Acceptance: generated data matches snapshot or difference has approved provenance.
- **P01-05** Import all `oa` formations and special records (Rommel, desert raiders, San Giorgio); validate IDs, national characteristics, parent relationships, fills/fills_part, replaces/assigns/shifts, TOE weapon names and arrivals. Avoid forcing HQs into a generic combat unit shape. Acceptance: reconcile 1,024 named records and explain special cases, no dangling references.
- **P01-06** Import all nine scenarios, including `extends`, partial overrides and deployment constraints. Implement an explicit inheritance merge contract and fixtures (lists may need replacement or patch semantics, not naive deep merge). Detect cycles and unresolved references. Acceptance: every scenario produces a complete normalized setup or explicit blocked-data report.
- **P01-07** Import reinforcement, withdrawal, production, calendar, aircraft and pilot schedules. Normalize game turn / opstage without losing original notation; preserve national and faction distinctions. Acceptance: each event fires exactly once at its designated phase and references valid entities.
- **P01-08** Parse every `::: spi`, `::: spi-omit`, `::: spi-ref` badge; audit omissions. Add trace columns for module, implementation status, tests, rule version, ruling choices and evidence. Acceptance: no unclassified omission and no primary case duplicate or missing; distinguish documentary from executable requirements.
- **P01-09** Resolve missing national ID codes, weapon aliases, BR20 discrepancy, ship/flak ratings, SGSU CPA and any ambiguous numeric fields. Use authorized source evidence and upstream rulings. Record a decision for each conflict; use a typed unresolved state instead of invented zero. Acceptance: no unresolved value can enter a rated calculation without a surfaced blocker/approved experimental decision.
- **P01-10** Establish data-update pipeline: compare old/new manifests, pin new revisions only after conformance and license checks, preserve older save-compatible bundles. Generate deterministic canonical content hash, schema version and migration reports. Acceptance: identical inputs produce identical hash and an incompatible change fails CI until addressed.

**Gate G1:** all source data imports deterministically; every reference resolves or is explicitly quarantined, and the fidelity register is ready to drive development.

### Phase 2 — domain engine, deterministic clock, persistence skeleton (G1)

- **P02-01** Define typed IDs (hex, unit definition/runtime, side, nation, weapon, aircraft, location, phase, player). Distinguish Commonwealth (`cw`) from Axis coalition (`it`, `de`). Define exact units of quantity and rounding; use data-driven national tables. Acceptance: invalid types/negative balances are rejected at boundary.
- **P02-02** Define locations as graph nodes, not strings: hex, off-map holding box, ship/air base, transit, pool, destroyed, withdrawn and captured states as relevant. Build validated state constructors. Acceptance: each runtime entity has one valid location and cannot be simultaneously on map and in transit.
- **P02-03** Implement ground unit state: HQ/echelon, parent, actual strength points by weapon type, TOE maxima, morale, cohesion, training, motorization, CP allowance/spent, position, reserve, breakdown/recovery status, supply inventory. Acceptance: invalid strengths, duplicate parents, illegal attachments rejected; current state differs from historical definition without modifying it.
- **P02-04** Define aircraft, pilots, SGSUs, fleet ships, coastal ships, trucks, cargo, supply dumps, construction sites, wells, pipelines, rail segments, minefields, prisoners, wrecks and objectives. Add them incrementally when required, with separate entity types rather than a catch-all status map. Acceptance: data serialization round trips every implemented type.
- **P02-05** Implement calendar and exact 111-turn / three-stage clock, including scenario starts mid-turn/stage and early ends. Separate turn-level, joint and player-specific substeps. Preserve original phase letters A–H, J–L (no I). Acceptance: test all stage and turn transitions, scenario boundaries and last-turn termination.
- **P02-06** Implement initiative roll with calendar/national ratings, tie rerolls and scenario-fixed first-turn initiative; stage-by-stage first/last declaration; Player A/B positions are not permanent faction identities. Acceptance: consecutive half-stages possible when initiative holder changes choice; scripted dice reproduce expected example.
- **P02-07** Build explicit phase state machine with substeps and pending-response queues. Encode land-only sequence and full logistics sequence table, with air/logistics switches and their differing abstract rules. Organization subsegments allow permitted order choices; repeated G movement-combat cycles never skip breakdown/combat/reserve release. Acceptance: golden phase traces for all four combinations; no out-of-phase command is accepted.
- **P02-08** Build legal command registry and `validate` / `resolve` / `apply` separation. Return machine-readable error codes, missing decisions and legal alternatives. Enforce phase, player, entity, visibility and resource preconditions on the authoritative engine. Acceptance: illegal commands produce no events or mutation.
- **P02-09** Implement seeded deterministic RNG and injectable test dice stream. Serialize algorithm/version and position; record each roll's rule purpose. Do not use wall time or UI random for simulation. Acceptance: same start/commands/dice produce same events and final hash across supported platforms.
- **P02-10** Implement transactional event log, stable ordering, invariant checks, canonical state hash, save/load/replay and schema migration skeleton. Add request deduplication and optimistic version checks. Acceptance: crash or rejected command never partially deducts resources or advances phase; replay reconstructs identical state.
- **P02-11** Build command-line headless runner: load scenario, show legal actions, run scripted commands, inspect state, save and replay. Support debug-only fixture editing without making it a legal game action. Acceptance: tests can run without renderer/server and produce readable failure reports.

**Gate G2:** deterministic skeleton loads source definitions, advances valid empty/test phases, rejects illegal commands and round-trips save/replay. Empty phases are not yet a playable game.

### Phase 3 — interactive map, spatial rules and foundational UI (G1/G2)

- **P03-01** Build hex graph using source pointy-top convention, row numbers increasing north, columns east and sheet-specific odd-row offsets. Use `seams.json` for cross-sheet neighbors; `map_geom.is_adjacent` is same-sheet only. Malta is disconnected from A–E except through explicit travel rules. Acceptance: no missing/duplicate nodes; seam and Malta tests agree with source geometry.
- **P03-02** Build edge model for slope/escarpment direction (`up`), ridges, wadis, rivers, roads, tracks, rail, coast, lakes and incomplete infrastructure. Derive passes from track crossing an escarpment, not a fictitious terrain flag. Acceptance: targeted tests at Sollum C4021 and Halfaya C3922; correct direction and feature stacking.
- **P03-03** Implement terrain lookup and mode-specific movement cost API; combine base terrain, edge, route, weather, unit class and ruleset. Preserve prohibited routes rather than replacing them with high costs. Acceptance: fixtures cover each terrain/edge and conditional crossing rule.
- **P03-04** Implement pathfinder over legal neighbors with CP cost, terrain and traversal constraints; distinguish shortest path from cheapest legal path. Search state must include route-dependent restrictions where necessary. Do not automatically move along a preview. Acceptance: compare small maps to exhaustive search; legal path preview and committed result agree absent reactions.
- **P03-05** Implement map rendering from data, not tiled PDF images: land fill, water, road/rail/track/edge linework, city names, coordinates, elevation direction, Malta view, off-map connectors and legend. Use independent style. Acceptance: all 7,073 hexes selectable and correctly labeled, map features reviewed against source SVGs.
- **P03-06** Add smooth pan/zoom, camera bounds, minimap, hex/location search, keyboard shortcuts, scale display, selectable overlays and map-to-screen hit tests. Cull off-screen geometry, avoid per-frame DOM for each hex. Acceptance: no selection mismatch across zoom or sheet seam; target performance measured on reference machine.
- **P03-07** Render original NATO-like unit symbols or independently designed labels, nation coding, counter stacking, strength/CP/status indicators, accessible color+shape signals. Clicking stack opens filtered unit inspector. Use stable source IDs in detail views, optional print ID crosswalk. Acceptance: select any visible unit; no hidden units in rendered model, tooltips or searches.
- **P03-08** Build menu, new game/scenario selector, main map shell, phase banner, order queue, inspector, event timeline, handbook search and debug-only developer overlay. Establish UI components and responsive desktop layouts. Acceptance: launch and inspect a historical setup without PDF or console; no placeholder production actions falsely indicate successful gameplay.

**Gate G3:** interactive canonical map with accurate graph and usable UI; movement legal previews supported once land rules are implemented.

### Phase 4 — Land Game execution (§3–32; G2/G3)

Source modules: `rules/10-units-and-state.md` through `95-abstract-logistics-and-air.md`. Implement by rule, not by visual feature. Use `unit-characteristics`, `weapon-systems`, `cp-costs`, terrain and combat tables.

- **P04-01** Implement CP allowance, use, resetting per operations stage, slowest formation constraint, no banking/lending, motorization allowance and conversions. Include all action costs, partial/rounding rules and limits. Acceptance: boundary fixtures for each action and nationality; no free or negative CP.
- **P04-02** Implement movement legality including active/eligible units, repeated movement cycles, terrain restrictions, formations, march path, stops, retreat and breakoff. Step movement through a reaction window rather than teleporting to destination. Acceptance: tests cover blocked edge, over-budget path, repeated cycle and interrupt after movement.
- **P04-03** Implement stacking points and unit equivalents (different measures), roads/tracks, HQ/formation and reserve exemptions, temporary passage vs final legality, zones of control, entry/exit and hostile occupancy. Acceptance: exact-limit and one-over-limit tests; no illegal final stack can be committed.
- **P04-04** Implement reaction eligibility and triggers for non-phasing side; queue offers, costs, responses/declines, legal stopping positions and resume interrupted move. Prevent infinite reaction loops. Acceptance: deterministic multi-actor scripted reaction and skipped/no-eligible case.
- **P04-05** Implement reserve designation, prohibited movement before release and proper timing of release; prevent double action. Acceptance: reserve can be released only at authorized substep and then act only within remaining CP and rules.
- **P04-06** Implement organization: assigned vs attached, HQ echelon, fills/fills_part, attachment limits, detach/attach costs and timing, split/recombine, parent restrictions, Italian/German/CW differences. Include Axis battle groups, ad hoc AT batteries and Commonwealth infantry anti-tank rules. Acceptance: valid organization reconstructs source chart and invalid cycles/slot overflows reject.
- **P04-07** Implement effective strength derived from actual weapon TOE, unit class and combat position; cohesion/morale/training modifiers, disrupted/pinned conditions, target categories and national restrictions. Acceptance: independently calculate example strength vectors and compare results.
- **P04-08** Implement secret simultaneous barrage plots: targets, weapon allocation, eligibility, range, ammunition/CP, table shifts and die results. Lock both sides' plans before revealing. Acceptance: both sides can suffer results simultaneously; private plans cannot leak through legal-action hints.
- **P04-09** Implement retreat-before-assault offers only to eligible non-phasing units, retreat path/cost, stacking and pursuit implications. Acceptance: declining or completing retreat advances correct combat substep.
- **P04-10** Implement secret force assignment between anti-armour and close assault, probes and withheld strength points. Prevent using one strength point twice, unauthorized unit types or invalid targets. Acceptance: both sides commit and anti-armour executes from consistent pre-loss state.
- **P04-11** Implement anti-armour result calculation with type ratings, modifiers and table lookups; resolve simultaneous fire, allocate losses, create destroyed tank records, remove incapable units appropriately. Acceptance: scripted dice and mixed weapon classes match independently worked examples; conservation of actual TOE.
- **P04-12** Implement close assault: phasing player's assault order, odds/strength, terrain, morale, cohesion, size shifts, maneuver modifiers, table results, losses, retreat, prisoner and advance consequences; reveal probe after resolution. Acceptance: attack/defense edge cases, multiple targets, probe, withheld points, zero effective strength and retreat blocking tested.
- **P04-13** Implement combat expenditure and target legality for all substeps, including abstract or full supply hook, air-support and fleet-support hooks. Make outcomes explainable via ordered inputs and table lookup trace. Acceptance: rejected combat consumes nothing; no double charging when multiple modules active.
- **P04-14** Implement patrol and reconnaissance, required absence of assault, range, detection/survival and information lifetime. Acceptance: discovery only reveals permitted information, hidden enemy strength stays server-side.
- **P04-15** Implement breakdown checks for both sides each G cycle, using vehicle type, terrain and modifiers; towing, abandoned vehicles, destroyed tanks and repair tables. Separate breakdown from combat loss, track recovery/repair eligibility and timing. Acceptance: each eligible vehicle checked once per required occurrence; repair restores only permitted points.
- **P04-16** Implement rail movement, rail capacity, Commonwealth and Axis restrictions, off-map Tripoli/Tunisia movement, transit stages, reinforcements and exits. Acceptance: off-map journey does not use nonexistent hex path; delayed arrival accurate to source schedule.
- **P04-17** Implement construction/engineering: work assignment, duration, completion timing, movement restriction, repair, roads/rail, fortification and other structures. Persist map modifications with original definitions intact. Acceptance: construction completion occurs at correct organization substep and affects subsequent cost/defense only.
- **P04-18** Implement minefields, clearing/demolition, engineers and special obstacles; distinguish owner knowledge and detection. Acceptance: tests for entry, construction, breach and clearing under permitted conditions.
- **P04-19** Implement morale/cohesion changes, objective losses, training and replacements, voluntary surrender, prisoner guards and transfers. Include national rates and calendar differences. Acceptance: loss, recovery and training flows never exceed permitted TOE or state bounds.
- **P04-20** Implement arrivals, assignment, Axis replacement planning and pool, CW production, conversion, upgrades, withdrawals and scheduled obligations. Ensure schedule entries are idempotent and cannot create duplicate units. Acceptance: test mid-scenario start and date-specific changes against source tables.
- **P04-21** Implement special weather, seasons and foul-weather regions; apply effects to movement, breakdown, air and logistics when applicable. Implement Rommel, desert raiders, SAS/commandos, Mediterranean Fleet, ship repair and San Giorgio via rule-specific actions. Acceptance: rule-specific scenario fixtures and restrictions validated.
- **P04-22** Implement original abstract supply/air rules: supply units, draw range, costs, shipping/rail/air lift, motorization points/losses, simplified Axis convoys, abstract fleet bombardment, anti-air modifications and limited intelligence. Only apply when the correct module combination selects them. Acceptance: Land-only game performs supply checks and movement/combat with no hidden full-logistics double charges.
- **P04-23** Build land order screens: unit groups, legal path preview, CP cost breakdown, reaction modal, reserve control, combat planner, force allocation, loss/retreat dialog, construction and replacement queues, reports and tooltips with rule references. Acceptance: two local players complete a full operations stage without console/manual calculations.

**Gate G4:** playable Land-only Graziani's Offensive (GT 1/1–6/3), all relevant phase actions, complete scenario and victory result, scripted and human hotseat playthrough. This is an alpha, not the final game.

### Phase 5 — full Logistics Game (§48–58; G4)

- **P05-01** Define four-resource ledger (`fuel`, `ammo`, `stores`, `water`), sources/sinks/transfers, ownership, capacity, storage location, unit quantities and timing. Record each transfer as atomic debit/credit; add consumption and losses as explicit reasoned events. Acceptance: conservation across transfer; total change equals documented arrivals/consumption/losses.
- **P05-02** Implement fuel consumption per TOE vehicle point and CP blocks, fuel capacity derived from CPA and rate with case-specific rounding, truck-specific values, draw/siphon/carry rules, evaporation/spillage and weather. Acceptance: full and partial block examples, captured fuel, insufficient fuel, exact capacity and national vehicle rates tested.
- **P05-03** Implement ammunition by weapon and combat activity, eligibility, capture, required location and consumption table; check costs during planning and resolution. Acceptance: barrage/anti-armour/assault consume exactly the correct amount, invalid supply source denied.
- **P05-04** Implement stores consumption, half-rations, consequences of shortage, prisoners/guards, movement/capture of stores and stage-specific expenditure. Acceptance: test normal/half/no stores at relevant stages and avoid applying attrition twice.
- **P05-05** Implement water production/draw: wells, oasis availability, pipelines, depletion/replenishment, poisoning, capacity, construction, control, distribution, seasonal use and shortage attrition. Implement Italian pasta requirement exactly as documented in `30-water.md`, not as a blanket arbitrary multiplier. Acceptance: matched cases for Italian and other troops, hot weather, wells and pipelines, water attrition and delivery.
- **P05-06** Implement truck point types and line classifications, assignment to units and convoys, payload/weight conversion, fuel/capacity, unloading/loading, abandoned vehicles and damage. Model detached trucks as actual entities/quantities as the rules require, not merely a supply radius. Acceptance: legal mixed cargo and overloaded, insufficient fuel, line-restricted cases.
- **P05-07** Implement supply dumps: creation, owner, inventory, capacity, stacking/locations, capture, destruction and demolition tables. Support authorized supply transfers among units, trucks and dumps with exact timing. Acceptance: cargo cannot exist in two places after unloading and captured resources follow rules.
- **P05-08** Implement inland transport planning and railway operations, including capacity and national restrictions. Plan convoy paths and loads, but only execute after player commits. Acceptance: route preview accurately predicts supply/CP costs, interruptions and stranded convoy state.
- **P05-09** Implement port capacities, damage, blocking/clearing, mines, unloading, ownership and shipping schedule; allocate throughput by turn/phase as defined. Acceptance: simultaneous cargo choices cannot exceed available capacity and delayed cargo remains tracked.
- **P05-10** Implement Axis naval convoy planning: lane, level, cargo, replacement pool scheduling, departure/arrival phase, interception/loss and landing loss. Implement Axis coastal ships and Commonwealth coastal movement per different capacity model; CW supply base and production. Acceptance: convoy cargo balances reconcile, dates and routes validated, losses not duplicated.
- **P05-11** Implement full logistics without Air Game using §58 abstract air, and full logistics with Air Game using correct full-air hooks. Integrate source `logistics-sequence.json` flags. Acceptance: mutually exclusive abstract/full actions and four module phase traces; no duplicate convoy/air or stores/water events.
- **P05-12** Build logistics management workspace: unit stock and consumption, low supply warnings, cargo planner, port and rail capacities, truck assignment, water sources, route overlays, supply flow and forecast. Distinguish exact known state from forecasts and enemy-unknown data. Acceptance: user plans and executes convoy, refuels units and reviews before/after balances without external worksheet.
- **P05-13** Add bulk transactions: load by explicit selected cargo, group resupply, saved templates and optional suggested convoy routing. Preview individual rule costs and require player confirmation; preserve the logistics commander's decisions. Acceptance: batch output equals legal sequence of individual operations, with atomic or clearly documented partial semantics.

**Gate G5:** Land+Logistics game completes a short scenario with four resources, transport and shortages exercised; rule-level and ledger conservation tests pass. Full logistics is not replaced by a generic supply score.

### Phase 6 — full Air Game (§33–47; G4, integration with G5)

- **P06-01** Load aircraft models by source `aircraft_id`, nationality, attributes and availability; create distinct aircraft instances or exact individually tracked points as specified. Import pilot ratings/arrivals, SGSU status and air squadron composition; resolve aircraft alias and BR20 ambiguity in data review. Acceptance: exact scenario counts and identities; no unspecified aircraft model used silently.
- **P06-02** Implement air facilities (airfields, strips, flying-boat basins/alighting areas, off-map facilities), capacity, suitability, damage/repair, construction and basing constraints. Include Malta standard levels. Acceptance: overcapacity and wrong aircraft facility restrictions enforced.
- **P06-03** Implement flight distances, range/path, fuel, emergency flight, transfer, return, refit, maintenance, recovery and readiness. Track pilot/plane assignment and losses independently. Acceptance: boundary range, insufficient fuel, damaged/unready, recovery/refit and pilot availability cases.
- **P06-04** Implement once-per-turn strategic designation between land support and strategic missions; Axis Malta availability/commitment, Commonwealth reconnaissance/bombing reserve, permitted bases and aircraft eligibility. Acceptance: assigned aircraft cannot be double-committed to an incompatible mission.
- **P06-05** Implement Axis strategic Malta raids and strategic convoy operations: reconnaissance, lane-specific commitments, cover, flak suppression, bombing, convoy loss and return/recovery. Apply correct sequencing and no unavailable Africa-based convoy cover. Acceptance: multi-lane fixture with attacks/escorts and no double-use aircraft; port losses reconcile with logistics.
- **P06-06** Implement every-stage land-support air planning after fleet phase and before reserves: allocate legal missions and aircraft, fuel checks, place/route, scramble/interception, abort conditions, air combat, flak, mission effects, survivors return and ready for next stage. Acceptance: all substeps in exact source order, private assignments committed and revealed appropriately.
- **P06-07** Implement fighter rules: CAP, scramble, interception, night fighters, strafing, flak suppression, pilot modifiers and restrictions. Acceptance: test legal and illegal night missions, CAP scope, target restrictions and pilot outcomes.
- **P06-08** Implement air-to-air resolution, odds, die/table modifiers, aborts/losses, mission survival and flak. Resolve each operation at the source abstraction level (not a fictional real-time dogfight). Acceptance: scripted multi-aircraft engagement matches independent worked outcome and conserves planes/pilots.
- **P06-09** Implement bombing, land support, night bombing, air bombardment, torpedoes, Tripoli, ships, trucks, dumps, ground targets and pinned status. Feed damage/loss and suppression events to land/logistics systems. Acceptance: target-specific eligibility, strength and loss allocation; no target information leakage.
- **P06-10** Implement transport, airdrops and reconnaissance of land units and convoys, legal cargo/weight, transfer, spotting/survival, intelligence updates and supply ledger integration. Acceptance: airlift cannot create cargo, and reconnaissance reveals only specified data.
- **P06-11** Implement off-map Mediterranean bases, Malta inset, strategic recovery at turn end, arrivals/withdrawals, pilot refit and maintenance. Acceptance: off-map distances respected; readiness and fuel persist across stage/turn boundary.
- **P06-12** Implement §47 abstract logistics with full air: supply units, depots, aircraft supply, air targets, motorization, convoy and fleet modifications, AA retained. Wire full logistics/full air without applying obsolete §32 or §58 rules. Acceptance: each of four switch combinations runs correct sequence and data mutations.
- **P06-13** Build air workspace: base map/list, aircraft and pilot roster, SGSU assignments, readiness/fuel indicators, range overlays, mission planner, strategic convoy/Malta screen, air combat result breakdown and maintenance queue. Support bulk assignment only when legal; display which aircraft are committed. Acceptance: players complete full strategic and tactical air cycles without manual arithmetic or paper rosters.

**Gate G6:** full Land + Air + Logistics short scenario complete, including realistic historical deployment, strategic and tactical mission cycles, convoy interaction, all four supply resources, human decisions and reproducible replay. Land+Air and Land+Logistics paths also tested. No false claim of full campaign readiness yet.

### Phase 7 — historical scenarios, victory, campaign continuity (G4–G6)

- **P07-01** Build scenario setup interpreter that distinguishes fixed hexes, named places, region/range restrictions, off-map locations, free player placements and inherited deployments. Validate constraints in source order; if a constraint cannot be interpreted, block scenario instead of placing units arbitrarily. Acceptance: every setup choice has provenance and a legal confirmation workflow.
- **P07-02** Initialize ground units, HQs, actual TOE, training/cohesion, status, construction, truck loads, supply, fleet, aircraft, pilots and all initial pools from scenario data and mode-specific abstraction blocks. Reconcile counts by side, nation, weapon and location. Acceptance: audited initialization snapshot per scenario per supported mode.
- **P07-03** Implement placement wizard with remaining units, legal hex highlighting, terrain/range constraints, automatic legal suggestions where appropriate and player overrides. Lock each side's private setup before revealing allowed details. Acceptance: illegal placement or forgotten required entity prevents start with specific explanation.
- **P07-04** Implement each scenario's victory criteria, deadlines, control of named objectives, state/strength thresholds and applicable exceptions from the scenario rule file. Interpret source expressions with a small typed predicate system and review ambiguous text; do not invent a universal victory-point score. Acceptance: independent win/loss/draw and threshold fixtures for each scenario.
- **P07-05** Implement campaign progression across calendar changes, replacement pools, withdrawals, changing weather and initiative, repeated turn-level and stage-level commitments, ship/air arrivals, objective losses and recovery. Handle campaign start/end precisely without inventing a reset between historical operations. Acceptance: automated end-to-end campaign crosses every scheduled date and reaches GT 111/3 with consistent state.
- **P07-06** Implement scenario-specific rules and group differences. Create separate tests for a start mid-turn such as GT 26/3 and a finish mid-turn such as GT 65/1. Avoid automatically running phases belonging to earlier stages. Acceptance: no premature reinforcements or extra first/last phases.
- **P07-07** Create independently checked golden setup and terminal fixtures for all nine scenarios. Compare actual state against source, including inherited data, not just counts. Run setup and finish tests in each of four modes (36 combinations, with any unsupported combination explicitly justified by source). Acceptance: reproducible audit report with no silently skipped scenario.
- **P07-08** Play through complete short scenarios in full mode with human testers; record every disputed rule, command, roll and outcome. Fix or classify disputes before calling the scenario complete. Run a long campaign automated smoke test plus multi-session human campaign acceptance; automation cannot substitute entirely for actual player testing. Acceptance: complete logs, no crashes/deadlocks and reviewed victory determination.

| Scenario | Source ID (suffix) | Start | End |
|---|---|---|---|
| Graziani's Offensive | grazianis-offensive | GT 1/1 | GT 6/3 |
| The Italian Campaign | italian-campaign | GT 1/1 | GT 20/3 |
| The Desert Fox: the Race for Tobruk | rommels-arrival | GT 26/3 | GT 38/3 |
| The Desert Fox: Campaign | desert-fox-campaign | GT 26/3 | GT 111/3 |
| Operation Crusader | operation-crusader | GT 57/3 | GT 65/1 |
| El Alamein: The Last Chance | the-last-chance | GT 102/1 | GT 102/3 |
| El Alamein: The Long Retreat | the-long-retreat | GT 102/1 | GT 110/3 |
| The Campaign for North Africa | campaign-game | GT 1/1 | GT 111/3 |
| Shorter campaign from Rommel's arrival | short-campaign-game | GT 26/3 | GT 111/3 |

Here the notation is explicitly Game Turn/Operations Stage, not the source's reinforcement arrival notation (which may print stage/turn).

**Gate G7:** all nine scenarios load, play and terminate according to the source, including inheritance and date boundaries; full campaign automated traversal demonstrated. Full human campaign fidelity remains a final gate.

### Phase 8 — complete player experience and usability (G3–G7; parallel UI tasks allowed)

- **P08-01** Design the primary screen around the hex map, order/phase banner, selected stack and context panel. Provide resizable panels and keyboard navigation. Keep the stage and acting role visible at all times, including pending responses. Acceptance: player can identify what they must do next without opening a manual.
- **P08-02** Build turn inbox and decision queue. Each mandatory choice must show acting side, responsible role, rule reference, allowed choices and consequences known to that role. No 'end phase' until mandatory choices are satisfied or a legal pass recorded. Acceptance: no dead-end dialog or ambiguous waiting state.
- **P08-03** Build command workspace with roster/filter by nationality, HQ, status, location, supply, CP, training and readiness. Support group selection, shortcuts, order templates and batch preview. Acceptance: manage a full formation without selecting every counter separately; all actions still resolve through canonical engine.
- **P08-04** Build formation tree and reorganization editor, strength/weapon breakdown, HQ slots and attachments. Show historic parent vs current attachment and eligibility; explain conflicts. Acceptance: complete valid reorganization and recover from rejected changes without state corruption.
- **P08-05** Build combat planning and after-action UI: targets, relative strengths permitted by intelligence, costs, commitments, dice/table explanation, casualty selection, retreat and probe reveal. Never display omniscient odds to a player who lacks information. Acceptance: each combat substep has a complete UI path and hidden inputs do not leak.
- **P08-06** Build logistics reports: depot/truck/port and airbase stock, consumption forecast, payload, fleet and convoy schedules, supply bottlenecks, shortfalls and source/sink ledger. Support filters and CSV export of authorized data. Acceptance: each paper ledger field has a digital counterpart or a documented derivation/nonessential reason.
- **P08-07** Build map overlays for terrain/edges, ZOC, ownership, reachable hexes, supply, road/rail and air range, weather, minefield visibility and objectives. Disable overlays when data is not known to actor. Acceptance: overlay accuracy tested against core queries, not duplicate client calculations.
- **P08-08** Build searchable in-game manual from licensed Markdown with source case IDs, rule/ruling links and effective reference tables. Add context links from errors, calculations and units. Acceptance: users find a rule and trace a result without internet or physical PDF.
- **P08-09** Build tutorial sandbox with small original training fixtures and guided tasks: movement/CP, reaction, combat, organization, convoy fuel/water, aircraft sortie, ending turn. Then guided historical Graziani scenario; never mislabel a training fixture as a historical scenario. Acceptance: first-time user completes lessons unaided and can switch to full rules.
- **P08-10** Build accessibility: font scaling, color-independent symbols, keyboard shortcuts, remappable controls, high contrast, reduced motion, sensible screen reader support for non-canvas controls and accessible unit list alternative to map. Acceptance: all required actions are reachable without relying only on color or fine pointer accuracy.
- **P08-11** Add restrained original art and optional audio (UI cues, period-inspired original ambience) under documented licenses. Avoid making 3D artwork or cinematic combat a dependency of fidelity. Acceptance: readable symbols at multiple zoom levels and all asset provenance captured.
- **P08-12** Conduct usability tests with one experienced wargamer and multiple newcomers; time representative actions and compare bookkeeping load to print materials. Fix recurring confusion and provide configurable confirmation for destructive actions. Acceptance: users finish a full stage in hotseat without using a console or external worksheet.

**Gate G8:** feature-complete local UI covering every mandatory rule action and reporting surface; no unfinished required workflows.

### Phase 9 — durable saves, multiplayer and role-based command (G2/G6/G8)

- **P09-01** Finalize storage: SQLite transactions, game metadata, immutable content/ruleset IDs, snapshots, event log, private drafts and committed decisions. Create migration/backup policy and export format. Acceptance: atomic save after every committed action, crash recovery and restore from backup verified.
- **P09-02** Create save manager: list games, resume exact phase/substep, manual checkpoint, autosave, archive/export/import and readable incompatibility messages. Validate imported files size/schema and avoid unsafe archive extraction. Acceptance: restore during simultaneous planning and reaction windows with no duplicate roll or consumption.
- **P09-03** Define API command and projection schemas with versioning. Authenticate and authorize every request server-side. Keep internal state unavailable to clients; network messages contain only actor-appropriate projections. Acceptance: crafted commands cannot change another faction's entities or roles.
- **P09-04** Implement hotseat privacy transition: hide outgoing player's private panels and cached data before switching, use explicit handoff screen, enforce seat perspective, document trusted-local limitations. Acceptance: next player sees only legal information in normal hotseat use.
- **P09-05** Implement private LAN/self-host multiplayer: lobby, game creation, join/invite tokens, seat ownership, reconnect, timeouts and disconnect recovery. Default local service to loopback; remote access requires explicit configuration and secure transport. Acceptance: two independent clients complete a turn across disconnects and no data corruption.
- **P09-06** Implement team roles for 2–10 human players as supported by the source/game product design, with a configurable commander-in-chief, operations/ground command, logistics, air and rear/administrative responsibilities per side. Verify role mapping against rule authority; proposed splits are workflow convenience, not new legal powers. Acceptance: distinct role views and commands; player can hold multiple roles; conflicting submissions resolve through authoritative state/version checks.
- **P09-07** Implement simultaneous private planning and commit/reveal barriers for barrage, force assignment, air operations and other required secret decisions. Support asynchronous play with pause/resume, explicit passes and authorized timeout rules (never silently choose a combat result). Acceptance: a delayed or reconnecting client cannot read opponent draft or submit after lock.
- **P09-08** Implement asynchronous notifications within game (pending decision, phase advanced, resource warning) and optional external notifications only with consent. Store no unnecessary personal data. Acceptance: message conveys actionable state without hidden enemy information.
- **P09-09** Implement replay viewer with seat-limited mode, authorized omniscient after-action mode and no live rewind affecting current state. Redact exports and logs by role. Acceptance: replay final hash matches authoritative state, spectator cannot infer hidden data through event IDs/counts or error differences beyond designed disclosure.
- **P09-10** Test concurrency, duplicate/reordered messages, stale versions, reconnect, network partitions, authentication/session expiry, malformed requests, cross-game access and data exposure. Add rate limits, safe error responses and bounded message sizes. Acceptance: security test suite demonstrates no unauthorized state mutation or information disclosure.

**Gate G9:** stable local hotseat and private multiplayer, role delegation, replay, save recovery and security tests. Do not expose a public service until a separate security review.

### Phase 10 — computer-controlled opponents (G6/G7/G9 command interface)

Solo play is a proposed requirement. Prioritize reliable rule compliance and reasonable decisions over an opaque 'smart' opponent. Do not let AI query hidden enemy state or change the engine directly.

- **P10-01** Define AI interface consuming the same redacted projection, public rule metadata and legal action query as a human client. Seed any policy randomness separately from game dice and log policy version/seed. Acceptance: AI cannot access private enemy projections or write game state.
- **P10-02** Build deterministic baseline policy to handle every mandatory decision (including pass when legal), selecting eligible actions with bounded computation. Add headless self-play, action budget, deadlock watchdog and invalid-action reporting. Acceptance: baseline finishes a short full-mode scenario without invalid commands, infinite loops or manual intervention.
- **P10-03** Implement hierarchical strategic planning: objectives, theater posture, reserves, HQ tasking and force allocation based on observed enemy information and known logistics. Keep plans advisory until submitted via legal commands. Acceptance: AI pursues scenario goals, not generic casualty maximization.
- **P10-04** Implement operational ground policy: reachability, supply-aware path choice, force concentration, reaction, combat selection and withdrawals. Use risk estimates based on information available; evaluate combat through pure rule estimates without consuming authoritative RNG. Acceptance: beats or materially improves on random/baseline policy on fixed benchmark seeds.
- **P10-05** Implement logistics policy: forecast demand, choose depot and convoy allocation, water/fuel priorities, port throughput, truck routing, reserve stocks and resupply plans. Use constrained optimization or heuristics that respect legal cargo/timing. Acceptance: avoids obvious preventable supply collapse and never creates resources.
- **P10-06** Implement air policy: strategic/land allocation, CAP, reconnaissance, escort, bombing, maintenance, pilot assignments and mission fuel/readiness. Coordinate with supply and land objectives. Acceptance: no duplicate assignment; mission choices reflect known target/range and strategic tasks.
- **P10-07** Implement national/scenario doctrine and difficulty through better search, planning horizon, prioritization and risk management, not secret bonuses. If optional handicaps are ever added, label them as variants outside historical fidelity mode. Acceptance: easy/normal/hard differences are reproducible and do not change rules silently.
- **P10-08** Add AI delegation for friendly team roles and optional recommendations to human users. A delegated AI executes only permitted seat actions; support pausing delegation between decisions. Acceptance: player can hand off logistics or air without changing the opponent or ruleset.
- **P10-09** Run policy regressions and self-play tournaments across scenarios, factions, modes and fixed seeds. Inspect losses due to invalid reasoning, starvation and path loops. Measure decision latency and completion rate; require 100% legal-command conformance and documented competence thresholds. Acceptance: solo scenario completes on both sides, no omniscience and no unhandled decision type.

**Gate G10:** credible, fully rules-constrained solo play; if delayed, label multiplayer/hotseat version separately rather than claiming complete solo support. No cloud LLM is required; an optional local LLM advisor can be studied later but must not be a rules engine or decide hidden/random outcomes.

### Phase 11 — verification, performance and fidelity acceptance (continuous; final gate depends on G1–G10)

- **P11-01** Complete the per-case trace register. For each restated primary case and relevant omission, link engine path, test fixture, applicable module mode and ruling version. Classify pure documentation or UI-only cases explicitly. Acceptance: zero unreviewed or silently unsupported executable cases; no counting headings as tested mechanics.
- **P11-02** Write independent rule-level test vectors: input state, command(s), prescribed dice, expected events and final state, citations, reviewer. Include positive, negative, exact boundary, one-over/one-under and interactions. Prefer hand-calculated goldens or separate reference implementation; avoid computing expected value with production function under test. Acceptance: every executable case has meaningful assertions, not a stub test.
- **P11-03** Run upstream validator/coverage and tests on pinned source, then importer, unit, integration, property, replay, network and end-to-end suites. Record machine-readable test results and coverage reports. Mutation-test critical calculations (wrong rounding, omitted costs, incorrect table shift); tests must catch mutations. Acceptance: CI fails on a deliberately injected representative rule error.
- **P11-04** Property tests: resource conservation, valid TOE, no duplicate unique entity, no attachment cycles, legal locations, valid phase transition, no action after end, bounded counters, deterministic RNG, rejected-command non-mutation. Use randomized legal sequences and shrink failing examples into regression fixtures. Acceptance: long seeded runs without invariant violation.
- **P11-05** Scenario conformance matrix: all nine scenarios x four module modes, initial state, schedule, victory and full turn sequence. Test historically fixed first initiative, mid-turn starts, withdrawal and date endpoints; validate mode-specific setup adjustments. Acceptance: all supported combinations pass; every exception linked to source.
- **P11-06** Create complete worked examples for movement/reaction, mixed anti-armour/assault, breakdown/repair, water/pasta, truck cargo/evaporation, fleet/convoy, aircraft/flak and reinforcement. Compare manually against licensed source and have independent reviewer verify arithmetic. Acceptance: exact event and value agreement.
- **P11-07** Run differential tests against any verified reusable engine or authorized tabletop examples. Differences are review issues, not automatic proof one is correct. Review source ambiguities with domain experts; keep test evidence and explicit choice. Acceptance: no unresolved critical divergence in supported fidelity profile.
- **P11-08** Run headless full campaigns to GT 111/3 under deterministic policies, with repeated save/reload, different seeds and both initiative orders. Record events, memory, state hashes and all skipped or exercised rules. Ensure no fabricated progress by auto-skipping mandatory actions. Acceptance: campaign terminates legally, no leak/invariant failure, all scheduled events accounted for.
- **P11-09** Conduct human acceptance in every short scenario and at least one complete long campaign across multiple sessions, ideally including experienced CNA players. Compare major decisions and calculations against written rules rather than historical outcome (players may diverge from history). Acceptance: signed or recorded reports, all critical mechanics disputes fixed or documented as an explicit non-fidelity limitation.
- **P11-10** Performance test with complete map, thousands of entities, long event histories, bulk logistics and large formations. Establish baseline on chosen hardware. Proposed targets: smooth pan/zoom near 60 fps on reference hardware, routine legal action response under 250 ms at p95, large phase resolution responsive with progress indication, ordinary save/load under 5 seconds for representative late campaign. Measure and revise target hardware/SLA transparently; do not claim numbers before testing. This is the planned checkpoint for the owner's deferred target-PC renderer and performance-budget measurements; no target-PC execution is authorized now.
- **P11-11** Profile and optimize hotspots only after tests: graph cache, incremental projection, spatial index, virtualized lists, batched rendering, snapshot cadence and bounded search. Do not trade determinism or hidden-information guarantees for speed. Acceptance: benchmarks improve with identical results and no rule divergence.
- **P11-12** Test recovery and data safety: forced termination during commit, corrupt/truncated save, disk full, network loss, duplicate requests, old content bundle, OS paths and permission errors. Acceptance: no silent loss; backup and actionable errors available; saves cannot execute code.
- **P11-13** Audit dependency licenses, vulnerabilities, secrets, logs and auth. Verify client bundle never includes private game state, debug endpoints disabled in release, and local server defaults safe. Run accessibility and platform tests. Acceptance: zero unresolved critical/high security defects or explicit non-release blocker.
- **P11-14** Triage bugs by rules impact, state corruption, privacy, playability and cosmetic severity. Define stop-ship: incorrect mandatory rule, unresolvable scenario, resource duplication, broken save/replay, hidden-info leak, deadlock or missing required UI action. Acceptance: no open stop-ship issues; remaining limitations disclosed and scope agreed.

**Gate G11:** conformance report, actual full-scenario/campaign testing, performance and security evidence. Do not label the product an exact original-box recreation without comparison to authorized original materials and accepted expert review. Source-based fidelity is a defensible release label if proven against the pinned ruleset.

### Phase 12 — packaging, deployment, maintenance (G11)

- **P12-01** Generate reproducible release builds with lockfiles, content hash, version and SBOM. Bundle all required licensed content, fonts and assets. No internet fetch is required to start an offline local match. Acceptance: clean machine can install and launch without dev tools.
- **P12-02** Create Windows installer/portable build and Linux package or archive; optional Tauri wrapper or native shell chosen in G0. Sign artifacts if infrastructure permits, publish checksums, avoid embedding secrets. Acceptance: clean VM tests install, launch, update and uninstall without touching unrelated user files.
- **P12-03** Package self-hosted server separately with configuration example, loopback default, TLS/reverse proxy guidance, backup and upgrade instructions. If Docker is chosen, use non-root, pinned image, persistent data volume and documented port. Acceptance: private LAN setup and backup recovery on clean host.
- **P12-04** Publish offline user manual, quick start, ruleset/license credits, scenarios, known limitations, supported OS/hardware and troubleshooting. Include instructions for exporting diagnostic logs without exposing hidden/private game data. Acceptance: a tester installs, starts and resumes a full scenario using only bundled docs.
- **P12-05** Establish release channels (alpha, beta, stable), semantic version plus independent ruleset/data version. Release gates require CI, signed-off conformance and migration report. Public publication requires rights/naming decision. Acceptance: older saves keep their original rules bundle or migrate only with explicit compatibility checks.
- **P12-06** Establish feedback and maintenance loop: reproduce defects using redacted save, rule case, build/data version and command trace; write regression before fix; update upstream data only through reviewed snapshot bump. Acceptance: a reproduced bug becomes a tracked test and patch release with clear notes.
- **P12-07** Archive final release, source, licenses, rule register, evidence and test artifacts; document outstanding non-blocking items. Mark milestones complete only after acceptance. Acceptance: independently reproducible release, traceable source and no outstanding mandatory feature.

**Gate G12:** installable offline game, optional private server, documented and validated. The deliverable is a playable video game, not a collection of unfinished systems.

## 5. Milestones, dependencies and prioritization

| Milestone | Gates | Demonstration |
|---|---|---|
| M0 Feasibility | G0–G1 | Source pin, reuse decision, typed data import, fidelity backlog |
| M1 Vertical slice | G2–G3 plus subset of G4 | Historical setup, map, one legal move, reaction, a combat example, save/replay |
| M2 Land alpha | G4 | Complete six-turn Graziani Land-only hotseat scenario |
| M3 Full mechanics alpha | G5–G6 | Full logistics and air integrated, short full-mode scenario |
| M4 Scenario beta | G7–G8 | Nine scenarios, complete interface, complete historical short games |
| M5 Multiplayer beta | G9 | Private game, team roles, persistence and reconnect |
| M6 Solo beta | G10 | Rules-constrained opponent and delegated roles |
| M7 Release candidate | G11 | Full campaign, independent rules evidence, performance/security gates |
| M8 Stable release | G12 | Installers, offline play, server package, maintenance process |

Recommended critical path: source/reuse -> importer -> domain/clock -> map and legal actions -> ground combat -> logistics -> air -> scenario acceptance -> multiplayer/AI -> final validation. UI, documentation and test authoring can run alongside core implementation but cannot validate nonexistent behavior. Do not implement every screen before proving a deterministic vertical slice. For the first playable slice, use a tiny controlled fixture plus real historical initial state to prove importer, map, movement and phase mechanics. Then finish Graziani. The short El Alamein scenario is useful for later high-complexity tactical integration (one game turn), not necessarily easier to implement than early-war Graziani.

### 5.1 Order of work for the first ten pull requests or reviewed commits

1. Repository skeleton, pinned source, licenses, ADR template, CI placeholder with real lint/test invocation.
2. Reuse spike report and stack decision; build existing engine or fallback core harness.
3. Source validation + canonical manifest + typed table and errata loader tests.
4. Map graph import, seam and edge tests including Malta; geometry renderer fixture.
5. OA and scenario normalization with Graziani setup fixture and explicit unresolved data reports.
6. Domain state, invariant checks, canonical serialization, RNG and command/event contract.
7. Phase/initiative machine with all four rule-mode trace fixtures and pending-decision model.
8. First legal unit movement with CP/terrain validation and rejected-action non-mutation tests.
9. Minimal map UI and unit inspector invoking real engine commands; local perspective filtering.
10. Reaction plus scripted combat vertical slice, save/reload/replay and independent review before expanding.

## 6. Testing and issue templates

Use this template for every implementation issue. A broad epic must be split until the change has bounded scope and can be independently reviewed.

```text
Title: [Pxx-yy] <action or mechanic>
Dependency / milestone:
Source paths, rule cases, table IDs, R/E/V IDs:
Expected player-facing behavior:
Inputs / prerequisites / phase / seat:
Validation and rejection behavior:
State transition and event payload:
Rounding, exceptional cases, and hidden-information implications:
Required tests: legal, illegal, boundary, interaction, persistence/replay
Independent expected-value evidence:
Acceptance criteria:
Non-goals:
Unresolved fidelity questions:
```

Example: `Implement cross-sheet movement` depends on P03-01 and CP cost implementation; inputs are unit, active phase, hex path and remaining CP. Validate adjacency through `seams.json`, applicable feature and higher side, class/terrain cost, ZOC, stacking, reaction trigger and supply hook. Emit ordered moves and costs only after commitment. Test both directions at seam, uphill/downhill where present, illegal row adjacency, Malta disconnected, inadequate CP, and replay state equality. Accept only if source geometry and independently worked cost agree. It is not sufficient that the sprite visibly crosses a seam.

Example: `Italian water expenditure` depends on logistics ledger, unit strengths, national identity and stage calendar. Extract exact requirements and exceptions from `rules/logistics/30-water.md`; compute expected values independently for specific inputs, hot weather and insufficient water; debit once at correct step, apply authorized shortage consequences; test non-Italian comparison and integer/fraction rounding. Do not hardcode folklore or a flat faction penalty without rule evidence.

Example: `Secret barrage commitment` depends on command queue and visibility. Each side privately submits legal weapon allocation; server checks eligibility and locks submission, does not expose payload before reveal; after both complete, resolution uses prescribed roll order and simultaneous pre-resolution state. Tests include an early peek attempt, duplicate request, network reconnect, insufficient ammo and replay. Accept only if opponent cannot see forbidden allocations or infer them through error messages.

## 7. Development workflow for Codex or human developers

1. Read this roadmap, upstream `AGENTS.md`, `data/README.md`, `rules/coverage.md`, and the applicable rule file before coding. Read the entire related ruling, not just its selected option. Preserve source IDs and option numbering.
2. Pick the highest-priority unblocked work item. Create/claim a narrowly scoped issue with explicit rule citations and test requirements. Confirm no conflicting work is in progress.
3. Run baseline tests, inspect existing code, define input/output contract. If source data is incomplete, create a fidelity blocker rather than a guessed value. Record decisions requiring user/maintainer review.
4. Write failing tests against independent expectations; implement smallest coherent complete functionality; run targeted tests, then full relevant tests, lint and format. Include non-mutation tests and privacy tests for commands.
5. Review the diff for accidental source modification, unnecessary dependencies, unlicensed assets, duplicated rule logic, swallowed errors and hidden state leaks. Never disable failing tests, change goldens merely to pass, add a fake implementation, or mark an unimplemented requirement done.
6. Update rule trace register, issue evidence, documentation, release/decision notes and source manifest if applicable. Reviewers should be able to reproduce a result from the input fixture and prescribed dice.
7. Merge only passing, reviewed changes. For solo direct-to-main workflows, keep commits small, run all mandatory gates before pushing, use revertable commits and avoid unreviewed bulk changes. Prefer PRs for risky concurrent or external changes. Do not force-push or rewrite unrelated history.
8. Recalculate gate status, select next unblocked task, stop on genuine blockers or usage limits. When resuming, read recorded issue/CI state rather than assume prior work completed. Any unresolved rule choice must be approved and recorded before it becomes a default.
9. At each milestone, demonstrate a working executable, not just source files and green tests. At release, give a downloadable installable game, conformance report and explicit known limitations.

## 8. Risk register

| Risk | Mitigation / stop condition |
|---|---|
| Upstream Rust project unavailable or incompatible | Evidence-based reuse spike; retain independent fallback; don't assume engine exists in supplied ZIP |
| Provisional interpretations differ from original game | Track exact case/ruling, independent review, immutable selectable profiles; block unresolved mandatory mechanic |
| 164 documented omissions include observable behaviors | Review every omission; implement applicable behaviors or document explicit non-runtime reason |
| Missing printed data or ambiguous ratings | Quarantine unresolved fields; corroborate using authorized sources; no guessed zeros |
| Scenario inheritance wrong | Per-scenario goldens, explicit list/patch semantics and all supported mode setup tests |
| Complex phase/reaction deadlocks | Formal substate machine, pending choices, replay and seeded randomized state tests |
| Logistics numeric drift and duplication | Exact arithmetic and ledger conservation; atomic transfer events and independent fixtures |
| Unfair fog of war / multiplayer leaks | Server-side projections, permission and side-channel tests, no omniscient AI |
| AI work overwhelms core | Build hotseat first; simple legal policy then strategic improvements |
| Long campaign data corruption | Versioned snapshots, append-only events, hashes, backup/restore and full campaign stress tests |
| Licensing and naming uncertainty | Retain notices, independent assets, rights review before distribution |
| Overly tedious UI | Contextual decisions, batch previews, useful summaries and playtest; automate bookkeeping, not mandatory choices |
| Scope and estimates unrealistic | Gate-based delivery, actual throughput after vertical slice, track unresolved work and don't promise a date |

## 9. Effort planning (rough, not a quote or delivery promise)

This is a complex simulation engineering project. Until the reuse audit and vertical slice are complete, a fixed schedule would be speculative. As an illustrative planning envelope for a mostly new implementation: foundation/import/core 4–8 engineer-weeks; land and ground UI 12–24; logistics 8–16; air 10–20; scenarios and remaining UI 8–16; persistence/multiplayer 6–12; AI 8–20; conformance, packaging and playtest 12–24. These ranges are assumptions, may overlap, omit unknown rework and are not externally benchmarked. They imply roughly 68–140 engineer-weeks if mostly sequential, not elapsed calendar time and not a promise. Reusing a genuinely complete, licensed rules engine could substantially reduce implementation time but does not remove independent verification. A full human campaign playtest may itself take many sessions. Use observed velocity after M1 to revise estimates and separate programming hours from human testing. Avoid paid cloud services as a default: local builds, local DB and private LAN can work without subscriptions.

## 10. Final release definition of done

- [ ] Pinned source, license and attribution manifest verified; every data import and overlay reproducible.
- [ ] All 7,073 map hexes, seams, terrain/edges and off-map regions represented; named unit records and historical schedules reconciled.
- [ ] All executable cases (including relevant omissions) individually implemented/tested or clearly blocked; no unresolved required fidelity issue in the claimed full-fidelity mode.
- [ ] Original four module combinations work; full Land, Air and Logistics mode is complete, without simplified supply as substitute.
- [ ] Nine scenarios, campaign calendar and victory rules run; full scenario and campaign acceptance evidence retained.
- [ ] Every necessary player choice available in UI; calculations, bookkeeping, legal validation, reports and manual work integrated without needing external spreadsheets or PDFs.
- [ ] Local hotseat, private network multiplayer/team role support and save/replay complete; solo AI if included in release scope demonstrated on both factions.
- [ ] All required tests, deterministic replay, data conservation, security, accessibility and performance gates pass.
- [ ] Offline Windows/Linux release artifacts tested from clean installations; server deployment/backup guide if applicable.
- [ ] Any remaining non-blocking limitation clearly disclosed; no claim of exact 1979 fidelity unless independently verified against authorized originals.

## 11. Source references and verification limits

Local reviewed files: the two archives named in section 2; especially `00_START_HERE_Print_and_Assembly.pdf`, `19_Source_and_Coverage.pdf`, rulebooks, map/counter/record sheet PDFs, `README.md`, `AGENTS.md`, `data/README.md`, `rules/coverage.md`, `rules/20-sequence-of-play.md`, `rules/air/00-overview-and-sequence.md`, `rules/logistics/00-overview-and-sequence.md`, `data/map`, `data/oa`, `data/tables`, `data/scenarios`, `data/schema`, `rulings/` and `tools/check_data.py` / `check_coverage.py`. Upstream website: https://basmith.net/cna/; source repo: https://github.com/basmith7/cna; separate public engine candidate: https://tangled.org/glassparency.bsky.social/cna-agent-sim/tree/main. The Rust engine mentioned in upstream AGENTS was not part of the supplied archive and could not be verified during this review. No software implementation, complete upstream pytest run, exact original physical inventory comparison, independent historical rule conformance audit or complete playtest was performed for this planning deliverable. Estimates, architecture, target OS, AI and network design are recommendations rather than observed functionality. This plan provides the work breakdown and gates; implementation still needs case-level decomposition, test vectors and decisions as individual tasks are undertaken.
