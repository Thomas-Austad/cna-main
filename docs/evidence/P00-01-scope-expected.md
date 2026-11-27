# P00-01 scope matrix: independent expected values

Created before the product scope matrix. This note records the source-derived fixture and acceptance checks; it is not a human sign-off.

## Scenario inventory fixture

Source: the nine JSON definitions under `vendor/cna/data/scenarios/`. Expected scenario ID, display name, and start/end boundary:

| Scenario ID | Source display name | Start | End |
|---|---|---:|---:|
| `scenario:campaign-game` | The Campaign for North Africa (campaign game) | GT 1/1 | GT 111/3 |
| `scenario:desert-fox-campaign` | The Desert Fox: Campaign | GT 26/3 | GT 111/3 |
| `scenario:grazianis-offensive` | Graziani's Offensive | GT 1/1 | GT 6/3 |
| `scenario:italian-campaign` | The Italian Campaign | GT 1/1 | GT 20/3 |
| `scenario:operation-crusader` | Operation Crusader | GT 57/3 | GT 65/1 |
| `scenario:rommels-arrival` | The Desert Fox: the Race for Tobruk | GT 26/3 | GT 38/3 |
| `scenario:short-campaign-game` | The Campaign for North Africa (shorter campaign game, from Rommel's arrival) | GT 26/3 | GT 111/3 |
| `scenario:the-last-chance` | El Alamein: The Last Chance | GT 102/1 | GT 102/3 |
| `scenario:the-long-retreat` | El Alamein: The Long Retreat | GT 102/1 | GT 110/3 |

Expected unique scenario count: **9**. The archive hashes are not yet verified; P00-02 owns that provenance check, so this inventory must be rechecked against the pinned archive before data import is accepted.

## Module matrix fixture

The source describes each game as playable alone or combined (`vendor/cna/rules/00-overview.md`, SPI §§1.0 and 32.0). Expected independent module switch pairs are:

| Mode ID | Land | Air | Logistics | Applicable abstraction |
|---|---:|---:|---:|---|
| `land-only` | On | Off | Off | §32 Land Game abstraction |
| `land-air` | On | On | Off | §47 abstract logistics with Air Game |
| `land-logistics` | On | Off | On | §58 abstract air with Logistics Game |
| `land-air-logistics` | On | On | On | Full Air and Logistics rules |

Expected unique module-mode count: **4**. Every one of the nine scenario rows must be paired with all four modes: **9 × 4 = 36** scenario/mode cells in the full-fidelity target matrix. Any source-defined incompatibility must be documented by case and remain visible as a blocker; it must not be silently removed from the matrix.

## Alpha boundary and player-count evidence

- Roadmap G4 defines the first playable alpha as Land-only Graziani's Offensive, GT 1/1–6/3, including a scripted and human hotseat playthrough. Expected alpha matrix cells: **one**; the other 35 cells are staged for later gates.
- The restated overview says the original game divides paperwork among five roles per side and that the rules edition treats a side as one decision-maker (`vendor/cna/rules/00-overview.md`, “Roles”). The engine therefore must support two opposing sides; optional assignment of those five roles to teams is not a new legal power.
- The product maximum and minimum number of human participants, team arrangements, and whether a person may hold multiple roles remain a verification item for P09-06 and human playtests. Do not advertise a 2–10 player range as settled solely because it appears as a proposed roadmap workflow.
- Windows and Linux are target platforms. P00-07 must identify reference hardware before performance claims are made.
- Work remains private and noncommercial until a rights review permits distribution.

## Pre-implementation acceptance checks

1. Independently enumerate source JSON files and confirm nine unique scenario IDs, names, and start/end dates match the table above.
2. Confirm the four switch triples are unique and exactly match the module definitions above.
3. Parse the product matrix and require every one of the 36 scenario/mode pairs exactly once; require exactly one G4 alpha cell: `scenario:grazianis-offensive × land-only`.
4. Confirm the matrix marks player-count verification, target hardware, archive verification, rights review, and owner sign-off as pending rather than inventing decisions.
