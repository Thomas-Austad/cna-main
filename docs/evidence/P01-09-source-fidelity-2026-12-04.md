# P01-09 source-fidelity review — 2026-12-04

- Issue: [#16 — P01-09](https://github.com/Thomas-Austad/cna-main/issues/16) (remains open; `blocked-fidelity`).
- Pinned upstream source: `cna-main@c8769224721feb252cef530a2099cb44efbd6f28`, tree `56bfb4f6a5a89e1452e89a640347029765749c4a`.
- Print reference: `Campaign_for_North_Africa_Print_and_Play.zip`, SHA-256 `395f02643aac28e1973946356000829e695a2d749adf9b70baef3617c764a10e`. It matches `docs/planning/Audit_Manifest.json`; its 23 ZIP members passed CRC and safe-path checks. Original ZIP and PDFs remain outside Git.

## Evidence limit

The reference's `00_START_HERE_Print_and_Assembly.pdf` (p. 1) calls itself an independent print-and-play edition based on CNA Living Rules, explicitly not a scan or official SPI reissue. It says the physical pieces are newly designed. `19_Source_and_Coverage.pdf` (pp. 1–2) says the map is based on a community VASSAL redraw and describes the data as the living-rules project's own tables. `08b_Fleet_SGSU_and_Replacement_Counters.pdf` (p. 1) calls its rated SGSUs replacements for the unrated set. The reference therefore confirms what this edition renders; it does not independently authenticate an original counter, original chart, or SPI map value.

The pinned source files retain page/source citations and unresolved notes, but the verified print ZIP does not contain the original counter sheet or an SPI map scan. No P01-09 value is changed on the strength of this adaptation. The open question IDs below are in `vendor/cna/docs/autopilot/decisions.json`; those entries are questions, not rulings.

## Value-by-value matrix

### Missing ID codes and weapon-name aliases

The pinned OA sheets and `docs/evidence/P01-05-oa-golden.json` preserve 14 `id_code: null` records. The print edition's `21_Unit_ID_Index.pdf` prints an em dash for each corresponding ID code. This corroborates the absence in the adaptation; it does not supply a missing national code. Counter IDs in that index are separate serials and are not ID-code replacements.

| Source unit ID | Current pinned value | Print index | Reference page |
|---|---|---|---:|
| `unit:cw:lrdg-1` | `id_code: null` | `—` | 14 |
| `unit:cw:lrdg-2` | `id_code: null` | `—` | 14 |
| `unit:de:dsa` | `id_code: null` | `—` | 18 |
| `unit:de:rommel` | `id_code: null` | `—` | 20 |
| `unit:it:iiim-tank-bn` | `id_code: null` | `—` | 31 |
| `unit:it:iil-tank-bn` | `id_code: null` | `—` | 31 |
| `unit:it:il-tank-bn` | `id_code: null` | `—` | 31 |
| `unit:it:ivm-tank-bn` | `id_code: null` | `—` | 31 |
| `unit:it:liim-tank-bn` | `id_code: null` | `—` | 31 |
| `unit:it:lim-tank-bn` | `id_code: null` | `—` | 31 |
| `unit:it:the-san-giorgio` | `id_code: null` | `—` | 32 |
| `unit:it:vmtankbn` | `id_code: null` | `—` | 33 |
| `unit:it:xiiim-tank-bn` | `id_code: null` | `—` | 33 |
| `unit:it:xxim-tank-bn` | `id_code: null` | `—` | 33 |

`vv` is not a weapon alias: the source notes identify `vv` and `ww` as Italian unit ID codes (Autoblinda 41 and Autoblinda 40 respectively). The OA importer records the specific unresolved TOE token as `documented-non-weapon`, with no weapon ID; `scripts/test_oa_manifest.py` verifies this. Keep the code and alias namespaces separate.

### German characteristics and weapon rows

| Field | Pinned source reading | Print-reference observation | Disposition |
|---|---|---|---|
| German characteristic codes `c` and `d`, CPA | `30†` from `scan:p170`; the other source copy `scan:p136` prints `30**`. The chart key defines `**` but not `†`. The upstream note and `uc-german-cd-cpa` decision record both readings and ask for the owner's copy. | `12_Reference_Tables.pdf` p. 160 renders `30†`; p. 162 repeats the unresolved note. | Conflict remains. A rendering from the same living-rules interpretation cannot choose between source-chart copies. Keep the value flagged; do not normalize `†` to `**` here. |
| German code `v`, close assault | `close_assault_offence: "*"`, defence `null`, from `scan:p170`; the lone mark has no defined key meaning and its field extent is uncertain. | The reference table is a restatement of the living-rules table, not an independent key or original chart. | Leave as an unresolved mark with no inferred numeric rating. Need an authoritative chart/key interpretation. |
| `weapon:de:pz-iii-e` | Current normalized values: CPA 25, AA 1, anti-armour 4, vulnerability `null`, armour 3, close assault 4/4, fuel 3, BAR 0. The retained `printed` vector is `[25, 1, null, 4, 3, "4/4", 3, "4/4", 3]`; source `scan:p172`. | `12_Reference_Tables.pdf` p. 169 prints the normalized row; p. 173 repeats the row-alignment explanation. | The reference restates the current normalization. Keep the cell-placement question open; no independent correction. |
| `weapon:de:7-62cm-pak-r` | Current normalized values: CPA 15, anti-armour 9, vulnerability 2, armour `null`, close assault 1/1, fuel 1, BAR `null`; retained printed vector `[null, null, 9, 2, null, "1/1", 1, null, null]`, from `scan:p172`. | `12_Reference_Tables.pdf` p. 171 renders the normalized row; p. 173 repeats the proposed one-cell shift. | CPA 15 is a comparison-based inference (“like every towed gun”), not a counter reading. Keep the alignment/CPA question open. |
| `weapon:de:marder-iii-sp` | Current normalized values: CPA `null`, anti-armour 9, vulnerability 2, armour 2, close assault 3/2, fuel 2, BAR 0; retained printed vector `[null, null, 9, 2, 2, "3/2", 2, 0, null]`, from `scan:p172`. | `12_Reference_Tables.pdf` p. 171 renders CPA as a dash; p. 173 repeats that its CPA remains unknown. | Preserve `null`; do not infer a CPA from another gun. |
| `weapon:de:5cm-pak-38`, close assault | Source note records printed `1½1`, normalized as 1/1, from `scan:p172`. | `12_Reference_Tables.pdf` p. 171 renders 1/1 and p. 173 repeats the reading. | The adaptation repeats the interpretation, not a clearer original. Keep the ambiguity recorded; no data change. |

The differing notes inside the pinned `unit-characteristics.json` are preserved in this audit rather than silently reconciled. Its source-row field remains `30†` for `c` and `d`, and the unresolved decision remains open.

### Schedule, ship, flak, and SGSU values

| Item | Current pinned value and provenance | Print-reference value | Disposition |
|---|---|---|---|
| Italian BR20, January 1942 (GT 63–66) | `count: null`, `count_as_printed: "B"`, aircraft ID `aircraft:it:b-r-20-cicogna`; the source note says both source reads show `B`, with `8` and `6` only candidates (`air-axis-br20-january-1942`). | `16_Reinforcement_and_Calendar.pdf` includes the same printed `B` in its Jan 1942 row; it restates the same living-rules data. | Preserve `null`; no arrival count is inferred. The generated schedule catalog currently carries this as `count: null`, not zero. The new regression test below locks that behavior. |
| Axis coastal-ship capacities | `ship:axis:a` 1,000t; `b` 1,000t; `c` 1,000t; `d` 2,000t. `CNA1979:56.31` says the values are on counters; current numeric source is `vassal:CNAv2.1.0`, with no original counter sheet (`oa-coastal-ship-tonnage`). | `12_Reference_Tables.pdf` p. 44 describes the same four values and repeats that the source counter sheet is absent. | No independent counter evidence. Keep all four unverified; do not alter the pinned source. |
| Commonwealth fleet gun/AA ratings | Values below are from `vassal:CNAv2.1.0`; the archive scan has the schedule/types but no counter sheet (`oa-warship-ratings`). | `08b_Fleet_SGSU_and_Replacement_Counters.pdf` p. 1 prints the same replacement-counter values. | The print adaptation reproduces the VASSAL values, so it cannot verify original counters. Keep all ratings flagged for original-counter comparison. |

| Ship | Type | Gun / AA |
|---|---:|---:|
| Valiant | BB | 6 / 12 |
| Arethusa | CL | 3 / 6 |
| Dido | CLAA | 2 / 6 |
| Euryalus | CLAA | 2 / 6 |
| Airedale | DD | 1 / 1 |
| Bedouin | DD | 1 / 3 |
| Jervis | DD | 1 / 2 |
| Lance | DD | 1 / 2 |
| Ledbury | DD | 1 / 2 |
| Mohawk | DD | 1 / 2 |
| Nubian | DD | 1 / 2 |
| Barham | BB | 6 / 12 |
| York | CA | 4 / 8 |
| Ajax | CL | 3 / 6 |
| Marne | DD | 1 / 3 |
| Partridge | DD | 1 / 2 |
| Queen Elizabeth | BB | 6 / 12 |
| Fiji | CA | 4 / 8 |
| Naiad | CLAA | 2 / 6 |

| Off-map box | Current AA points | Competing evidence | Disposition |
|---|---:|---|---|
| Tunis | 15 | VASSAL redraw; no SPI map scan in the pinned source. | Unverified. |
| Gabes | 10 | VASSAL redraw; no SPI map scan in the pinned source. | Unverified. |
| Tripoli | 25 | VASSAL redraw; one community database reads 26. | Unresolved conflict; no map scan in the print ZIP. |
| Tripolitania | 10 | VASSAL redraw; no SPI map scan in the pinned source. | Unverified. |

`02_Map_US_Letter_Tiles.pdf` has no extractable place/box text for these values and is a newly rendered adaptation. It adds no source-map evidence.

| SGSU counter group in `08b` | Printed CPA in this edition | Provenance status |
|---|---:|---|
| CW 01–48 | 25 | Newly rated replacement counters; not an original-counter scan. |
| DE 01–48 | 25 | Newly rated replacement counters; not an original-counter scan. |
| IT 01–48 | 20 | Newly rated replacement counters; not an original-counter scan. |
| USAAF 01–24 | 30 | The rule text also states USAAF SGSU CPA 30 (§34.82); other counter sets still require original-source verification. |

The remaining classification question is the Italian 40/9 Bersaglieri battalion: the OA sheet names it heavy-weapons while the VASSAL counter symbol reads motorised infantry (`oa-40-9-heavy-weapons`). The print set is a redesigned counter; it is not an original counter source. Preserve the current typed value and conflict record pending original-counter evidence.

## Guard status and remaining human evidence

- Existing OA tests preserve all 14 null ID codes and ensure the `vv` token does not become a weapon mapping. The schedule catalog test added with this review checks the source `B`/`null` pair and asserts the emitted event count remains `None` at `/rows/16/arrivals/11`.
- The schedule/OA catalogs are data-validation artifacts, not runtime calculation consumers. They do not prove the future engine will reject an unresolved rating at a rated calculation boundary. That P01-09 acceptance remains unverified; issue #16 stays open and `blocked-fidelity`.
- Minimum source evidence to resolve the remaining items: the original OA/organization pages for the 14 absent codes; legible images from the original game's German characteristics copies and key; the German Tank and Gun chart; relevant warship, coastal-ship and SGSU counters; the Italian 40/9 counter; and the west-edge Map A flak boxes. A physical source or scan directly traceable to the original edition is needed; another living-rules rendering is not sufficient.
- No source JSON, upstream file, map, counter art, PDF, or notice was changed or copied into the repository. This is a private provenance audit, not rights clearance.

## Pinned data file fingerprints

These are the values already recorded in `docs/evidence/P00-02-source-file-hashes.csv` for the pinned source tree:

| Source path | SHA-256 |
|---|---|
| `data/tables/axis-air-reinforcement-schedule.json` | `376fcd8551d2c4b56e9620ba868647b8516cc8f069e0d38b493b9156ba64a833` |
| `data/tables/axis-coastal-ships.json` | `c558189c2b3661dedbade7e5b757dc153f2be38bc4f9a983d0462b13d1c5ab54` |
| `data/tables/printed-flak.json` | `f182a46c4de2bcfec877b38940af3af72b81992e157fd0e794994f4a67176c84` |
| `data/tables/cw-fleet-schedule.json` | `df5946553db995f1d6eda9dfbba198fbb9b198ad538563b24c2f88274fc86628` |
| `data/tables/unit-characteristics.json` | `1bdba3d7b82ed934cd42af8414a451c06f7dd05fe6f20bbb8d3f5d4eba691a44` |
| `data/tables/weapon-systems.json` | `1d42754e43dba22328753ef449a895236fcbf08210a0fbc9646ee2b56e600dbe` |

These hashes identify the reviewed source data. They do not elevate the adaptation into primary evidence.
