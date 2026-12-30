# Controlled first-segment voluntary foot movement foundation

Partial #37/#38/#58. Isolated durable game-state module, not live Start or movement integration, no phase advance. Source pins: SPI 8.11–19 adjacent voluntary own movement, movement terrain §8.31–37, reaction §8.51–56, first segment/wider continual movement §8.21–25, CW Marble Arch boundary; SPI 6.11–16 and 6.3 CP, §9 stacking, §32 zero foot fuel. MapGraph already pins geometry, chart, rulings and E031. Source OA and characteristic tables independently bind a full unmarked CPA8/10 infantry battalion-equivalent with exact deployed normal strength, no weapon assignment and no OA parent. Controlled policy binds full seed roster, weather, ordinary mine-free cells, source counter identities, current status and phasing side; no player-supplied CP/strength or occupancy Boolean.

Frozen oracle: source CW 1-Ches infantry, deployed normal 3 TOE, CPA8, full 1 SP; actual E1730↔E1830 plain adjacent major-city hex each costs 1 CP (4 quarter CP). Fixture uses synthetic authoritative first-movement stage with known normal weather and no mines/contacts/reserves or other special voluntary restrictions, never asserts that is the historical opening scenario state.

Explicit controlled scope is typed LandOnlyFirstVoluntaryMovement. The entire initial nested FuelStageState is reconstructed from trusted source-bound terms and compared, including policy identity, empty permit set and zero counters; a forged seed cannot inherit otherwise valid board authority. One step updates confirmed position and single existing FuelStageState accounting together in one DurableEventStore event. It requires unfeatured non-seam known ordinary clear/gravel/major-city land, empty destination, no opposing piece within two graph steps of either hex, independent unmotorised positive full-size foot battalion, cohesion above -26, no contact/engaged/reserve; no overspend beyond CPA. All CW map A/M movement is excluded conservatively rather than extrapolating the Marble Arch boundary. Anything requiring mines, dynamic terrain, actual ZOC/reaction/release, attachments, later movement segments, transport, breakdown, multiple units, nonmovement CP or disorganisation is unintegrated. Fuel rate zero; no stock or fuel debit, current isolated ledger is empty. No duplicate CP accumulator or invented phase transition.

Synthetic compiled test exercises eight actual on-map position changes with four quarter CP per step in a single movement segment, durable replay and continuation after two steps, forged nested fuel seed rejection, exact duplicate idempotence and new request reused permit rejection; invalid actor/stage/phase/stale/origin, nonadjacent/featured crossing, occupied, nearby opposition, unverified mine-free cells, reserve/contact/engaged/cohesion/motorisation and boundary rejected with byte-identical state/save tree. Prior fuel reducer test remains unchanged.

## Independent acceptance

Baseline `983438cbff29bea2affde685fe0c320ed5588300`, exact hosted CI
52648070773 green on Windows and Ubuntu. Root source review confirmed
CW OA ID `unit:cw:1-ches`, deployed N, parent null; characteristic
`cw:u` infantry battalion equivalent, CPA8 and max TOE3; both E1730
and E1830 are major-city land; terrain table non-motorised entry 1 CP,
stack ceiling 8; no explicit featured hexside. Controlled seed uses
1 SP, no other pieces, normal weather and known mine-free cells.
Does not claim actual historical opening readiness. V2 corrected
the complete nested fuel seed invariant and bound all voluntary
eligibility restrictions to the authoritative controlled policy.

Exact V2 root checks: Rust 1.100.1 `cargo fmt --all -- --check`,
`cargo clippy --locked --all-targets -- -D warnings`,
`cargo test --locked --lib --test foot_movement --test abstract_fuel --test save_migration --test schedule_application --test session_handoff --test headless_entry -- --nocapture`.
37 tests passed, including new movement tests (17.83s) and existing
fuel/phase/setup/save/replay. 44 guard/audit and four table-manifest
tests passed. Source 1587 pinned files, traceability 145 task links /
1736 cases, rights 28 components, SPI audit zero unclassified.
Complete source-bound integration suite runs in hosted CI, not rerun
locally for this isolated module. No private save, asset, producer,
live session or rule-register status change.

All original #29–36 prerequisites remain open; isolated controlled
fixture does not waive any of their gates or imply complete acceptance
of #37/#38/#58. No live movement, reaction segment or Start entitlement.
