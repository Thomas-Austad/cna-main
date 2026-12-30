# P04-21 / #57 controlled stage weather transaction

Source-bound engine foundation, **not live Start, phase advancement, or complete weather effects**. The caller must have independently established stage B after initiative declaration (5.2), the initiative holder and their A/B declaration, and a committed secret 256-bit seed. This module does not establish that authority from a source setup save. Source-contract Start remains fenced.

Pinned inputs: rules/20-sequence-of-play.md §5.2; rules/90-special.md §§29.0, 29.1, 29.6, 29.7; errata E-024 inline and errata index (weeks of month), E-025 JSON (corrected season sequence); calendar, seasons, weather, and foul-weather-location JSON. Calendar month/week joins to the season intervals (inclusive, winter wraps); printed weather chart turn bands are deliberately unused, including the last turn 111.

A command carries only actor, turn/operations-stage and phase. The host authority binds stage, initiative holder, A/B declaration and seed; the serialized state contains its digest, not the seed. SHA256 domain-separated counter stream uses secret seed and authority digest; one byte per hash, rejecting 252–255 before reducing modulo 6. Two accepted dice are read sequentially; only a storm consumes a third accepted die. Rejected bytes advance the counter; no caller-selectable die, reroll or phase advancement. This design requires host seed management outside the player interface; the hash commitment is not a replacement for a secure randomly generated seed or independent authority validation. No claims about future turn randomness or public seed reveal.

Known fixed independent Python oracle (GT1 OS1 Axis Player A, 32 repeated seed bytes): seed3 -> 2,4 normal counter2; seed5 -> 4,6 hot counter2; seed0 -> 6,6 rain, location3, counter3; seed74 -> 5,6 sandstorm, location4, counter4 (one rejection). Table tests cover all 144 season/die combinations and all six location faces, every campaign turn and invalid digits. Normal has no anomalous sheet; hot covers A–E; storms exact chart sheet lists. Explicit typed excluded off-map (Malta, Italy, Sicily, Crete, Tripoli–Tunisia boxes), E weather applies to Allied off-map airfields. Sandstorm geography exceptions require source-verified coastal and E Delta classification from caller; missing classification yields unresolved, never invented. This is not a map geometry classifier or implementation of weather movement, breakdown, supply, engineering, or air effects.

DurableEventStore persists one event and the deterministic outcome. Replay reconstructs exact seed-bound state, including the random counter and result; a version-zero already-resolved state is invalid even if its result is plausible. Wrong actor, stage, phase, revision, reroll and unknown fields reject. Same request is idempotent. Tests compare disk trees, reopen and reject corrupted state. No protected artwork or scenario data is added. #57 acceptance and #22/#24 integration remain open.

## Independent acceptance and traceability

Baseline `4aecea18030af4f1854a1a8eba86b9bbccdd1b2c` passed both hosted
jobs (52664684041), including earlier movement and fuel tests. Independent
root computed the four seed oracles with Python SHA256: 3:[2,4]/2,
5:[4,6]/2, 0:[6,6,3]/3, 74:[5,6,4]/4 with rejected byte 254. Direct
calendar/season table join confirms GT1 autumn; 13 winter; 25 spring;
37 summer; 49 autumn; 61 winter; 73 spring; 85 summer; 97 autumn;
109–111 winter. Independent count per 36 readings (normal/hot/sand/rain):
spring 20/9/5/2; summer 9/20/7/0; autumn 17/11/3/5; winter 26/0/0/10.
Exact V1 worker patch byte matched before documentation/register edits.

Root Rust 1.100.1 `cargo fmt --all -- --check`,
`cargo clippy --locked --all-targets -- -D warnings`,
`cargo test --locked --lib --test stage_weather --test foot_movement --test abstract_fuel --test save_migration --test schedule_application --test session_handoff --test headless_entry -- --nocapture`.
40 tests passed, including 3 new weather tests (0.07s), prior movement and
fuel, existing setup/phase/save/replay. Repository checks 99 passed
(88 + 11); table manifest 4 passed after final formatting. Ruff check
and format check passed for changed Python test. Source 1587 pinned files,
traceability 145 task links / 1736 cases, rights inventory 28 components
and SPI audit zero unclassified verified. Source-bound full runtime
suite remains a hosted-CI requirement, not rerun locally here.

Precisely 29.1/29.6/29.7 recorded partial for isolated controlled stage
weather only. Preserved table and schedule catalog evidence and existing
source/overlay assertions, appended code, test, and evidence links,
and extended exact partial-case expectations. Old normalized register
hash matched frozen golden; reviewed exactly three row changes and
changed only normalized register hash from
`a1b8b4c7a7b7b9416927a6efdd9de2182c506acabdf71362cb237753d131d542`
to `00f455e4efc7ceb9d8ffdb15ead60a4366dd591997864ae8999cc165b5529ac9`;
all other golden fields unchanged and exact audit passed. Original
P03 prerequisites and #57 remain open. No full weather-effect or
authoritative live stage B acceptance; no Start or convoy bypass.
