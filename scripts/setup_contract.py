"""Produce and verify deliberately partial, source-bound setup contracts.

Schema v1 selects one directly authored deployment row. Schema v2 deterministically
collects the narrow fixed single-unit rows from a direct side block or an exact,
one-level inherited block whose parent bytes are bound into the partial coverage.
Schema v3 binds both side selections to one scenario and a product-scope-validated
module mode. Schema v4 adds directly authored fixed multi-unit rows as one atomic
setup fact. Schema v5 adds a narrowly source-derived projection for supported
explicit understrength marks; v6 adds a separately typed, source-derived
opening supply-stock projection; v7 adds conditional opening reserve candidates
and a nested source-verified recipient-identity projection without activating
stock or selecting a player branch. Schema v8 adds a source-derived choice to
split one supported fixed-hex first-line truck allotment into Land-only
motorisation points. Schema v9 adds supported HQ-counter-only opening rows.
Schema v10 adds a directly authored opening attachment relation distinct from
its assigned OA parent, plus source-derived player choices for regular supply.
Its optional opening-dummy projection is separately versioned and remains
non-spendable. No schema establishes that the whole scenario setup is valid
or ready to start.
"""

from __future__ import annotations

import argparse
import copy
import json
import re
import sys
from dataclasses import dataclass
from pathlib import Path, PurePosixPath
from typing import Any

import cna_source_import
import content_bundle
import oa_manifest
import scenario_manifest
import schedule_manifest

TOOLS_DIR = Path(__file__).resolve().parents[1] / "vendor/cna/tools"
if str(TOOLS_DIR) not in sys.path:
    sys.path.insert(0, str(TOOLS_DIR))
import map_build
import map_geom

ROOT = Path(__file__).resolve().parents[1]
CONTRACT_SCHEMA_VERSION = 1
CONTRACT_KIND = "cna.setup.fixed-single-unit.v1"
SELECTION_CONTRACT_SCHEMA_VERSION = 2
SELECTION_CONTRACT_KIND = "cna.setup.direct-fixed-single-unit-selection.v2"
HOTSEAT_CONTRACT_SCHEMA_VERSION = 10
HOTSEAT_CONTRACT_KIND = "cna.setup.two-side-fixed-selection-groups-initial-units-supply-reserves-truck-splits-opening-hq-and-attachments.v10"
HOTSEAT_FIXED_GROUP_SCHEMA_VERSION = 2
HOTSEAT_INITIAL_UNIT_STATE_SCHEMA_VERSION = 1
HOTSEAT_INITIAL_SUPPLY_STATE_SCHEMA_VERSION = 5
LEGACY_HOTSEAT_INITIAL_SUPPLY_STATE_SCHEMA_VERSION = 1
LEGACY_HOTSEAT_V10_INITIAL_SUPPLY_STATE_SCHEMA_VERSION = 2
LEGACY_HOTSEAT_V10_TRIPOLI_SUPPLY_STATE_SCHEMA_VERSION = 4
HOTSEAT_OPENING_HEADQUARTERS_SCHEMA_VERSION = 1
HOTSEAT_FIRST_LINE_TRUCK_SPLIT_SCHEMA_VERSION = 1
HOTSEAT_CONDITIONAL_RESERVE_SCHEMA_VERSION = 2
HOTSEAT_PLAYER_SUPPLY_GROUP_SCHEMA_VERSION = 2
HOTSEAT_PLAYER_SUPPLY_GROUP_KIND = "direct-player-supply-group-placements"
HOTSEAT_OPENING_DUMMY_SUPPLY_GROUP_SCHEMA_VERSION = 1
HOTSEAT_OPENING_DUMMY_SUPPLY_GROUP_KIND = "direct-player-opening-dummy-supply-groups"
# Preserve the two direct attachments present in earlier v10 contracts. The
# current projector admits other rows only when they satisfy its source-backed
# structural checks; this list is used to reconstruct the prior projection.
LEGACY_DIRECT_OPENING_ATTACHMENT_POINTERS = {
    "/sides/axis/deployments/0",
    "/sides/axis/deployments/1",
}
NEW_DIRECT_OPENING_ATTACHMENT_POINTERS = {
    "/sides/axis/deployments/3",
    "/sides/axis/deployments/5",
    "/sides/axis/deployments/6",
}
MARMARICA_OPENING_ATTACHMENT_NOTE = (
    "spelled 'Marmarcia' in the scan; tank bn LXII(L) attached from Ar/LTC"
)
MATRUH_GARRISON_OPENING_POINTER = "/sides/cw/deployments/7"
MATRUH_GARRISON_ID = "unit:cw:selby-force-the-matruh-garrison"
MATRUH_GARRISON_MEMBERS = (
    "unit:cw:1-essex",
    "unit:cw:1-dur-lt",
    "unit:cw:1-sostff",
    "unit:cw:1-buffs",
    "unit:cw:1-hamp",
)
MATRUH_GARRISON_ERRATA_NOTE = (
    "The 1st Buffs and 1st Hampshires start assigned to the Matruh Garrison "
    "(SPI errata 4.44b item 2); their OA sheet lists them as unassigned."
)
LEGACY_HOTSEAT_CONDITIONAL_RESERVE_SCHEMA_VERSION = 1
LEGACY_HOTSEAT_V6_SCHEMA_VERSION = 6
LEGACY_HOTSEAT_V6_KIND = (
    "cna.setup.two-side-fixed-selection-groups-initial-units-and-supply.v6"
)
LEGACY_HOTSEAT_V7_SCHEMA_VERSION = 7
LEGACY_HOTSEAT_V7_KIND = "cna.setup.two-side-fixed-selection-groups-initial-units-supply-and-conditional-reserves.v7"
LEGACY_HOTSEAT_V8_SCHEMA_VERSION = 8
LEGACY_HOTSEAT_V8_KIND = "cna.setup.two-side-fixed-selection-groups-initial-units-supply-reserves-and-truck-splits.v8"
LEGACY_HOTSEAT_V9_SCHEMA_VERSION = 9
LEGACY_HOTSEAT_V9_KIND = "cna.setup.two-side-fixed-selection-groups-initial-units-supply-reserves-truck-splits-and-opening-hq.v9"
LEGACY_HOTSEAT_V5_SCHEMA_VERSION = 5
LEGACY_HOTSEAT_V5_KIND = (
    "cna.setup.two-side-fixed-selection-groups-and-initial-units.v5"
)
LEGACY_HOTSEAT_V4_SCHEMA_VERSION = 4
LEGACY_HOTSEAT_V4_KIND = "cna.setup.two-side-fixed-selection-and-groups.v4"
LEGACY_HOTSEAT_CONTRACT_SCHEMA_VERSION = 3
LEGACY_HOTSEAT_CONTRACT_KIND = "cna.setup.two-side-fixed-selection.v3"
MODE_MATRIX_PATH = "docs/planning/Product_Scope_Matrix.md"
MODULE_MODES = {
    "land-only": "Land only",
    "land-air": "Land + Air",
    "land-logistics": "Land + Logistics",
    "land-air-logistics": "Land + Air + Logistics",
}
HEX_ID = scenario_manifest.HEX_ID
UNIT_ID = scenario_manifest.UNIT_ID
PLACE_ID = re.compile(r"^[a-z0-9-]+$")
SCENARIO_ID = re.compile(r"^scenario:[a-z0-9][a-z0-9-]*$")
SIDES = frozenset({"axis", "cw"})
MAP_HEXES_PATH = "data/map/hexes.json"
MAP_PLACES_PATH = "data/map/places.json"
MAP_REGIONS_PATH = "data/map/regions.json"
MAP_SHEETS_PATH = "data/map/sheets.json"
MAP_RESERVE_RULE = re.compile(
    r"(?P<points>Two) TOE strength points of "
    r"(?P<equipment>[A-Za-z0-9-]+(?: [A-Za-z0-9-]+)*) "
    r"(?P<class>recce) \(ID code (?P<id_code>[A-Z]{2})\) "
    r"may each be attached to a different unit regardless of normal "
    r"composition limits, or both may instead start in "
    r"(?P<place>[A-Za-z][A-Za-z -]*) as trained, fuelled replacement points "
    r"\(60\.31\)\."
)


class SetupContractError(ValueError):
    """A setup contract is unsupported or does not match validated inputs."""


@dataclass(frozen=True)
class Selection:
    scenario_id: str
    side: str
    deployment_index: int


@dataclass(frozen=True)
class SelectionScope:
    scenario_id: str
    side: str


@dataclass(frozen=True)
class HotseatSelection:
    scenario_id: str
    mode: str


def _hotseat_selection_dict(selection: HotseatSelection) -> dict[str, str]:
    if (
        not isinstance(selection.scenario_id, str)
        or SCENARIO_ID.fullmatch(selection.scenario_id) is None
        or not isinstance(selection.mode, str)
        or selection.mode not in MODULE_MODES
    ):
        raise SetupContractError("invalid scenario or module mode selection")
    return {"scenario_id": selection.scenario_id, "mode": selection.mode}


def _selection_scope_dict(scope: SelectionScope) -> dict[str, str]:
    if (
        not isinstance(scope.scenario_id, str)
        or SCENARIO_ID.fullmatch(scope.scenario_id) is None
        or not isinstance(scope.side, str)
        or scope.side not in SIDES
    ):
        raise SetupContractError("invalid scenario or side selection")
    return {"scenario_id": scope.scenario_id, "side": scope.side}


def _strict_object(pairs: list[tuple[str, Any]]) -> dict[str, Any]:
    result: dict[str, Any] = {}
    for key, value in pairs:
        if key in result:
            raise SetupContractError(f"duplicate JSON key: {key}")
        result[key] = value
    return result


def _strict_json_bytes(data: bytes, label: str) -> Any:
    try:
        return json.loads(data.decode("utf-8"), object_pairs_hook=_strict_object)
    except (UnicodeDecodeError, json.JSONDecodeError) as exc:
        raise SetupContractError(f"{label}: invalid UTF-8 JSON: {exc}") from exc


def _read_json(path: Path, label: str) -> Any:
    if path.is_symlink() or not path.is_file():
        raise SetupContractError(f"{label}: expected a regular file")
    try:
        return _strict_json_bytes(path.read_bytes(), label)
    except OSError as exc:
        raise SetupContractError(f"{label}: cannot read file: {exc}") from exc


def _selection_dict(selection: Selection) -> dict[str, Any]:
    if (
        not isinstance(selection.scenario_id, str)
        or SCENARIO_ID.fullmatch(selection.scenario_id) is None
        or not isinstance(selection.side, str)
        or selection.side not in SIDES
        or not isinstance(selection.deployment_index, int)
        or isinstance(selection.deployment_index, bool)
        or selection.deployment_index < 0
    ):
        raise SetupContractError("invalid scenario, side, or deployment selection")
    return {
        "scenario_id": selection.scenario_id,
        "side": selection.side,
        "deployment_index": selection.deployment_index,
    }


def _safe_source_path(value: str) -> PurePosixPath:
    if (
        not isinstance(value, str)
        or "\\" in value
        or value.startswith("/")
        or "\x00" in value
    ):
        raise SetupContractError("scenario source path is unsafe")
    path = PurePosixPath(value)
    if path.as_posix() != value or any(part in {"", ".", ".."} for part in path.parts):
        raise SetupContractError("scenario source path is unsafe")
    return path


def _project_file(root: Path, relative: str, label: str) -> Path:
    safe = _safe_source_path(relative)
    path = root
    for part in safe.parts:
        path /= part
        if path.is_symlink():
            raise SetupContractError(f"{label}: refusing symlink path")
    if not path.is_file():
        raise SetupContractError(f"{label}: expected a regular file")
    return path


def _ledger_record(bundle: dict[str, Any], source_path: str) -> dict[str, Any]:
    records = [entry for entry in bundle["files"] if entry["path"] == source_path]
    if len(records) != 1:
        raise SetupContractError(
            "selected scenario source is not uniquely in the bundle ledger"
        )
    return records[0]


def _derive_contract(
    selection: Selection,
    *,
    scenario_record: scenario_manifest.ScenarioRecord,
    scenario_source_pin: dict[str, str],
    source_document: dict[str, Any],
    source_bytes: bytes,
    bundle_manifest: dict[str, Any],
    allow_notes_and_trucks: bool = False,
) -> dict[str, Any]:
    """Derive a contract from catalog output and the exact authored source bytes.

    Production callers must first validate the full source tree, source catalog,
    and current content bundle. This lower-level function also verifies the
    exact source bytes against both the scenario catalog and content ledger.
    """
    selected = _selection_dict(selection)
    try:
        content_bundle.validate_manifest(bundle_manifest)
    except content_bundle.ContentBundleError as exc:
        raise SetupContractError(f"invalid content bundle manifest: {exc}") from exc
    if bundle_manifest["source_pin"] != scenario_source_pin:
        raise SetupContractError(
            "scenario catalog and content bundle source pins differ"
        )
    if scenario_record.scenario_id != selection.scenario_id:
        raise SetupContractError(
            "selected scenario does not match the resolved catalog record"
        )
    parsed_source = _strict_json_bytes(source_bytes, "selected scenario source")
    if not isinstance(parsed_source, dict) or parsed_source != source_document:
        raise SetupContractError(
            "selected scenario document does not match its exact bytes"
        )
    source_document = parsed_source

    expected_path = (
        f"data/scenarios/{selection.scenario_id.removeprefix('scenario:')}.json"
    )
    source_path = str(_safe_source_path(scenario_record.source_file))
    if source_path != expected_path:
        raise SetupContractError("selected scenario source path does not match its ID")
    source_digest = content_bundle._sha256(source_bytes)
    if (
        source_digest != scenario_record.source_sha256
        or source_document.get("id") != selection.scenario_id
    ):
        raise SetupContractError(
            "selected scenario bytes do not match the resolved catalog"
        )
    ledger = _ledger_record(bundle_manifest, source_path)
    if ledger["sha256"] != source_digest or ledger["size_bytes"] != len(source_bytes):
        raise SetupContractError(
            "selected scenario bytes do not match the content ledger"
        )

    side = selection.side
    side_provenance = scenario_record.block_provenance.get("sides", {})
    if side_provenance.get(side, {}).get("deployments") != selection.scenario_id:
        raise SetupContractError(
            "inherited deployment blocks are unsupported by contract v1"
        )
    authored_side = source_document.get("sides", {}).get(side)
    resolved_side = scenario_record.effective.get("sides", {}).get(side)
    if not isinstance(authored_side, dict) or not isinstance(resolved_side, dict):
        raise SetupContractError(
            "selected side has no directly authored deployment block"
        )
    authored_rows = authored_side.get("deployments")
    resolved_rows = resolved_side.get("deployments")
    index = selection.deployment_index
    if (
        not isinstance(authored_rows, list)
        or not isinstance(resolved_rows, list)
        or index >= len(authored_rows)
        or index >= len(resolved_rows)
    ):
        raise SetupContractError("selected deployment row does not exist")
    if authored_rows != resolved_rows:
        raise SetupContractError("authored and resolved deployment rows differ")

    row = authored_rows[index]
    allowed_row_keys = {"placement", "units", "notes", "trucks"}
    if (
        not isinstance(row, dict)
        or not {"placement", "units"}.issubset(row)
        or (
            set(row) != {"placement", "units"}
            and not (allow_notes_and_trucks and set(row).issubset(allowed_row_keys))
        )
    ):
        raise SetupContractError("deployment row shape is unsupported by this contract")
    placement = row["placement"]
    if not isinstance(placement, dict) or set(placement) != {"hexes"}:
        raise SetupContractError("deployment placement is not one fixed hex")
    hexes = placement["hexes"]
    if (
        not isinstance(hexes, list)
        or len(hexes) != 1
        or not isinstance(hexes[0], str)
        or HEX_ID.fullmatch(hexes[0]) is None
    ):
        raise SetupContractError(
            "deployment placement must contain exactly one valid hex"
        )
    units = row["units"]
    if (
        not isinstance(units, list)
        or len(units) != 1
        or not isinstance(units[0], dict)
        or set(units[0]) != {"unit"}
        or not isinstance(units[0]["unit"], str)
        or UNIT_ID.fullmatch(units[0]["unit"]) is None
    ):
        raise SetupContractError(
            "deployment row must contain exactly one typed unit ID"
        )

    row_pointer = f"/sides/{side}/deployments/{index}"
    body: dict[str, Any] = {
        "schema_version": CONTRACT_SCHEMA_VERSION,
        "contract_kind": CONTRACT_KIND,
        "selection": selected,
        "content_bundle": {
            "bundle_id": bundle_manifest["bundle_id"],
            "content_sha256": bundle_manifest["content_sha256"],
            "source_pin": bundle_manifest["source_pin"],
        },
        "source": {
            "path": source_path,
            "sha256": source_digest,
            "size_bytes": len(source_bytes),
            "block_provenance": selection.scenario_id,
            "row_pointer": row_pointer,
        },
        "requirements": [
            {
                "id": f"setup.{side}.deployment.{index}.unit.0.location",
                "side": side,
                "unit_id": units[0]["unit"],
                "location": {"kind": "fixed-hex", "id": hexes[0]},
                "source_pointer": row_pointer,
            }
        ],
        "coverage": {
            "kind": "single-fixed-unit-row",
            "complete": False,
            "start_eligible": False,
        },
    }
    body["contract_sha256"] = content_bundle._sha256(
        content_bundle._canonical_json(body)
    )
    return body


def _fixed_single_unit_values(row: Any) -> tuple[str, str] | None:
    """Return the narrow v2 projection; all other row data stays uninterpreted."""
    if not isinstance(row, dict) or not {"placement", "units"}.issubset(row):
        return None
    if not set(row).issubset({"placement", "units", "notes", "trucks"}):
        return None
    placement = row["placement"]
    if not isinstance(placement, dict) or set(placement) != {"hexes"}:
        return None
    hexes = placement["hexes"]
    if (
        not isinstance(hexes, list)
        or len(hexes) != 1
        or not isinstance(hexes[0], str)
        or HEX_ID.fullmatch(hexes[0]) is None
    ):
        return None
    units = row["units"]
    if (
        not isinstance(units, list)
        or len(units) != 1
        or not isinstance(units[0], dict)
        or set(units[0]) != {"unit"}
        or not isinstance(units[0]["unit"], str)
        or UNIT_ID.fullmatch(units[0]["unit"]) is None
    ):
        return None
    return units[0]["unit"], hexes[0]


def _graziani_tripolitania_single_unit_values(
    scenario_id: str, side: str, index: int, row: Any
) -> tuple[str, str] | None:
    """Project only the directly authored Tripolitania single-unit opening row."""
    if (
        scenario_id != "scenario:grazianis-offensive"
        or side != "axis"
        or index != 25
        or row
        != {
            "placement": {"box": "tripolitania"},
            "units": [{"unit": "unit:it:4th-fanterie-mtr-regt"}],
        }
    ):
        return None
    return "unit:it:4th-fanterie-mtr-regt", "tripolitania"


def _fixed_single_named_place_values(
    row: Any, named_place_locations: dict[str, tuple[str, str]]
) -> tuple[str, str] | None:
    """Resolve only a directly authored, single-unit canonical place ID."""
    if (
        not isinstance(row, dict)
        or not {"placement", "units"}.issubset(row)
        or not set(row).issubset({"placement", "units", "notes"})
    ):
        return None
    placement = row["placement"]
    if (
        not isinstance(placement, dict)
        or set(placement) != {"place"}
        or not isinstance(placement["place"], str)
        or PLACE_ID.fullmatch(placement["place"]) is None
    ):
        return None
    resolved = named_place_locations.get(placement["place"])
    if (
        not isinstance(resolved, tuple)
        or len(resolved) != 2
        or not isinstance(resolved[0], str)
        or not isinstance(resolved[1], str)
        or HEX_ID.fullmatch(resolved[1]) is None
    ):
        return None
    name, hex_id = resolved
    notes = row.get("notes")
    if notes is not None and notes != [f"Printed as {name} ({hex_id})."]:
        return None
    units = row["units"]
    if (
        not isinstance(units, list)
        or len(units) != 1
        or not isinstance(units[0], dict)
        or set(units[0]) != {"unit"}
        or not isinstance(units[0]["unit"], str)
        or UNIT_ID.fullmatch(units[0]["unit"]) is None
    ):
        return None
    return units[0]["unit"], hex_id


# Exact canonical-place rows, not player-selected hex distributions.
_GARRISON_ROWS = {
    11: (
        "benghazi",
        "A4827",
        {"formation": "it:benghazi-garrison-hex-a4827"},
        "Printed as Benghazi (B4827); places.json has benghazi at A4827.",
        4,
    ),
    13: (
        "derna",
        "B5925",
        {"formation": "it:derna-garrison-hex-b5925"},
        "Printed as Derna (B5925).",
        4,
    ),
    15: (
        "giarabub",
        "C1014",
        {
            "notes": ["spelled 'Giaribub' in the scan)"],
            "formation": "it:giariabub-oasis-complex-garrison-hex-c-1014",
        },
        "Printed as Giaribub (C1014).",
        6,
    ),
    17: (
        "fort-maddalena",
        "C3019",
        {
            "unit": "unit:it:fort-maddalenna-garrison-bn",
            "notes": ["spelled 'Maddelena' in the scan)"],
        },
        "Printed as Fort Maddelena (C3019).",
        1,
    ),
}


def _garrison_row_members(source, index, places, records):
    """Resolve only the pinned, forced single-cell roster; never derive SP."""
    if not places or not records or index not in _GARRISON_ROWS:
        return None
    place, cell, entry, note, count = _GARRISON_ROWS[index]
    rows = source.get("sides", {}).get("axis", {}).get("deployments", [])
    if (
        len(rows) <= index
        or rows[index]
        != {"placement": {"place": place}, "units": [entry], "notes": [note]}
        or places.get(place, (None, None))[1] != cell
    ):
        return None
    members = (
        [entry["unit"]]
        if "unit" in entry
        else [
            uid
            for uid, record in records.items()
            if record.get("nation") == "it"
            and record.get("formation_id") == entry["formation"].split(":", 1)[1]
        ]
    )
    selected = set(members)
    if (
        len(selected) != count
        or len(members) != count
        or any(
            uid not in records
            or records[uid].get("nation") != "it"
            or records[uid].get("parent") is not None
            or records[uid].get("arrives") != "deployed"
            or any(r.get("parent") == uid for r in records.values())
            for uid in members
        )
    ):
        return None

    def strings(value):
        if isinstance(value, dict):
            return {ref for item in value.values() for ref in strings(item)}
        if isinstance(value, list):
            return {ref for item in value for ref in strings(item)}
        return {value} if isinstance(value, str) else set()

    for side, doc in source["sides"].items():
        for other_index, other in enumerate(doc.get("deployments", [])):
            if side == "axis" and other_index == index:
                continue
            refs = strings(other)
            if selected & refs or any(
                "it:" + records[uid]["formation_id"] in refs for uid in members
            ):
                return None
    return members, cell


def _el_grein_fixed_unit(source, places, records, bundle, root):
    """Corroborate the annotated scenario identity with the OA sheet location."""
    uid = "unit:it:egug-garrison-bn"
    expected = {
        "placement": {"place": "el-grein"},
        "units": [
            {
                "unit": uid,
                "notes": [
                    "Mapped to the EGUG garrison battalion, the only Minor Garrison counter not named for another place; unconfirmed."
                ],
            }
        ],
        "notes": ["Printed as el Grein (C1715)."],
    }
    rows = source["sides"]["axis"]["deployments"]
    if (
        len(rows) <= 18
        or rows[18] != expected
        or not places
        or places.get("el-grein", (None, None))[1] != "C1715"
    ):
        return None
    if not records or uid not in records:
        return None
    record = records[uid]
    data, _ = _verified_bundle_bytes(
        bundle, root, "data/oa/it.json", "el Grein OA location"
    )
    formations = _strict_json_bytes(data, "el Grein OA location")["formations"]
    matches = [
        formation
        for formation in formations
        if formation["id"] == record["formation_id"]
    ]
    if (
        len(matches) != 1
        or record.get("nation") != "it"
        or record.get("arrives") != "deployed"
        or record.get("parent") is not None
        or any(r.get("parent") == uid for r in records.values())
        or not any(
            note
            == " locations: Sceferzen Oasis C3419, Fort Maddalenna C3019, EGUG C1715, Benina A4829, Mechili B4921, Soluch A4130"
            for note in matches[0]["notes"]
        )
        or len(
            [
                u
                for u in matches[0]["units"]
                if u["id"] == uid and u.get("abbreviation") == "EGUG"
            ]
        )
        != 1
    ):
        return None
    for side, doc in source["sides"].items():
        for index, row in enumerate(doc["deployments"]):
            if (side, index) != ("axis", 18) and (
                uid in json.dumps(row)
                or "it:" + record["formation_id"] in json.dumps(row)
            ):
                return None
    return uid, "C1715"


def _derive_selection_contract(
    scope: SelectionScope,
    *,
    mode: str | None = None,
    scenario_record: scenario_manifest.ScenarioRecord,
    scenario_catalog: scenario_manifest.ScenarioCatalog | None = None,
    scenario_source_pin: dict[str, str],
    source_document: dict[str, Any],
    source_bytes: bytes,
    bundle_manifest: dict[str, Any],
    named_place_locations: dict[str, tuple[str, str]] | None = None,
    oa_records: dict[str, dict[str, Any]] | None = None,
    root: Path = ROOT,
) -> dict[str, Any]:
    """Derive fixed one-unit rows without interpreting unrelated row fields."""
    selected = _selection_scope_dict(scope)
    source = _strict_json_bytes(source_bytes, "selected scenario source")
    if not isinstance(source, dict) or source != source_document:
        raise SetupContractError(
            "selected scenario document does not match its exact bytes"
        )
    authored_side = source.get("sides", {}).get(scope.side)
    resolved_side = scenario_record.effective.get("sides", {}).get(scope.side)
    provenance = scenario_record.block_provenance.get("sides", {}).get(scope.side, {})
    inherited_block: dict[str, Any] | None = None
    direct_rows = (
        authored_side.get("deployments") if isinstance(authored_side, dict) else None
    )
    if (
        scenario_record.scenario_id == scope.scenario_id
        and provenance.get("deployments") == scope.scenario_id
        and isinstance(resolved_side, dict)
        and isinstance(direct_rows, list)
        and direct_rows == resolved_side.get("deployments")
    ):
        rows = direct_rows
    else:
        if scenario_catalog is None or oa_records is None:
            raise SetupContractError(
                "inherited deployment block requires a validated scenario catalog and organization records"
            )
        rows, inherited_block = _verified_direct_parent_deployments(
            scope,
            scenario_record=scenario_record,
            scenario_catalog=scenario_catalog,
            scenario_source_pin=scenario_source_pin,
            source_document=source,
            source_bytes=source_bytes,
            bundle_manifest=bundle_manifest,
            root=root,
        )

    projected: list[tuple[int, str, str, str]] = []
    used_fields: set[str] = set()
    for index, row in enumerate(rows):
        values = _fixed_single_unit_values(row)
        location_kind = "fixed-hex"
        # One directly authored opening unit is placed in the Tripolitania
        # region box. Keep this exception exact: the other off-map formations
        # have different expansion semantics and remain uninterpreted here.
        if values is None and inherited_block is None and mode == "land-only":
            values = _graziani_tripolitania_single_unit_values(
                scope.scenario_id, scope.side, index, row
            )
            if values is not None:
                location_kind = "holding-box"
        if location_kind == "holding-box":
            oa_record = oa_records.get(values[0]) if oa_records is not None else None
            has_children = (
                any(
                    isinstance(candidate, dict) and candidate.get("parent") == values[0]
                    for candidate in oa_records.values()
                )
                if oa_records is not None
                else True
            )
            if (
                not isinstance(oa_record, dict)
                or oa_record.get("nation") != "it"
                or oa_record.get("parent") is not None
                or oa_record.get("arrives") != "deployed"
                or has_children
            ):
                continue
        if (
            values is None
            and inherited_block is None
            and mode == "land-only"
            and scope.scenario_id == "scenario:grazianis-offensive"
            and scope.side == "axis"
            and index == 17
        ):
            garrison = _garrison_row_members(
                source, index, named_place_locations, oa_records
            )
            if garrison is not None:
                values = garrison[0][0], garrison[1]
        if (
            values is None
            and inherited_block is None
            and mode == "land-only"
            and scope.scenario_id == "scenario:grazianis-offensive"
            and scope.side == "axis"
            and index == 18
        ):
            values = _el_grein_fixed_unit(
                source, named_place_locations, oa_records, bundle_manifest, root
            )
        if values is None and named_place_locations is not None:
            values = _fixed_single_named_place_values(row, named_place_locations)
        if values is None:
            continue
        unit_id, location_id = values
        if inherited_block is not None:
            oa_record = oa_records.get(unit_id) if oa_records is not None else None
            nation = unit_id.removeprefix("unit:").split(":", 1)[0]
            expected_side = "cw" if nation == "cw" else "axis"
            if (
                not isinstance(oa_record, dict)
                or oa_record.get("nation") != nation
                or expected_side != scope.side
                or oa_record.get("arrives") != "deployed"
            ):
                continue
        projected.append((index, unit_id, location_kind, location_id))
        used_fields.update(set(row) - {"placement", "units"})

    unit_counts: dict[str, int] = {}
    for _index, unit_id, _location_kind, _location_id in projected:
        unit_counts[unit_id] = unit_counts.get(unit_id, 0) + 1
    duplicated_units = {unit_id for unit_id, count in unit_counts.items() if count > 1}
    requirements: list[dict[str, Any]] = []
    included_indexes: set[int] = set()
    for index, unit_id, location_kind, location_id in projected:
        if unit_id in duplicated_units:
            continue
        pointer = f"/sides/{scope.side}/deployments/{index}"
        requirements.append(
            {
                "id": f"setup.{scope.side}.deployment.{index}.unit.0.location",
                "side": scope.side,
                "unit_id": unit_id,
                "location": {"kind": location_kind, "id": location_id},
                "source_pointer": pointer,
            }
        )
        included_indexes.add(index)
    if len(requirements) < 2:
        raise SetupContractError(
            "selection has fewer than two unambiguous supported fixed single-unit rows"
        )

    # Reuse the v1 source/catalog/ledger verifier for the first included row;
    # all other rows are drawn from the same exact document and block.
    first_index = next(
        index
        for index, _unit, _location_kind, _location in projected
        if index in included_indexes
    )
    if inherited_block is None:
        verified_source = _derive_contract(
            Selection(scope.scenario_id, scope.side, first_index),
            scenario_record=scenario_record,
            scenario_source_pin=scenario_source_pin,
            source_document=source,
            source_bytes=source_bytes,
            bundle_manifest=bundle_manifest,
            allow_notes_and_trucks=True,
        )
    else:
        source_path = str(_safe_source_path(scenario_record.source_file))
        verified_source = {
            "content_bundle": {
                "bundle_id": bundle_manifest["bundle_id"],
                "content_sha256": bundle_manifest["content_sha256"],
                "source_pin": bundle_manifest["source_pin"],
            },
            "source": {
                "path": source_path,
                "sha256": content_bundle._sha256(source_bytes),
                "size_bytes": len(source_bytes),
                "block_provenance": scope.scenario_id,
            },
        }
    omitted_indexes = sorted(set(range(len(rows))) - included_indexes)
    coverage: dict[str, Any] = {
        "kind": (
            "inherited-fixed-single-unit-rows"
            if inherited_block is not None
            else "direct-fixed-single-unit-rows"
        ),
        "deployment_row_count": len(rows),
        "supported_requirement_count": len(requirements),
        "uninterpreted_row_indexes": omitted_indexes,
        "ignored_fields": sorted(used_fields),
        "complete": False,
        "start_eligible": False,
    }
    if inherited_block is not None:
        coverage["inherited_block"] = inherited_block
    body: dict[str, Any] = {
        "schema_version": SELECTION_CONTRACT_SCHEMA_VERSION,
        "contract_kind": SELECTION_CONTRACT_KIND,
        "selection": selected,
        "content_bundle": verified_source["content_bundle"],
        "source": {
            key: verified_source["source"][key]
            for key in ("path", "sha256", "size_bytes", "block_provenance")
        },
        "requirements": requirements,
        "coverage": coverage,
    }
    body["contract_sha256"] = content_bundle._sha256(
        content_bundle._canonical_json(body)
    )
    return body


def _fixed_multi_unit_values(
    row: Any,
) -> tuple[list[str], str, list[str]] | None:
    """Return only a literal one-hex multi-unit row with no interpreted extras."""
    if (
        not isinstance(row, dict)
        or not {"placement", "units"}.issubset(row)
        or not set(row).issubset({"placement", "units", "trucks"})
    ):
        return None
    placement = row["placement"]
    if not isinstance(placement, dict) or set(placement) != {"hexes"}:
        return None
    hexes = placement["hexes"]
    if (
        not isinstance(hexes, list)
        or len(hexes) != 1
        or not isinstance(hexes[0], str)
        or HEX_ID.fullmatch(hexes[0]) is None
    ):
        return None
    units = row["units"]
    if not isinstance(units, list) or len(units) < 2:
        return None
    unit_ids: list[str] = []
    for unit in units:
        if (
            not isinstance(unit, dict)
            or set(unit) != {"unit"}
            or not isinstance(unit["unit"], str)
            or UNIT_ID.fullmatch(unit["unit"]) is None
        ):
            return None
        unit_ids.append(unit["unit"])
    if len(set(unit_ids)) != len(unit_ids):
        return None
    return unit_ids, hexes[0], sorted(set(row) - {"placement", "units"})


def _fixed_attached_unit_values(
    row: Any,
) -> tuple[str, str, str, list[str], list[str]] | None:
    """Read one literal, one-hex parent with one directly listed attachment."""
    if (
        not isinstance(row, dict)
        or not {"placement", "units"}.issubset(row)
        or not set(row).issubset({"placement", "units", "trucks"})
    ):
        return None
    placement = row["placement"]
    units = row["units"]
    if (
        not isinstance(placement, dict)
        or set(placement) != {"hexes"}
        or not isinstance(placement["hexes"], list)
        or len(placement["hexes"]) != 1
        or not isinstance(placement["hexes"][0], str)
        or HEX_ID.fullmatch(placement["hexes"][0]) is None
        or not isinstance(units, list)
        or len(units) != 1
    ):
        return None
    unit = units[0]
    if (
        not isinstance(unit, dict)
        or set(unit) not in ({"unit", "attached"}, {"unit", "attached", "notes"})
        or not isinstance(unit["unit"], str)
        or UNIT_ID.fullmatch(unit["unit"]) is None
        or not isinstance(unit["attached"], list)
        or len(unit["attached"]) != 1
        or not isinstance(unit["attached"][0], str)
        or UNIT_ID.fullmatch(unit["attached"][0]) is None
        or unit["unit"] == unit["attached"][0]
    ):
        return None
    notes = unit.get("notes", [])
    if not isinstance(notes, list) or any(
        not isinstance(note, str) or not note.strip() for note in notes
    ):
        return None
    return (
        unit["unit"],
        unit["attached"][0],
        placement["hexes"][0],
        sorted(set(row) - {"placement", "units"}),
        notes,
    )


def _scenario_detachment_source_matches(
    source_document: dict[str, Any],
    side: str,
    assigned_parent: str,
    child_id: str,
) -> list[str]:
    """Find direct opening rows that explicitly detach a child from its OA parent."""
    side_document = source_document.get("sides", {}).get(side)
    deployments = (
        side_document.get("deployments") if isinstance(side_document, dict) else None
    )
    if not isinstance(deployments, list):
        return []
    pointers: list[str] = []
    for deployment_index, deployment in enumerate(deployments):
        units = deployment.get("units") if isinstance(deployment, dict) else None
        if not isinstance(units, list):
            continue
        for unit_index, unit in enumerate(units):
            if not isinstance(unit, dict) or unit.get("unit") != assigned_parent:
                continue
            detached = unit.get("detached")
            if not isinstance(detached, list):
                continue
            matches = [
                detached_index
                for detached_index, detached_id in enumerate(detached)
                if detached_id == child_id
            ]
            if len(matches) == 1:
                pointers.append(
                    f"/sides/{side}/deployments/{deployment_index}/units/"
                    f"{unit_index}/detached/{matches[0]}"
                )
            elif matches:
                return []
    return pointers


def _project_direct_opening_attachment(
    row: Any,
    side: str,
    index: int,
    oa_records: dict[str, dict[str, Any]],
    source_document: dict[str, Any],
) -> tuple[list[str], str, list[str], list[dict[str, Any]]] | None:
    """Resolve one row only when its active OA relation is source-pinned."""
    values = _fixed_attached_unit_values(row)
    if values is None:
        return None
    parent_id, child_id, location_id, ignored_fields, scenario_notes = values
    if scenario_notes and not (
        side == "axis"
        and index == 5
        and parent_id == "unit:it:62nd-marmarica-div-hq"
        and child_id == "unit:it:lxiil-tank-bn"
        and scenario_notes == [MARMARICA_OPENING_ATTACHMENT_NOTE]
    ):
        return None
    parent_record = oa_records.get(parent_id)
    child_record = oa_records.get(child_id)
    assigned_parent = (
        child_record.get("parent") if isinstance(child_record, dict) else None
    )
    assigned_parent_record = (
        oa_records.get(assigned_parent) if isinstance(assigned_parent, str) else None
    )
    relations = (
        child_record.get("opening_attachment_relations")
        if isinstance(child_record, dict)
        else None
    )
    if (
        not isinstance(parent_record, dict)
        or not isinstance(child_record, dict)
        or not isinstance(assigned_parent_record, dict)
        or parent_record.get("nation") != parent_id.split(":", 2)[1]
        or child_record.get("nation") != child_id.split(":", 2)[1]
        or assigned_parent_record.get("nation") != child_record.get("nation")
        or parent_record.get("arrives") != "deployed"
        or child_record.get("arrives") != "deployed"
        or not isinstance(relations, list)
        or len(relations) != 1
        or not isinstance(assigned_parent, str)
        or UNIT_ID.fullmatch(assigned_parent) is None
        or assigned_parent in {parent_id, child_id}
    ):
        return None
    relation = relations[0]
    if (
        not isinstance(relation, dict)
        or relation.get("attached_to") != parent_id
        or relation.get("source_path") != child_record.get("source_file")
        or not isinstance(relation.get("source_sha256"), str)
        or re.fullmatch(r"[0-9a-f]{64}", relation["source_sha256"]) is None
        or not isinstance(relation.get("source_pointer"), str)
        or not re.fullmatch(
            r"/formations/[0-9]+/attached/[0-9]+", relation["source_pointer"]
        )
    ):
        return None
    nominal_detachments = _scenario_detachment_source_matches(
        source_document, side, assigned_parent, child_id
    )
    if len(nominal_detachments) != 1:
        return None
    pointer = f"/sides/{side}/deployments/{index}"
    attachment = {
        "unit_id": child_id,
        "attached_to": parent_id,
        "assigned_parent": assigned_parent,
        "scenario_source_pointer": f"{pointer}/units/0/attached/0",
        "oa_source": {
            "path": relation["source_path"],
            "sha256": relation["source_sha256"],
            "pointer": relation["source_pointer"],
        },
    }
    return [parent_id, child_id], location_id, ignored_fields, [attachment]


def _project_direct_matruh_garrison_group(
    row: Any,
    side: str,
    index: int,
    oa_records: dict[str, dict[str, Any]],
    source_document: dict[str, Any],
    bundle_manifest: dict[str, Any],
    *,
    root: Path,
) -> tuple[list[str], str, list[str], list[dict[str, Any]], dict[str, str]] | None:
    """Project the exact six-counter Matruh garrison without deriving TOE."""
    if side != "cw" or index != 7:
        return None
    expected_attached = list(MATRUH_GARRISON_MEMBERS[:3])
    expected_assigned = list(MATRUH_GARRISON_MEMBERS[3:])
    if (
        not isinstance(row, dict)
        or set(row) != {"placement", "units", "trucks"}
        or row.get("placement") != {"hexes": ["D3714"]}
        or not isinstance(row.get("trucks"), dict)
        or not isinstance(row.get("units"), list)
        or len(row["units"]) != 1
    ):
        return None
    source_unit = row["units"][0]
    if (
        not isinstance(source_unit, dict)
        or set(source_unit) != {"unit", "attached", "assigned", "notes"}
        or source_unit.get("unit") != MATRUH_GARRISON_ID
        or source_unit.get("attached") != expected_attached
        or source_unit.get("assigned") != expected_assigned
        or source_unit.get("notes") != [MATRUH_GARRISON_ERRATA_NOTE]
    ):
        return None

    scenario_pointer = f"/sides/cw/deployments/{index}"
    group_unit_ids = [MATRUH_GARRISON_ID, *MATRUH_GARRISON_MEMBERS]
    if len(set(group_unit_ids)) != len(group_unit_ids):
        return None

    oa_path = "data/oa/cw.json"
    oa_bytes, oa_ledger = _verified_bundle_bytes(
        bundle_manifest, root, oa_path, "Matruh garrison organization source"
    )
    oa_document = _strict_json_bytes(oa_bytes, "Matruh garrison organization source")
    formations = (
        oa_document.get("formations") if isinstance(oa_document, dict) else None
    )
    if not isinstance(formations, list):
        return None
    oa_rows: dict[str, tuple[int, int, dict[str, Any]]] = {}
    for formation_index, formation in enumerate(formations):
        units = formation.get("units") if isinstance(formation, dict) else None
        if not isinstance(units, list):
            continue
        for unit_index, unit in enumerate(units):
            unit_id = unit.get("id") if isinstance(unit, dict) else None
            if isinstance(unit_id, str) and unit_id in group_unit_ids:
                if unit_id in oa_rows:
                    return None
                oa_rows[unit_id] = (formation_index, unit_index, unit)
    if set(oa_rows) != set(group_unit_ids):
        return None

    garrison = oa_rows[MATRUH_GARRISON_ID][2]
    garrison_record = oa_records.get(MATRUH_GARRISON_ID)
    if (
        not isinstance(garrison_record, dict)
        or garrison_record.get("nation") != "cw"
        or garrison_record.get("parent") is not None
        or garrison.get("parent") is not None
        or garrison.get("arrives") is not None
        or not isinstance(garrison.get("notes"), list)
        or not any(
            isinstance(note, str) and note.startswith("no unit table; sheet text:")
            for note in garrison.get("notes", [])
        )
    ):
        return None

    relation_sources: list[dict[str, Any]] = []
    relation_rows = [
        ("attached", expected_attached),
        ("assigned", expected_assigned),
    ]
    rule_path = "rules/70-organisation.md"
    rule_bytes, rule_ledger = _verified_bundle_bytes(
        bundle_manifest, root, rule_path, "starting attachment rule"
    )
    try:
        rule_text = rule_bytes.decode("utf-8")
    except UnicodeDecodeError:
        return None
    if re.search(r"(?m)^::: spi 4\.25\s*$", rule_text) is None:
        return None

    for relation_kind, unit_ids in relation_rows:
        for relation_index, unit_id in enumerate(unit_ids):
            record = oa_records.get(unit_id)
            oa_row = oa_rows[unit_id][2]
            oa_parent = record.get("parent") if isinstance(record, dict) else None
            if (
                not isinstance(record, dict)
                or record.get("nation") != "cw"
                or record.get("source_file") != oa_path
                or record.get("arrives") != "deployed"
                or oa_row.get("id") != unit_id
                or oa_row.get("parent") != oa_parent
                or (oa_parent is not None and not isinstance(oa_parent, str))
            ):
                return None
            relation_sources.append(
                {
                    "unit_id": unit_id,
                    "active_parent": MATRUH_GARRISON_ID,
                    "scenario_relation": relation_kind,
                    "scenario_source_pointer": (
                        f"{scenario_pointer}/units/0/{relation_kind}/{relation_index}"
                    ),
                    "oa_assigned_parent": oa_parent,
                    "oa_source": {
                        "path": oa_path,
                        "sha256": oa_ledger["sha256"],
                        "pointer": (
                            f"/formations/{oa_rows[unit_id][0]}/units/"
                            f"{oa_rows[unit_id][1]}"
                        ),
                    },
                }
            )
    return (
        group_unit_ids,
        "D3714",
        ["trucks"],
        relation_sources,
        {
            "reference": "CNA1979:4.25",
            "path": rule_path,
            "sha256": rule_ledger["sha256"],
        },
    )


def _project_tripoli_box(
    source: dict[str, Any],
    bundle: dict[str, Any],
    root: Path,
    occupied: set[str],
) -> dict[str, Any] | None:
    """Resolve the one exact region-box roster by the ledger-bound OA tree."""
    rows = source["sides"]["axis"]["deployments"]
    row = {
        "placement": {"box": "tripoli"},
        "units": [
            {"unit": "unit:it:2nd-ccnn-div-hq"},
            {"formation": "it:3rd-ccnn-21st-april-div"},
            {"unit": "unit:it:xxii-corps-artillery-regt"},
            {"unit": "unit:it:xxiii-corps-artillery-regt"},
        ],
    }
    if len(rows) <= 24 or rows[24] != row:
        return None
    data, ledger = _verified_bundle_bytes(bundle, root, "data/oa/it.json", "Tripoli OA")
    formations = _strict_json_bytes(data, "Tripoli OA")["formations"]
    records = {
        u["id"]: (u, f"/formations/{i}/units/{j}", f["id"])
        for i, f in enumerate(formations)
        for j, u in enumerate(f["units"])
    }

    def descendants(uid: str) -> list[str]:
        return [
            uid,
            *(
                d
                for key, (u, _, _) in records.items()
                if u.get("parent") == uid
                for d in descendants(key)
            ),
        ]

    members = descendants(row["units"][0]["unit"])
    members += [
        uid for uid, (_, _, f) in records.items() if f == "3rd-ccnn-21st-april-div"
    ]
    members += [entry["unit"] for entry in row["units"][2:]]
    selected = set(members)
    if len(members) != 22 or len(selected) != 22 or selected & occupied:
        return None
    if any(
        records[uid][0].get("arrives") != "deployed"
        or records[uid][0].get("parent") not in selected | {None}
        for uid in members
    ):
        return None

    # Reject references to a selected member, its OA ancestor or its formation
    # elsewhere in either side's authored deployments (including assignment lists).
    def strings(value: Any) -> set[str]:
        if isinstance(value, str):
            return {value}
        if isinstance(value, dict):
            return {v for item in value.values() for v in strings(item)}
        if isinstance(value, list):
            return {v for item in value for v in strings(item)}
        return set()

    for side, document in source["sides"].items():
        for i, other in enumerate(document.get("deployments", [])):
            if side == "axis" and i == 24:
                continue
            refs = strings(other)
            if refs & selected or any(
                "it:" + records[uid][2] in refs for uid in members
            ):
                return None
            for ref in refs & records.keys():
                if selected.intersection(descendants(ref)):
                    return None
    for path in ("rules/scenarios/00-reading-scenarios.md", "rules/40-movement.md"):
        _verified_bundle_bytes(bundle, root, path, "Tripoli placement rule")
    return {
        "id": "setup.axis.deployment.24.group.location",
        "side": "axis",
        "unit_ids": members,
        "location": {"kind": "holding-box", "id": "tripoli"},
        "source_pointer": "/sides/axis/deployments/24",
        "ignored_fields": [],
        "attachments": [],
        "oa_members": [
            {
                "unit_id": uid,
                "assigned_parent": records[uid][0].get("parent"),
                "oa_source": {
                    "path": "data/oa/it.json",
                    "sha256": ledger["sha256"],
                    "pointer": records[uid][1],
                },
            }
            for uid in members
        ],
    }


_RETAINED_HQ_ROWS = {
    ("axis", 4): (
        "it",
        2,
        {
            "placement": {"hexes": ["C3919"]},
            "trucks": {"heavy": 5, "medium": 5},
            "units": [
                {
                    "detached": [
                        "unit:it:lxiil-tank-bn",
                        "unit:it:lxiiil-tank-bn",
                        "unit:it:im-tank-bn",
                    ],
                    "unit": "unit:it:aresca-1st-regt-hq",
                }
            ],
        },
    ),
    ("cw", 8): (
        "cw",
        7,
        {
            "placement": {"hexes": ["D3612"]},
            "trucks": {"heavy": 5, "light": 5, "medium": 5},
            "units": [
                {
                    "detached": [
                        "unit:cw:1-krrc",
                        "unit:cw:2-rflbde",
                        "unit:cw:3-rha",
                        "unit:cw:4-rha",
                        "unit:cw:11-hus",
                        "unit:cw:1-rtr",
                    ],
                    "less": ["unit:cw:7-mtr-hq"],
                    "notes": [
                        (
                            "Every 7th Armoured unit placed elsewhere in this set-up "
                            "starts detached from it."
                        ),
                        (
                            "The 7th Motor Bde HQ arrives at OpStage 2 of Game-Turn 68 "
                            "(OA, 7th Armored Division sheet), so it is not set up."
                        ),
                    ],
                    "unit": "unit:cw:7th-armored-div-hq",
                }
            ],
        },
    ),
    ("cw", 9): (
        "cw",
        11,
        {
            "placement": {"hexes": ["D3615"]},
            "trucks": {"heavy": 2, "light": 5, "medium": 20},
            "units": [
                {
                    "detached": ["unit:cw:31-fld", "unit:cw:7-in-hq"],
                    "less": ["unit:cw:1-fld"],
                    "notes": [
                        (
                            "The 1st Field Artillery Regt arrives at OpStage 3 of "
                            "Game-Turn 3 (OA, Indian sheet; reinforcement schedule), so "
                            "it is not set up; 60.41 detaches only the 31st Field "
                            "Artillery and the 7th Indian Bde."
                        )
                    ],
                    "unit": "unit:cw:4-in-hq",
                }
            ],
        },
    ),
}


_NAMED_HQ_ROWS = {
    ("axis", 9): (
        "it",
        15,
        {
            "placement": {"place": "bardia"},
            "units": [
                {
                    "unit": "unit:it:trivioli-2nd-regt-hq",
                    "detached": ["unit:it:iim-tank-bn", "unit:it:ixl-tank-bn"],
                },
                {"formation": "it:bardia-garrison-hex-c4321"},
            ],
            "trucks": {"medium": 20},
            "notes": ["Printed as Bardia (C4321)."],
        },
    ),
    ("axis", 10): (
        "it",
        23,
        {
            "placement": {"place": "tobruk"},
            "units": [
                {"unit": "unit:it:libyan-tank-command-hq", "alone": True},
                {
                    "formation": "it:the-tobruk-garrison-hex-c4807",
                    "less": ["unit:it:the-san-giorgio"],
                    "notes": [
                        (
                            "The San Giorgio is the partly sunk "
                            "cruiser in Tobruk harbour (a note on "
                            "the OA sheet), a fixed harbour "
                            "blockship with no ID code or TOE, not "
                            "placed with the garrison: its OA "
                            "entry's `blockship` gives its hex and "
                            "values, and R-151 puts it in play in "
                            "every scenario that starts on Game-Turn "
                            "1."
                        )
                    ],
                },
            ],
            "trucks": {"medium": 5},
            "notes": [
                (
                    "Printed as Tobruk (C4807). 'HQ:' read as the HQ "
                    "counter only; unconfirmed."
                )
            ],
        },
    ),
}
_NAMED_HQ_ROWS[("axis", 20)] = (
    "it",
    3,
    {
        "placement": {"place": "soluch"},
        "units": [
            {"unit": "unit:it:soluch-garrison-at-coy"},
            {
                "unit": "unit:it:soluch-garrison-arty-regt",
                "notes": [
                    (
                        "The printed 'Soluch Garrison' is taken as both Soluch "
                        "garrison counters of the Minor Garrison Units sheet "
                        "(the AT company and the artillery regiment); the X "
                        "Corps artillery regiment is the separate 'X Cp "
                        "(Ar)'."
                    )
                ],
            },
            {"unit": "unit:it:x-corps-artillery-regt"},
        ],
        "notes": ["Printed as Soluch (A4130)."],
    },
)
_NAMED_HQ_CELLS = {9: "C4321", 10: "C4807", 20: "A4130"}


def _project_retained_hq_group(source, bundle, root, side, index, occupied, places):
    """Resolve the exact retained roster, not the truck pool or combat state."""
    nation, count, expected = (_RETAINED_HQ_ROWS | _NAMED_HQ_ROWS)[(side, index)]
    if (side, index) in _NAMED_HQ_ROWS:
        cell = _NAMED_HQ_CELLS[index]
        if (
            not places
            or places.get(expected["placement"]["place"], (None, None))[1] != cell
        ):
            return None
    else:
        cell = expected["placement"]["hexes"][0]
    rows = source["sides"][side]["deployments"]
    if len(rows) <= index or rows[index] != expected:
        return None
    path = f"data/oa/{nation}.json"
    data, ledger = _verified_bundle_bytes(bundle, root, path, "retained HQ OA")
    formations = _strict_json_bytes(data, "retained HQ OA")["formations"]
    records = {
        u["id"]: (u, f"/formations/{i}/units/{j}", f["id"])
        for i, f in enumerate(formations)
        for j, u in enumerate(f["units"])
    }

    def descendants(uid):
        return [
            uid,
            *(
                d
                for key, (u, _, _) in records.items()
                if u.get("parent") == uid
                for d in descendants(key)
            ),
        ]

    def expand(entry):
        if "unit" in entry:
            uid = entry["unit"]
            if uid not in records:
                return []
            members = [uid] if entry.get("alone") else descendants(uid)
        else:
            members = [
                uid
                for uid, (_, _, fid) in records.items()
                if entry.get("formation") == f"{nation}:{fid}"
            ]
        exclusions = {
            uid
            for key in entry.get("less", []) + entry.get("detached", [])
            if key in records
            for uid in descendants(key)
        }
        return (
            [uid for uid in members if uid not in exclusions]
            + entry.get("attached", [])
            + entry.get("assigned", [])
        )

    members = [uid for entry in expected["units"] for uid in expand(entry)]
    selected = set(members)
    if len(selected) != count or len(members) != count or selected & occupied:
        return None
    if any(records[uid][0].get("arrives") != "deployed" for uid in members):
        return None
    if any(
        selected.intersection(expand(other_entry))
        for other_side, doc in source["sides"].items()
        for other_index, other in enumerate(doc["deployments"])
        if (other_side, other_index) != (side, index)
        for other_entry in other.get("units", [])
    ):
        return None
    for entry in expected["units"]:
        for key in entry.get("detached", []) + entry.get("less", []):
            if (
                index == 10
                and side == "axis"
                and key == "unit:it:the-san-giorgio"
                and entry.get("formation") == "it:the-tobruk-garrison-hex-c4807"
            ):
                if records[key][2] != entry["formation"].split(":", 1)[
                    1
                ] or not records[key][0].get("blockship"):
                    return None
                _verified_bundle_bytes(
                    bundle, root, "rulings/R-151.md", "excluded harbour blockship"
                )
                continue
            if "unit" not in entry or key not in descendants(entry["unit"]):
                return None
            # A detached counter must be placed elsewhere or have an explicit future OA arrival.
            elsewhere = any(
                key in expand(other_entry)
                for other_side, doc in source["sides"].items()
                for other_index, other in enumerate(doc["deployments"])
                if (other_side, other_index) != (side, index)
                for other_entry in other.get("units", [])
            )
            arrival = records[key][0].get("arrives")
            if not elsewhere and not isinstance(arrival, dict):
                return None
            if key in {"unit:cw:7-in-hq", "unit:cw:1-fld"}:
                schedule, _ = _verified_bundle_bytes(
                    bundle,
                    root,
                    "data/tables/reinforcement-schedule.json",
                    "retained HQ future arrival",
                )
                event = _strict_json_bytes(schedule, "future arrival")["rows"][
                    4 if key == "unit:cw:7-in-hq" else 2
                ]
                if (
                    key not in event["units"]
                    or event["kind"] != "arrives"
                    or (event["game_turn"], event["opstage"])
                    != (arrival["game_turn"], arrival["opstage"])
                ):
                    return None
    for path_rule in ("rules/scenarios/00-reading-scenarios.md", "rulings/R-189.md"):
        _verified_bundle_bytes(bundle, root, path_rule, "forced retained HQ placement")
    return {
        "id": f"setup.{side}.deployment.{index}.group.location",
        "side": side,
        "unit_ids": members,
        "location": {"kind": "fixed-hex", "id": cell},
        "source_pointer": f"/sides/{side}/deployments/{index}",
        "ignored_fields": ["trucks"] if "trucks" in expected else [],
        "attachments": [],
        "oa_members": [
            {
                "unit_id": uid,
                "assigned_parent": records[uid][0].get("parent"),
                "oa_source": {
                    "path": path,
                    "sha256": ledger["sha256"],
                    "pointer": records[uid][1],
                },
            }
            for uid in members
        ],
    }


def _derive_atomic_fixed_groups(
    source_document: dict[str, Any],
    side: str,
    *,
    oa_records: dict[str, dict[str, Any]],
    duplicate_source_units: set[str],
    already_supported_units: set[str],
    attached_source_pointers: set[str] | None = None,
    include_matruh_garrison: bool = False,
    bundle_manifest: dict[str, Any] | None = None,
    root: Path = ROOT,
) -> list[dict[str, Any]]:
    """Project exact direct rows without expanding listed members' OA children."""
    side_document = source_document.get("sides", {}).get(side)
    rows = side_document.get("deployments") if isinstance(side_document, dict) else None
    if not isinstance(rows, list):
        return []

    children: dict[str, set[str]] = {}
    for unit_id, record in oa_records.items():
        parent = record.get("parent")
        if isinstance(parent, str):
            children.setdefault(parent, set()).add(unit_id)

    groups: list[dict[str, Any]] = []
    for index, row in enumerate(rows):
        values = _fixed_multi_unit_values(row)
        attachments: list[dict[str, Any]] = []
        opening_relationships: list[dict[str, Any]] = []
        starting_attachment_rule: dict[str, str] | None = None
        if values is None:
            pointer = f"/sides/{side}/deployments/{index}"
            if pointer in (attached_source_pointers or set()):
                attachment_projection = _project_direct_opening_attachment(
                    row, side, index, oa_records, source_document
                )
                if attachment_projection is None:
                    continue
                unit_ids, location_id, ignored_fields, attachments = (
                    attachment_projection
                )
            elif (
                include_matruh_garrison
                and bundle_manifest is not None
                and side == "cw"
                and index == 7
            ):
                projection = _project_direct_matruh_garrison_group(
                    row,
                    side,
                    index,
                    oa_records,
                    source_document,
                    bundle_manifest,
                    root=root,
                )
                if projection is None:
                    continue
                (
                    unit_ids,
                    location_id,
                    ignored_fields,
                    opening_relationships,
                    starting_attachment_rule,
                ) = projection
            else:
                continue
        else:
            unit_ids, location_id, ignored_fields = values
        if any(
            unit_id in duplicate_source_units or unit_id in already_supported_units
            for unit_id in unit_ids
        ):
            continue
        records = [oa_records.get(unit_id) for unit_id in unit_ids]
        if any(record is None for record in records):
            continue
        resolved_records = [record for record in records if record is not None]
        if any(
            record.get("nation") != unit_id.split(":", 2)[1]
            or (not attachments and children.get(unit_id))
            for unit_id, record in zip(unit_ids, resolved_records, strict=True)
        ):
            continue

        pointer = f"/sides/{side}/deployments/{index}"
        group_document = {
            "id": f"setup.{side}.deployment.{index}.group.location",
            "side": side,
            "unit_ids": unit_ids,
            "location": {"kind": "fixed-hex", "id": location_id},
            "source_pointer": pointer,
            "ignored_fields": ignored_fields,
            "attachments": attachments,
        }
        if opening_relationships:
            group_document["opening_relationships"] = opening_relationships
            group_document["starting_attachment_rule"] = starting_attachment_rule
        groups.append(group_document)
    return groups


def _starting_toe_for_first_line_trucks(
    record: dict[str, Any],
) -> tuple[int, str] | None:
    """Return current TOE only for a printed N mark or explicit OA TOE lines."""
    payload = record.get("payload")
    characteristics = record.get("characteristics")
    if (
        not isinstance(payload, dict)
        or not isinstance(characteristics, dict)
        or payload.get("arrives") != "deployed"
        or record.get("special_kind") is not None
        or not isinstance(characteristics.get("max_toe"), int)
        or isinstance(characteristics.get("max_toe"), bool)
        or characteristics["max_toe"] < 1
    ):
        return None

    mark = payload.get("toe_mark")
    if mark == "N" and payload.get("toe") == []:
        return characteristics["max_toe"], "oa-n-mark-equals-maximum"
    if mark is not None:
        return None
    toe = payload.get("toe")
    weapon_refs = record.get("weapon_refs")
    if (
        not isinstance(toe, list)
        or not toe
        or not isinstance(weapon_refs, list)
        or len(weapon_refs) != len(toe)
        or any(
            not isinstance(line, dict)
            or not isinstance(line.get("points"), int)
            or isinstance(line.get("points"), bool)
            or line["points"] < 1
            for line in toe
        )
        or any(
            not isinstance(ref, dict) or ref.get("disposition") != "resolved"
            for ref in weapon_refs
        )
    ):
        return None
    current = sum(line["points"] for line in toe)
    if current > characteristics["max_toe"]:
        return None
    return current, "oa-explicit-toe-lines"


def _first_line_truck_recipient_eligible(record: dict[str, Any]) -> bool:
    """Apply the narrow Land-only foot-infantry / gun transport eligibility."""
    payload = record.get("payload")
    characteristics = record.get("characteristics")
    if not isinstance(payload, dict) or not isinstance(characteristics, dict):
        return False
    unit_type = characteristics.get("unit_type")
    cpa = characteristics.get("cpa")
    if isinstance(cpa, str) and cpa.endswith("+"):
        # Historically motorised battalions have a separate first-service rule.
        return False
    if isinstance(unit_type, str) and unit_type.startswith("Infantry"):
        infantry_type = payload.get("infantry_type")
        return infantry_type in {"machine-gun", "heavy-weapons"} or (
            infantry_type is None
            and payload.get("vehicle") is None
            and record.get("special_kind") is None
        )
    if unit_type in {"Artillery Battalion-Eq", "Anti-tank Battalion-Eq"}:
        return (
            isinstance(cpa, int)
            and not isinstance(cpa, bool)
            and cpa >= 0
            and bool(record.get("weapon_refs"))
        )
    return False


def _derive_first_line_truck_splits(
    selection: HotseatSelection,
    source_document: dict[str, Any],
    groups_by_side: dict[str, list[dict[str, Any]]],
    *,
    oa_records: dict[str, dict[str, Any]],
    bundle_manifest: dict[str, Any],
    root: Path,
) -> dict[str, Any]:
    """Derive one genuine, bounded Land-only split where all input is explicit."""
    result: dict[str, Any] = {
        "schema_version": HOTSEAT_FIRST_LINE_TRUCK_SPLIT_SCHEMA_VERSION,
        "kind": "direct-fixed-first-line-truck-motorisation-splits",
        "allocations": [],
        "complete": False,
        "start_eligible": False,
    }
    if selection.mode != "land-only":
        return result

    has_supported_pool_shape = False
    for side in sorted(SIDES):
        rows = source_document.get("sides", {}).get(side, {}).get("deployments")
        if not isinstance(rows, list):
            continue
        groups_by_pointer = {
            group["source_pointer"]: group for group in groups_by_side.get(side, [])
        }
        for index, row in enumerate(rows):
            pointer = f"/sides/{side}/deployments/{index}"
            group = groups_by_pointer.get(pointer)
            trucks = row.get("trucks") if isinstance(row, dict) else None
            if (
                group is not None
                and len(group["unit_ids"]) == 2
                and isinstance(trucks, dict)
                and trucks
                and not set(trucks) - {"light", "medium", "heavy"}
                and all(
                    isinstance(count, int)
                    and not isinstance(count, bool)
                    and count >= 0
                    for count in trucks.values()
                )
                and trucks.get("medium", 0) + trucks.get("heavy", 0) > 0
            ):
                has_supported_pool_shape = True
                break
        if has_supported_pool_shape:
            break
    if not has_supported_pool_shape:
        return result

    rule_paths = [
        "rules/scenarios/00-reading-scenarios.md",
        "rules/95-abstract-logistics-and-air.md",
        "rules/40-movement.md",
    ]
    rule_sources = []
    for source_path in rule_paths:
        _data, ledger = _verified_bundle_bytes(
            bundle_manifest, root, source_path, "first-line truck rule source"
        )
        rule_sources.append({"path": source_path, "sha256": ledger["sha256"]})

    unit_table_path = "data/tables/unit-characteristics.json"
    _unit_table_bytes, unit_table_ledger = _verified_bundle_bytes(
        bundle_manifest, root, unit_table_path, "unit characteristics table"
    )
    scenario_path = (
        f"data/scenarios/{selection.scenario_id.removeprefix('scenario:')}.json"
    )
    scenario_ledger = _ledger_record(bundle_manifest, scenario_path)
    candidates: list[dict[str, Any]] = []
    for side in sorted(SIDES):
        rows = source_document.get("sides", {}).get(side, {}).get("deployments")
        if not isinstance(rows, list):
            continue
        groups_by_pointer = {
            group["source_pointer"]: group for group in groups_by_side.get(side, [])
        }
        for index, row in enumerate(rows):
            pointer = f"/sides/{side}/deployments/{index}"
            group = groups_by_pointer.get(pointer)
            trucks = row.get("trucks") if isinstance(row, dict) else None
            if group is None or not isinstance(trucks, dict) or not trucks:
                continue
            if set(trucks) - {"light", "medium", "heavy"} or any(
                not isinstance(count, int) or isinstance(count, bool) or count < 0
                for count in trucks.values()
            ):
                continue
            if len(group["unit_ids"]) != 2:
                continue
            counts = {
                kind: trucks[kind]
                for kind in ("light", "medium", "heavy")
                if kind in trucks
            }
            motorisation_points = counts.get("medium", 0) + counts.get("heavy", 0)
            if motorisation_points < 1:
                continue
            recipient_records = [
                oa_records.get(unit_id) for unit_id in group["unit_ids"]
            ]
            if any(record is None for record in recipient_records):
                continue
            resolved_records = [
                record for record in recipient_records if record is not None
            ]
            if any(
                record.get("nation") != unit_id.split(":", 2)[1]
                or not _first_line_truck_recipient_eligible(record)
                for unit_id, record in zip(
                    group["unit_ids"], resolved_records, strict=True
                )
            ):
                continue
            current_values = [
                _starting_toe_for_first_line_trucks(record)
                for record in resolved_records
            ]
            if any(value is None for value in current_values):
                continue
            current = [value[0] for value in current_values if value is not None]
            bases = [value[1] for value in current_values if value is not None]
            if len(current) != 2 or sum(current) < motorisation_points:
                continue
            choices = []
            for first_recipient_points in range(
                min(motorisation_points, current[0]) + 1
            ):
                second_recipient_points = motorisation_points - first_recipient_points
                if second_recipient_points > current[1]:
                    continue
                value = f"split-{first_recipient_points}-{second_recipient_points}"
                choices.append(
                    {
                        "value": value,
                        "allocations": [
                            {
                                "unit_id": group["unit_ids"][0],
                                "motorisation_points": first_recipient_points,
                            },
                            {
                                "unit_id": group["unit_ids"][1],
                                "motorisation_points": second_recipient_points,
                            },
                        ],
                    }
                )
            if len(choices) < 2:
                continue
            oa_path = resolved_records[0].get("source_file")
            if not isinstance(oa_path, str) or any(
                record.get("source_file") != oa_path for record in resolved_records
            ):
                continue
            oa_ledger = _ledger_record(bundle_manifest, oa_path)
            candidates.append(
                {
                    "requirement_id": f"{group['id']}.first-line-truck-motorisation",
                    "group_id": group["id"],
                    "side": side,
                    "location": group["location"]["id"],
                    "source_pointer": pointer,
                    "truck_counts": counts,
                    "motorisation_points": motorisation_points,
                    "recipients": [
                        {
                            "unit_id": unit_id,
                            "current_toe_points": current[index],
                            "current_toe_basis": bases[index],
                            "transport_basis": (
                                "foot-infantry-not-meharisti"
                                if resolved_records[index]["characteristics"][
                                    "unit_type"
                                ].startswith("Infantry")
                                else "gun-with-cpa-0-plus"
                            ),
                            "historical_motorized_priority": False,
                        }
                        for index, unit_id in enumerate(group["unit_ids"])
                    ],
                    "choices": choices,
                    "rule_references": [
                        "CNA1979:59.4",
                        "CNA1979:59.63",
                        "CNA1979:32.51",
                        "CNA1979:8.91",
                        "R-123",
                    ],
                    "source": {
                        "scenario_path": scenario_path,
                        "scenario_sha256": scenario_ledger["sha256"],
                        "oa_path": oa_path,
                        "oa_sha256": oa_ledger["sha256"],
                        "characteristics_path": unit_table_path,
                        "characteristics_sha256": unit_table_ledger["sha256"],
                        "rules": rule_sources,
                    },
                }
            )
    # The source order makes multiple independently validated groups
    # deterministic; unsupported rows remain pending.
    result["allocations"] = candidates
    return result


def _derive_player_supply_group_placements(
    selection: HotseatSelection,
    source_document: dict[str, Any],
    scenario_source: dict[str, Any],
    bundle_manifest: dict[str, Any],
    *,
    root: Path,
) -> dict[str, Any]:
    """Derive one together-placement from its authored locators and map."""
    result: dict[str, Any] = {
        "schema_version": HOTSEAT_PLAYER_SUPPLY_GROUP_SCHEMA_VERSION,
        "kind": HOTSEAT_PLAYER_SUPPLY_GROUP_KIND,
        "groups": [],
        "complete": False,
        "start_eligible": False,
    }
    if (
        selection.scenario_id != "scenario:grazianis-offensive"
        or selection.mode != "land-only"
    ):
        return result

    abstraction = source_document.get("abstractions", {}).get("air_and_logistics")
    replacements = (
        abstraction.get("replaces") if isinstance(abstraction, dict) else None
    )
    additions = abstraction.get("adds") if isinstance(abstraction, dict) else None
    cw = replacements.get("cw") if isinstance(replacements, dict) else None
    rows = cw.get("supply") if isinstance(cw, dict) else None
    if (
        not isinstance(abstraction, dict)
        or "CNA1979:60.92" not in abstraction.get("sources", [])
        or not isinstance(rows, list)
        or len(rows) <= 3
    ):
        raise SetupContractError(
            "Graziani Land-only first Commonwealth supply choice is absent"
        )
    row = rows[2]
    placement = row.get("placement") if isinstance(row, dict) else None
    if (
        not isinstance(row, dict)
        or row.get("kind") != "supply-unit"
        or type(row.get("count")) is not int
        or row["count"] != 3
        or type(row.get("ammo")) is not int
        or row["ammo"] != 40
        or type(row.get("fuel")) is not int
        or row["fuel"] != 30
        or row.get("notes") != ["Dump I."]
        or not isinstance(placement, dict)
        or set(placement) != {"sheets", "west_of", "together"}
        or placement.get("sheets") != ["D"]
        or placement.get("west_of") != "D3714"
        or placement.get("together") is not True
    ):
        raise SetupContractError(
            "Graziani Land-only first Commonwealth supply row differs from its verified form"
        )

    scenario_path = scenario_source.get("path")
    scenario_sha256 = scenario_source.get("sha256")
    if (
        scenario_path != "data/scenarios/grazianis-offensive.json"
        or not isinstance(scenario_sha256, str)
        or re.fullmatch(r"[0-9a-f]{64}", scenario_sha256) is None
    ):
        raise SetupContractError(
            "player supply choice has malformed scenario provenance"
        )
    scenario_bytes, scenario_record = _verified_bundle_bytes(
        bundle_manifest, root, scenario_path, "player supply choice scenario"
    )
    if (
        content_bundle._sha256(scenario_bytes) != scenario_sha256
        or scenario_record.get("sha256") != scenario_sha256
    ):
        raise SetupContractError(
            "player supply choice scenario differs from its bundle"
        )

    map_bytes, map_record = _verified_bundle_bytes(
        bundle_manifest, root, MAP_HEXES_PATH, "player supply choice map"
    )
    places_bytes, _places_record = _verified_bundle_bytes(
        bundle_manifest, root, MAP_PLACES_PATH, "player supply choice places"
    )
    map_document = _strict_json_bytes(map_bytes, "player supply choice map")
    places_document = _strict_json_bytes(places_bytes, "player supply choice places")
    hex_rows = map_document.get("hexes") if isinstance(map_document, dict) else None
    place_rows = (
        places_document.get("places") if isinstance(places_document, dict) else None
    )
    if not isinstance(hex_rows, list) or not isinstance(place_rows, list):
        raise SetupContractError("player supply choice map inputs are malformed")
    hexes = {item.get("id"): item for item in hex_rows if isinstance(item, dict)}
    places = {item.get("id"): item for item in place_rows if isinstance(item, dict)}
    if len(hexes) != len(hex_rows) or len(places) != len(place_rows):
        raise SetupContractError("player supply choice map inputs have duplicate rows")

    target_pointer = "/abstractions/air_and_logistics/replaces/cw/supply/2"
    fixed_counts: dict[str, int] = {}
    source_rows: list[tuple[str, dict[str, Any]]] = []
    for block_name, sides in (("replaces", replacements), ("adds", additions)):
        if not isinstance(sides, dict):
            continue
        for side, side_data in sides.items():
            side_rows = (
                side_data.get("supply", []) if isinstance(side_data, dict) else None
            )
            if not isinstance(side_rows, list):
                raise SetupContractError("source supply rows are malformed")
            for index, source_row in enumerate(side_rows):
                if not isinstance(source_row, dict):
                    raise SetupContractError("source supply row is malformed")
                source_rows.append(
                    (
                        f"/abstractions/air_and_logistics/{block_name}/{side}/supply/{index}",
                        source_row,
                    )
                )
    if sum(pointer == target_pointer for pointer, _row in source_rows) != 1:
        raise SetupContractError("player supply choice pointer is not unique")

    for pointer, source_row in source_rows:
        if pointer == target_pointer or source_row.get("kind") not in {
            "supply-unit",
            "dummy-supply-unit",
        }:
            continue
        count = source_row.get("count", 1)
        source_placement = source_row.get("placement")
        if (
            type(count) is not int
            or count < 1
            or not isinstance(source_placement, dict)
        ):
            raise SetupContractError("fixed supply occupancy is malformed")
        fixed_locations: list[str] = []
        if set(source_placement) == {"place"}:
            place = places.get(source_placement["place"])
            if not isinstance(place, dict):
                raise SetupContractError("fixed supply place is not in the map catalog")
            place_hexes = place.get("hexes", [place.get("hex")])
            if not isinstance(place_hexes, list) or any(
                not isinstance(hex_id, str) or hex_id not in hexes
                for hex_id in place_hexes
            ):
                raise SetupContractError("fixed supply place has invalid map cells")
            if len(place_hexes) == 1:
                fixed_locations = place_hexes
        elif set(source_placement) == {"hexes"}:
            locations = source_placement["hexes"]
            if not isinstance(locations, list) or any(
                not isinstance(hex_id, str) or hex_id not in hexes
                for hex_id in locations
            ):
                raise SetupContractError("fixed supply hex list is invalid")
            if len(locations) == 1:
                fixed_locations = locations
        elif set(source_placement) == {"box"}:
            fixed_locations = []
        elif "sheets" in source_placement or "air_facility" in source_placement:
            # Other owner-chosen rows do not occupy a hex before their own
            # explicit record; they are never merged into this group.
            fixed_locations = []
        else:
            raise SetupContractError("supply placement form is not supported")
        for location in fixed_locations:
            fixed_counts[location] = fixed_counts.get(location, 0) + count

    candidate_ids: list[str] = []
    for location_id, cell in hexes.items():
        if (
            not isinstance(location_id, str)
            or HEX_ID.fullmatch(location_id) is None
            or cell.get("id") != location_id
            or cell.get("sheet") != location_id[0]
            or not isinstance(cell.get("terrain"), str)
        ):
            raise SetupContractError(
                "bundle map contains a malformed supply destination"
            )
        # Hex IDs are sheet + row RR + column CC. Both authored locators
        # apply: Map D, with a column strictly below D3714's column 14.
        if location_id[0] != "D" or int(location_id[3:5]) >= 14:
            continue
        settlement = cell.get("settlement")
        if settlement not in {None, "major-city", "village", "bir", "oasis"}:
            raise SetupContractError(
                "map supply destination has an unknown settlement type"
            )
        limit = 5 if settlement == "major-city" else 3
        if fixed_counts.get(location_id, 0) + row["count"] <= limit:
            candidate_ids.append(location_id)
    candidate_ids.sort()
    if len(candidate_ids) < 2:
        raise SetupContractError(
            "source placement has fewer than two legal map choices"
        )

    alexandria_target_pointer = "/abstractions/air_and_logistics/adds/cw/supply/0"
    cairo_target_pointer = "/abstractions/air_and_logistics/adds/cw/supply/1"
    cw_additions = additions.get("cw") if isinstance(additions, dict) else None
    added_supply_rows = (
        cw_additions.get("supply") if isinstance(cw_additions, dict) else None
    )
    if not isinstance(added_supply_rows, list) or len(added_supply_rows) <= 1:
        raise SetupContractError("Alexandria and Cairo opening supply rows are absent")
    alexandria_row = added_supply_rows[0]
    if alexandria_row != {
        "placement": {"hexes": ["E3613", "E3714"]},
        "kind": "supply-unit",
        "count": 3,
        "ammo": 40,
        "fuel": 60,
        "notes": ["Alexandria."],
    }:
        raise SetupContractError(
            "Alexandria opening supply row differs from its pinned form"
        )
    cairo_row = added_supply_rows[1]
    if cairo_row != {
        "placement": {"place": "cairo"},
        "kind": "supply-unit",
        "count": 3,
        "ammo": 40,
        "fuel": 60,
        "notes": ["Cairo."],
    }:
        raise SetupContractError(
            "Cairo opening supply row differs from its pinned form"
        )
    if (
        sum(
            pointer == alexandria_target_pointer for pointer, _source_row in source_rows
        )
        != 1
        or sum(pointer == cairo_target_pointer for pointer, _source_row in source_rows)
        != 1
    ):
        raise SetupContractError(
            "Alexandria or Cairo opening supply pointer is not unique"
        )

    alexandria_cells = ["E3613", "E3714"]
    expected_alexandria_places = {
        "alexandria-west": ("Alexandria (west hex)", "E3613"),
        "alexandria-east": ("Alexandria (east hex)", "E3714"),
    }
    for place_id, (name, location_id) in expected_alexandria_places.items():
        place = places.get(place_id)
        if (
            not isinstance(place, dict)
            or place.get("id") != place_id
            or place.get("name") != name
            or place.get("kind") != "major-city"
            or place.get("hex") != location_id
        ):
            raise SetupContractError(
                "Alexandria named-place mapping differs from its pinned cells"
            )
    alexandria_distribution_options = _city_supply_distribution_options(
        source_rows,
        places,
        hexes,
        target_pointer=alexandria_target_pointer,
        cells=alexandria_cells,
        count=alexandria_row["count"],
        city_name="Alexandria",
    )

    cairo_place = places.get("cairo")
    cairo_cells = ["E1730", "E1829", "E1830", "E1930", "E1931"]
    if (
        not isinstance(cairo_place, dict)
        or cairo_place.get("id") != "cairo"
        or cairo_place.get("name") != "Cairo"
        or cairo_place.get("kind") != "major-city"
        or cairo_place.get("hex") != "E1730"
        or cairo_place.get("hexes") != cairo_cells
    ):
        raise SetupContractError(
            "Cairo named-place mapping differs from its pinned cells"
        )
    distribution_options = _city_supply_distribution_options(
        source_rows,
        places,
        hexes,
        target_pointer=cairo_target_pointer,
        cells=cairo_cells,
        count=cairo_row["count"],
        city_name="Cairo",
    )

    axis_dump1_group = _derive_axis_player_supply_group(
        selection,
        source_document,
        scenario_source,
        bundle_manifest,
        source_index=5,
        dump_name="Dump 1.",
        requirement_suffix="dump1",
        candidate_id="C0101",
        reserved_locations=(),
        root=root,
    )
    axis_dump2_group = _derive_axis_player_supply_group(
        selection,
        source_document,
        scenario_source,
        bundle_manifest,
        source_index=6,
        dump_name="Dump 2.",
        requirement_suffix="dump2",
        candidate_id="C0102",
        reserved_locations=("C0101",),
        root=root,
    )
    groups = [
        {
            "requirement_id": "setup.cw.supply.replaces.2.together-location",
            "owner": "cw",
            "source_pointer": target_pointer,
            "count": row["count"],
            "ammo_points": row["ammo"],
            "fuel_points": row["fuel"],
            "placement": {
                "sheets": ["D"],
                "west_of": "D3714",
                "together": True,
            },
            "location_options": candidate_ids,
            "distribution_options": [],
            "source": {
                "scenario_path": scenario_path,
                "scenario_sha256": scenario_record["sha256"],
                "map_path": MAP_HEXES_PATH,
                "map_sha256": map_record["sha256"],
                "rule_references": ["CNA1979:59.2", "CNA1979:32.11", "R-189"],
            },
        },
        {
            "requirement_id": "setup.cw.supply.adds.0.alexandria-distribution",
            "owner": "cw",
            "source_pointer": alexandria_target_pointer,
            "count": alexandria_row["count"],
            "ammo_points": alexandria_row["ammo"],
            "fuel_points": alexandria_row["fuel"],
            "placement": {"hexes": alexandria_cells},
            "location_options": alexandria_cells,
            "distribution_options": alexandria_distribution_options,
            "source": {
                "scenario_path": scenario_path,
                "scenario_sha256": scenario_record["sha256"],
                "map_path": MAP_HEXES_PATH,
                "map_sha256": map_record["sha256"],
                "rule_references": [
                    "CNA1979:60.92",
                    "CNA1979:59.2",
                    "CNA1979:32.11",
                    "R-189",
                ],
            },
        },
        {
            "requirement_id": "setup.cw.supply.adds.1.cairo-distribution",
            "owner": "cw",
            "source_pointer": cairo_target_pointer,
            "count": cairo_row["count"],
            "ammo_points": cairo_row["ammo"],
            "fuel_points": cairo_row["fuel"],
            "placement": {"place": "cairo"},
            "location_options": cairo_cells,
            "distribution_options": distribution_options,
            "source": {
                "scenario_path": scenario_path,
                "scenario_sha256": scenario_record["sha256"],
                "map_path": MAP_HEXES_PATH,
                "map_sha256": map_record["sha256"],
                "rule_references": [
                    "CNA1979:60.92",
                    "CNA1979:59.2",
                    "CNA1979:32.11",
                    "R-189",
                ],
            },
        },
    ]
    if axis_dump1_group is not None:
        groups.append(axis_dump1_group)
    if axis_dump2_group is not None:
        groups.append(axis_dump2_group)
    return {
        "schema_version": HOTSEAT_PLAYER_SUPPLY_GROUP_SCHEMA_VERSION,
        "kind": HOTSEAT_PLAYER_SUPPLY_GROUP_KIND,
        "groups": groups,
        "complete": False,
        "start_eligible": False,
    }


def _derive_axis_player_supply_group(
    selection: HotseatSelection,
    source_document: dict[str, Any],
    scenario_source: dict[str, Any],
    bundle_manifest: dict[str, Any],
    *,
    source_index: int,
    dump_name: str,
    requirement_suffix: str,
    candidate_id: str,
    reserved_locations: tuple[str, ...],
    root: Path,
) -> dict[str, Any] | None:
    """Offer one verified safe cell for a directly authored Axis dump group.

    This deliberately offers one conservative subset cell per source row.
    Candidates are checked against every source-permitted Commonwealth
    opening cell using seam-aware map geometry; live supply occupancy is
    checked again on command apply. `reserved_locations` keeps separate
    source-authored dump groups in distinct cells.
    """
    if (
        selection.scenario_id != "scenario:grazianis-offensive"
        or selection.mode != "land-only"
    ):
        return None

    abstraction = source_document.get("abstractions", {}).get("air_and_logistics")
    replacements = (
        abstraction.get("replaces") if isinstance(abstraction, dict) else None
    )
    axis = replacements.get("axis") if isinstance(replacements, dict) else None
    axis_rows = axis.get("supply") if isinstance(axis, dict) else None
    source_pointer = (
        f"/abstractions/air_and_logistics/replaces/axis/supply/{source_index}"
    )
    expected_placement = {
        "sheets": ["C"],
        "not_within": {"of": "enemy-unit", "hexes": 4},
        "region": "libya",
        "together": True,
    }
    if not isinstance(abstraction, dict) or "CNA1979:60.92" not in abstraction.get(
        "sources", []
    ):
        raise SetupContractError("Graziani Land-only Axis supply source is absent")
    if not isinstance(axis_rows, list) or len(axis_rows) <= source_index:
        # The v10 producer is also used by exact historical projections and
        # by scoped synthetic fixtures that predate the Axis group.  Absence
        # is not treated as an inferred row; the contract remains unextended.
        return None
    row = axis_rows[source_index]
    if row != {
        "placement": expected_placement,
        "kind": "supply-unit",
        "count": 3,
        "ammo": 40,
        "fuel": 50,
        "notes": [dump_name],
    }:
        raise SetupContractError(f"Axis {dump_name} differs from its pinned source row")

    scenario_path = scenario_source.get("path")
    scenario_sha256 = scenario_source.get("sha256")
    if (
        scenario_path != "data/scenarios/grazianis-offensive.json"
        or not isinstance(scenario_sha256, str)
        or re.fullmatch(r"[0-9a-f]{64}", scenario_sha256) is None
    ):
        raise SetupContractError("Axis Dump 1 has malformed scenario provenance")
    scenario_bytes, scenario_record = _verified_bundle_bytes(
        bundle_manifest, root, scenario_path, "Axis Dump 1 scenario"
    )
    if (
        content_bundle._sha256(scenario_bytes) != scenario_sha256
        or scenario_record.get("sha256") != scenario_sha256
    ):
        raise SetupContractError("Axis Dump 1 scenario differs from its bundle")

    rule_path = "rules/scenarios/10-the-italians.md"
    rule_bytes, _rule_record = _verified_bundle_bytes(
        bundle_manifest, root, rule_path, "Axis Dump 1 placement rule"
    )
    rule_text = rule_bytes.decode("utf-8")
    stacking_path = "rules/95-abstract-logistics-and-air.md"
    stacking_bytes, _stacking_record = _verified_bundle_bytes(
        bundle_manifest, root, stacking_path, "Axis Dump 1 supply capacity rule"
    )
    stacking_text = stacking_bytes.decode("utf-8")
    setup_rule_path = "rules/50-stacking-and-zoc.md"
    setup_rule_bytes, _setup_rule_record = _verified_bundle_bytes(
        bundle_manifest, root, setup_rule_path, "Axis Dump 1 setup stacking rule"
    )
    setup_rule_text = setup_rule_bytes.decode("utf-8")
    rule_text_normalized = " ".join(rule_text.split())
    stacking_text_normalized = " ".join(stacking_text.split())
    setup_rule_text_normalized = " ".join(setup_rule_text.split())
    if (
        "Two more real dumps and two dummies go anywhere in the Libyan part of map C that is more than four hexes from every Commonwealth unit."
        not in rule_text_normalized
        or "At most **five** may stand in a major city hex, **three** in any other hex"
        not in stacking_text_normalized
        or "Where the set-up lets the owner choose among hexes, he must choose within the ceiling"
        not in setup_rule_text_normalized
    ):
        raise SetupContractError(
            "Axis Dump 1 placement rules differ from their pinned text"
        )

    map_bytes, map_record = _verified_bundle_bytes(
        bundle_manifest, root, MAP_HEXES_PATH, "Axis Dump 1 map"
    )
    places_bytes, _places_record = _verified_bundle_bytes(
        bundle_manifest, root, MAP_PLACES_PATH, "Axis Dump 1 places"
    )
    regions_bytes, _regions_record = _verified_bundle_bytes(
        bundle_manifest, root, MAP_REGIONS_PATH, "Axis Dump 1 regions"
    )
    sheets_bytes, _sheets_record = _verified_bundle_bytes(
        bundle_manifest, root, MAP_SHEETS_PATH, "Axis Dump 1 sheet geometry"
    )
    map_document = _strict_json_bytes(map_bytes, "Axis Dump 1 map")
    places_document = _strict_json_bytes(places_bytes, "Axis Dump 1 places")
    regions_document = _strict_json_bytes(regions_bytes, "Axis Dump 1 regions")
    sheets_document = _strict_json_bytes(sheets_bytes, "Axis Dump 1 sheet geometry")
    hex_rows = map_document.get("hexes") if isinstance(map_document, dict) else None
    place_rows = (
        places_document.get("places") if isinstance(places_document, dict) else None
    )
    sheet_rows = (
        sheets_document.get("sheets") if isinstance(sheets_document, dict) else None
    )
    if (
        not isinstance(hex_rows, list)
        or not isinstance(place_rows, list)
        or not isinstance(sheet_rows, dict)
        or not isinstance(regions_document, dict)
    ):
        raise SetupContractError("Axis Dump 1 map inputs are malformed")
    hexes = {item.get("id"): item for item in hex_rows if isinstance(item, dict)}
    places = {item.get("id"): item for item in place_rows if isinstance(item, dict)}
    if len(hexes) != len(hex_rows) or len(places) != len(place_rows):
        raise SetupContractError("Axis Dump 1 map inputs contain duplicate rows")

    candidate = hexes.get(candidate_id)
    if (
        not isinstance(candidate, dict)
        or candidate.get("id") != candidate_id
        or candidate.get("sheet") != "C"
        or not isinstance(candidate.get("terrain"), str)
        or candidate.get("settlement") == "major-city"
        or map_geom.country(candidate_id, regions_document) != "libya"
    ):
        raise SetupContractError(
            f"Axis {dump_name} candidate is not a verified ordinary Libyan hex"
        )
    if candidate_id in reserved_locations:
        raise SetupContractError(f"Axis {dump_name} overlaps another dump group")

    def placement_cells(placement: Any, *, combat_group: bool) -> list[str]:
        if not isinstance(placement, dict):
            raise SetupContractError("Commonwealth opening placement is malformed")
        if set(placement) == {"hexes"}:
            locations = placement["hexes"]
            if not isinstance(locations, list) or not locations:
                raise SetupContractError("Commonwealth fixed hex list is malformed")
            cells = list(locations)
        elif set(placement) == {"place"}:
            place_ids = placement["place"]
            place_ids = place_ids if isinstance(place_ids, list) else [place_ids]
            if not place_ids or any(
                not isinstance(place_id, str) for place_id in place_ids
            ):
                raise SetupContractError("Commonwealth opening place list is malformed")
            cells = []
            for place_id in place_ids:
                place = places.get(place_id)
                if not isinstance(place, dict):
                    raise SetupContractError(
                        "Commonwealth opening place is absent from the map"
                    )
                place_cells = place.get("hexes", [place.get("hex")])
                if not isinstance(place_cells, list) or not place_cells:
                    raise SetupContractError(
                        "Commonwealth opening place has no map cells"
                    )
                cells.extend(place_cells)
        elif "sheets" in placement and set(placement) <= {
            "sheets",
            "west_of",
            "together",
        }:
            sheet_ids = placement["sheets"]
            if (
                not isinstance(sheet_ids, list)
                or not sheet_ids
                or any(
                    not isinstance(sheet, str) or sheet not in sheet_rows
                    for sheet in sheet_ids
                )
            ):
                raise SetupContractError("Commonwealth opening sheet list is malformed")
            cells = [
                location
                for location, cell in hexes.items()
                if isinstance(location, str) and cell.get("sheet") in sheet_ids
            ]
        elif set(placement) == {"box"} and not combat_group:
            return []
        else:
            raise SetupContractError(
                "Commonwealth opening placement form is unsupported"
            )
        if any(
            not isinstance(location, str) or location not in hexes for location in cells
        ):
            raise SetupContractError(
                "Commonwealth opening placement references an absent map cell"
            )
        return sorted(set(cells))

    cw_side = source_document.get("sides", {}).get("cw")
    deployments = cw_side.get("deployments") if isinstance(cw_side, dict) else None
    if not isinstance(deployments, list):
        raise SetupContractError("Commonwealth opening deployments are absent")
    possible_commonwealth_cells: set[str] = set()
    for deployment in deployments:
        if not isinstance(deployment, dict):
            raise SetupContractError("Commonwealth opening deployment is malformed")
        members = deployment.get("units", [])
        if not isinstance(members, list):
            raise SetupContractError("Commonwealth opening unit list is malformed")
        if not members:
            continue
        if any(
            not isinstance(member, dict) or not isinstance(member.get("unit"), str)
            for member in members
        ):
            raise SetupContractError("Commonwealth opening unit identity is malformed")
        possible_commonwealth_cells.update(
            placement_cells(deployment.get("placement"), combat_group=True)
        )

    for block_name in ("replaces", "adds"):
        sides = abstraction.get(block_name, {})
        if not isinstance(sides, dict):
            raise SetupContractError("Commonwealth opening supply blocks are malformed")
        cw = sides.get("cw")
        rows = cw.get("supply") if isinstance(cw, dict) else []
        if not isinstance(rows, list):
            raise SetupContractError("Commonwealth opening supply rows are malformed")
        for supply_row in rows:
            if not isinstance(supply_row, dict):
                raise SetupContractError("Commonwealth opening supply row is malformed")
            if supply_row.get("kind") in {"supply-unit", "dummy-supply-unit"}:
                possible_commonwealth_cells.update(
                    placement_cells(supply_row.get("placement"), combat_group=False)
                )

    sheets = sheet_rows
    if any(
        map_geom.distance(candidate_id, location, sheets) <= 4
        for location in possible_commonwealth_cells
    ):
        raise SetupContractError(
            f"Axis {dump_name} candidate is not beyond every Commonwealth opening location"
        )

    source_rows: list[tuple[str, dict[str, Any]]] = []
    for block_name in ("replaces", "adds"):
        sides = abstraction.get(block_name, {})
        if not isinstance(sides, dict):
            continue
        for side, side_data in sides.items():
            rows = side_data.get("supply", []) if isinstance(side_data, dict) else None
            if not isinstance(rows, list):
                raise SetupContractError("opening supply rows are malformed")
            source_rows.extend(
                (
                    f"/abstractions/air_and_logistics/{block_name}/{side}/supply/{index}",
                    source_row,
                )
                for index, source_row in enumerate(rows)
                if isinstance(source_row, dict)
            )
    if sum(pointer == source_pointer for pointer, _source_row in source_rows) != 1:
        raise SetupContractError(f"Axis {dump_name} source pointer is not unique")
    for pointer, source_row in source_rows:
        if pointer == source_pointer or source_row.get("kind") not in {
            "supply-unit",
            "dummy-supply-unit",
        }:
            continue
        placement = source_row.get("placement")
        if not isinstance(placement, dict):
            raise SetupContractError("opening supply occupancy has malformed placement")
        if set(placement) in ({"hexes"}, {"place"}):
            if candidate_id in placement_cells(placement, combat_group=False):
                raise SetupContractError(
                    f"Axis {dump_name} candidate overlaps fixed opening stock"
                )
        elif set(placement) == {"box"}:
            continue
        elif "sheets" in placement:
            # A source-permitted choice is not initial occupancy; the compiled
            # record path rechecks capacity against any earlier live choice.
            continue
        else:
            raise SetupContractError(
                "opening supply occupancy uses an unsupported locator"
            )

    return {
        "requirement_id": (
            f"setup.axis.supply.replaces.{source_index}.{requirement_suffix}-location"
        ),
        "owner": "axis",
        "source_pointer": source_pointer,
        "count": row["count"],
        "ammo_points": row["ammo"],
        "fuel_points": row["fuel"],
        "placement": expected_placement,
        "location_options": [candidate_id],
        "distribution_options": [],
        "source": {
            "scenario_path": scenario_path,
            "scenario_sha256": scenario_record["sha256"],
            "map_path": MAP_HEXES_PATH,
            "map_sha256": map_record["sha256"],
            "rule_references": [
                "CNA1979:60.92",
                "CNA1979:59.2",
                "CNA1979:32.11",
                "R-189",
            ],
        },
    }


def _derive_opening_dummy_supply_groups(
    selection: HotseatSelection,
    source_document: dict[str, Any],
    scenario_source: dict[str, Any],
    bundle_manifest: dict[str, Any],
    *,
    root: Path,
) -> dict[str, Any]:
    """Project directly authored Land-only dummy groups to safe subsets.

    The Commonwealth row keeps its established D3613 choice. Each Axis row
    gets one independently verified, empty Libyan Map C cell. These
    conservative choices are checked against live supply occupancy again when
    recorded; other legal cells are deliberately not enumerated here.
    """
    result: dict[str, Any] = {
        "schema_version": HOTSEAT_OPENING_DUMMY_SUPPLY_GROUP_SCHEMA_VERSION,
        "kind": HOTSEAT_OPENING_DUMMY_SUPPLY_GROUP_KIND,
        "groups": [],
        "complete": False,
        "start_eligible": False,
    }
    if (
        selection.scenario_id != "scenario:grazianis-offensive"
        or selection.mode != "land-only"
    ):
        return result

    abstraction = source_document.get("abstractions", {}).get("air_and_logistics")
    replacements = (
        abstraction.get("replaces") if isinstance(abstraction, dict) else None
    )
    additions = abstraction.get("adds", {}) if isinstance(abstraction, dict) else None
    cw = replacements.get("cw") if isinstance(replacements, dict) else None
    rows = cw.get("supply") if isinstance(cw, dict) else None
    if (
        not isinstance(abstraction, dict)
        or "CNA1979:60.92" not in abstraction.get("sources", [])
        or not isinstance(rows, list)
        or len(rows) != 4
    ):
        raise SetupContractError("Graziani Land-only dummy supply row is absent")
    row = rows[3]
    placement = row.get("placement") if isinstance(row, dict) else None
    expected_placement = {"sheets": ["D"], "west_of": "D3714", "together": True}
    if (
        not isinstance(row, dict)
        or set(row) != {"placement", "kind", "count"}
        or row.get("kind") != "dummy-supply-unit"
        or type(row.get("count")) is not int
        or row["count"] != 3
        or placement != expected_placement
    ):
        raise SetupContractError(
            "Graziani Land-only dummy group differs from its source row"
        )

    scenario_path = scenario_source.get("path")
    scenario_sha256 = scenario_source.get("sha256")
    if (
        scenario_path != "data/scenarios/grazianis-offensive.json"
        or not isinstance(scenario_sha256, str)
        or re.fullmatch(r"[0-9a-f]{64}", scenario_sha256) is None
    ):
        raise SetupContractError(
            "opening dummy group has malformed scenario provenance"
        )
    scenario_bytes, scenario_record = _verified_bundle_bytes(
        bundle_manifest, root, scenario_path, "opening dummy group scenario"
    )
    if (
        content_bundle._sha256(scenario_bytes) != scenario_sha256
        or scenario_record.get("sha256") != scenario_sha256
    ):
        raise SetupContractError("opening dummy group scenario differs from its bundle")

    # Bind both the ordinary per-hex cap and the accepted running-total ruling
    # to the same pinned content bundle as the scenario.
    rules_path = "rules/95-abstract-logistics-and-air.md"
    rules_bytes, _rules_record = _verified_bundle_bytes(
        bundle_manifest, root, rules_path, "opening dummy supply rules"
    )
    rules_text = rules_bytes.decode("utf-8")
    ruling_path = "rulings/R-128.md"
    ruling_bytes, _ruling_record = _verified_bundle_bytes(
        bundle_manifest, root, ruling_path, "opening dummy supply ruling"
    )
    ruling_text = ruling_bytes.decode("utf-8")
    if (
        "::: spi 32.11 32.12 32.13 32.14 32.15 32.16 32.17 32.18" not in rules_text
        or "At most **five** may stand in a major city hex, **three** in any"
        not in rules_text
        or "one per three real units received or started with" not in rules_text
        or "::: ruling R-128" not in rules_text
        or "status: accepted" not in ruling_text
        or "A real supply unit counts toward dummies when it is received"
        not in ruling_text
    ):
        raise SetupContractError("opening dummy supply rules or R-128 are not verified")

    scenario_rule_path = "rules/scenarios/10-the-italians.md"
    scenario_rule_bytes, _scenario_rule_record = _verified_bundle_bytes(
        bundle_manifest, root, scenario_rule_path, "opening dummy setup rule"
    )
    scenario_rule_text = " ".join(scenario_rule_bytes.decode("utf-8").split())
    if (
        "the Italian Dump 1 and Dump 2 groups placed whole in one hex each"
        not in scenario_rule_text
        or "with groups of three dummies placed the same way." not in scenario_rule_text
    ):
        raise SetupContractError(
            "opening dummy group placement differs from the pinned §60.92 wording"
        )

    map_bytes, map_record = _verified_bundle_bytes(
        bundle_manifest, root, MAP_HEXES_PATH, "opening dummy supply map"
    )
    map_document = _strict_json_bytes(map_bytes, "opening dummy supply map")
    hex_rows = map_document.get("hexes") if isinstance(map_document, dict) else None
    if not isinstance(hex_rows, list):
        raise SetupContractError("opening dummy supply map cells are malformed")
    places_bytes, _places_record = _verified_bundle_bytes(
        bundle_manifest, root, MAP_PLACES_PATH, "opening dummy supply places"
    )
    regions_bytes, _regions_record = _verified_bundle_bytes(
        bundle_manifest, root, MAP_REGIONS_PATH, "opening dummy supply regions"
    )
    sheets_bytes, _sheets_record = _verified_bundle_bytes(
        bundle_manifest, root, MAP_SHEETS_PATH, "opening dummy supply sheet geometry"
    )
    places_document = _strict_json_bytes(places_bytes, "opening dummy supply places")
    regions_document = _strict_json_bytes(regions_bytes, "opening dummy supply regions")
    sheets_document = _strict_json_bytes(
        sheets_bytes, "opening dummy supply sheet geometry"
    )
    place_rows = (
        places_document.get("places") if isinstance(places_document, dict) else None
    )
    sheet_rows = (
        sheets_document.get("sheets") if isinstance(sheets_document, dict) else None
    )
    if (
        not isinstance(place_rows, list)
        or not isinstance(regions_document, dict)
        or not isinstance(sheet_rows, dict)
    ):
        raise SetupContractError("opening dummy supply place rows are malformed")
    places_by_id = {
        place.get("id"): place for place in place_rows if isinstance(place, dict)
    }
    if len(places_by_id) != len(place_rows):
        raise SetupContractError("opening dummy supply places contain duplicate IDs")
    hexes = {cell.get("id"): cell for cell in hex_rows if isinstance(cell, dict)}
    if len(hexes) != len(hex_rows):
        raise SetupContractError("opening dummy supply map contains duplicate cells")
    candidate_id = "D3613"
    matching_cells = [
        cell
        for cell in hex_rows
        if isinstance(cell, dict) and cell.get("id") == candidate_id
    ]
    if len(matching_cells) != 1:
        raise SetupContractError(
            "opening dummy supply candidate is absent or duplicated"
        )
    cell = matching_cells[0]
    if (
        cell.get("sheet") != "D"
        or cell.get("terrain") != "clear"
        or cell.get("settlement") is not None
        or int(candidate_id[3:5]) >= int("D3714"[3:5])
    ):
        raise SetupContractError(
            "opening dummy supply candidate is not a clear western cell"
        )

    supply_rows: list[tuple[str, dict[str, Any]]] = []
    for block_name, sides in (("replaces", replacements), ("adds", additions)):
        if not isinstance(sides, dict):
            continue
        for side, side_data in sides.items():
            side_rows = (
                side_data.get("supply", []) if isinstance(side_data, dict) else None
            )
            if not isinstance(side_rows, list):
                raise SetupContractError(
                    "opening dummy supply occupancy rows are malformed"
                )
            for index, source_row in enumerate(side_rows):
                if not isinstance(source_row, dict):
                    raise SetupContractError("opening dummy supply row is malformed")
                supply_rows.append(
                    (
                        f"/abstractions/air_and_logistics/{block_name}/{side}/supply/{index}",
                        source_row,
                    )
                )

    axis_side = replacements.get("axis") if isinstance(replacements, dict) else None
    axis_rows = axis_side.get("supply") if isinstance(axis_side, dict) else None
    axis_dummy_specs = (
        (
            8,
            "setup.axis.supply.replaces.8.dummy-location",
            "C0103",
            "First group of three dummies.",
        ),
        (
            9,
            "setup.axis.supply.replaces.9.dummy-location",
            "C0104",
            "Second group of three dummies.",
        ),
    )
    axis_dummy_placement = {
        "sheets": ["C"],
        "not_within": {"of": "enemy-unit", "hexes": 4},
        "region": "libya",
        "together": True,
    }
    if not isinstance(axis_rows, list) or len(axis_rows) != 10:
        raise SetupContractError("Graziani Land-only Axis dummy rows are absent")
    if any(
        not isinstance(row, dict) or row.get("kind") != "supply-unit"
        for row in axis_rows[:8]
    ):
        raise SetupContractError(
            "Axis starting real supply rows are not source-complete"
        )
    for index, _requirement_id, _candidate_id, note in axis_dummy_specs:
        if axis_rows[index] != {
            "placement": axis_dummy_placement,
            "kind": "dummy-supply-unit",
            "count": 3,
            "notes": [note],
        }:
            raise SetupContractError(
                f"Axis opening dummy row {index} differs from its pinned source"
            )

    def side_supply_totals(side: str) -> tuple[int, int]:
        real_count = 0
        dummy_count = 0
        for block_name, sides in (("replaces", replacements), ("adds", additions)):
            side_data = sides.get(side) if isinstance(sides, dict) else None
            side_rows = (
                side_data.get("supply", []) if isinstance(side_data, dict) else []
            )
            if not isinstance(side_rows, list):
                raise SetupContractError("opening supply rows are malformed")
            for source_row in side_rows:
                if not isinstance(source_row, dict):
                    raise SetupContractError("opening supply row is malformed")
                count = source_row.get("count")
                if type(count) is not int or count < 0:
                    raise SetupContractError("opening supply count is malformed")
                if source_row.get("kind") == "supply-unit":
                    real_count += count
                elif source_row.get("kind") == "dummy-supply-unit":
                    dummy_count += count
        return real_count, dummy_count

    for side in ("axis", "cw"):
        real_count, dummy_count = side_supply_totals(side)
        if dummy_count > real_count // 3:
            raise SetupContractError(
                f"{side} opening dummy groups exceed the verified R-128 allowance"
            )

    target_pointer = "/abstractions/air_and_logistics/replaces/cw/supply/3"
    if sum(pointer == target_pointer for pointer, _source_row in supply_rows) != 1:
        raise SetupContractError("opening dummy supply pointer is not unique")
    for pointer, source_row in supply_rows:
        if pointer == target_pointer or source_row.get("kind") not in {
            "supply-unit",
            "dummy-supply-unit",
        }:
            continue
        source_placement = source_row.get("placement")
        if not isinstance(source_placement, dict):
            raise SetupContractError("opening supply occupancy has malformed placement")
        if set(source_placement) == {"place"}:
            place_name = source_placement["place"]
            place = places_by_id.get(place_name)
            if place is None:
                raise SetupContractError(
                    "opening supply occupancy names an unknown place"
                )
            locations = place.get("hexes", [place.get("hex")])
            if candidate_id in locations:
                raise SetupContractError("dummy candidate overlaps fixed supply stock")
        elif set(source_placement) == {"hexes"}:
            if candidate_id in source_placement["hexes"]:
                raise SetupContractError("dummy candidate overlaps fixed supply stock")
        elif set(source_placement) in ({"box"}, {"air_facility"}):
            continue
        elif isinstance(source_placement.get("sheets"), list):
            if "D" in source_placement["sheets"] and pointer not in {
                "/abstractions/air_and_logistics/replaces/cw/supply/2",
                target_pointer,
            }:
                raise SetupContractError(
                    "unresolved supply row may occupy the dummy candidate"
                )
        else:
            raise SetupContractError(
                "opening supply occupancy uses an unsupported locator"
            )

    def source_placement_cells(placement: Any, *, source_name: str) -> list[str]:
        if not isinstance(placement, dict):
            raise SetupContractError(f"{source_name} placement is malformed")
        if set(placement) == {"hexes"}:
            cells = placement["hexes"]
            if not isinstance(cells, list) or not cells:
                raise SetupContractError(f"{source_name} hex list is malformed")
        elif set(placement) == {"place"}:
            place_ids = placement["place"]
            place_ids = place_ids if isinstance(place_ids, list) else [place_ids]
            if not place_ids or any(
                not isinstance(place_id, str) for place_id in place_ids
            ):
                raise SetupContractError(f"{source_name} place list is malformed")
            cells = []
            for place_id in place_ids:
                place = places_by_id.get(place_id)
                if not isinstance(place, dict):
                    raise SetupContractError(f"{source_name} place is not in the map")
                place_cells = place.get("hexes", [place.get("hex")])
                if not isinstance(place_cells, list) or not place_cells:
                    raise SetupContractError(f"{source_name} place has no map cells")
                cells.extend(place_cells)
        elif isinstance(placement.get("sheets"), list):
            sheet_ids = placement["sheets"]
            if not sheet_ids or any(
                not isinstance(sheet, str) or sheet not in sheet_rows
                for sheet in sheet_ids
            ):
                raise SetupContractError(f"{source_name} sheet list is malformed")
            # Ignore other predicates when deriving the possible-cell bound;
            # they only narrow the source-permitted cells.
            cells = [
                item.get("id")
                for item in hex_rows
                if isinstance(item, dict) and item.get("sheet") in sheet_ids
            ]
        elif set(placement) == {"box"}:
            return []
        else:
            raise SetupContractError(f"{source_name} placement form is unsupported")
        if any(not isinstance(cell, str) or cell not in hexes for cell in cells):
            raise SetupContractError(f"{source_name} placement names an absent cell")
        return sorted(set(cells))

    cw_side = source_document.get("sides", {}).get("cw")
    deployments = cw_side.get("deployments") if isinstance(cw_side, dict) else None
    if not isinstance(deployments, list):
        raise SetupContractError("Commonwealth opening deployments are absent")
    possible_commonwealth_cells: set[str] = set()
    for deployment in deployments:
        if not isinstance(deployment, dict):
            raise SetupContractError("Commonwealth opening deployment is malformed")
        members = deployment.get("units", [])
        if not isinstance(members, list):
            raise SetupContractError("Commonwealth opening unit list is malformed")
        if members:
            possible_commonwealth_cells.update(
                source_placement_cells(
                    deployment.get("placement"),
                    source_name="Commonwealth opening deployment",
                )
            )

    known_choice_cells = {
        "/abstractions/air_and_logistics/replaces/axis/supply/5": {"C0101"},
        "/abstractions/air_and_logistics/replaces/axis/supply/6": {"C0102"},
        "/abstractions/air_and_logistics/replaces/axis/supply/8": {"C0103"},
        "/abstractions/air_and_logistics/replaces/axis/supply/9": {"C0104"},
        target_pointer: {"D3613"},
    }
    fixed_stock_cells: set[str] = set()
    for pointer, source_row in supply_rows:
        if source_row.get("kind") not in {"supply-unit", "dummy-supply-unit"}:
            continue
        source_placement = source_row.get("placement")
        if not isinstance(source_placement, dict):
            raise SetupContractError("opening supply occupancy has malformed placement")
        if set(source_placement) in ({"place"}, {"hexes"}):
            fixed_stock_cells.update(
                source_placement_cells(source_placement, source_name="opening supply")
            )
        elif set(source_placement) in ({"box"}, {"air_facility"}):
            continue
        elif isinstance(source_placement.get("sheets"), list):
            if "C" in source_placement["sheets"] and pointer not in known_choice_cells:
                raise SetupContractError(
                    "unresolved source supply row may occupy an Axis dummy site"
                )
        else:
            raise SetupContractError(
                "opening supply occupancy uses an unsupported locator"
            )

    excluded_axis_cells = {"C0101", "C0102", "C0716"} | fixed_stock_cells
    axis_dummy_groups: list[dict[str, Any]] = []
    axis_candidate_ids: set[str] = set()
    for index, requirement_id, axis_candidate_id, _note in axis_dummy_specs:
        matching_cells = [
            cell
            for cell in hex_rows
            if isinstance(cell, dict) and cell.get("id") == axis_candidate_id
        ]
        if len(matching_cells) != 1:
            raise SetupContractError("Axis dummy candidate is absent or duplicated")
        cell = matching_cells[0]
        if (
            cell.get("sheet") != "C"
            or cell.get("terrain") != "desert"
            or cell.get("settlement") is not None
            or map_geom.country(axis_candidate_id, regions_document) != "libya"
            or axis_candidate_id in excluded_axis_cells
            or axis_candidate_id in axis_candidate_ids
            or any(
                map_geom.distance(axis_candidate_id, location, sheet_rows) <= 4
                for location in possible_commonwealth_cells
            )
        ):
            raise SetupContractError(
                f"Axis dummy candidate {axis_candidate_id} is not an eligible empty Libyan cell"
            )
        source_pointer = f"/abstractions/air_and_logistics/replaces/axis/supply/{index}"
        if sum(pointer == source_pointer for pointer, _source_row in supply_rows) != 1:
            raise SetupContractError("Axis dummy source pointer is not unique")
        if any(
            axis_candidate_id in values
            for pointer, values in known_choice_cells.items()
            if pointer != source_pointer
        ):
            raise SetupContractError(
                "Axis dummy candidates overlap another source choice"
            )
        axis_candidate_ids.add(axis_candidate_id)
        axis_dummy_groups.append(
            {
                "requirement_id": requirement_id,
                "owner": "axis",
                "source_pointer": source_pointer,
                "count": 3,
                "placement": axis_dummy_placement,
                "location_options": [axis_candidate_id],
                "source": {
                    "scenario_path": scenario_path,
                    "scenario_sha256": scenario_record["sha256"],
                    "map_path": MAP_HEXES_PATH,
                    "map_sha256": map_record["sha256"],
                    "rule_references": [
                        "CNA1979:60.92",
                        "CNA1979:32.11",
                        "CNA1979:32.14",
                        "CNA1979:32.18",
                        "R-128",
                    ],
                },
            }
        )

    groups = [
        {
            "requirement_id": "setup.cw.supply.replaces.3.dummy-location",
            "owner": "cw",
            "source_pointer": target_pointer,
            "count": 3,
            "placement": expected_placement,
            "location_options": [candidate_id],
            "source": {
                "scenario_path": scenario_path,
                "scenario_sha256": scenario_record["sha256"],
                "map_path": MAP_HEXES_PATH,
                "map_sha256": map_record["sha256"],
                "rule_references": [
                    "CNA1979:60.92",
                    "CNA1979:32.11",
                    "CNA1979:32.14",
                    "CNA1979:32.18",
                    "R-128",
                ],
            },
        }
    ]
    groups.extend(axis_dummy_groups)
    return {
        "schema_version": HOTSEAT_OPENING_DUMMY_SUPPLY_GROUP_SCHEMA_VERSION,
        "kind": HOTSEAT_OPENING_DUMMY_SUPPLY_GROUP_KIND,
        "groups": groups,
        "complete": False,
        "start_eligible": False,
    }


def _derive_axis_free_placements(selection, source, bundle, root):
    """Conservative shared land-cell subset on maps A/B, not actual SP."""
    if (
        selection.scenario_id != "scenario:grazianis-offensive"
        or selection.mode != "land-only"
    ):
        return None
    paths = [
        "data/scenarios/grazianis-offensive.json",
        "data/oa/it.json",
        "data/tables/unit-characteristics.json",
        "data/tables/stacking-point-values.json",
        "data/tables/terrain-effects.json",
        "data/map/regions.json",
        "data/map/sheets.json",
        "data/map/seams.json",
        "data/map/hexes.json",
        "data/map/places.json",
        "rules/50-stacking-and-zoc.md",
        "rules/scenarios/00-reading-scenarios.md",
        "rulings/R-189.md",
    ]
    verified = {
        p: _verified_bundle_bytes(bundle, root, p, "free placement") for p in paths
    }

    def data(p):
        return _strict_json_bytes(verified[p][0], p)

    rows = source["sides"]["axis"]["deployments"]
    oa = {u["id"]: u for f in data(paths[1])["formations"] for u in f["units"]}
    chars = {r["id_code"]: r for r in data(paths[2])["rows"] if r["nation"] == "it"}
    requirements = []
    for row, count, loc in [
        (21, 6, {"region": "libya"}),
        (23, 11, {"sheets": ["A", "B"]}),
    ]:
        if rows[row]["placement"] != loc or len(rows[row]["units"]) != count:
            raise SetupContractError("free placement source row differs")
        for i, entry in enumerate(rows[row]["units"]):
            uid = entry["unit"]
            u = oa[uid]
            if (
                set(entry) != {"unit"}
                or u["arrives"] != "deployed"
                or u["parent"] is not None
                or any(v.get("parent") == uid for v in oa.values())
                or chars[u["id_code"]]["equivalent"] != "battalion"
                or u["id_code"] not in {"x", "mm", "kk"}
                or chars[u["id_code"]]["cpa"] not in {10, 15}
            ):
                raise SetupContractError(
                    "free placement is not a verified direct battalion"
                )
            requirements.append(
                {
                    "id": f"setup.axis.deployment.{row}.unit.{i}.free-location",
                    "unit_id": uid,
                    "source_pointer": f"/sides/axis/deployments/{row}/units/{i}",
                }
            )
    free_ids = {r["unit_id"] for r in requirements}
    free_formations = {
        f"it:{f['id']}"
        for f in data(paths[1])["formations"]
        if free_ids.intersection(u["id"] for u in f["units"])
    }
    for side, side_doc in source["sides"].items():
        for i, row in enumerate(side_doc["deployments"]):
            if side == "axis" and i in {21, 23}:
                continue
            if any(
                uid in json.dumps(row["units"]) for uid in free_ids | free_formations
            ):
                raise SetupContractError(
                    "free placement overlaps another opening roster"
                )
    if len(free_ids) != 17:
        raise SetupContractError("duplicate free-placement counter")
    regions = data(paths[5])
    if any(regions["whole_sheets"].get(s) != "libya" for s in ["A", "B"]):
        raise SetupContractError("free placement region differs")
    if rows[22]["placement"] != {"within": {"of": "C0716", "hexes": 3}} or data(
        paths[6]
    )["sheets"]["B"]["cols"] != [1, 33]:
        raise SetupContractError("unresolved range could overlap free placement")
    if not any(
        r["equivalent"] == "battalion" and r["sp"] == 1 for r in data(paths[3])["rows"]
    ):
        raise SetupContractError("battalion upper bound differs")
    places = {p["id"]: p["hex"] for p in data(paths[9])["places"]}
    blocked = set()
    for side, side_doc in source["sides"].items():
        for i, r in enumerate(side_doc["deployments"]):
            if side == "axis" and i in {21, 22, 23}:
                continue
            loc = r["placement"]
            if "hexes" in loc:
                blocked.update(loc["hexes"])
            elif isinstance(loc.get("place"), str):
                if loc["place"] != "cairo":
                    blocked.add(places[loc["place"]])
            elif "box" in loc or (
                side == "cw"
                and (
                    loc == {"place": ["cairo", "helwan"]}
                    or loc == {"sheets": ["D", "E"]}
                )
            ):
                pass
            else:
                raise SetupContractError("unresolved opening placement could overlap")
    limits = {
        r["terrain"]: r["stacking"]
        for r in data(paths[4])["rows"]
        if r["kind"] == "hex" and isinstance(r.get("stacking"), int)
    }
    for side_doc in source["sides"].values():
        for r in side_doc["supply"] + source["abstractions"]["air_and_logistics"][
            "replaces"
        ].get("axis" if side_doc is source["sides"]["axis"] else "cw", {}).get(
            "supply", []
        ):
            loc = r["placement"]
            if "hexes" in loc:
                blocked.update(loc["hexes"])
            elif isinstance(loc.get("place"), str) and loc["place"] != "cairo":
                blocked.add(places[loc["place"]])
            elif (
                "box" in loc
                or loc.get("air_facility") is True
                or loc.get("region") == "egypt"
                or loc.get("sheets") in (["C"], ["D"], ["E"])
                or loc.get("place") == "cairo"
            ):
                pass
            else:
                raise SetupContractError(
                    "unresolved supply could overlap free placement"
                )
    sheets = data(paths[6])["sheets"]
    cells = {
        c["id"]: limits[c["terrain"]]
        for c in data(paths[8])["hexes"]
        if c["sheet"] in {"A", "B"}
        and c["id"] not in blocked
        and map_geom.country(c["id"], regions) == "libya"
        and map_geom.distance(c["id"], "C0716", sheets) > 3
        and c["settlement"] is None
        and c["terrain"] != "sea"
        and c["terrain"] in limits
        and limits[c["terrain"]] > 0
    }
    return {
        "schema_version": 1,
        "kind": "conservative-axis-free-placement-ab",
        "requirements": requirements,
        "cell_limits": cells,
        "sources": [{"path": p, "sha256": verified[p][1]["sha256"]} for p in paths],
    }


def _derive_cw_free_placements(selection, source, bundle, root):
    """Conservative shared land-cell subset on maps D/E, not actual SP."""
    if (
        selection.scenario_id != "scenario:grazianis-offensive"
        or selection.mode != "land-only"
    ):
        return None
    paths = [
        "data/scenarios/grazianis-offensive.json",
        "data/oa/cw.json",
        "data/tables/unit-characteristics.json",
        "data/tables/stacking-point-values.json",
        "data/tables/terrain-effects.json",
        "data/map/regions.json",
        "data/map/sheets.json",
        "data/map/seams.json",
        "data/map/hexes.json",
        "data/map/places.json",
        "rules/50-stacking-and-zoc.md",
        "rules/95-abstract-logistics-and-air.md",
        "rules/scenarios/00-reading-scenarios.md",
        "rulings/R-189.md",
    ]
    verified = {
        p: _verified_bundle_bytes(bundle, root, p, "free placement") for p in paths
    }

    def data(p):
        return _strict_json_bytes(verified[p][0], p)

    rows = source["sides"]["cw"]["deployments"]
    oa = {u["id"]: u for f in data(paths[1])["formations"] for u in f["units"]}
    chars = {r["id_code"]: r for r in data(paths[2])["rows"] if r["nation"] == "cw"}
    requirements = []
    for row, count, loc in [
        (14, 6, {"sheets": ["D", "E"]}),
    ]:
        if rows[row]["placement"] != loc or len(rows[row]["units"]) != count:
            raise SetupContractError("free placement source row differs")
        for i, entry in enumerate(rows[row]["units"]):
            uid = entry["unit"]
            u = oa[uid]
            if (
                set(entry) != {"unit"}
                or u["arrives"] != "deployed"
                or u["parent"] is not None
                or any(v.get("parent") == uid for v in oa.values())
                or chars[u["id_code"]]["equivalent"] != "battalion"
                or u["id_code"] not in {"x", "aa", "ee", "gg"}
                or chars[u["id_code"]]["cpa"] not in {15, 20}
            ):
                raise SetupContractError(
                    "free placement is not a verified direct battalion"
                )
            requirements.append(
                {
                    "id": f"setup.cw.deployment.{row}.unit.{i}.free-location",
                    "unit_id": uid,
                    "source_pointer": f"/sides/cw/deployments/{row}/units/{i}",
                }
            )
    free_ids = {r["unit_id"] for r in requirements}
    free_formations = {
        f"cw:{f['id']}"
        for f in data(paths[1])["formations"]
        if free_ids.intersection(u["id"] for u in f["units"])
    }
    for side, side_doc in source["sides"].items():
        for i, row in enumerate(side_doc["deployments"]):
            if side == "cw" and i == 14:
                continue
            if any(
                uid in json.dumps(row["units"]) for uid in free_ids | free_formations
            ):
                raise SetupContractError(
                    "free placement overlaps another opening roster"
                )
    if len(free_ids) != 6:
        raise SetupContractError("duplicate free-placement counter")
    regions = data(paths[5])
    if any(regions["whole_sheets"].get(s) != "egypt" for s in ["D", "E"]):
        raise SetupContractError("free placement region differs")
    if not any(
        r["equivalent"] == "battalion" and r["sp"] == 1 for r in data(paths[3])["rows"]
    ):
        raise SetupContractError("battalion upper bound differs")
    places = {p["id"]: p for p in data(paths[9])["places"]}
    # Exclude all named places, including all multihex city locations.
    blocked = {h for p in places.values() for h in p.get("hexes", [p["hex"]])}
    sheets = data(paths[6])["sheets"]
    for side, side_doc in source["sides"].items():
        for i, row in enumerate(side_doc["deployments"]):
            loc = row["placement"]
            if "hexes" in loc:
                blocked.update(loc["hexes"])
            elif "place" in loc:
                for place in (
                    [loc["place"]] if isinstance(loc["place"], str) else loc["place"]
                ):
                    blocked.update(places[place].get("hexes", [places[place]["hex"]]))
            elif side == "cw" and i == 14 and loc == {"sheets": ["D", "E"]}:
                pass
            elif side == "axis" and i in {21, 22, 23, 24, 25}:
                if loc == {"within": {"of": "C0716", "hexes": 3}}:
                    if any(
                        map_geom.distance(c["id"], "C0716", sheets) <= 3
                        for c in data(paths[8])["hexes"]
                        if c["sheet"] in {"D", "E"}
                    ):
                        raise SetupContractError("Axis range overlaps CW pool")
                elif loc not in (
                    {"region": "libya"},
                    {"sheets": ["A", "B"]},
                    {"box": "tripoli"},
                    {"box": "tripolitania"},
                ):
                    raise SetupContractError("unexpected Axis location")
            else:
                raise SetupContractError("unresolved opening placement could overlap")
        for facility in side_doc.get("air", {}).get("facilities", []):
            if "hex" in facility:
                blocked.add(facility["hex"])
    # §32.11–18 abstract supply has zero SP and a separate marker ceiling.
    # §9.29 trucks do not count towards terrain ceiling. Named supply/repair
    # sites are already excluded; D supply/dummy choices do not consume SP.
    limits = {
        r["terrain"]: r["stacking"]
        for r in data(paths[4])["rows"]
        if r["kind"] == "hex" and isinstance(r.get("stacking"), int)
    }
    cells = {
        c["id"]: limits[c["terrain"]]
        for c in data(paths[8])["hexes"]
        if c["sheet"] in {"D", "E"}
        and c["id"] not in blocked
        and map_geom.country(c["id"], regions) == "egypt"
        and c["settlement"] is None
        and c["terrain"] not in {"sea", "swamp", "major-city", "road", "track"}
        and c["terrain"] in limits
        and limits[c["terrain"]] > 0
    }
    return {
        "schema_version": 1,
        "kind": "conservative-cw-free-placement-de",
        "requirements": requirements,
        "cell_limits": cells,
        "sources": [{"path": p, "sha256": verified[p][1]["sha256"]} for p in paths],
    }


def _derive_saharan_opening_placement(selection, source, bundle, root):
    """A whole-roster co-location subset of the printed radius choice."""
    if (
        selection.scenario_id != "scenario:grazianis-offensive"
        or selection.mode != "land-only"
    ):
        return None
    paths = [
        "data/scenarios/grazianis-offensive.json",
        "data/oa/it.json",
        "data/tables/unit-characteristics.json",
        "data/tables/stacking-point-values.json",
        "data/tables/terrain-effects.json",
        "data/map/regions.json",
        "data/map/sheets.json",
        "data/map/seams.json",
        "data/map/hexes.json",
        "data/map/places.json",
        "rules/50-stacking-and-zoc.md",
        "rules/scenarios/00-reading-scenarios.md",
        "rules/95-abstract-logistics-and-air.md",
        "rulings/R-189.md",
    ]
    verified = {
        p: _verified_bundle_bytes(bundle, root, p, "Saharan placement") for p in paths
    }

    def data(p):
        return _strict_json_bytes(verified[p][0], p)

    axis_rows = source["sides"]["axis"]["deployments"]
    row = axis_rows[22]
    hq = "unit:it:saharan-detachment-hq"
    if (
        row["placement"] != {"within": {"of": "C0716", "hexes": 3}}
        or row["units"] != [{"unit": hq}]
        or row["trucks"] != {"light": 5}
    ):
        raise SetupContractError("Saharan opening row differs")
    oa = {u["id"]: u for f in data(paths[1])["formations"] for u in f["units"]}
    expected = {
        hq: ("b", "hq"),
        "unit:it:1-saharan-libyan-bn": ("x", "battalion"),
        "unit:it:2-saharan-libyan-bn": ("x", "battalion"),
        "unit:it:sahara-machinegun-bn": ("z", "battalion"),
        "unit:it:sahara-mtr-machinegun-coy": ("hh", "company"),
        "unit:it:saharan-artillery-battery": ("mm", "battalion"),
        "unit:it:meharisiti-camel-cavalry": ("yy", "battalion"),
    }
    if oa[hq]["parent"] is not None or {
        u["id"] for u in oa.values() if u.get("parent") == hq
    } != set(expected) - {hq}:
        raise SetupContractError("Saharan roster differs")
    chars = {r["id_code"]: r for r in data(paths[2])["rows"] if r["nation"] == "it"}
    for uid, (code, equivalent) in expected.items():
        u = oa[uid]
        if (
            u["arrives"] != "deployed"
            or u["id_code"] != code
            or chars[code]["equivalent"] != equivalent
            or (uid != hq and any(v.get("parent") == uid for v in oa.values()))
        ):
            raise SetupContractError("Saharan roster equivalent differs")
    if (
        not {"battalion": 1, "company": 0}.items()
        <= {r["equivalent"]: r["sp"] for r in data(paths[3])["rows"]}.items()
    ):
        raise SetupContractError("Saharan conservative stacking differs")
    formations = {
        f"it:{f['id']}"
        for f in data(paths[1])["formations"]
        if set(expected).intersection(u["id"] for u in f["units"])
    }
    places = {p["id"]: p for p in data(paths[9])["places"]}
    blocked = {h for p in places.values() for h in p.get("hexes", [p["hex"]])}
    for side, side_doc in source["sides"].items():
        for idx, r in enumerate(side_doc["deployments"]):
            if side == "axis" and idx == 22:
                continue
            if any(uid in json.dumps(r["units"]) for uid in set(expected) | formations):
                raise SetupContractError("Saharan roster overlaps opening")
            loc = r["placement"]
            if "hexes" in loc:
                blocked.update(loc["hexes"])
            elif "place" in loc:
                for place in (
                    [loc["place"]] if isinstance(loc["place"], str) else loc["place"]
                ):
                    blocked.update(places[place].get("hexes", [places[place]["hex"]]))
            elif (
                side == "axis"
                and idx in {21, 23, 24, 25}
                and loc
                in (
                    {"region": "libya"},
                    {"sheets": ["A", "B"]},
                    {"box": "tripoli"},
                    {"box": "tripolitania"},
                )
            ):
                # The currently implemented row 21/23 pool is A/B only.
                pass
            elif side == "cw" and idx == 14 and loc == {"sheets": ["D", "E"]}:
                pass
            else:
                raise SetupContractError(
                    "Other opening location could overlap Saharan range"
                )
        for facility in side_doc.get("air", {}).get("facilities", []):
            if "hex" in facility:
                blocked.add(facility["hex"])
    sheets = data(paths[6])["sheets"]
    regions = data(paths[5])
    limits = {
        r["terrain"]: r["stacking"]
        for r in data(paths[4])["rows"]
        if r["kind"] == "hex" and isinstance(r.get("stacking"), int)
    }
    cells = sorted(
        c["id"]
        for c in data(paths[8])["hexes"]
        if c["sheet"] == "C"
        and c["id"] not in blocked
        and c["settlement"] is None
        and c["terrain"] in {"clear", "gravel", "desert", "salt-marsh"}
        and limits.get(c["terrain"], 0) >= 5
        and map_geom.country(c["id"], regions) == "libya"
        and map_geom.distance(c["id"], "C0716", sheets) <= 3
    )
    if not cells:
        raise SetupContractError("No conservative Saharan locations")
    # §9.25: HQ without active attachments zero SP; separate nominal OA
    # relationships only. Five full battalion equivalents plus one company.
    # §32.11–18 supply zero SP; §9.29 trucks excluded from terrain ceiling.
    return {
        "schema_version": 1,
        "kind": "saharan-opening-whole-roster-location",
        "id": "setup.axis.deployment.22.saharan-location",
        "source_pointer": "/sides/axis/deployments/22",
        "members": [
            {"unit_id": uid, "nominal_parent": oa[uid]["parent"]} for uid in expected
        ],
        "center": "C0716",
        "radius": 3,
        "conservative_sp_ceiling": 5,
        "locations": cells,
        "sources": [{"path": p, "sha256": verified[p][1]["sha256"]} for p in paths],
    }


def _derive_cairo_opening_placements(selection, source, bundle, root):
    """Conservative whole-roster choices with shared city capacity."""
    if (
        selection.scenario_id != "scenario:grazianis-offensive"
        or selection.mode != "land-only"
    ):
        return None
    paths = [
        "data/scenarios/grazianis-offensive.json",
        "data/oa/cw.json",
        "data/tables/unit-characteristics.json",
        "data/tables/stacking-point-values.json",
        "data/tables/terrain-effects.json",
        "data/map/hexes.json",
        "data/map/places.json",
        "rules/50-stacking-and-zoc.md",
        "rules/scenarios/00-reading-scenarios.md",
        "rules/95-abstract-logistics-and-air.md",
        "rules/10-units-and-state.md",
        "rules/scenarios/10-the-italians.md",
        "rulings/R-189.md",
    ]
    verified = {
        p: _verified_bundle_bytes(bundle, root, p, "Cairo opening") for p in paths
    }

    def data(p):
        return _strict_json_bytes(verified[p][0], p)

    rows = source["sides"]["cw"]["deployments"]
    hq = "unit:cw:6-aus-hq"
    less = ["unit:cw:19-aus-hq", "unit:cw:2-1-afld", "unit:cw:2-2-afld"]
    if rows[12]["placement"] != {"place": ["cairo", "helwan"]} or rows[12]["units"] != [
        {"unit": hq, "status": "in-training", "less": less}
    ]:
        raise SetupContractError("Australian training opening row differs")
    direct = ["unit:cw:8-fld", "unit:cw:1-wlch", "unit:cw:1-ches", "unit:cw:2-kor"]
    if (
        rows[13]["placement"] != {"place": "cairo"}
        or [u["unit"] for u in rows[13]["units"]] != direct
        or any(set(u) - {"unit", "notes"} for u in rows[13]["units"])
    ):
        raise SetupContractError("Cairo independent opening row differs")
    oa = {u["id"]: u for f in data(paths[1])["formations"] for u in f["units"]}

    def subtree(uid):
        return [uid] + [
            n
            for child in oa.values()
            if child.get("parent") == uid
            for n in subtree(child["id"])
        ]

    excluded = {uid for base in less for uid in subtree(base)}
    if excluded != set(less) | {
        "unit:cw:2-4-aus",
        "unit:cw:2-8-aus",
        "unit:cw:2-11-aus",
    } or any(oa[u]["arrives"] == "deployed" for u in excluded):
        raise SetupContractError("Australian later-arrival exclusions differ")
    training = [u for u in subtree(hq) if u not in excluded]
    expected = {
        hq: ("a", "hq"),
        "unit:cw:16-aus-hq": ("f", "hq"),
        "unit:cw:17-aus-hq": ("e", "hq"),
        "unit:cw:6-auscav": ("ll", "battalion"),
        **{f"unit:cw:2-{n}-aus": ("p", "battalion") for n in [1, 2, 3, 5, 6, 7]},
        **dict(
            zip(
                direct,
                [
                    ("x", "battalion"),
                    ("m", "battalion"),
                    ("u", "battalion"),
                    ("m", "battalion"),
                ],
                strict=True,
            )
        ),
    }
    chars = {r["id_code"]: r for r in data(paths[2])["rows"] if r["nation"] == "cw"}
    if (
        set(training + direct) != set(expected)
        or oa[hq]["parent"] is not None
        or any(oa[u]["parent"] is not None or len(subtree(u)) != 1 for u in direct)
    ):
        raise SetupContractError("Cairo roster differs")
    for uid, (code, equivalent) in expected.items():
        if (
            oa[uid]["arrives"] != "deployed"
            or oa[uid]["id_code"] != code
            or chars[code]["equivalent"] != equivalent
        ):
            raise SetupContractError("Cairo roster equivalent differs")
    if not any(
        r["equivalent"] == "battalion" and r["sp"] == 1 for r in data(paths[3])["rows"]
    ):
        raise SetupContractError("Cairo stacking bound differs")
    places = {p["id"]: p for p in data(paths[6])["places"]}
    cairo = set(places["cairo"]["hexes"])
    helwan = places["helwan"]["hex"]
    if cairo != {"E1730", "E1829", "E1830", "E1930", "E1931"} or helwan != "E1430":
        raise SetupContractError("Training place map differs")
    hexes = {h["id"]: h for h in data(paths[5])["hexes"]}
    city_capacity = next(
        r["stacking"]
        for r in data(paths[4])["rows"]
        if r["kind"] == "hex" and r["terrain"] == "major-city"
    )
    if city_capacity != 8 or any(
        hexes[c]["terrain"] != "major-city" for c in cairo | {helwan}
    ):
        raise SetupContractError("Training city capacity differs")
    blocked = set()
    for side, side_doc in source["sides"].items():
        for idx, row in enumerate(side_doc["deployments"]):
            if side == "cw" and idx in {12, 13}:
                continue
            if any(uid in json.dumps(row["units"]) for uid in expected):
                raise SetupContractError("Cairo roster overlaps opening")
            loc = row["placement"]
            if "hexes" in loc:
                blocked.update(loc["hexes"])
            elif isinstance(loc.get("place"), str):
                place = places[loc["place"]]
                blocked.update(place.get("hexes", [place["hex"]]))
            elif side == "axis" and idx in {21, 22, 23, 24, 25}:
                # Existing Axis domains are A/B or the Saharan radius in C.
                if loc not in (
                    {"region": "libya"},
                    {"within": {"of": "C0716", "hexes": 3}},
                    {"sheets": ["A", "B"]},
                    {"box": "tripoli"},
                    {"box": "tripolitania"},
                ):
                    raise SetupContractError("Unexpected Axis domain")
            elif side == "cw" and idx == 14 and loc == {"sheets": ["D", "E"]}:
                # Implemented D/E independent pool excludes all named cities.
                pass
            else:
                raise SetupContractError("Unexpected overlapping opening")
    if blocked & (cairo | {helwan}) != {"E1829"}:
        raise SetupContractError("Cairo fixed occupancy differs")
    cairo = cairo - blocked
    groups = []
    for row, roster, locations, bound, status in [
        (12, training, cairo | {helwan}, 7, "in-training"),
        (13, direct, cairo, 4, None),
    ]:
        groups.append(
            {
                "id": f"setup.cw.deployment.{row}.city-location",
                "source_pointer": f"/sides/cw/deployments/{row}",
                "members": [
                    {"unit_id": uid, "nominal_parent": oa[uid]["parent"]}
                    for uid in roster
                ],
                "locations": sorted(locations),
                "conservative_sp_ceiling": bound,
                "source_status": status,
            }
        )
    # HQ without modeled active attachment 0 SP; no instructor credit or
    # actual training stage implied. §32.11–18 supply has 0 terrain SP.
    return {
        "schema_version": 1,
        "kind": "cairo-helwan-whole-roster-choices",
        "cell_limits": {c: city_capacity for c in sorted(cairo | {helwan})},
        "groups": groups,
        "sources": [{"path": p, "sha256": verified[p][1]["sha256"]} for p in paths],
    }


def _derive_alexandria_opening_placements(selection, source, bundle, root):
    """Whole NZ roster and independent loose broken-down marker choices."""
    if (
        selection.scenario_id != "scenario:grazianis-offensive"
        or selection.mode != "land-only"
    ):
        return None
    paths = [
        "data/scenarios/grazianis-offensive.json",
        "data/oa/cw.json",
        "data/tables/unit-characteristics.json",
        "data/tables/stacking-point-values.json",
        "data/tables/terrain-effects.json",
        "data/map/hexes.json",
        "data/map/places.json",
        "rules/50-stacking-and-zoc.md",
        "rules/scenarios/00-reading-scenarios.md",
        "rules/95-abstract-logistics-and-air.md",
        "rules/scenarios/10-the-italians.md",
        "rulings/R-189.md",
        "rules/90-special.md",
        "rulings/R-098.md",
        "data/tables/weapon-systems.json",
    ]
    verified = {
        p: _verified_bundle_bytes(bundle, root, p, "Alexandria opening") for p in paths
    }

    def data(p):
        return _strict_json_bytes(verified[p][0], p)

    rows = source["sides"]["cw"]["deployments"]
    cells = ["E3613", "E3714"]
    hq = "unit:cw:2-nz-hq"
    brigade = "unit:cw:4-nz-hq"
    direct = ["unit:cw:27-nz", "unit:cw:2-nz-cv", "unit:cw:4-nz-fld"]
    if (
        rows[11]["placement"] != {"hexes": cells}
        or rows[11]["units"]
        != [{"unit": hq, "alone": True}, {"unit": brigade}]
        + [{"unit": u} for u in direct]
        or rows[11]["trucks"] != {"light": 10, "medium": 15, "heavy": 5}
    ):
        raise SetupContractError("Alexandria NZ row differs")
    oa = {u["id"]: u for f in data(paths[1])["formations"] for u in f["units"]}
    children = [f"unit:cw:{i}-nz" for i in [18, 19, 20]]
    if (
        oa[hq]["parent"] is not None
        or oa[brigade]["parent"] != hq
        or {u["id"] for u in oa.values() if u.get("parent") == brigade} != set(children)
    ):
        raise SetupContractError("Alexandria OA roster differs")
    excluded = {
        "unit:cw:5-nz-hq",
        "unit:cw:6-nz-hq",
        "unit:cw:7-nz",
        "unit:cw:5-nz-fld",
        "unit:cw:6-nz-fld",
        "unit:cw:14-nz-lt",
    }
    if {u["id"] for u in oa.values() if u.get("parent") == hq} != set(
        [brigade] + direct
    ) | excluded or any(oa[u]["arrives"] == "deployed" for u in excluded):
        raise SetupContractError("Alexandria excluded OA arrivals differ")
    expected = {
        hq: ("a", "hq"),
        brigade: ("a", "hq"),
        **{u: ("m", "battalion") for u in children},
        **dict(
            zip(
                direct,
                [("u", "battalion"), ("ll", "battalion"), ("x", "battalion")],
                strict=True,
            )
        ),
    }
    chars = {r["id_code"]: r for r in data(paths[2])["rows"] if r["nation"] == "cw"}
    for uid, (code, equivalent) in expected.items():
        if (
            oa[uid]["arrives"] != "deployed"
            or oa[uid]["id_code"] != code
            or chars[code]["equivalent"] != equivalent
            or (
                uid not in {hq, brigade}
                and any(v.get("parent") == uid for v in oa.values())
            )
        ):
            raise SetupContractError("Alexandria unit equivalent differs")
    if any(oa[u]["parent"] != hq for u in direct) or not any(
        r["equivalent"] == "battalion" and r["sp"] == 1 for r in data(paths[3])["rows"]
    ):
        raise SetupContractError("Alexandria stacking bound differs")
    places = {p["id"]: p for p in data(paths[6])["places"]}
    hexes = {h["id"]: h for h in data(paths[5])["hexes"]}
    capacity = next(
        r["stacking"]
        for r in data(paths[4])["rows"]
        if r["kind"] == "hex" and r["terrain"] == "major-city"
    )
    if (
        sorted(p["hex"] for p in places.values() if p["id"].startswith("alexandria"))
        != cells
        or capacity != 8
        or any(hexes[c]["terrain"] != "major-city" for c in cells)
    ):
        raise SetupContractError("Alexandria city hexes differ")
    blocked = set()
    for side, side_doc in source["sides"].items():
        for idx, row in enumerate(side_doc["deployments"]):
            if side == "cw" and idx in {11, 15}:
                continue
            if any(uid in json.dumps(row["units"]) for uid in expected):
                raise SetupContractError("Alexandria roster overlaps opening")
            loc = row["placement"]
            if "hexes" in loc:
                blocked.update(loc["hexes"])
            elif "place" in loc:
                for place in (
                    [loc["place"]] if isinstance(loc["place"], str) else loc["place"]
                ):
                    blocked.update(places[place].get("hexes", [places[place]["hex"]]))
            elif (
                side == "axis"
                and idx in {21, 22, 23, 24, 25}
                and loc
                in (
                    {"region": "libya"},
                    {"within": {"of": "C0716", "hexes": 3}},
                    {"sheets": ["A", "B"]},
                    {"box": "tripoli"},
                    {"box": "tripolitania"},
                )
            ):
                pass
            elif side == "cw" and idx == 14 and loc == {"sheets": ["D", "E"]}:
                # Implemented D/E pool explicitly excludes named cities.
                pass
            else:
                raise SetupContractError("Unexpected overlapping opening location")
    if blocked & set(cells):
        raise SetupContractError("Alexandria combat occupancy differs")
    marker_note = "Broken-down vehicles in Alexandria: 2 TOE points of A9 cruiser tanks and 1 TOE point of A10 cruiser tanks, not tied to a listed unit; the schema has no field for loose broken-down TOE."
    if rows[15] != {"placement": {"hexes": cells}, "units": [], "notes": [marker_note]}:
        raise SetupContractError("Alexandria loose breakdown source differs")
    weapon_rows = {r["id"]: r for r in data(paths[14])["rows"]}
    contents = []
    for name, identity, points in [
        ("A9 Cruiser", "weapon:cw:a9-cruiser", 2),
        ("A10 Cruiser", "weapon:cw:a10-cruiser", 1),
    ]:
        row = weapon_rows[identity]
        if row["weapon"] != name or row["nation"] != "cw" or row["class"] != "tank":
            raise SetupContractError("Alexandria breakdown weapon identity differs")
        contents.append({"weapon_id": identity, "toe_points": points})
    # §59.2 allows whole or split in multiple-hex choices. No active
    # attachment: 6 full battalions + 2 zero-SP HQs. Row15 has no unit;
    # §21.41–45 marker contents and §9.11–15 marker zero SP allow co-location.
    # No marker number, ownership change, repair or active TOE inferred.
    return {
        "schema_version": 1,
        "kind": "alexandria-roster-and-loose-marker-choices",
        "cell_limits": dict.fromkeys(cells, capacity),
        "group": {
            "id": "setup.cw.deployment.11.alexandria-location",
            "source_pointer": "/sides/cw/deployments/11",
            "members": [
                {"unit_id": uid, "nominal_parent": oa[uid]["parent"]}
                for uid in expected
            ],
            "locations": cells,
            "conservative_sp_ceiling": 6,
        },
        "marker": {
            "id": "setup.cw.deployment.15.alexandria-marker-location",
            "source_pointer": "/sides/cw/deployments/15",
            "kind": "loose-broken-down-vehicles",
            "contents": contents,
            "locations": cells,
            "conservative_sp_ceiling": 0,
        },
        "sources": [{"path": p, "sha256": verified[p][1]["sha256"]} for p in paths],
    }


def _derive_supplemental_fixed_rosters(selection, source, bundle, root, body):
    """OA descendants of ten existing fixed opening requirements, not active attachments."""
    if (
        selection.scenario_id != "scenario:grazianis-offensive"
        or selection.mode != "land-only"
    ):
        return None
    paths = [
        "data/scenarios/grazianis-offensive.json",
        "data/oa/it.json",
        "data/oa/cw.json",
        "data/map/hexes.json",
        "rules/scenarios/00-reading-scenarios.md",
        "rules/50-stacking-and-zoc.md",
        "rulings/R-189.md",
    ]
    verified = {
        p: _verified_bundle_bytes(bundle, root, p, "supplemental fixed roster")
        for p in paths
    }

    def data(p):
        return _strict_json_bytes(verified[p][0], p)

    specs = [
        ("axis", 0, "C4218", "unit:it:1st-ccnn-div-hq", 12, "unit:it:im-tank-bn"),
        (
            "axis",
            1,
            "C4120",
            "unit:it:63rd-cirene-div-hq",
            13,
            "unit:it:lxiiil-tank-bn",
        ),
        ("axis", 2, "C4020", "unit:it:1st-libyan-infantry-hq", 10, None),
        (
            "axis",
            3,
            "C3920",
            "unit:it:2nd-libyan-infantry-hq",
            9,
            "unit:it:ixl-tank-bn",
        ),
        (
            "axis",
            5,
            "C3918",
            "unit:it:62nd-marmarica-div-hq",
            12,
            "unit:it:lxiil-tank-bn",
        ),
        ("axis", 6, "C3617", "unit:it:maletti-div-hq", 13, "unit:it:iim-tank-bn"),
        ("axis", 7, "C4707", "unit:it:64th-catanzaro-div-hq", 12, None),
        ("axis", 8, "C4507", "unit:it:4th-ccnn-div-hq", 11, None),
        ("axis", 12, "B5504", "unit:it:libyan-parachute-regt-hq", 2, None),
        ("cw", 10, "E1829", "unit:cw:16th-infantry-bde-hq", 3, None),
    ]
    known_placements = (
        {
            r["unit_id"]
            for side in ("axis", "cw")
            for r in body["side_inputs"][side]["requirements"]
        }
        | {
            uid
            for side in ("axis", "cw")
            for group in body["fixed_groups"]["by_side"][side]
            for uid in group["unit_ids"]
        }
        | {
            r["unit_id"]
            for key in ("axis_free_placements", "cw_free_placements")
            for r in body[key]["requirements"]
        }
        | {
            m["unit_id"]
            for group in [
                body["saharan_opening_placement"],
                *body["cairo_opening_placements"]["groups"],
                body["alexandria_opening_placements"]["group"],
            ]
            for m in group["members"]
        }
    )
    by_side = {"axis": [], "cw": []}
    seen = set()
    map_cells = {h["id"] for h in data(paths[3])["hexes"]}
    oa_by_side = {
        side: data(paths[i])["formations"] for side, i in [("axis", 1), ("cw", 2)]
    }
    for side, index, cell, hq, count, external in specs:
        formations = oa_by_side[side]
        oa = {u["id"]: u for f in formations for u in f["units"]}

        def subtree(uid, records):
            return [uid] + [
                n
                for u in records.values()
                if u.get("parent") == uid
                for n in subtree(u["id"], records)
            ]

        row = source["sides"][side]["deployments"][index]
        entry = row["units"][0]
        if (
            row["placement"] != {"hexes": [cell]}
            or cell not in map_cells
            or len(row["units"]) != 1
            or entry["unit"] != hq
            or set(entry) - {"unit", "attached", "notes"}
            or entry.get("attached", []) != ([external] if external else [])
        ):
            raise SetupContractError("Supplemental fixed opening row differs")
        if oa[hq]["arrives"] != "deployed" or oa[hq].get("echelon") is None:
            raise SetupContractError("Supplemental HQ source differs")
        descendants = subtree(hq, oa)[1:]
        excluded = [u for u in descendants if oa[u]["arrives"] != "deployed"]
        if excluded != (["unit:cw:16th-bde-anti-tank-coy"] if side == "cw" else []) or (
            side == "cw"
            and oa[excluded[0]]["arrives"] != {"game_turn": 50, "opstage": 1}
        ):
            raise SetupContractError("Supplemental later-arrival exclusions differ")
        children = [u for u in descendants if u not in excluded]
        if (
            len(children) != count
            or set(children) & (seen | known_placements)
            or len(set(children)) != len(children)
        ):
            raise SetupContractError("Supplemental roster count or identity overlaps")
        if any(oa[u]["parent"] not in {hq, *children} for u in children):
            raise SetupContractError("Supplemental nominal parent is unresolved")
        # Reject any other opening row directly referencing the descendants,
        # a nominal ancestor, or the OA formation that contains them.
        ancestors = {hq}
        parent = oa[hq].get("parent")
        while parent is not None:
            ancestors.add(parent)
            parent = oa[parent].get("parent")
        formation_ids = {
            f"{'it' if side == 'axis' else 'cw'}:{f['id']}"
            for f in formations
            if set(children).intersection(u["id"] for u in f["units"])
        }
        for s, sd in source["sides"].items():
            for j, other in enumerate(sd["deployments"]):
                if s == side and j == index:
                    continue
                if any(
                    u in json.dumps(other["units"])
                    for u in set(children) | ancestors | formation_ids
                ):
                    raise SetupContractError(
                        "Supplemental roster overlaps another opening source"
                    )
        pointer = f"/sides/{side}/deployments/{index}"
        singles = [
            r
            for r in body["side_inputs"][side]["requirements"]
            if r["source_pointer"] == pointer
        ]
        groups = [
            g
            for g in body["fixed_groups"]["by_side"][side]
            if g["source_pointer"] == pointer
        ]
        if external:
            if (
                singles
                or len(groups) != 1
                or groups[0]["unit_ids"] != [hq, external]
                or groups[0]["location"] != {"kind": "fixed-hex", "id": cell}
            ):
                raise SetupContractError("Supplemental attached base differs")
            base = groups[0]
        else:
            if (
                groups
                or len(singles) != 1
                or singles[0]["unit_id"] != hq
                or singles[0]["location"] != {"kind": "fixed-hex", "id": cell}
            ):
                raise SetupContractError("Supplemental single base differs")
            base = singles[0]
        seen.update(children)
        by_side[side].append(
            {
                "id": f"setup.{side}.deployment.{index}.supplemental-roster",
                "base_requirement_id": base["id"],
                "base_unit_ids": [hq] + ([external] if external else []),
                "location": cell,
                "source_pointer": pointer,
                "members": [
                    {"unit_id": uid, "nominal_parent": oa[uid]["parent"]}
                    for uid in children
                ],
            }
        )
    if len(seen) != 97:
        raise SetupContractError("Supplemental fixed roster total differs")
    return {
        "schema_version": 1,
        "kind": "fixed-opening-supplemental-oa-rosters",
        "by_side": by_side,
        "sources": [{"path": p, "sha256": verified[p][1]["sha256"]} for p in paths],
    }


def _derive_opening_toe(selection, bundle, root, body, oa_records):
    """Pin current TOE evidence to existing placeable unit requirements."""
    if (
        selection.scenario_id != "scenario:grazianis-offensive"
        or selection.mode != "land-only"
    ):
        return None
    paths = [
        "data/scenarios/grazianis-offensive.json",
        "data/oa/it.json",
        "data/oa/cw.json",
        "data/tables/unit-characteristics.json",
        "data/tables/weapon-systems.json",
        "rules/10-units-and-state.md",
        "EXTRACTION.md",
    ]
    verified = {
        p: _verified_bundle_bytes(bundle, root, p, "opening TOE evidence")
        for p in paths
    }
    oa_docs = {
        nation: _strict_json_bytes(verified[path][0], path)
        for nation, path in [("it", paths[1]), ("cw", paths[2])]
    }
    if (
        not all(
            any("toe_mark N means the maximum TOE" in note for note in doc["notes"])
            for doc in oa_docs.values()
        )
        or not any(
            "'U@x' = understrength at x TOE points" in note
            for note in oa_docs["it"]["notes"]
        )
        or "U@n" not in verified["EXTRACTION.md"][0].decode("utf-8")
    ):
        raise SetupContractError("OA TOE mark conventions differ")
    pointers = {
        u["id"]: f"/formations/{fi}/units/{ui}"
        for doc in oa_docs.values()
        for fi, f in enumerate(doc["formations"])
        for ui, u in enumerate(f["units"])
    }
    by_side = {"axis": [], "cw": []}
    seen = set()

    def add(side, requirement, units):
        for uid in units:
            if uid in seen:
                raise SetupContractError("Opening TOE unit repeats placement")
            seen.add(uid)
            record = oa_records[uid]
            payload = record["payload"]
            characteristics = record.get("characteristics") or {}
            maximum = characteristics.get("max_toe")
            mark = payload.get("toe_mark")
            lines = payload.get("toe")
            refs = record.get("weapon_refs")
            current = None
            weapons = []
            basis = "unresolved"
            reason = None
            notes = [note.lower() for note in payload.get("notes", [])]
            if record.get("special_kind") is not None:
                reason = "special-unit"
            elif payload.get("arrives") != "deployed":
                reason = "oa-arrival-not-deployed"
            elif characteristics.get("equivalent") == "hq":
                reason = "headquarters-strength-separate"
            elif (
                not isinstance(maximum, int) or isinstance(maximum, bool) or maximum < 1
            ):
                reason = "nonnumeric-or-nonpositive-maximum"
            elif any(
                "uncertain" in note
                and (
                    "id code" in note
                    or "toe" in note
                    or "strength" in note
                    or "arrives" in note
                )
                for note in notes
            ):
                reason = "source-uncertain"
            elif mark == "N" and lines == []:
                current = maximum
                basis = "oa-n-mark-equals-maximum"
            elif (
                isinstance(mark, str)
                and re.fullmatch(r"U@[1-9][0-9]*", mark)
                and lines == []
            ):
                value = int(mark[2:])
                if value <= maximum:
                    current = value
                    basis = "oa-understrength-mark"
                else:
                    reason = "mark-exceeds-maximum"
            elif mark is not None:
                reason = "unsupported-or-conflicting-mark"
            elif not lines:
                reason = "no-current-strength-evidence"
            elif (
                not isinstance(lines, list)
                or not isinstance(refs, list)
                or len(lines) != len(refs)
            ) or any(
                not isinstance(line, dict)
                or set(line) != {"weapon", "points"}
                or not isinstance(line["points"], int)
                or isinstance(line["points"], bool)
                or line["points"] < 1
                or not isinstance(ref, dict)
                or ref.get("source_name") != line["weapon"]
                or ref.get("points") != line["points"]
                or ref.get("disposition") != "resolved"
                or not isinstance(ref.get("weapon_id"), str)
                for line, ref in zip(lines, refs, strict=True)
            ):
                reason = "unverified-weapon-lines"
            elif sum(line["points"] for line in lines) > maximum:
                reason = "weapon-total-exceeds-maximum"
            else:
                current = sum(line["points"] for line in lines)
                basis = "oa-explicit-toe-lines"
                weapons = [
                    {"weapon_id": ref["weapon_id"], "points": ref["points"]}
                    for ref in refs
                ]
                if len({w["weapon_id"] for w in weapons}) != len(weapons):
                    current = None
                    weapons = []
                    basis = "unresolved"
                    reason = "duplicate-weapon-lines"
            by_side[side].append(
                {
                    "unit_id": uid,
                    "requirement_id": requirement,
                    "oa_pointer": pointers[uid],
                    "id_code": payload.get("id_code"),
                    "printed_maximum_toe": maximum,
                    "printed_toe_mark": mark,
                    "current_toe_points": current,
                    "basis": basis,
                    "unresolved_reason": reason,
                    "weapon_system_points": weapons,
                    "weapon_system_points_status": "verified"
                    if weapons
                    else "not-derived",
                }
            )

    for side in ("axis", "cw"):
        for r in body["side_inputs"][side]["requirements"]:
            add(side, r["id"], [r["unit_id"]])
        for g in body["fixed_groups"]["by_side"][side]:
            add(side, g["id"], g["unit_ids"])
        for r in body[f"{side}_free_placements"]["requirements"]:
            add(side, r["id"], [r["unit_id"]])
        for g in body["supplemental_fixed_rosters"]["by_side"][side]:
            add(side, g["id"], [m["unit_id"] for m in g["members"]])
    for side, groups in [
        ("axis", [body["saharan_opening_placement"]]),
        (
            "cw",
            [
                *body["cairo_opening_placements"]["groups"],
                body["alexandria_opening_placements"]["group"],
            ],
        ),
    ]:
        for g in groups:
            add(side, g["id"], [m["unit_id"] for m in g["members"]])
    if len(seen) != 285:
        raise SetupContractError("Opening TOE placement roster differs")
    for records in by_side.values():
        records.sort(key=lambda r: r["unit_id"])
    return {
        "schema_version": 1,
        "kind": "source-verified-opening-toe-by-placement",
        "by_side": by_side,
        "sources": [{"path": p, "sha256": verified[p][1]["sha256"]} for p in paths],
    }


def _derive_opening_toe_refinements(selection, bundle, root, body, oa_records):
    """Resolve only source-proved special bounds, keeping v25 evidence intact."""
    if (
        selection.scenario_id != "scenario:grazianis-offensive"
        or selection.mode != "land-only"
    ):
        return None
    paths = [
        "data/scenarios/grazianis-offensive.json",
        "data/oa/it.json",
        "data/oa/cw.json",
        "data/tables/unit-characteristics.json",
        "data/tables/weapon-systems.json",
        "rules/10-units-and-state.md",
        "rules/scenarios/00-reading-scenarios.md",
        "rulings/R-096.md",
    ]
    verified = {
        p: _verified_bundle_bytes(bundle, root, p, "opening TOE refinement")
        for p in paths
    }
    chars = _strict_json_bytes(verified[paths[3]][0], paths[3])
    weapons = _strict_json_bytes(verified[paths[4]][0], paths[4])
    weapon_rows = {w["id"]: w for w in weapons["rows"]}
    expected_notes = [
        "'†' on CW max TOE 10 (code g): if the unit is all US tank TOE Strength Points, its maximum is nine.",
        "Max TOE may be exceeded only by the unit's arrival/deployment TOE strength.",
        "Italian kk max TOE printed as '9' over '+3' (nine artillery plus three AA); recorded as '9+3'. Italian pp max TOE printed '8AA'.",
    ]
    if not all(n in chars["notes"] for n in expected_notes) or not any(
        "a US tank" in n for n in weapons["notes"]
    ):
        raise SetupContractError("TOE refinement chart conventions differ")
    scenario = _strict_json_bytes(verified[paths[0]][0], paths[0])
    by_side = {"axis": [], "cw": []}
    for side in ("axis", "cw"):
        for prior in body["opening_toe"]["by_side"][side]:
            if prior["current_toe_points"] is not None:
                continue
            uid = prior["unit_id"]
            record = oa_records[uid]
            payload = record["payload"]
            char = record.get("characteristics") or {}
            mark = payload.get("toe_mark")
            maximum = char.get("max_toe")
            code = payload.get("id_code")
            lines = payload.get("toe")
            refs = record.get("weapon_refs")
            if record.get("special_kind") is not None or any(
                "uncertain" in note.lower()
                and any(
                    word in note.lower()
                    for word in ("id code", "toe", "strength", "arrives")
                )
                for note in payload.get("notes", [])
            ):
                continue
            # Exact lines may only be used when independently resolved.
            explicit = (
                mark is None
                and isinstance(lines, list)
                and bool(lines)
                and isinstance(refs, list)
                and len(lines) == len(refs)
                and all(
                    isinstance(line, dict)
                    and set(line) == {"weapon", "points"}
                    and isinstance(line["points"], int)
                    and not isinstance(line["points"], bool)
                    and line["points"] > 0
                    and isinstance(ref, dict)
                    and ref.get("source_name") == line["weapon"]
                    and ref.get("points") == line["points"]
                    and ref.get("disposition") == "resolved"
                    and isinstance(ref.get("weapon_id"), str)
                    and ref["weapon_id"] in weapon_rows
                    for line, ref in zip(lines or [], refs or [], strict=True)
                )
            )
            points = (
                [{"weapon_id": r["weapon_id"], "points": r["points"]} for r in refs]
                if explicit
                else []
            )
            if explicit and len({p["weapon_id"] for p in points}) != len(points):
                continue
            roles = {
                role: sum(
                    p["points"]
                    for p in points
                    if weapon_rows[p["weapon_id"]]["class"] == role
                )
                for role in ("tank", "artillery", "anti-air")
            }
            total = sum(p["points"] for p in points)
            basis = None
            scope = "counter-strength"
            limits = []

            def limit(role, current, bound):
                return {"role": role, "current": current, "maximum": bound}

            if uid == "unit:cw:1-fr-mtr-marine":
                row = scenario["sides"]["cw"]["deployments"][1]
                if (
                    prior["requirement_id"] != "setup.cw.deployment.1.unit.0.location"
                    or row["placement"] != {"hexes": ["C3926"]}
                    or row["units"][0]["unit"] != uid
                    or payload["arrives"] != {"game_turn": 65, "opstage": 3}
                    or mark != "N"
                    or lines != []
                    or maximum != 1
                ):
                    raise SetupContractError("R-096 own TOE evidence differs")
                basis = "r096-normal-mark"
                total = 1
                limits = [limit("counter-toe", total, maximum)]
            elif payload.get("arrives") != "deployed":
                continue
            elif char.get("equivalent") == "hq":
                scope = "headquarters-own-component"
                if explicit and (
                    (
                        isinstance(maximum, int)
                        and not isinstance(maximum, bool)
                        and 0 < total <= maximum
                    )
                    or (maximum == "(1)" and total == 1)
                ):
                    basis = "hq-own-explicit-lines"
                    limits = [
                        limit(
                            "hq-own-toe",
                            total,
                            maximum if isinstance(maximum, int) else None,
                        )
                    ]
                elif (
                    mark == "N"
                    and lines == []
                    and isinstance(maximum, int)
                    and not isinstance(maximum, bool)
                    and maximum > 0
                ):
                    basis = "hq-own-numeric-normal-mark"
                    total = maximum
                    limits = [limit("hq-own-toe", total, maximum)]
            elif (
                record["nation"] == "cw"
                and code == "g"
                and char.get("assign_note") == "may assign up to ten tank SP"
                and maximum == "10†"
                and explicit
                and roles["tank"] == total
            ):
                all_us = all(
                    weapon_rows[p["weapon_id"]].get("marks") == "*" for p in points
                )
                bound = 9 if all_us else 10
                if total <= bound:
                    basis = "cw-tank-footnoted-maximum"
                    limits = [limit("tank-toe", total, bound)]
            elif (
                record["nation"] == "it"
                and code == "kk"
                and char.get("assign_note")
                == "may assign up to nine artillery SP plus up to three heavy AA or up to three light AA SP"
                and maximum == "9+3"
                and explicit
                and roles["artillery"] + roles["anti-air"] == total
                and roles["artillery"] <= 9
                and roles["anti-air"] <= 3
            ):
                aa = {
                    p["weapon_id"]
                    for p in points
                    if weapon_rows[p["weapon_id"]]["class"] == "anti-air"
                }
                if aa in (
                    set(),
                    {"weapon:it:heavy-75-46-mod-34"},
                    {"weapon:it:light-20mm-m-35-breda"},
                ):
                    basis = "italian-artillery-aa-compound"
                    limits = [
                        limit("artillery-toe", roles["artillery"], 9),
                        limit("aa-toe", roles["anti-air"], 3),
                    ]
            elif (
                record["nation"] == "it"
                and code == "pp"
                and char.get("assign_note")
                == "may assign the emplaced guns, and up to eight anti-air SP"
                and maximum == "8AA"
                and char.get("cpa") == 0
                and explicit
                and roles["artillery"] + roles["anti-air"] == total
                and roles["anti-air"] <= 8
            ):
                basis = "italian-coastal-artillery-aa"
                limits = [
                    limit("artillery-toe", roles["artillery"], None),
                    limit("aa-toe", roles["anti-air"], 8),
                ]
            elif (
                uid == "unit:it:saharan-artillery-battery"
                and explicit
                and maximum == 4
                and total == 5
                and prior["requirement_id"]
                == "setup.axis.deployment.22.saharan-location"
            ):
                basis = "explicit-deployed-toe-exception"
                limits = [limit("deployment-toe", total, maximum)]
            if basis is not None:
                by_side[side].append(
                    {
                        "unit_id": uid,
                        "requirement_id": prior["requirement_id"],
                        "scope": scope,
                        "basis": basis,
                        "current_toe_points": total,
                        "printed_maximum_toe": maximum,
                        "component_limits": limits,
                        "weapon_system_points": points,
                        "weapon_system_points_status": "verified"
                        if points
                        else "not-derived",
                    }
                )
    if not by_side["axis"] or not by_side["cw"]:
        raise SetupContractError("TOE refinement roster absent")
    return {
        "schema_version": 1,
        "kind": "source-verified-opening-toe-refinements",
        "by_side": by_side,
        "sources": [{"path": p, "sha256": verified[p][1]["sha256"]} for p in paths],
    }


def _derive_opening_harbor(selection, source, bundle, root):
    """Initial harbor facts only; no throughput, combat, or removal semantics."""
    if (
        selection.scenario_id != "scenario:grazianis-offensive"
        or selection.mode != "land-only"
    ):
        return None
    port = source["construction"]["ports"]
    if (
        source["start"] != {"game_turn": 1, "opstage": 1}
        or len(port) != 1
        or port[0]["place"] != "tobruk"
        or port[0]["efficiency"] != 2
    ):
        raise SetupContractError(
            "Tobruk initial harbor configuration differs from source"
        )
    paths = [
        "data/scenarios/grazianis-offensive.json",
        "data/oa/it.json",
        "data/map/places.json",
        "data/map/hexes.json",
        "rulings/R-027.md",
        "rulings/R-151.md",
    ]
    verified = {
        path: _verified_bundle_bytes(bundle, root, path, "Tobruk harbor")
        for path in paths
    }
    oa = _strict_json_bytes(verified[paths[1]][0], "Tobruk blockship OA")
    ship = oa["formations"][20]["units"][22]
    if (
        ship["id"] != "unit:it:the-san-giorgio"
        or ship["id_code"] is not None
        or ship["toe"] != []
        or ship["arrives"] is not None
        or ship["blockship"]["hex"] != "C4807"
        or ship["blockship"]["vulnerability"] is not None
    ):
        raise SetupContractError("Tobruk blockship is not the source special element")
    places = _strict_json_bytes(verified[paths[2]][0], "Tobruk places")["places"]
    cells = _strict_json_bytes(verified[paths[3]][0], "Tobruk map")["hexes"]
    if (
        len(
            [
                p
                for p in places
                if p["id"] == "tobruk" and p["hex"] == "C4807" and p["port"]
            ]
        )
        != 1
        or len([c for c in cells if c["id"] == "C4807"]) != 1
        or not all(b"status: accepted" in verified[p][0] for p in paths[4:])
    ):
        raise SetupContractError("Tobruk harbor lacks accepted source identity")
    return {
        "schema_version": 1,
        "kind": "source-defined-opening-harbor",
        "hex_id": "C4807",
        "place_id": "tobruk",
        "port_efficiency_level": 2,
        "blockship": {"id": "unit:it:the-san-giorgio", "present": True},
        "source_pointer": "/construction/ports/0",
        "oa_source_pointer": "/formations/20/units/22/blockship",
        "sources": [{"path": p, "sha256": verified[p][1]["sha256"]} for p in paths],
    }


def _derive_opening_rail_terminal(
    selection: HotseatSelection,
    scenario_record: scenario_manifest.ScenarioRecord,
    source_document: dict[str, Any],
    source_bytes: bytes,
    scenario_source: dict[str, Any],
    bundle_manifest: dict[str, Any],
    *,
    root: Path,
) -> dict[str, Any] | None:
    """Bind the one directly authored Graziani Land-only rail endpoint.

    This is an operational endpoint fact only. It creates no route, movement,
    capacity, construction, or setup-readiness rule.
    """
    if (
        selection.scenario_id != "scenario:grazianis-offensive"
        or selection.mode != "land-only"
    ):
        return None

    scenario_path = "data/scenarios/grazianis-offensive.json"
    rule_path = "rules/scenarios/10-the-italians.md"
    if (
        scenario_record.scenario_id != selection.scenario_id
        or scenario_record.source_file != scenario_path
        or scenario_source.get("path") != scenario_path
    ):
        raise SetupContractError(
            "opening rail terminal has a mismatched scenario source"
        )

    pinned_scenario, scenario_record_from_bundle = _verified_bundle_bytes(
        bundle_manifest, root, scenario_path, "opening rail terminal scenario"
    )
    scenario_sha256 = content_bundle._sha256(pinned_scenario)
    if (
        pinned_scenario != source_bytes
        or scenario_record_from_bundle.get("sha256") != scenario_sha256
        or scenario_source.get("sha256") != scenario_sha256
        or _strict_json_bytes(pinned_scenario, "opening rail terminal scenario")
        != source_document
    ):
        raise SetupContractError(
            "opening rail terminal scenario differs from its bundle"
        )
    construction = source_document.get("construction")
    if (
        not isinstance(construction, dict)
        or construction.get("railroad_ends") != "D3714"
    ):
        raise SetupContractError(
            "opening rail terminal is not directly authored at D3714"
        )

    rule_bytes, rule_record = _verified_bundle_bytes(
        bundle_manifest, root, rule_path, "opening rail terminal rule"
    )
    rule_text = rule_bytes.decode("utf-8")
    rule_sections = re.findall(r"(?ms)^::: spi 60\.7\s+(.*?)(?=^::: |\Z)", rule_text)
    if (
        len(rule_sections) != 1
        or re.search(
            r"railway, which ends\s+at Mersa Matruh \(D3714\)\.", rule_sections[0]
        )
        is None
    ):
        raise SetupContractError(
            "opening rail terminal rule does not confirm Mersa Matruh"
        )

    map_bytes, map_record = _verified_bundle_bytes(
        bundle_manifest, root, MAP_HEXES_PATH, "opening rail terminal map"
    )
    map_document = _strict_json_bytes(map_bytes, "opening rail terminal map")
    hex_rows = map_document.get("hexes") if isinstance(map_document, dict) else None
    terminal_cells = (
        [
            cell
            for cell in hex_rows
            if isinstance(cell, dict) and cell.get("id") == "D3714"
        ]
        if isinstance(hex_rows, list)
        else []
    )
    if (
        len(terminal_cells) != 1
        or terminal_cells[0].get("sheet") != "D"
        or terminal_cells[0].get("terrain") != "clear"
        or terminal_cells[0].get("settlement") != "village"
    ):
        raise SetupContractError(
            "opening rail terminal is absent or duplicated on the pinned map"
        )

    places_bytes, places_record = _verified_bundle_bytes(
        bundle_manifest, root, MAP_PLACES_PATH, "opening rail terminal place catalog"
    )
    places_document = _strict_json_bytes(
        places_bytes, "opening rail terminal place catalog"
    )
    place_rows = (
        places_document.get("places") if isinstance(places_document, dict) else None
    )
    place_ids = (
        [
            place
            for place in place_rows
            if isinstance(place, dict) and place.get("id") == "mersa-matruh"
        ]
        if isinstance(place_rows, list)
        else []
    )
    place_names = (
        [
            place
            for place in place_rows
            if isinstance(place, dict) and place.get("name") == "Mersa Matruh"
        ]
        if isinstance(place_rows, list)
        else []
    )
    if (
        len(place_ids) != 1
        or len(place_names) != 1
        or place_ids[0] != place_names[0]
        or place_ids[0].get("hex") != "D3714"
        or place_ids[0].get("kind") != "village"
    ):
        raise SetupContractError("Mersa Matruh does not resolve uniquely to D3714")

    return {
        "schema_version": 1,
        "kind": "source-defined-operational-rail-terminal",
        "status": "operational",
        "place_id": "mersa-matruh",
        "place_name": "Mersa Matruh",
        "hex_id": "D3714",
        "source_pointer": "/construction/railroad_ends",
        "rule_reference": "CNA1979:60.7",
        "source": {
            "scenario_path": scenario_path,
            "scenario_sha256": scenario_sha256,
            "rule_path": rule_path,
            "rule_sha256": rule_record["sha256"],
            "map_path": MAP_HEXES_PATH,
            "map_sha256": map_record["sha256"],
            "places_path": MAP_PLACES_PATH,
            "places_sha256": places_record["sha256"],
        },
    }


def _city_supply_distribution_options(
    source_rows: list[tuple[str, dict[str, Any]]],
    places: dict[str, dict[str, Any]],
    hexes: dict[str, dict[str, Any]],
    *,
    target_pointer: str,
    cells: list[str],
    count: int,
    city_name: str,
) -> list[str]:
    """Derive whole-group distributions from pinned source rows and city cells."""
    if (
        not cells
        or len(cells) != len(set(cells))
        or type(count) is not int
        or count < 1
    ):
        raise SetupContractError(f"{city_name} distribution inputs are malformed")
    occupancy = dict.fromkeys(cells, 0)
    for pointer, source_row in source_rows:
        if pointer == target_pointer or source_row.get("kind") not in {
            "supply-unit",
            "dummy-supply-unit",
        }:
            continue
        source_placement = source_row.get("placement")
        if not isinstance(source_placement, dict):
            raise SetupContractError(
                f"{city_name} supply occupancy has malformed placement"
            )
        possible_cells: list[str] = []
        if set(source_placement) == {"place"}:
            other_place = places.get(source_placement["place"])
            if not isinstance(other_place, dict):
                raise SetupContractError(
                    f"{city_name} supply occupancy names an unknown place"
                )
            other_cells = other_place.get("hexes", [other_place.get("hex")])
            if not isinstance(other_cells, list) or any(
                not isinstance(cell, str) or cell not in hexes for cell in other_cells
            ):
                raise SetupContractError(
                    f"{city_name} supply occupancy has invalid place cells"
                )
            overlap = sorted(set(other_cells) & set(cells))
            if overlap:
                if source_row.get("kind") != "supply-unit" or len(other_cells) != 1:
                    raise SetupContractError(
                        f"another source place can choose {city_name} cells; capacity is unresolved"
                    )
                possible_cells = other_cells
        elif set(source_placement) == {"hexes"}:
            other_cells = source_placement["hexes"]
            if not isinstance(other_cells, list) or any(
                not isinstance(cell, str) or cell not in hexes for cell in other_cells
            ):
                raise SetupContractError(
                    f"{city_name} supply occupancy has invalid hexes"
                )
            overlap = sorted(set(other_cells) & set(cells))
            if overlap:
                if source_row.get("kind") != "supply-unit" or len(other_cells) != 1:
                    raise SetupContractError(
                        f"another source row can choose {city_name} cells; capacity is unresolved"
                    )
                possible_cells = other_cells
        elif set(source_placement) in ({"box"}, {"air_facility"}):
            continue
        elif isinstance(source_placement.get("sheets"), list):
            if any(cell[0] in source_placement["sheets"] for cell in cells):
                raise SetupContractError(
                    f"an unresolved map-range supply row can overlap {city_name}"
                )
            continue
        else:
            raise SetupContractError(
                f"{city_name} supply occupancy uses an unsupported locator"
            )

        for location_id in possible_cells:
            fixed_count = source_row.get("count", 1)
            if type(fixed_count) is not int or fixed_count < 1:
                raise SetupContractError(
                    f"{city_name} supply occupancy count is malformed"
                )
            occupancy[location_id] += fixed_count

    for location_id in cells:
        cell = hexes.get(location_id)
        if (
            not isinstance(cell, dict)
            or cell.get("id") != location_id
            or cell.get("sheet") != location_id[0]
            or cell.get("terrain") != "major-city"
            or cell.get("settlement") != "major-city"
        ):
            raise SetupContractError(
                f"{city_name} map cell is not a verified major-city hex"
            )

    options: list[str] = []
    allocation: list[tuple[str, int]] = []

    def enumerate_distributions(index: int, remaining: int) -> None:
        if index == len(cells):
            if remaining == 0:
                options.append(
                    ".".join(
                        f"{location_id}x{quantity}"
                        for location_id, quantity in allocation
                        if quantity
                    )
                )
            return
        location_id = cells[index]
        remaining_capacity = 5 - occupancy[location_id]
        if remaining_capacity < 0:
            return
        for quantity in range(min(remaining, remaining_capacity) + 1):
            allocation.append((location_id, quantity))
            enumerate_distributions(index + 1, remaining - quantity)
            allocation.pop()

    enumerate_distributions(0, count)
    options.sort()
    if not options:
        raise SetupContractError(f"{city_name} has no source-legal supply distribution")
    return options


def verify_selection_contract(
    contract: Any,
    scope: SelectionScope,
    **source_inputs: Any,
) -> str:
    expected = _derive_selection_contract(scope, **source_inputs)
    if contract != expected:
        raise SetupContractError(
            "contract differs from the recomputed source-backed selection result"
        )
    return expected["contract_sha256"]


def _matrix_cells(line: str) -> list[str]:
    return [cell.strip() for cell in line.strip().strip("|").split("|")]


def _validated_mode_authority(
    selection: HotseatSelection,
    *,
    scenario_record: scenario_manifest.ScenarioRecord,
    source_document: dict[str, Any],
    root: Path,
) -> dict[str, Any]:
    """Bind a requested module mode to this scenario's checked scope-matrix cell."""
    _hotseat_selection_dict(selection)
    if scenario_record.scenario_id != selection.scenario_id:
        raise SetupContractError(
            "module-mode selection does not match the validated scenario"
        )
    relative = _safe_source_path(MODE_MATRIX_PATH)
    path = _project_file(root.resolve(), relative.as_posix(), "product scope matrix")
    if path.is_symlink() or not path.is_file():
        raise SetupContractError("product scope matrix is not a regular file")
    try:
        matrix_bytes = path.read_bytes()
        matrix_text = matrix_bytes.decode("utf-8")
    except (OSError, UnicodeDecodeError) as exc:
        raise SetupContractError(
            "product scope matrix cannot be read as UTF-8"
        ) from exc

    header: list[str] | None = None
    selected_row: list[str] | None = None
    for line in matrix_text.splitlines():
        if line.startswith("| Scenario ID |"):
            if header is not None:
                raise SetupContractError("product scope matrix has duplicate headers")
            header = _matrix_cells(line)
        elif line.startswith("| `scenario:"):
            cells = _matrix_cells(line)
            if cells and cells[0].strip("`") == selection.scenario_id:
                if selected_row is not None:
                    raise SetupContractError(
                        "product scope matrix duplicates the scenario"
                    )
                selected_row = cells
    if header is None or selected_row is None or len(header) != len(selected_row):
        raise SetupContractError("product scope matrix has no matching scenario row")

    matrix_modes = [
        re.sub(r"<br\s*/?>.*$", "", header[index], flags=re.IGNORECASE).strip()
        for index in range(3, 3 + len(MODULE_MODES))
        if index < len(header)
    ]
    if matrix_modes != list(MODULE_MODES.values()):
        raise SetupContractError("product scope matrix module columns are unsupported")
    source_name = source_document.get("name")
    start = source_document.get("start")
    end = source_document.get("end")
    if (
        not isinstance(source_name, str)
        or not isinstance(start, dict)
        or not isinstance(end, dict)
        or len(selected_row) < 7
        or selected_row[1] != source_name
        or selected_row[2]
        != f"GT {start.get('game_turn')}/{start.get('opstage')}–{end.get('game_turn')}/{end.get('opstage')}"
    ):
        raise SetupContractError(
            "product scope row does not match the validated scenario"
        )
    mode_column = 3 + list(MODULE_MODES).index(selection.mode)
    if selected_row[mode_column] not in {"Required", "**In scope**"}:
        raise SetupContractError(
            "selected module mode is not authorized for this scenario"
        )

    return {
        "path": MODE_MATRIX_PATH,
        "sha256": content_bundle._sha256(matrix_bytes),
        "size_bytes": len(matrix_bytes),
    }


def _derive_hotseat_contract(
    selection: HotseatSelection,
    *,
    scenario_record: scenario_manifest.ScenarioRecord,
    scenario_catalog: scenario_manifest.ScenarioCatalog | None = None,
    scenario_source_pin: dict[str, str],
    source_document: dict[str, Any],
    source_bytes: bytes,
    bundle_manifest: dict[str, Any],
    mode_authority: dict[str, Any],
    oa_records: dict[str, dict[str, Any]] | None = None,
    named_place_locations: dict[str, tuple[str, str]] | None = None,
    root: Path = ROOT,
) -> dict[str, Any]:
    """Compose both directly authored side contracts under one checked selection."""
    selected = _hotseat_selection_dict(selection)
    expected_mode_authority = _validated_mode_authority(
        selection,
        scenario_record=scenario_record,
        source_document=source_document,
        root=root,
    )
    if mode_authority != expected_mode_authority:
        raise SetupContractError(
            "module-mode authority differs from the checked scope matrix"
        )
    side_inputs: dict[str, dict[str, Any]] = {}
    for side in sorted(SIDES):
        side_inputs[side] = _derive_selection_contract(
            SelectionScope(selection.scenario_id, side),
            mode=selection.mode,
            scenario_record=scenario_record,
            scenario_catalog=scenario_catalog,
            scenario_source_pin=scenario_source_pin,
            source_document=source_document,
            source_bytes=source_bytes,
            bundle_manifest=bundle_manifest,
            named_place_locations=named_place_locations,
            oa_records=oa_records,
            root=root,
        )
    first = side_inputs[min(SIDES)]
    if any(
        document["content_bundle"] != first["content_bundle"]
        or document["source"] != first["source"]
        for document in side_inputs.values()
    ):
        raise SetupContractError(
            "both sides must bind to the same source and content bundle"
        )

    counts = {
        side: {
            "deployment_rows": side_inputs[side]["coverage"]["deployment_row_count"],
            "supported_rows": side_inputs[side]["coverage"][
                "supported_requirement_count"
            ],
            "uninterpreted_rows": len(
                side_inputs[side]["coverage"]["uninterpreted_row_indexes"]
            ),
        }
        for side in sorted(SIDES)
    }
    source_unit_counts: dict[str, int] = {}
    unit_source_document = (
        scenario_record.effective
        if any(
            "inherited_block" in side_input["coverage"]
            for side_input in side_inputs.values()
        )
        else source_document
    )
    for side in sorted(SIDES):
        side_document = unit_source_document.get("sides", {}).get(side)
        rows = (
            side_document.get("deployments")
            if isinstance(side_document, dict)
            else None
        )
        if not isinstance(rows, list):
            continue
        for row in rows:
            units = row.get("units") if isinstance(row, dict) else None
            if not isinstance(units, list):
                continue
            for unit in units:
                unit_id = unit.get("unit") if isinstance(unit, dict) else None
                if isinstance(unit_id, str) and UNIT_ID.fullmatch(unit_id):
                    source_unit_counts[unit_id] = source_unit_counts.get(unit_id, 0) + 1
                attached = unit.get("attached") if isinstance(unit, dict) else None
                if isinstance(attached, list):
                    for attached_id in attached:
                        if isinstance(attached_id, str) and UNIT_ID.fullmatch(
                            attached_id
                        ):
                            source_unit_counts[attached_id] = (
                                source_unit_counts.get(attached_id, 0) + 1
                            )

    already_supported_units = {
        requirement["unit_id"]
        for side_input in side_inputs.values()
        for requirement in side_input["requirements"]
    }
    duplicate_source_units = {
        unit_id for unit_id, count in source_unit_counts.items() if count > 1
    }
    attached_source_pointers: set[str] = set()
    if (
        selection.scenario_id == "scenario:grazianis-offensive"
        and selection.mode == "land-only"
    ):
        for side in sorted(SIDES):
            side_document = source_document.get("sides", {}).get(side)
            rows = (
                side_document.get("deployments")
                if isinstance(side_document, dict)
                else None
            )
            if not isinstance(rows, list):
                continue
            for index, row in enumerate(rows):
                projection = _project_direct_opening_attachment(
                    row, side, index, oa_records or {}, source_document
                )
                if projection is None:
                    continue
                unit_ids = projection[0]
                if any(
                    unit_id in duplicate_source_units
                    or unit_id in already_supported_units
                    for unit_id in unit_ids
                ):
                    continue
                attached_source_pointers.add(f"/sides/{side}/deployments/{index}")
    groups_by_side = {
        side: _derive_atomic_fixed_groups(
            source_document,
            side,
            oa_records=oa_records or {},
            duplicate_source_units=duplicate_source_units,
            already_supported_units=already_supported_units,
            attached_source_pointers=attached_source_pointers,
            include_matruh_garrison=(
                selection.scenario_id == "scenario:grazianis-offensive"
                and selection.mode == "land-only"
            ),
            bundle_manifest=bundle_manifest,
            root=root,
        )
        for side in sorted(SIDES)
    }
    if (
        selection.scenario_id == "scenario:grazianis-offensive"
        and selection.mode == "land-only"
    ):
        tripoli = _project_tripoli_box(
            source_document,
            bundle_manifest,
            root,
            already_supported_units
            | {
                uid
                for groups in groups_by_side.values()
                for group in groups
                for uid in group["unit_ids"]
            },
        )
        if tripoli is not None:
            groups_by_side["axis"].append(tripoli)
        occupied = already_supported_units | {
            uid
            for groups in groups_by_side.values()
            for group in groups
            for uid in group["unit_ids"]
        }
        for index in (11, 13, 15):
            garrison = _garrison_row_members(
                source_document, index, named_place_locations, oa_records
            )
            if garrison is None:
                continue
            members, cell = garrison
            if occupied.intersection(members):
                continue
            for path in ("rules/scenarios/00-reading-scenarios.md", "rulings/R-189.md"):
                _verified_bundle_bytes(
                    bundle_manifest, root, path, "forced garrison location"
                )
            if index == 11:
                _verified_bundle_bytes(
                    bundle_manifest,
                    root,
                    "rulings/R-136.md",
                    "canonical Benghazi location",
                )
            groups_by_side["axis"].append(
                {
                    "id": f"setup.axis.deployment.{index}.group.location",
                    "side": "axis",
                    "unit_ids": members,
                    "location": {"kind": "fixed-hex", "id": cell},
                    "source_pointer": f"/sides/axis/deployments/{index}",
                    "ignored_fields": [],
                    "attachments": [],
                }
            )
            occupied.update(members)
        groups_by_side["axis"].sort(
            key=lambda group: int(group["source_pointer"].rsplit("/", 1)[1])
        )

        for side, index in _RETAINED_HQ_ROWS | _NAMED_HQ_ROWS:
            group = _project_retained_hq_group(
                source_document,
                bundle_manifest,
                root,
                side,
                index,
                occupied,
                named_place_locations,
            )
            if group is not None:
                groups_by_side[side].append(group)
                occupied.update(group["unit_ids"])
        for side in SIDES:
            groups_by_side[side].sort(
                key=lambda group: int(group["source_pointer"].rsplit("/", 1)[1])
            )

    first_line_truck_splits = _derive_first_line_truck_splits(
        selection,
        source_document,
        groups_by_side,
        oa_records=oa_records or {},
        bundle_manifest=bundle_manifest,
        root=root,
    )
    player_supply_groups = _derive_player_supply_group_placements(
        selection,
        source_document,
        first["source"],
        bundle_manifest,
        root=root,
    )
    opening_dummy_supply_groups = _derive_opening_dummy_supply_groups(
        selection,
        source_document,
        first["source"],
        bundle_manifest,
        root=root,
    )
    opening_rail_terminal = _derive_opening_rail_terminal(
        selection,
        scenario_record,
        source_document,
        source_bytes,
        first["source"],
        bundle_manifest,
        root=root,
    )
    reserve_candidates = _derive_conditional_opening_reserve_candidates(
        selection,
        source_document,
        first["source"],
        bundle_manifest,
        side_inputs["axis"]["requirements"],
        root=root,
    )
    opening_headquarters = _derive_opening_headquarters(
        selection,
        scenario_record,
        source_document,
        bundle_manifest,
        oa_records or {},
        named_place_locations,
        root=root,
    )
    body: dict[str, Any] = {
        "schema_version": HOTSEAT_CONTRACT_SCHEMA_VERSION,
        "contract_kind": HOTSEAT_CONTRACT_KIND,
        "initial_unit_state_schema_version": HOTSEAT_INITIAL_UNIT_STATE_SCHEMA_VERSION,
        "initial_supply_state_schema_version": HOTSEAT_INITIAL_SUPPLY_STATE_SCHEMA_VERSION,
        "selection": selected,
        "mode_authority": mode_authority,
        "content_bundle": first["content_bundle"],
        "source": first["source"],
        "side_inputs": side_inputs,
        "fixed_groups": {
            **(
                {"schema_version": HOTSEAT_FIXED_GROUP_SCHEMA_VERSION}
                if any(
                    group.get("source_pointer") == MATRUH_GARRISON_OPENING_POINTER
                    for group in groups_by_side.get("cw", [])
                )
                else {}
            ),
            "kind": "direct-fixed-multi-unit-row-groups",
            "by_side": groups_by_side,
            "complete": False,
            "start_eligible": False,
        },
        "conditional_opening_reserve_candidates": reserve_candidates,
        "first_line_truck_splits": first_line_truck_splits,
        "player_supply_groups": player_supply_groups,
        "opening_dummy_supply_groups": opening_dummy_supply_groups,
        "opening_headquarters": opening_headquarters,
        "coverage": {
            "kind": "paired-side-fixed-single-unit-rows",
            "by_side": counts,
            "complete": False,
            "start_eligible": False,
        },
    }
    if opening_rail_terminal is not None:
        body["opening_rail_terminal"] = opening_rail_terminal
    harbor = _derive_opening_harbor(selection, source_document, bundle_manifest, root)
    if harbor is not None:
        body["opening_harbor"] = harbor
    free = _derive_axis_free_placements(
        selection, source_document, bundle_manifest, root
    )
    if free is not None:
        body["axis_free_placements"] = free
    cw_free = _derive_cw_free_placements(
        selection, source_document, bundle_manifest, root
    )
    if cw_free is not None:
        body["cw_free_placements"] = cw_free
    saharan = _derive_saharan_opening_placement(
        selection, source_document, bundle_manifest, root
    )
    if saharan is not None:
        body["saharan_opening_placement"] = saharan
    cairo = _derive_cairo_opening_placements(
        selection, source_document, bundle_manifest, root
    )
    if cairo is not None:
        body["cairo_opening_placements"] = cairo
    alexandria = _derive_alexandria_opening_placements(
        selection, source_document, bundle_manifest, root
    )
    if alexandria is not None:
        body["alexandria_opening_placements"] = alexandria
    supplemental = _derive_supplemental_fixed_rosters(
        selection, source_document, bundle_manifest, root, body
    )
    if supplemental is not None:
        body["supplemental_fixed_rosters"] = supplemental
    toe = _derive_opening_toe(selection, bundle_manifest, root, body, oa_records or {})
    if toe is not None:
        body["opening_toe"] = toe
    refinements = _derive_opening_toe_refinements(
        selection, bundle_manifest, root, body, oa_records or {}
    )
    if refinements is not None:
        body["opening_toe_refinements"] = refinements
    if refinements is not None:
        body["opening_motorisation"] = _derive_opening_motorisation(
            source_document, bundle_manifest, root, body, oa_records or {}
        )
    if "opening_motorisation" in body:
        body["opening_motorisation_distributions"] = _derive_motorisation_distributions(
            source_document, bundle_manifest, root, body, oa_records or {}
        )
    if "opening_motorisation_distributions" in body:
        body["remaining_motorisation_distributions"] = (
            _derive_remaining_motorisation_distributions(
                source_document, bundle_manifest, root, body, oa_records or {}
            )
        )
    if "remaining_motorisation_distributions" in body:
        body["unattached_motorisation_pools"] = _derive_unattached_motorisation(
            source_document, bundle_manifest, root, body
        )
    if "unattached_motorisation_pools" in body:
        body["opening_completion"] = _derive_opening_completion(
            source_document, bundle_manifest, root, body
        )
    if "opening_completion" in body:
        body["opening_unit_registry"] = _derive_opening_unit_registry(
            bundle_manifest, root, body, oa_records or {}
        )
    if "opening_unit_registry" in body:
        body["opening_organisation"] = _derive_opening_organisation(
            source_document, bundle_manifest, root, body
        )
    if "opening_organisation" in body:
        body["opening_logistics"] = _derive_opening_logistics(
            source_document, bundle_manifest, root, body
        )
    if "opening_logistics" in body:
        body["opening_capabilities"] = _derive_opening_capabilities(
            bundle_manifest, root, body
        )
    if "opening_capabilities" in body:
        body["opening_fleet"] = _derive_opening_fleet(bundle_manifest, root)
        body["opening_unit_materialization"] = {
            "schema_version": 2,
            "kind": "source-bound-durable-opening-units",
            "headquarters_own_component_not_applicable": _derive_opening_hq_na(
                bundle_manifest, root, body
            ),
            "source_pool_sha256": {
                field: content_bundle._sha256(
                    content_bundle._canonical_json(body[field])
                )
                for field in (
                    "opening_unit_registry",
                    "opening_toe",
                    "opening_toe_refinements",
                )
            },
        }
    body["contract_sha256"] = content_bundle._sha256(
        content_bundle._canonical_json(body)
    )
    return body


def _effective_land_only_opening(legacy, bundle, root):
    """Derive the effective setup from the immutable verified v37 source contract."""
    if (
        legacy["selection"]
        != {"scenario_id": "scenario:grazianis-offensive", "mode": "land-only"}
        or "opening_unit_materialization" not in legacy
    ):
        return legacy
    body = copy.deepcopy(legacy)
    paths = (
        "rules/95-abstract-logistics-and-air.md",
        "rulings/R-114.md",
        "data/tables/weapon-systems.json",
    )
    verified = [
        _verified_bundle_bytes(bundle, root, path, "land-only opening AA")
        for path in paths
    ]
    if (
        not all(
            k in verified[0][0].decode() for k in ("32.81", "32.82", "32.83", "32.84")
        )
        or "status: accepted" not in verified[1][0].decode()
    ):
        raise SetupContractError("land-only AA source authority differs")
    weapons = {r["id"]: r for r in _strict_json_bytes(verified[2][0], paths[2])["rows"]}
    removed = {}
    mixed = {}
    for side in SIDES:
        base = body["opening_toe"]["by_side"][side]
        codes = {r["unit_id"]: r["id_code"] for r in base}
        for row in base:
            code = row["id_code"]
            if (side == "axis" and code in ("ss", "tt", "uu")) or (
                side == "cw"
                and row["weapon_system_points"]
                and all(
                    weapons[w["weapon_id"]]["class"] == "anti-air"
                    for w in row["weapon_system_points"]
                )
            ):
                if (
                    not row["current_toe_points"]
                    or sum(
                        w["points"]
                        for w in row["weapon_system_points"]
                        if weapons[w["weapon_id"]]["class"] == "anti-air"
                    )
                    != row["current_toe_points"]
                ):
                    raise SetupContractError("standalone AA source strength differs")
                removed[row["unit_id"]] = row["current_toe_points"]
        for row in body["opening_toe_refinements"]["by_side"][side]:
            code = codes[row["unit_id"]]
            strip = [
                w
                for w in row["weapon_system_points"]
                if weapons[w["weapon_id"]]["class"] == "anti-air"
                and (
                    side == "cw"
                    or code == "pp"
                    or (
                        code == "kk"
                        and w["weapon_id"]
                        in ("weapon:it:heavy-75-46-mod-34", "weapon:it:i-heavy")
                    )
                )
            ]
            if code == "pp":
                for component in row["component_limits"]:
                    if component["role"] == "aa-toe":
                        component["maximum"] = 0
            if not strip:
                continue
            points = sum(w["points"] for w in strip)
            mixed[row["unit_id"]] = points
            row["current_toe_points"] -= points
            row["weapon_system_points"] = [
                w for w in row["weapon_system_points"] if w not in strip
            ]
            for component in row["component_limits"]:
                if component["role"] == "aa-toe":
                    component["current"] -= points
                    # Effective cap is zero for every pp AA component (including empty).
    if (
        len(removed) != 9
        or sum(removed.values()) != 47
        or len(mixed) != 7
        or sum(mixed.values()) != 26
    ):
        raise SetupContractError("land-only AA census differs")
    removed_reqs = set()
    for side in SIDES:
        side_input = body["side_inputs"][side]
        rejected = [r for r in side_input["requirements"] if r["unit_id"] in removed]
        for row in rejected:
            removed_reqs.add(row["id"])
            index = int(row["source_pointer"].rsplit("/", 1)[1])
            side_input["coverage"]["uninterpreted_row_indexes"].append(index)
        if rejected:
            side_input["requirements"] = [
                r for r in side_input["requirements"] if r not in rejected
            ]
            side_input["coverage"]["uninterpreted_row_indexes"].sort()
            side_input["coverage"]["supported_requirement_count"] -= len(rejected)
            body["coverage"]["by_side"][side]["supported_rows"] -= len(rejected)
            body["coverage"]["by_side"][side]["uninterpreted_rows"] += len(rejected)
            side_input.pop("contract_sha256")
            side_input["contract_sha256"] = content_bundle._sha256(
                content_bundle._canonical_json(side_input)
            )
        for group in body["fixed_groups"]["by_side"][side]:
            group["unit_ids"] = [uid for uid in group["unit_ids"] if uid not in removed]
            if "oa_members" in group:
                group["oa_members"] = [
                    r for r in group["oa_members"] if r["unit_id"] not in removed
                ]
    pool = body["cw_free_placements"]
    removed_reqs.update(
        r["id"] for r in pool["requirements"] if r["unit_id"] in removed
    )
    pool["requirements"] = [
        r for r in pool["requirements"] if r["unit_id"] not in removed
    ]
    for side in SIDES:
        before = body["opening_toe"]["by_side"][side]
        for field in (
            "opening_toe",
            "opening_toe_refinements",
            "opening_unit_registry",
            "opening_capabilities",
        ):
            body[field]["by_side"][side] = [
                r for r in body[field]["by_side"][side] if r["unit_id"] not in removed
            ]
        for pool in (
            "opening_motorisation_distributions",
            "remaining_motorisation_distributions",
        ):
            for row in body[pool]["by_side"][side]:
                row["recipients"] = [
                    r for r in row["recipients"] if r["unit_id"] not in removed
                ]
        org = body["opening_organisation"]["by_side"][side]
        org["rows"] = [r for r in org["rows"] if r["unit_id"] not in removed]
        org["prerequisites"] = [
            v for v in org["prerequisites"] if v not in removed_reqs
        ]
        completion = body["opening_completion"]["by_side"][side]
        completion["counter_count"] = len(body["opening_toe"]["by_side"][side])
        for row in completion["deployment_rows"]:
            reqs = row["requirements"]
            row["counter_count"] -= sum(
                r["unit_id"] in removed and r["requirement_id"] in reqs for r in before
            )
            row["requirements"] = [req for req in reqs if req not in removed_reqs]
        # Re-evaluate printed allowance versus effective retained weapon points.
        refinements = {
            r["unit_id"]: r for r in body["opening_toe_refinements"]["by_side"][side]
        }
        for row in body["opening_capabilities"]["by_side"][side]:
            if row["unit_id"] in mixed:
                e = refinements[row["unit_id"]]
                raw = str(row["printed_cpa"])
                row["weapon_cpa_disagrees"] = not (
                    raw.endswith("*")
                    or row["base_cpa"] == 0
                    or all(
                        weapons[w["weapon_id"]]["cpa"] == row["base_cpa"]
                        for w in e["weapon_system_points"]
                    )
                )
    gate = body["opening_unit_materialization"]
    gate["schema_version"] = 3
    gate["land_only_aa"] = {
        "excluded_counters": removed,
        "removed_mixed_toe": mixed,
        "sources": [
            {"path": p, "sha256": v[1]["sha256"]} for p, v in zip(paths, verified)
        ],
    }
    gate["source_pool_sha256"] = {
        field: content_bundle._sha256(content_bundle._canonical_json(body[field]))
        for field in gate["source_pool_sha256"]
    }
    body.pop("contract_sha256")
    body["contract_sha256"] = content_bundle._sha256(
        content_bundle._canonical_json(body)
    )
    return body


def _refine_reviewed_opening_strength(effective, bundle, root):
    """Narrow reviewed source readings; legacy base evidence remains immutable."""
    if effective.get("opening_unit_materialization", {}).get("schema_version") != 3:
        return effective
    body = copy.deepcopy(effective)
    paths = [r["path"] for r in body["opening_toe_refinements"]["sources"]]
    pinned = {
        p: _verified_bundle_bytes(bundle, root, p, "reviewed numeric opening TOE")
        for p in paths
    }

    def read(p):
        return _strict_json_bytes(pinned[p][0], p)

    oa = {
        u["id"]: u
        for nation in ("it", "cw")
        for f in read(f"data/oa/{nation}.json")["formations"]
        for u in f["units"]
    }
    chart = {
        (r["nation"], r["id_code"]): r
        for r in read("data/tables/unit-characteristics.json")["rows"]
    }
    weapon_doc = read("data/tables/weapon-systems.json")
    weapons = {r["id"]: r for r in weapon_doc["rows"]}
    scenario = read("data/scenarios/grazianis-offensive.json")
    if (
        "59.2" not in pinned["rules/scenarios/00-reading-scenarios.md"][0].decode()
        or "status: accepted" not in pinned["rulings/R-096.md"][0].decode()
    ):
        raise SetupContractError("reviewed deployment authority differs")
    specs = [
        (
            "unit:cw:1-a-s",
            "m",
            6,
            "counter-strength",
            "scenario-deployment-normal-mark",
            "setup.cw.deployment.10.supplemental-roster",
            'uncertain: arrives printed lower-case "d", read as D',
            [],
            "cw",
            9,
        ),
        (
            "unit:cw:17-aus-hq",
            "e",
            1,
            "headquarters-own-component",
            "reviewed-hq-own-normal-mark",
            "setup.cw.deployment.12.city-location",
            "uncertain: ID code e",
            [],
            "cw",
            13,
        ),
        (
            "unit:it:8th-gaf-s-di-c-arty-regt",
            "ll",
            4,
            "counter-strength",
            "reviewed-artillery-explicit-lines",
            "setup.axis.deployment.9.group.location",
            "uncertain: ID code printed like '11', read as 'll'",
            [("100/17 Howitzer", 4)],
            "axis",
            13,
        ),
        (
            "unit:it:9th-gaf-s-di-c-arty-regt",
            "ll",
            6,
            "counter-strength",
            "reviewed-artillery-explicit-lines",
            "setup.axis.deployment.9.group.location",
            "uncertain: ID code printed like '11', read as 'll'",
            [("100/17 Howitzer", 4), ("75/27 Gun", 2)],
            "axis",
            13,
        ),
        (
            "unit:it:10th-gaf-s-di-c-arty-regt",
            "ll",
            7,
            "counter-strength",
            "reviewed-artillery-explicit-lines",
            "setup.axis.deployment.9.group.location",
            "uncertain: ID code printed like '11', read as 'll'",
            [("105/28 Gun", 4), ("100/17 Howitzer", 3)],
            "axis",
            13,
        ),
    ]
    citations = {}
    for uid, code, points, scope, basis, req, note, lines, side, page in specs:
        nation = "cw" if side == "cw" else "it"
        unit = oa[uid]
        c = chart[nation, code]
        prior = next(
            r for r in body["opening_toe"]["by_side"][side] if r["unit_id"] == uid
        )
        registry = next(
            r
            for r in body["opening_unit_registry"]["by_side"][side]
            if r["unit_id"] == uid
        )
        approved_notes = (
            [note]
            if side == "cw"
            else [
                note,
                "listed under the heading '30 Gaf S di C Artiglieri', which has no counter",
            ]
        )
        expected_max = 9 if lines else points
        if (
            unit["id_code"] != code
            or unit["arrives"] != "deployed"
            or unit["notes"] != approved_notes
            or unit.get("toe_mark") != ("N" if not lines else None)
            or unit["toe"]
            != [{"weapon": name, "points": count} for name, count in lines]
            or c["max_toe"] != expected_max
            or prior["printed_maximum_toe"] != expected_max
            or prior["current_toe_points"] is not None
            or prior["requirement_id"] != req
            or registry["requirement_id"] != req
            or registry["headquarters"] != (scope == "headquarters-own-component")
            or any(
                r["unit_id"] == uid
                for r in body["opening_toe_refinements"]["by_side"][side]
            )
        ):
            raise SetupContractError("reviewed opening TOE source row differs")
        if uid == "unit:cw:1-a-s":
            row = scenario["sides"]["cw"]["deployments"][10]
            if (
                row["placement"] != {"hexes": ["E1829"]}
                or row["units"] != [{"unit": unit["parent"]}]
                or unit["parent"] != "unit:cw:16th-infantry-bde-hq"
                or c["unit_type"] != "Infantry Bn-Eq"
            ):
                raise SetupContractError("reviewed infantry deployment differs")
        if scope == "headquarters-own-component" and c["equivalent"] != "hq":
            raise SetupContractError("reviewed headquarters own component differs")
        weapon_points = []
        for name, count in lines:
            wid = weapon_doc["oa_names"][nation][name]
            if (
                weapons[wid]["class"] != "artillery"
                or weapons[wid]["cpa"] != c["cpa"]
                or c["unit_type"] != "Artillery Bn-Eq"
            ):
                raise SetupContractError(
                    "reviewed artillery weapon identity or CPA differs"
                )
            weapon_points.append({"weapon_id": wid, "points": count})
        if lines and sum(w["points"] for w in weapon_points) != points:
            raise SetupContractError("reviewed artillery totals differ")
        role = (
            "hq-own-toe"
            if scope == "headquarters-own-component"
            else ("artillery-toe" if lines else "counter-toe")
        )
        body["opening_toe_refinements"]["by_side"][side].append(
            {
                "unit_id": uid,
                "requirement_id": req,
                "scope": scope,
                "basis": basis,
                "current_toe_points": points,
                "printed_maximum_toe": expected_max,
                "component_limits": [
                    {"role": role, "current": points, "maximum": expected_max}
                ],
                "weapon_system_points": weapon_points,
                "weapon_system_points_status": "verified" if lines else "not-derived",
            }
        )
        body["opening_completion"]["by_side"][side]["unresolved_toe"] = [
            r
            for r in body["opening_completion"]["by_side"][side]["unresolved_toe"]
            if r["unit_id"] != uid
        ]
        # Citations identify the independently reviewed original chart, not
        # copied images or a new upstream data edition.
        original = "CW" if side == "cw" else "Axis"
        url = f"https://www.spigames.net/PDFv10/CNA_Charts{original}Player.pdf"
        citations[uid] = {
            "oa_page": f"{url}#page={page}",
            "characteristics_page": f"{url}#page=27"
            if side == "axis"
            else "CNA1979:4.46 (scan p132)",
            "reading": basis,
        }

    # Newly verified, co-located recipients of already existing first-line
    # pools. §59.63 allows attachment in the hex, §59.66 distinguishes
    # nontransport attachment, §32.53/54 and R123 distinguish full transport.
    for path, terms in (
        ("rules/scenarios/00-reading-scenarios.md", ("59.63", "59.66")),
        ("rules/95-abstract-logistics-and-air.md", ("32.53", "32.54")),
        ("rulings/R-123.md", ("status: accepted",)),
    ):
        raw = _verified_bundle_bytes(
            bundle, root, path, "reviewed opening motorisation"
        )[0].decode()
        if not all(term in raw for term in terms):
            raise SetupContractError("reviewed transport source differs")
    for side, pool_id, location, names, capacity, cpa in (
        (
            "axis",
            "setup.axis.deployment.9.motorisation-distribution",
            "C4321",
            [
                "unit:it:8th-gaf-s-di-c-arty-regt",
                "unit:it:9th-gaf-s-di-c-arty-regt",
                "unit:it:10th-gaf-s-di-c-arty-regt",
            ],
            0,
            15,
        ),
        (
            "cw",
            "setup.cw.deployment.10.motorisation-distribution",
            "E1829",
            ["unit:cw:1-a-s"],
            6,
            10,
        ),
    ):
        pool = next(
            r
            for r in body["remaining_motorisation_distributions"]["by_side"][side]
            if r["id"] == pool_id
        )
        if (
            pool["location"] != location
            or pool["pool_points"] != 20
            or pool["distribution_points"] != 20
        ):
            raise SetupContractError("reviewed first-line pool differs")
        for uid in names:
            r = next(
                r
                for r in body["opening_toe_refinements"]["by_side"][side]
                if r["unit_id"] == uid
            )
            unit = next(
                r
                for r in body["opening_unit_registry"]["by_side"][side]
                if r["unit_id"] == uid
            )
            if unit["requirement_id"] != r["requirement_id"] or not any(
                q["id"] == unit["requirement_id"] and q.get("value") == location
                for q in pool["prerequisites"]
            ):
                raise SetupContractError("reviewed recipient placement differs")
            if (
                any(v["unit_id"] == uid for v in pool["recipients"])
                or r["scope"] != "counter-strength"
                or (capacity and r["current_toe_points"] != capacity)
            ):
                raise SetupContractError("reviewed recipient strength differs")
            pool["recipients"].append(
                {
                    "unit_id": uid,
                    "minimum_points": 0,
                    "transport_toe_points": capacity,
                    "printed_cpa": cpa,
                }
            )
        pool["recipients"].sort(key=lambda r: r["unit_id"])
    for side in SIDES:
        body["opening_toe_refinements"]["by_side"][side].sort(
            key=lambda r: r["unit_id"]
        )
    gate = body["opening_unit_materialization"]
    gate["schema_version"] = 4
    gate["reviewed_numeric_toe"] = citations
    gate["source_pool_sha256"] = {
        field: content_bundle._sha256(content_bundle._canonical_json(body[field]))
        for field in gate["source_pool_sha256"]
    }
    body.pop("contract_sha256")
    body["contract_sha256"] = content_bundle._sha256(
        content_bundle._canonical_json(body)
    )
    return body


def _classify_conditional_opening_one(reviewed, bundle, root):
    """Preserve printed N/(1) as conditional fallback, not ordinary strength."""
    if reviewed.get("opening_unit_materialization", {}).get("schema_version") != 4:
        return reviewed
    body = copy.deepcopy(reviewed)
    paths = (
        "data/oa/it.json",
        "data/tables/unit-characteristics.json",
        "rules/10-units-and-state.md",
        "rules/80-engineering.md",
        "data/errata/INDEX.md",
    )
    sources = {
        p: _verified_bundle_bytes(bundle, root, p, "conditional opening strength")
        for p in paths
    }
    oa, chart = (_strict_json_bytes(sources[p][0], p) for p in paths[:2])
    units = {
        u["id"]: (u, f"/formations/{fi}/units/{ui}")
        for fi, f in enumerate(oa["formations"])
        for ui, u in enumerate(f["units"])
    }
    chars = {r["id_code"]: r for r in chart["rows"] if r["nation"] == "it"}
    if (
        not any("TOE 'N' = the unit has the full TOE" in n for n in oa["notes"])
        or not any(
            "Replacement Points do not stop it" in n and "has ammo" in n
            for n in chart["notes"]
        )
        or "when the unit is attacked" not in sources[paths[2]][0].decode()
        or "engineers use parenthesised strengths only when not stacked with a friendly combat unit"
        not in sources[paths[3]][0].decode()
        or "E-019" not in sources[paths[4]][0].decode()
    ):
        raise SetupContractError("conditional fallback source authority differs")
    groups = {"headquarters": [], "engineers": []}
    refined = {r["unit_id"] for r in body["opening_toe_refinements"]["by_side"]["axis"]}
    roster = {r["unit_id"]: r for r in body["opening_unit_registry"]["by_side"]["axis"]}
    for r in body["opening_toe"]["by_side"]["axis"]:
        if r["printed_maximum_toe"] != "(1)" or r["printed_toe_mark"] != "N":
            continue
        uid = r["unit_id"]
        unit, pointer = units[uid]
        code = unit["id_code"]
        c = chars[code]
        hq = code in ("b", "f")
        if (
            code not in ("b", "f", "bbb")
            or unit["toe_mark"] != "N"
            or unit["toe"] != []
            or unit["arrives"] != "deployed"
            or r["oa_pointer"] != pointer
            or r["id_code"] != code
            or r["current_toe_points"] is not None
            or r["weapon_system_points"] != []
            or uid in refined
            or roster[uid]["headquarters"] != hq
            or roster[uid]["requirement_id"] != r["requirement_id"]
            or c["max_toe"] != "(1)"
            or c["close_assault_defence"] != "(1)"
            or c["close_assault_offence"] != 0
            or c["unit_type"] != ("Headquarters" if hq else "Engineer Battalion-Eq")
        ):
            raise SetupContractError("conditional fallback source row differs")
        groups["headquarters" if hq else "engineers"].append(uid)
    for group in groups.values():
        group.sort()
    expected = {
        r["unit_id"]
        for r in body["opening_completion"]["by_side"]["axis"]["unresolved_toe"]
    }
    if (
        len(groups["headquarters"]) != 16
        or len(groups["engineers"]) != 7
        or set(groups["headquarters"] + groups["engineers"]) != expected
    ):
        raise SetupContractError("conditional opening strength census differs")
    body["opening_completion"]["by_side"]["axis"]["unresolved_toe"] = []
    gate = body["opening_unit_materialization"]
    gate["schema_version"] = 5
    gate["conditional_normal_one"] = {
        **groups,
        "sources": [{"path": p, "sha256": sources[p][1]["sha256"]} for p in paths],
    }
    body.pop("contract_sha256")
    body["contract_sha256"] = content_bundle._sha256(
        content_bundle._canonical_json(body)
    )
    return body


def _derive_opening_hq_na(bundle, root, body):
    """Source dash is non-applicability, not zero or an unknown TOE."""
    paths = (
        "data/oa/cw.json",
        "data/tables/unit-characteristics.json",
        "rules/10-units-and-state.md",
        "data/scenarios/grazianis-offensive.json",
    )
    docs = [
        _verified_bundle_bytes(bundle, root, p, "opening HQ own component")[0]
        for p in paths
    ]
    oa, chart = [_strict_json_bytes(raw, p) for raw, p in zip(docs[:2], paths[:2])]
    (row,) = [r for r in chart["rows"] if r["nation"] == "cw" and r["id_code"] == "a"]
    if (
        row["max_toe"] is not None
        or row["assign_note"] is not None
        or row["unit_type"] != "Headquarters"
        or not any(
            "dash '-' in the chart means the rating does not apply" in n
            for n in chart["notes"]
        )
        or not all(rule in docs[2].decode("utf-8") for rule in ("3.31", "3.35"))
    ):
        raise SetupContractError("opening HQ non-applicability source differs")
    candidates = sorted(
        u["id"]
        for f in oa["formations"]
        for u in f["units"]
        if u["id_code"] == "a"
        and u["arrives"] == "deployed"
        and u["toe_mark"] == "N"
        and u["toe"] == []
        and not u.get("notes")
    )
    roster = {
        r["unit_id"]
        for r in body["opening_unit_registry"]["by_side"]["cw"]
        if r["headquarters"]
    }
    if len(candidates) != 7 or not set(candidates) <= roster:
        raise SetupContractError("opening HQ non-applicability census differs")
    # The Matruh Garrison has no OA unit table or TOE mark. Its exact
    # sheet note and scenario row independently establish deployed type a.
    selby = next(
        u for f in oa["formations"] for u in f["units"] if u["id"] == MATRUH_GARRISON_ID
    )
    scenario = _strict_json_bytes(docs[3], paths[3])
    deployment = scenario["sides"]["cw"]["deployments"][7]
    if (
        selby["id_code"] != "a"
        or selby["toe"] != []
        or selby["arrives"] is not None
        or selby.get("toe_mark") is not None
        or "no unit table; sheet text: deployed 1/1, ID code a, morale that of attached units"
        not in selby["notes"]
        or deployment["placement"]["hexes"] != ["D3714"]
        or [u["unit"] for u in deployment["units"]] != [MATRUH_GARRISON_ID]
        or MATRUH_GARRISON_ID not in roster
    ):
        raise SetupContractError("Matruh Garrison own TOE evidence differs")
    return sorted(candidates + [MATRUH_GARRISON_ID])


def _derive_opening_fleet(bundle, root):
    """Exact historical port roster; ratings intentionally not projected."""
    from itertools import combinations

    paths = [
        "data/scenarios/grazianis-offensive.json",
        "data/tables/cw-fleet-schedule.json",
        "rules/scenarios/10-the-italians.md",
        "rulings/R-095.md",
        "data/errata/INDEX.md",
    ]
    verified = {
        p: _verified_bundle_bytes(bundle, root, p, "opening fleet") for p in paths
    }
    scenario = _strict_json_bytes(verified[paths[0]][0], paths[0])
    fleet = scenario["sides"]["cw"]["fleet"]
    table = _strict_json_bytes(verified[paths[1]][0], paths[1])
    if (
        fleet["total"] != {"battleship": 1, "cruiser": 3, "destroyer": 7}
        or fleet["first_sail"] != {"game_turn": 2, "opstage": 1}
        or table["default_port"] != "alexandria"
        or table["malta_options"] != {"one-of-cruisers": 1, "two-of-destroyers": 2}
    ):
        raise SetupContractError("opening fleet source differs")
    roster = [
        {"ship": r["ship"], "type": r["type"], "malta_option": r.get("malta_option")}
        for r in table["rows"]
        if r["arrival"] == {"turn": 1, "stage": 1}
    ]
    expected = [
        "valiant",
        "arethusa",
        "dido",
        "euryalus",
        "airedale",
        "bedouin",
        "jervis",
        "lance",
        "ledbury",
        "mohawk",
        "nubian",
    ]
    if [r["ship"] for r in roster] != expected:
        raise SetupContractError("opening fleet roster differs")
    cruisers = sorted(
        r["ship"]
        for r in roster
        if r["malta_option"] == "one-of-cruisers" and r["type"] in ("CL", "CLAA")
    )
    destroyers = sorted(
        r["ship"]
        for r in roster
        if r["malta_option"] == "two-of-destroyers" and r["type"] == "DD"
    )
    if (
        len(cruisers) != 3
        or len(destroyers) != 7
        or roster[0]["type"] != "BB"
        or roster[0]["malta_option"] is not None
    ):
        raise SetupContractError("opening fleet categories differ")
    choices = []
    for cruiser in [None] + cruisers:
        for pair in [()] + list(combinations(destroyers, 2)):
            selected = ([cruiser] if cruiser else []) + list(pair)
            choices.append(
                "valletta-" + "-".join(selected) if selected else "alexandria-all"
            )
    return {
        "schema_version": 1,
        "kind": "source-bound-opening-fleet",
        "id": "setup.cw.opening.fleet-ports",
        "roster": roster,
        "choices": sorted(choices),
        "first_sail": {"game_turn": 2, "opstage": 1},
        "undamaged": True,
        "may_fire_before_first_sail": True,
        "ratings_status": "unverified-secondary-only",
        "sources": [{"path": p, "sha256": verified[p][1]["sha256"]} for p in paths],
    }


def _derive_opening_motorisation(source, bundle, root, body, oa_records):
    """Exact attachments for four lone counters and one mandatory partial priority."""
    paths = [
        "data/scenarios/grazianis-offensive.json",
        "data/oa/cw.json",
        "data/tables/unit-characteristics.json",
        "rules/scenarios/00-reading-scenarios.md",
        "rules/95-abstract-logistics-and-air.md",
        "rulings/R-123.md",
        "rulings/R-096.md",
    ]
    pins = [
        {
            "path": p,
            "sha256": _verified_bundle_bytes(bundle, root, p, "opening motorisation")[
                1
            ]["sha256"],
        }
        for p in paths
    ]
    evidence = {
        r["unit_id"]: r
        for key in ("opening_toe", "opening_toe_refinements")
        for r in body[key]["by_side"]["cw"]
    }
    rows = []
    for index, suffix, cell, code, cpa, current, transport, attached, priority in [
        (1, "1-fr-mtr-marine", "C3926", "v", "10+", 1, 1, 2, False),
        (2, "1-krrc", "C3922", "n", "10+", 6, 6, 6, True),
        (4, "1-rtr", "C3520", "g", 25, 7, 0, 5, False),
        (5, "2-rflbde", "C3320", "n", "10+", 6, 6, 10, True),
        (6, "11-hus", "C3020", "ll", 45, 6, 0, 3, False),
    ]:
        uid = "unit:cw:" + suffix
        source_row = source["sides"]["cw"]["deployments"][index]
        record = oa_records[uid]
        toe = evidence[uid]
        truck_counts = source_row["trucks"]
        points = truck_counts.get("medium", 0) + truck_counts.get("heavy", 0)
        if (
            source_row["placement"] != {"hexes": [cell]}
            or uid not in [u["unit"] for u in source_row["units"]]
            or (index != 2 and len(source_row["units"]) != 1)
            or record["payload"]["id_code"] != code
            or record["characteristics"]["cpa"] != cpa
            or toe["current_toe_points"] != current
            or points != (20 if index == 2 else attached)
            or not 0 <= transport <= attached <= points
        ):
            raise SetupContractError("opening motorisation source differs")
        rows.append(
            {
                "id": f"setup.cw.deployment.{index}.motorisation-confirmation",
                "base_requirement_id": toe["requirement_id"],
                "location": cell,
                "unit_id": uid,
                "truck_counts": truck_counts,
                "pool_points": points,
                "current_toe_points": current,
                "printed_cpa": cpa,
                "historical_battalion_priority": priority,
                "attached_points": attached,
                "transport_points": transport,
                "nontransport_attached_points": attached - transport,
                "pending_points": points - attached,
            }
        )
    return {
        "schema_version": 1,
        "kind": "source-verified-opening-motorisation",
        "by_side": {"axis": [], "cw": rows},
        "sources": pins,
    }


def _derive_motorisation_distributions(source, bundle, root, body, oa_records):
    """Conserved, same-hex allocation subsets, with historic priority minima."""
    paths = [
        "data/scenarios/grazianis-offensive.json",
        "data/oa/it.json",
        "data/oa/cw.json",
        "data/tables/unit-characteristics.json",
        "rules/scenarios/00-reading-scenarios.md",
        "rules/95-abstract-logistics-and-air.md",
        "rulings/R-123.md",
    ]
    verified = {
        p: _verified_bundle_bytes(bundle, root, p, "opening motorisation distributions")
        for p in paths
    }
    pins = [{"path": p, "sha256": verified[p][1]["sha256"]} for p in paths]
    chart = {
        (r["nation"], r["id_code"]): r
        for r in _strict_json_bytes(verified[paths[3]][0], paths[3])["rows"]
    }
    by_side = {"axis": [], "cw": []}
    historic = {
        "axis": {
            "unit:it:i-libyan-mtr-bn",
            "unit:it:iii-libyan-mtr-bn",
            "unit:it:v-libyan-mtr-bn",
        },
        "cw": {"unit:cw:1-krrc", "unit:cw:2-rflbde"},
    }
    for side, nation in [("axis", "it"), ("cw", "cw")]:
        oa = {
            u["id"]: u
            for f in _strict_json_bytes(
                verified[f"data/oa/{nation}.json"][0], f"data/oa/{nation}.json"
            )["formations"]
            for u in f["units"]
        }
        toe = {
            r["unit_id"]: r
            for key in ("opening_toe", "opening_toe_refinements")
            for r in body[key]["by_side"][side]
        }

        def priority(uid, oa=oa, nation=nation):
            rec = oa[uid]
            c = chart.get((nation, rec.get("id_code")), {})
            return c.get("equivalent") == "battalion" and c.get("cpa") in ("8+", "10+")

        if {
            uid
            for uid in oa
            if priority(uid) and (oa[uid]["arrives"] == "deployed" or uid in toe)
        } != historic[side]:
            raise SetupContractError("historical motorisation priority census differs")
        if not historic[side].issubset(toe):
            raise SetupContractError("historical priority unit not placeable")
        if side == "axis":
            scopes = [
                (
                    0,
                    35,
                    [
                        "201st-artillery-regt",
                        "201st-engineer-bn",
                        "201st-bersaglieri-mitrg-coy",
                    ],
                ),
                (
                    1,
                    50,
                    [
                        "63-anti-tank-coy",
                        "45th-artillery-regt",
                        "63-engineer-bn",
                        "63-bersaglieri-mitrg-coy",
                    ],
                ),
                (5, 45, ["62-anti-tank-coy", "44th-artillery-regt", "62-engineer-bn"]),
                (
                    6,
                    35,
                    [
                        "i-libyan-mtr-bn",
                        "iii-libyan-mtr-bn",
                        "v-libyan-mtr-bn",
                        "1st-maletti-artillery-bn",
                        "2nd-maletti-artillery-bn",
                    ],
                ),
                (
                    7,
                    35,
                    ["64th-anti-tank-coy", "203rd-artillery-regt", "64th-engineer-bn"],
                ),
                (8, 35, ["204th-artillery-regt", "204th-engineer-bn"]),
            ]
        else:
            scopes = [(2, 14, ["1-krrc", "3-cldgds", "4-rha", "7-med"])]
        for index, points, names in scopes:
            prefix = f"setup.{side}.deployment.{index}"
            row = source["sides"][side]["deployments"][index]
            cell = row["placement"]["hexes"][0]
            pool_points = row["trucks"].get("medium", 0) + row["trucks"].get("heavy", 0)
            existing = 6 if side == "cw" else 0
            if len(row["placement"]["hexes"]) != 1 or pool_points != existing + points:
                raise SetupContractError("motorisation distribution pool differs")
            if side == "axis":
                roster = next(
                    g
                    for g in body["supplemental_fixed_rosters"]["by_side"][side]
                    if g["id"] == prefix + ".supplemental-roster"
                )
                requirements = [
                    {"id": roster["base_requirement_id"], "value": cell},
                    {"id": roster["id"], "value": cell},
                ]
                eligible = {m["unit_id"] for m in roster["members"]}
            else:
                group = next(
                    g
                    for g in body["fixed_groups"]["by_side"][side]
                    if g["id"] == prefix + ".group.location"
                )
                eligible = set(group["unit_ids"])
                requirements = [
                    {"id": group["id"], "value": cell},
                    {"id": prefix + ".motorisation-confirmation", "value": cell},
                    {
                        "id": "setup.cw.deployment.5.motorisation-confirmation",
                        "value": "C3320",
                    },
                ]
            recipients = []
            for name in names:
                uid = f"unit:{nation}:{name}"
                c = chart[(nation, oa[uid]["id_code"])]
                if (
                    uid not in eligible
                    or oa[uid]["arrives"] != "deployed"
                    or uid not in toe
                    or oa_records[uid]["characteristics"]["cpa"] != c["cpa"]
                ):
                    raise SetupContractError(
                        "distribution recipient is not a confirmed-roster counter"
                    )
                minimum = 0
                transport = 0
                if side == "axis" and priority(uid):
                    minimum = transport = toe[uid]["current_toe_points"]
                    if minimum != 5:
                        raise SetupContractError("historical minimum differs")
                elif side == "cw" and name == "3-cldgds":
                    transport = toe[uid]["current_toe_points"]
                    if transport != 6 or c["cpa"] != 10:
                        raise SetupContractError("foot transport differs")
                elif side == "cw" and name == "1-krrc":
                    if c["cpa"] != "10+" or toe[uid]["current_toe_points"] != 6:
                        raise SetupContractError("historical prior differs")
                elif not (
                    isinstance(c["cpa"], int)
                    and c["cpa"] >= 15
                    and not c["unit_type"].startswith("Infantry")
                ):
                    raise SetupContractError("recipient built-in transport not proven")
                recipients.append(
                    {
                        "unit_id": uid,
                        "minimum_points": minimum,
                        "transport_toe_points": transport,
                        "printed_cpa": c["cpa"],
                    }
                )
            if (
                side == "axis"
                and index == 6
                and {r["unit_id"] for r in recipients if r["minimum_points"]}
                != historic[side]
            ):
                raise SetupContractError("Maletti priority recipients differ")
            by_side[side].append(
                {
                    "id": prefix + ".motorisation-distribution",
                    "location": cell,
                    "pool_points": pool_points,
                    "previously_attached_points": existing,
                    "distribution_points": points,
                    "prerequisites": requirements,
                    "recipients": recipients,
                }
            )
    return {
        "schema_version": 1,
        "kind": "source-verified-opening-motorisation-distributions",
        "by_side": by_side,
        "sources": pins,
    }


def _derive_remaining_motorisation_distributions(
    source, bundle, root, body, oa_records
):
    """Conserved first-line pools for the remaining verified opening rosters."""
    paths = [
        "data/scenarios/grazianis-offensive.json",
        "data/oa/it.json",
        "data/oa/cw.json",
        "data/tables/unit-characteristics.json",
        "rules/scenarios/00-reading-scenarios.md",
        "rules/95-abstract-logistics-and-air.md",
        "rulings/R-123.md",
        "data/map/places.json",
    ]
    verified = {
        p: _verified_bundle_bytes(bundle, root, p, "remaining first-line distribution")
        for p in paths
    }
    pins = [{"path": p, "sha256": verified[p][1]["sha256"]} for p in paths]
    chart = {
        (r["nation"], r["id_code"]): r
        for r in _strict_json_bytes(verified[paths[3]][0], paths[3])["rows"]
    }
    places = {
        p["id"]: p["hex"]
        for p in _strict_json_bytes(verified[paths[-1]][0], paths[-1])["places"]
    }
    by_side = {"axis": [], "cw": []}
    scopes = {
        "axis": [
            (
                2,
                15,
                [
                    "1st-libyan-anti-tank-coy",
                    "1st-libyan-artillery-regt",
                    "viii-libyan-bn",
                    "ix-libyan-bn",
                    "x-libyan-bn",
                    "xi-libyan-bn",
                    "xii-libyan-bn",
                    "xiii-libyan-bn",
                ],
            ),
            (3, 15, ["ixl-tank-bn", "2nd-libyan-artillery-regt"]),
            (4, 10, ["xxil-tank-bn"]),
            (
                9,
                20,
                [
                    "30-gaf-antitank-bn",
                    "lxil-tank-bn",
                    "lxl-tank-bn",
                    "xxl-tank-bn",
                    "xvii-anti-air-group",
                ],
            ),
            (
                10,
                5,
                [
                    "5th-artiglieri-regt",
                    "6th-artiglieri-regt",
                    "7th-artiglieri-regt",
                    "tobruk-light-aa-bn",
                ],
            ),
            (12, 5, ["1st-carabinieri-ccrr-bn", "1st-libyan-parachute-bn"]),
        ],
        "cw": [
            (7, 20, ["1-buffs", "1-dur-lt", "1-essex", "1-hamp", "1-sostff"]),
            (8, 10, ["6-rtr", "7-hus", "8-hus"]),
            (
                9,
                22,
                [
                    "1-6-rajrf",
                    "1-cih",
                    "1-rfslr",
                    "2-cmrn",
                    "25-fld",
                    "3-1-pjb",
                    "4-6-rajrf",
                    "4-7-rajpt",
                ],
            ),
            (10, 20, ["2-leicst", "2-qns"]),
            (11, 20, ["18-nz", "19-nz", "20-nz", "27-nz", "2-nz-cv", "4-nz-fld"]),
        ],
    }
    for side, nation in [("axis", "it"), ("cw", "cw")]:
        oa = {
            u["id"]: u
            for f in _strict_json_bytes(
                verified[f"data/oa/{nation}.json"][0], f"data/oa/{nation}.json"
            )["formations"]
            for u in f["units"]
        }
        evidence = {
            r["unit_id"]: r
            for key in ("opening_toe", "opening_toe_refinements")
            for r in body[key]["by_side"][side]
        }
        old_rows = {
            int(r["id"].split(".")[3])
            for r in body["opening_motorisation_distributions"]["by_side"][side]
        }
        old_rows.update(
            int(r["id"].split(".")[3])
            for r in body["opening_motorisation"]["by_side"][side]
        )
        old_rows.update(
            int(r["requirement_id"].split(".")[3])
            for r in body["first_line_truck_splits"]["allocations"]
            if r["side"] == side
        )
        new_rows = {i for i, _, _ in scopes[side]}
        expected_rows = {
            i
            for i, r in enumerate(source["sides"][side]["deployments"])
            if r.get("trucks", {}).get("medium", 0)
            + r.get("trucks", {}).get("heavy", 0)
            > 0
        }
        if old_rows & new_rows or old_rows | new_rows != expected_rows:
            raise SetupContractError("first-line row coverage differs or double counts")
        for index, points, names in scopes[side]:
            prefix = f"setup.{side}.deployment.{index}"
            row = source["sides"][side]["deployments"][index]
            trucks = row["trucks"]
            if trucks.get("medium", 0) + trucks.get("heavy", 0) != points:
                raise SetupContractError("first-line remaining pool differs")
            if side == "cw" and index == 11:
                group = body["alexandria_opening_placements"]["group"]
                locations = group["locations"]
                location_req = group["id"]
                eligible = {m["unit_id"] for m in group["members"]}
                prerequisites = [{"id": location_req, "values": locations}]
                if row["placement"] != {"hexes": locations}:
                    raise SetupContractError("Alexandria location differs")
            else:
                loc = row["placement"]
                locations = loc.get("hexes") or [places[loc["place"]]]
                if len(locations) != 1:
                    raise SetupContractError("remaining fixed pool location differs")
                cell = locations[0]
                roster = next(
                    (
                        g
                        for g in body["supplemental_fixed_rosters"]["by_side"][side]
                        if g["id"] == prefix + ".supplemental-roster"
                    ),
                    None,
                )
                group = next(
                    (
                        g
                        for g in body["fixed_groups"]["by_side"][side]
                        if g["id"] == prefix + ".group.location"
                    ),
                    None,
                )
                if roster:
                    if roster["location"] != cell:
                        raise SetupContractError("remaining roster location differs")
                    location_req = roster["base_requirement_id"]
                    eligible = set(roster["base_unit_ids"]) | {
                        m["unit_id"] for m in roster["members"]
                    }
                    prerequisites = [
                        {"id": location_req, "value": cell},
                        {"id": roster["id"], "value": cell},
                    ]
                elif group:
                    location_req = group["id"]
                    eligible = set(group["unit_ids"])
                    prerequisites = [{"id": location_req, "value": cell}]
                    if group["location"]["id"] != cell:
                        raise SetupContractError("remaining group differs")
                else:
                    raise SetupContractError("remaining pool has no verified location")
            if side == "axis":
                prerequisites.append(
                    {
                        "id": "setup.axis.deployment.6.motorisation-distribution",
                        "recorded": True,
                    }
                )
            else:
                prerequisites.extend(
                    [
                        {
                            "id": "setup.cw.deployment.2.motorisation-confirmation",
                            "value": "C3922",
                        },
                        {
                            "id": "setup.cw.deployment.5.motorisation-confirmation",
                            "value": "C3320",
                        },
                    ]
                )
            recipients = []
            for name in names:
                uid = f"unit:{nation}:{name}"
                c = chart[(nation, oa[uid]["id_code"])]
                if (
                    uid not in eligible
                    or uid not in evidence
                    or oa[uid]["arrives"] != "deployed"
                    or oa_records[uid]["characteristics"]["cpa"] != c["cpa"]
                ):
                    raise SetupContractError("remaining recipient not source verified")
                transport = 0
                if c["unit_type"].startswith("Infantry") and c["cpa"] in (8, 10):
                    transport = evidence[uid]["current_toe_points"]
                    if not isinstance(transport, int) or transport < 1:
                        raise SetupContractError("foot recipient current TOE unknown")
                elif not (
                    isinstance(c["cpa"], int)
                    and c["cpa"] >= 15
                    and not c["unit_type"].startswith("Infantry")
                ):
                    raise SetupContractError(
                        "remaining recipient transport not verified"
                    )
                recipients.append(
                    {
                        "unit_id": uid,
                        "minimum_points": 0,
                        "transport_toe_points": transport,
                        "printed_cpa": c["cpa"],
                    }
                )
            by_side[side].append(
                {
                    "id": prefix + ".motorisation-distribution",
                    "location": "/".join(locations),
                    "locations": locations,
                    "location_requirement_id": location_req,
                    "pool_points": points,
                    "previously_attached_points": 0,
                    "distribution_points": points,
                    "prerequisites": prerequisites,
                    "recipients": recipients,
                }
            )
    return {
        "schema_version": 1,
        "kind": "source-verified-remaining-motorisation-distributions",
        "by_side": by_side,
        "sources": pins,
    }


def _derive_unattached_motorisation(source, bundle, root, body):
    """Conserved supply motorisation, conservative unconditional settlement subsets."""
    paths = [
        "data/scenarios/grazianis-offensive.json",
        "data/map/hexes.json",
        "data/map/regions.json",
        "data/map/places.json",
        "data/map/sheets.json",
        "rules/scenarios/00-reading-scenarios.md",
        "rules/95-abstract-logistics-and-air.md",
        "rules/scenarios/10-the-italians.md",
    ]
    verified = {
        p: _verified_bundle_bytes(bundle, root, p, "unattached motorisation")
        for p in paths
    }
    pins = [{"path": p, "sha256": verified[p][1]["sha256"]} for p in paths]

    def data(i):
        return _strict_json_bytes(verified[paths[i]][0], paths[i])

    regions = data(2)
    places = {p["id"]: p for p in data(3)["places"]}
    cells = {c["id"]: c for c in data(1)["hexes"]}
    cairo = places["cairo"]["hexes"]
    alexandria = ["E3613", "E3714"]
    if cairo != ["E1730", "E1829", "E1830", "E1930", "E1931"] or any(
        cells[c]["settlement"] != "major-city" for c in cairo + alexandria
    ):
        raise SetupContractError("named supply motorisation geography differs")
    settlements = {}
    for side, sheets, country in [
        ("axis", ["A", "B"], "libya"),
        ("cw", ["D", "E"], "egypt"),
    ]:
        if any(regions["whole_sheets"].get(sheet) != country for sheet in sheets):
            raise SetupContractError("unconditional motorisation country differs")
        settlements[side] = sorted(
            c["id"]
            for c in cells.values()
            if c["sheet"] in sheets
            and c["terrain"] != "sea"
            and c["settlement"] in {"major-city", "oasis"}
            and map_geom.country(c["id"], regions) == country
        )
    # The restricted A/B and D/E subsets are disjoint from every opposite
    # opening location domain: pinned fixed requirements/groups, free pools,
    # Saharan/Cairo/Alexandria player choices.
    for side, other in [("axis", "cw"), ("cw", "axis")]:
        candidates = set(settlements[side])
        fixed = [
            r["location"]["id"] for r in body["side_inputs"][other]["requirements"]
        ] + [r["location"]["id"] for r in body["fixed_groups"]["by_side"][other]]
        free = set(body[f"{other}_free_placements"]["cell_limits"])
        extra = (
            set(body["saharan_opening_placement"]["locations"])
            if other == "axis"
            else set(cairo + alexandria + ["E1430"])
        )
        if candidates.intersection(set(fixed) | free | extra):
            raise SetupContractError(
                "unconditional motorisation location may have opposing opening units"
            )
    specs = {
        "axis": [
            ({"box": "tripoli"}, 180, ["tripoli"]),
            ({"region": "libya"}, 125, settlements["axis"]),
        ],
        "cw": [
            ({"place": "cairo"}, 50, cairo),
            ({"hexes": alexandria}, 20, alexandria),
            ({"sheets": ["A", "B", "C", "D", "E"]}, 45, settlements["cw"]),
        ],
    }
    by_side = {"axis": [], "cw": []}
    exclusions = {}
    for side, rows in specs.items():
        truck_rows = source["sides"][side]["trucks"]
        if len(truck_rows) != len(rows) + 1:
            raise SetupContractError("unattached motorisation source rows differ")
        for i, (placement, points, locations) in enumerate(rows):
            r = truck_rows[i]
            counts = r["trucks"]
            if (
                r["placement"] != placement
                or r["use"] != "any"
                or counts.get("medium", 0) + counts.get("heavy", 0) != points
            ):
                raise SetupContractError("unattached supply motorisation count differs")
            by_side[side].append(
                {
                    "id": f"setup.{side}.trucks.{i}.unattached-motorisation",
                    "source_pointer": f"/sides/{side}/trucks/{i}",
                    "truck_counts": counts,
                    "points": points,
                    "locations": sorted(locations),
                    "max_locations": min(8, len(locations)),
                    "cargo": "not-selected",
                }
            )
        air = truck_rows[-1]
        if (
            air["placement"] != {"air_facility": True}
            or air["use"] != "air-facility"
            or air["trucks"].get("medium", 0) + air["trucks"].get("heavy", 0) != 50
        ):
            raise SetupContractError("excluded air facility motorisation differs")
        exclusions[side] = {
            "source_pointer": f"/sides/{side}/trucks/{len(rows)}",
            "points": 50,
        }
    return {
        "schema_version": 1,
        "kind": "source-verified-unattached-supply-motorisation",
        "by_side": by_side,
        "air_facility_exclusions": exclusions,
        "sources": pins,
    }


def _derive_opening_completion(source, bundle, root, body):
    """Source-bounded completion evidence; not authority to Start."""
    paths = [
        "data/scenarios/grazianis-offensive.json",
        "data/map/places.json",
        "data/map/hexes.json",
        "rules/scenarios/00-reading-scenarios.md",
        "rules/scenarios/10-the-italians.md",
        "rules/80-engineering.md",
        "rules/95-abstract-logistics-and-air.md",
        "rulings/R-098.md",
        "rulings/R-099.md",
        "rulings/R-097.md",
    ]
    verified = {
        p: _verified_bundle_bytes(bundle, root, p, "opening completion") for p in paths
    }
    pins = [{"path": p, "sha256": verified[p][1]["sha256"]} for p in paths]
    places = {
        p["id"]: p
        for p in _strict_json_bytes(verified[paths[1]][0], paths[1])["places"]
    }
    cells = {
        c["id"]: c for c in _strict_json_bytes(verified[paths[2]][0], paths[2])["hexes"]
    }
    by_side = {}
    for side, count in [("axis", 26), ("cw", 16)]:
        rows = source["sides"][side]["deployments"]
        if len(rows) != count:
            raise SetupContractError("opening deployment row census differs")
        original = body["opening_toe"]["by_side"][side]
        evidence = {r["unit_id"]: r for r in original}
        if len(evidence) != len(original):
            raise SetupContractError("duplicate opening counter")
        for r in body["opening_toe_refinements"]["by_side"][side]:
            evidence[r["unit_id"]] = r
        deployment = []
        for i in range(count):
            prefix = f"setup.{side}.deployment.{i}."
            matches = [
                r for r in evidence.values() if r["requirement_id"].startswith(prefix)
            ]
            reqs = sorted({r["requirement_id"] for r in matches})
            if side == "cw" and i == 15:
                marker = body["alexandria_opening_placements"]["marker"]
                if matches or marker["id"] != prefix + "alexandria-marker-location":
                    raise SetupContractError("loose marker source census differs")
                reqs = [marker["id"]]
            if not reqs:
                raise SetupContractError("unmodeled deployment row")
            deployment.append(
                {"row": i, "requirements": reqs, "counter_count": len(matches)}
            )
        unresolved = [
            {"unit_id": uid, "reason": r["unresolved_reason"]}
            for uid, r in sorted(evidence.items())
            if r["current_toe_points"] is None
        ]
        if len(evidence) != (217 if side == "axis" else 68) or len(unresolved) != (
            26 if side == "axis" else 10
        ):
            raise SetupContractError("opening counter/TOE census differs")
        cargo_prereqs = [
            r["requirement_id"]
            for r in body["first_line_truck_splits"]["allocations"]
            if r["side"] == side
        ]
        for key in (
            "opening_motorisation",
            "opening_motorisation_distributions",
            "remaining_motorisation_distributions",
            "unattached_motorisation_pools",
        ):
            cargo_prereqs.extend(r["id"] for r in body[key]["by_side"][side])
        if len(cargo_prereqs) != len(set(cargo_prereqs)):
            raise SetupContractError("overlapping cargo prerequisites")
        repair_rows = source["sides"][side]["repair"]
        if side == "axis":
            expected = [
                {"placement": {"box": "tripoli"}, "kind": "major"},
                {"placement": {"place": "tobruk"}, "kind": "temporary"},
                {"placement": {"place": "benghazi"}, "kind": "temporary"},
            ]
            facilities = [
                {"location": "tripoli", "location_kind": "box", "kind": "major"},
                {
                    "location": places["tobruk"]["hex"],
                    "location_kind": "hex",
                    "kind": "temporary",
                },
                {
                    "location": places["benghazi"]["hex"],
                    "location_kind": "hex",
                    "kind": "temporary",
                },
            ]
        else:
            expected = [
                {"placement": {"hexes": ["E3613", "E3714"]}, "kind": "major"},
                {"placement": {"place": "mersa-matruh"}, "kind": "temporary"},
            ]
            # R-098 explicitly includes every Cairo and Alexandria major city hex.
            cities = places["cairo"]["hexes"] + ["E3613", "E3714"]
            if len(cities) != 7 or any(
                cells[c]["settlement"] != "major-city" for c in cities
            ):
                raise SetupContractError("repair city geography differs")
            facilities = [
                {"location": c, "location_kind": "hex", "kind": "major"} for c in cities
            ] + [
                {
                    "location": places["mersa-matruh"]["hex"],
                    "location_kind": "hex",
                    "kind": "temporary",
                }
            ]
        if repair_rows != expected:
            raise SetupContractError("repair source rows differ")
        if any(
            f["location_kind"] == "hex"
            and (f["location"] not in cells or cells[f["location"]]["terrain"] == "sea")
            for f in facilities
        ):
            raise SetupContractError("invalid repair facility cells")
        blockers = [
            "authoritative-unit-and-active-organisation-state",
            "first-turn-source-session-transition",
        ]
        if unresolved:
            blockers.append("unverified-opening-toe")
        if side == "axis":
            blockers.append("initial-september-convoy-plan-60.37-r097")
        by_side[side] = {
            "deployment_rows": deployment,
            "counter_count": len(evidence),
            "unresolved_toe": unresolved,
            "cargo": {
                "id": f"setup.{side}.opening.no-extra-cargo",
                "prerequisites": sorted(cargo_prereqs),
                "value": "no-extra-cargo",
            },
            "repair": {
                "id": f"setup.{side}.opening.repair-facilities",
                "value": "confirm-source-facilities",
                "facilities": facilities,
            },
            "source_blockers": blockers,
        }
    return {
        "schema_version": 1,
        "kind": "source-bound-opening-completion-evidence",
        "by_side": by_side,
        "sources": pins,
    }


def _derive_opening_unit_registry(bundle, root, body, oa_records):
    """Exact source-bound identities, locations through saved placement, nominal vs explicit active relation."""
    paths = [
        "data/scenarios/grazianis-offensive.json",
        "data/oa/it.json",
        "data/oa/cw.json",
        "data/tables/unit-characteristics.json",
        "data/map/hexes.json",
        "data/map/regions.json",
        "rules/70-organisation.md",
        "rules/10-units-and-state.md",
    ]
    verified = {
        p: _verified_bundle_bytes(bundle, root, p, "opening unit registry")
        for p in paths
    }
    pins = [{"path": p, "sha256": verified[p][1]["sha256"]} for p in paths]
    by_side = {}
    for side, nation, count in [("axis", "it", 217), ("cw", "cw", 68)]:
        path = f"data/oa/{nation}.json"
        oa = {
            u["id"]: (u, f"/formations/{fi}/units/{ui}")
            for fi, f in enumerate(
                _strict_json_bytes(verified[path][0], path)["formations"]
            )
            for ui, u in enumerate(f["units"])
        }
        fixed = {}
        explicit = {}
        for r in body["side_inputs"][side]["requirements"]:
            fixed[r["id"]] = r["location"]["kind"]
        for g in body["fixed_groups"]["by_side"][side]:
            fixed[g["id"]] = g["location"]["kind"]
            for a in g.get("attachments", []):
                if (
                    a["unit_id"] not in g["unit_ids"]
                    or a["attached_to"] not in g["unit_ids"]
                    or a["unit_id"] in explicit
                ):
                    raise SetupContractError("invalid explicit opening attachment")
                explicit[a["unit_id"]] = (
                    a["assigned_parent"],
                    {
                        "parent": a["attached_to"],
                        "relation": "attached",
                        "source_pointer": a["scenario_source_pointer"],
                    },
                )
            for a in g.get("opening_relationships", []):
                if (
                    a["unit_id"] not in g["unit_ids"]
                    or a["active_parent"] not in g["unit_ids"]
                    or a["unit_id"] in explicit
                ):
                    raise SetupContractError("invalid explicit opening relation")
                explicit[a["unit_id"]] = (
                    a["oa_assigned_parent"],
                    {
                        "parent": a["active_parent"],
                        "relation": a["scenario_relation"],
                        "source_pointer": a["scenario_source_pointer"],
                    },
                )
        rows = []
        for r in body["opening_toe"]["by_side"][side]:
            uid = r["unit_id"]
            unit, pointer = oa[uid]
            record = oa_records[uid]
            if (
                record["payload"] != unit
                or pointer != r["oa_pointer"]
                or record["nation"] != nation
            ):
                raise SetupContractError(
                    "authoritative opening identity source differs"
                )
            parent = unit["parent"]
            if parent is not None and parent not in oa:
                raise SetupContractError("nominal OA parent unknown")
            active = None
            if uid in explicit:
                nominal, active = explicit[uid]
                if nominal != parent:
                    raise SetupContractError("explicit relation nominal parent differs")
            kind = fixed.get(r["requirement_id"], "fixed-hex")
            if kind not in {"fixed-hex", "holding-box"}:
                raise SetupContractError("unknown opening location kind")
            headquarters = (record.get("characteristics") or {}).get(
                "equivalent"
            ) == "hq"
            rows.append(
                {
                    "unit_id": uid,
                    "requirement_id": r["requirement_id"],
                    "nation": nation,
                    "location_kind": "holding-box" if kind == "holding-box" else "hex",
                    "headquarters": headquarters,
                    "nominal_parent": parent,
                    "explicit_active_relation": active,
                }
            )
        if (
            len(rows) != count
            or len({r["unit_id"] for r in rows}) != count
            or len(explicit) != 5
        ):
            raise SetupContractError("opening registry census differs")
        by_side[side] = rows
    return {
        "schema_version": 1,
        "kind": "source-bound-opening-unit-registry",
        "by_side": by_side,
        "sources": pins,
    }


def _derive_opening_organisation(source, bundle, root, body):
    """Source-default paper and physical organisation, no voluntary growth."""
    paths = [
        "data/scenarios/grazianis-offensive.json",
        "data/oa/it.json",
        "data/oa/cw.json",
        "rules/70-organisation.md",
        "rules/scenarios/00-reading-scenarios.md",
        "rules/scenarios/10-the-italians.md",
        "rules/40-movement.md",
        "rules/10-units-and-state.md",
    ]
    verified = {
        p: _verified_bundle_bytes(bundle, root, p, "opening organisation")
        for p in paths
    }
    pins = [{"path": p, "sha256": verified[p][1]["sha256"]} for p in paths]
    by_side = {}
    for side, nation in [("axis", "it"), ("cw", "cw")]:
        path = f"data/oa/{nation}.json"
        oa = {
            u["id"]: u
            for f in _strict_json_bytes(verified[path][0], path)["formations"]
            for u in f["units"]
        }
        roster = body["opening_unit_registry"]["by_side"][side]
        ids = {r["unit_id"] for r in roster}
        alone = set()
        detached = set()
        less = set()
        training = set()
        assigned = {}
        for i, row in enumerate(source["sides"][side]["deployments"]):
            for entry in row["units"]:
                if set(entry) - {
                    "unit",
                    "formation",
                    "notes",
                    "attached",
                    "assigned",
                    "detached",
                    "less",
                    "alone",
                    "status",
                }:
                    raise SetupContractError(
                        "unsupported opening organisation override"
                    )
                uid = entry.get("unit")
                if entry.get("alone") is True:
                    alone.add(uid)
                detached.update(entry.get("detached", []))
                less.update(entry.get("less", []))
                for child in entry.get("assigned", []):
                    if child in assigned:
                        raise SetupContractError("duplicate scenario assignment")
                    assigned[child] = uid
                if entry.get("status") == "in-training":
                    if side != "cw" or i != 12 or uid != "unit:cw:6-aus-hq":
                        raise SetupContractError("unexpected training status")
                    training.update(
                        r["unit_id"]
                        for r in roster
                        if r["requirement_id"] == "setup.cw.deployment.12.city-location"
                    )
                elif "status" in entry:
                    raise SetupContractError("unknown opening status")
        if less & ids:
            raise SetupContractError("excluded less unit in opening roster")
        if any(oa[uid]["arrives"] == "deployed" for uid in detached - ids):
            raise SetupContractError("deployed detached unit missing")
        if (
            alone
            != (
                {"unit:it:libyan-tank-command-hq"}
                if side == "axis"
                else {"unit:cw:2-nz-hq"}
            )
            or assigned
            != (
                {}
                if side == "axis"
                else {
                    "unit:cw:1-buffs": "unit:cw:selby-force-the-matruh-garrison",
                    "unit:cw:1-hamp": "unit:cw:selby-force-the-matruh-garrison",
                }
            )
            or len(training) != (0 if side == "axis" else 10)
        ):
            raise SetupContractError("opening override census differs")
        rows = []
        for r in roster:
            uid = r["unit_id"]
            u = oa[uid]
            if u["parent"] != r["nominal_parent"]:
                raise SetupContractError("opening OA paper parent differs")
            uncertain = any(
                "uncertain" in n.lower()
                and ("parent" in n.lower() or "assign" in n.lower())
                for n in u.get("notes", [])
            )
            if uncertain and uid != "unit:cw:11-hus":
                raise SetupContractError("unexpected paper assignment uncertainty")
            parent = assigned.get(uid, u["parent"])
            if u.get("echelon") == "division" and parent is not None:
                raise SetupContractError("division not independent")
            explicit = r["explicit_active_relation"]
            if uid in assigned and (
                explicit is None
                or explicit["relation"] != "assigned"
                or explicit["parent"] != parent
            ):
                raise SetupContractError("source assignment override differs")
            rows.append(
                {
                    "unit_id": uid,
                    "assigned_to": None if uncertain else parent,
                    "paper_unresolved": uncertain,
                    "source_detached": uid in detached,
                    "alone_parent": parent in alone,
                    "formation_in_training": uid in training,
                    "explicit_attachment": explicit["parent"]
                    if explicit is not None and explicit["relation"] == "attached"
                    else None,
                }
            )
        prereqs = sorted({r["requirement_id"] for r in roster})
        by_side[side] = {
            "id": f"setup.{side}.opening.organisation",
            "value": "confirm-source-organisation",
            "prerequisites": prereqs,
            "rows": rows,
        }
    return {
        "schema_version": 1,
        "kind": "source-bound-opening-organisation",
        "by_side": by_side,
        "sources": pins,
    }


def _derive_opening_logistics(source, bundle, root, body):
    """Source-bound fixed partial stock and conservation ceilings for the typed ledger."""
    paths = [
        "data/scenarios/grazianis-offensive.json",
        "data/map/places.json",
        "data/oa/cw.json",
        "data/tables/unit-characteristics.json",
        "data/tables/weapon-systems.json",
        "rules/95-abstract-logistics-and-air.md",
        "rules/scenarios/00-reading-scenarios.md",
        "rulings/R-123.md",
    ]
    verified = {
        p: _verified_bundle_bytes(bundle, root, p, "opening logistics") for p in paths
    }
    places = {
        p["id"]: p
        for p in _strict_json_bytes(verified[paths[1]][0], paths[1])["places"]
    }
    row = source["abstractions"]["air_and_logistics"]["replaces"]["axis"]["supply"][3]
    if (
        row
        != {
            "placement": {"place": "derna"},
            "kind": "supply-unit",
            "count": 1,
            "fuel": 10,
            "notes": ["Ammo printed as a dash."],
        }
        or places["derna"]["hex"] != "B5925"
    ):
        raise SetupContractError("opening partial supply source differs")

    def read(path):
        return _strict_json_bytes(verified[path][0], path)

    oa = {u["id"]: u for f in read("data/oa/cw.json")["formations"] for u in f["units"]}
    chars = {
        r["id_code"]: r
        for r in read("data/tables/unit-characteristics.json")["rows"]
        if r["nation"] == "cw"
    }
    weapons = read("data/tables/weapon-systems.json")
    weapon_rows = {r["id"]: r for r in weapons["rows"]}
    split_recipients = {
        r["unit_id"]: r
        for split in body["first_line_truck_splits"]["allocations"]
        for r in split["recipients"]
    }
    transport = {}
    for uid, code, cpa, toe, weapon_id in [
        ("unit:cw:2-sctgds", "p", 10, 6, None),
        ("unit:cw:1-rnf", "u", 8, 3, None),
        ("unit:cw:31-fld", "x", 20, 6, "weapon:cw:18-pounder-gun"),
        ("unit:cw:3-rha", "aa", 15, 6, "weapon:cw:2-pounder"),
    ]:
        unit = oa[uid]
        char = chars[code]
        if (
            unit["id_code"] != code
            or unit["arrives"] != "deployed"
            or char["cpa"] != cpa
            or split_recipients[uid]["current_toe_points"] != toe
        ):
            raise SetupContractError("legacy split recipient evidence differs")
        if weapon_id is None:
            if (
                unit["toe"]
                or unit["toe_mark"] != "N"
                or char["max_toe"] != toe
                or char["unit_type"] != "Infantry Bn-Eq"
            ):
                raise SetupContractError("legacy foot transport strength differs")
            transport[uid] = toe
        else:
            if len(unit["toe"]) != 1:
                raise SetupContractError("legacy artillery weapon count differs")
            entry = unit["toe"][0]
            if (
                entry["points"] != toe
                or weapons["oa_names"]["cw"].get(entry["weapon"]) != weapon_id
                or weapon_rows[weapon_id]["cpa"] != 15
            ):
                raise SetupContractError(
                    "legacy artillery built-in transport evidence differs"
                )
            transport[uid] = 0
    if set(transport) != set(split_recipients):
        raise SetupContractError("unresolved legacy split recipient")
    sides = {}
    for side, first, unattached in [("axis", 305, 305), ("cw", 147, 115)]:
        actual_first = sum(
            r["motorisation_points"]
            for r in body["first_line_truck_splits"]["allocations"]
            if r["side"] == side
        )
        actual_first += sum(
            r["attached_points"] for r in body["opening_motorisation"]["by_side"][side]
        )
        actual_first += sum(
            r["distribution_points"]
            for key in (
                "opening_motorisation_distributions",
                "remaining_motorisation_distributions",
            )
            for r in body[key]["by_side"][side]
        )
        if (
            actual_first != first
            or sum(
                r["points"]
                for r in body["unattached_motorisation_pools"]["by_side"][side]
            )
            != unattached
        ):
            raise SetupContractError("opening logistics conservation differs")
        sides[side] = {
            "first_line_points": first,
            "legacy_transport_toe_points": transport if side == "cw" else {},
            "unattached_points": unattached,
            "partial_supply": [
                {
                    "inventory_id": "opening:axis:derna:partial:1",
                    "location": "B5925",
                    "fuel_points": 10,
                    "ammo_points": None,
                    "source_pointer": "/abstractions/air_and_logistics/replaces/axis/supply/3",
                }
            ]
            if side == "axis"
            else [],
        }
    return {
        "schema_version": 1,
        "kind": "source-bound-opening-logistics",
        "by_side": sides,
        "sources": [{"path": p, "sha256": verified[p][1]["sha256"]} for p in paths],
    }


def _derive_opening_capabilities(bundle, root, body):
    """Verify exact printed CPA and conservative independent allowance basis."""
    paths = [
        "data/oa/it.json",
        "data/oa/cw.json",
        "data/tables/unit-characteristics.json",
        "data/tables/weapon-systems.json",
        "rules/30-capability-points.md",
        "rules/10-units-and-state.md",
        "rules/95-abstract-logistics-and-air.md",
        "rulings/R-123.md",
        "rules/40-movement.md",
    ]
    files = {p: _verified_bundle_bytes(bundle, root, p, "opening CPA") for p in paths}

    def read(p):
        return _strict_json_bytes(files[p][0], p)

    units = {
        u["id"]: u for p in paths[:2] for f in read(p)["formations"] for u in f["units"]
    }
    chars = {(r["nation"], r["id_code"]): r for r in read(paths[2])["rows"]}
    weapons = {r["id"]: r for r in read(paths[3])["rows"]}
    by_side = {}
    for side in ("axis", "cw"):
        refined = {
            r["unit_id"]: r for r in body["opening_toe_refinements"]["by_side"][side]
        }
        rows = []
        for r in body["opening_toe"]["by_side"][side]:
            uid = r["unit_id"]
            unit = units[uid]
            if unit["id_code"] != r["id_code"]:
                raise SetupContractError("opening capability OA identity differs")
            char = chars[(uid.split(":")[1], r["id_code"])]
            printed = char["cpa"]
            raw = str(printed)
            if not re.fullmatch(r"[0-9]+[+*]?", raw):
                raise SetupContractError("unverified CPA mark")
            base = int(raw.rstrip("+*"))
            e = refined.get(uid, r)
            wp = [weapons[w["weapon_id"]]["cpa"] for w in e["weapon_system_points"]]
            # Asterisk explicitly fixes the counter's own printed CPA; zero
            # coastal-defence counters cannot move. Otherwise differing weapon
            # and chart allowance is not silently reconciled by assuming a min.
            known = raw.endswith("*") or base == 0 or all(cpa == base for cpa in wp)
            transport = (
                1 if base in (8, 10) and char["unit_type"].startswith("Infantry") else 0
            )
            rows.append(
                {
                    "unit_id": uid,
                    "printed_cpa": printed,
                    "base_cpa": base if known else None,
                    "transport_kind": transport,
                    "weapon_cpa_disagrees": not known,
                }
            )
        by_side[side] = rows
    return {
        "schema_version": 1,
        "kind": "source-bound-opening-capabilities",
        "by_side": by_side,
        "sources": [{"path": p, "sha256": files[p][1]["sha256"]} for p in paths],
    }


def _legacy_hotseat_before_opening_hq_na(current):
    gate = current.get("opening_unit_materialization", {})
    if gate.get("schema_version") != 2:
        return current
    old = copy.deepcopy(current)
    old["opening_unit_materialization"].pop("headquarters_own_component_not_applicable")
    old["opening_unit_materialization"]["schema_version"] = 1
    old.pop("contract_sha256")
    old["contract_sha256"] = content_bundle._sha256(content_bundle._canonical_json(old))
    return old


def _legacy_hotseat_before_opening_unit_materialization(current):
    if "opening_unit_materialization" not in current:
        return current
    old = copy.deepcopy(current)
    old.pop("opening_unit_materialization")
    old.pop("contract_sha256")
    old["contract_sha256"] = content_bundle._sha256(content_bundle._canonical_json(old))
    return old


def _legacy_hotseat_before_opening_fleet(current):
    current = _legacy_hotseat_before_opening_unit_materialization(current)
    if "opening_fleet" not in current:
        return current
    old = copy.deepcopy(current)
    old.pop("opening_fleet")
    old.pop("contract_sha256")
    old["contract_sha256"] = content_bundle._sha256(content_bundle._canonical_json(old))
    return old


def _legacy_hotseat_before_opening_capabilities(current):
    current = _legacy_hotseat_before_opening_fleet(current)
    if "opening_capabilities" not in current:
        return current
    old = copy.deepcopy(current)
    old.pop("opening_capabilities")
    old.pop("contract_sha256")
    old["contract_sha256"] = content_bundle._sha256(content_bundle._canonical_json(old))
    return old


def _legacy_hotseat_before_opening_logistics(current):
    current = _legacy_hotseat_before_opening_capabilities(current)
    if "opening_logistics" not in current:
        return current
    old = copy.deepcopy(current)
    old.pop("opening_logistics")
    old.pop("contract_sha256")
    old["contract_sha256"] = content_bundle._sha256(content_bundle._canonical_json(old))
    return old


def _legacy_hotseat_before_opening_organisation(current):
    current = _legacy_hotseat_before_opening_logistics(current)
    if "opening_organisation" not in current:
        return current
    old = copy.deepcopy(current)
    old.pop("opening_organisation")
    old.pop("contract_sha256")
    old["contract_sha256"] = content_bundle._sha256(content_bundle._canonical_json(old))
    return old


def _legacy_hotseat_before_opening_unit_registry(current):
    current = _legacy_hotseat_before_opening_organisation(current)
    if "opening_unit_registry" not in current:
        return current
    old = copy.deepcopy(current)
    old.pop("opening_unit_registry")
    old.pop("contract_sha256")
    old["contract_sha256"] = content_bundle._sha256(content_bundle._canonical_json(old))
    return old


def _legacy_hotseat_before_opening_completion(current):
    current = _legacy_hotseat_before_opening_unit_registry(current)
    if "opening_completion" not in current:
        return current
    old = copy.deepcopy(current)
    old.pop("opening_completion")
    old.pop("contract_sha256")
    old["contract_sha256"] = content_bundle._sha256(content_bundle._canonical_json(old))
    return old


def _legacy_hotseat_before_unattached_motorisation(current):
    current = _legacy_hotseat_before_opening_completion(current)
    if "unattached_motorisation_pools" not in current:
        return current
    old = copy.deepcopy(current)
    old.pop("unattached_motorisation_pools")
    old.pop("contract_sha256")
    old["contract_sha256"] = content_bundle._sha256(content_bundle._canonical_json(old))
    return old


def _legacy_hotseat_before_remaining_distributions(current):
    current = _legacy_hotseat_before_unattached_motorisation(current)
    if "remaining_motorisation_distributions" not in current:
        return current
    old = copy.deepcopy(current)
    old.pop("remaining_motorisation_distributions")
    old.pop("contract_sha256")
    old["contract_sha256"] = content_bundle._sha256(content_bundle._canonical_json(old))
    return old


def _legacy_hotseat_before_motorisation_distributions(current):
    current = _legacy_hotseat_before_remaining_distributions(current)
    if "opening_motorisation_distributions" not in current:
        return current
    old = copy.deepcopy(current)
    old.pop("opening_motorisation_distributions")
    old.pop("contract_sha256")
    old["contract_sha256"] = content_bundle._sha256(content_bundle._canonical_json(old))
    return old


def _legacy_hotseat_before_motorisation(current):
    current = _legacy_hotseat_before_motorisation_distributions(current)
    if "opening_motorisation" not in current:
        return current
    old = copy.deepcopy(current)
    old.pop("opening_motorisation")
    old.pop("contract_sha256")
    old["contract_sha256"] = content_bundle._sha256(content_bundle._canonical_json(old))
    return old


def _legacy_hotseat_before_toe_refinements(current):
    current = _legacy_hotseat_before_motorisation(current)
    if "opening_toe_refinements" not in current:
        return current
    old = copy.deepcopy(current)
    old.pop("opening_toe_refinements")
    old.pop("contract_sha256")
    old["contract_sha256"] = content_bundle._sha256(content_bundle._canonical_json(old))
    return old


def _legacy_hotseat_before_opening_toe(current):
    current = _legacy_hotseat_before_toe_refinements(current)
    if "opening_toe" not in current:
        return current
    old = copy.deepcopy(current)
    old.pop("opening_toe")
    old.pop("contract_sha256")
    old["contract_sha256"] = content_bundle._sha256(content_bundle._canonical_json(old))
    return old


def _legacy_hotseat_before_supplemental_rosters(current):
    current = _legacy_hotseat_before_opening_toe(current)
    if "supplemental_fixed_rosters" not in current:
        return current
    old = copy.deepcopy(current)
    old.pop("supplemental_fixed_rosters")
    old.pop("contract_sha256")
    old["contract_sha256"] = content_bundle._sha256(content_bundle._canonical_json(old))
    return old


def _legacy_hotseat_before_alexandria(current):
    current = _legacy_hotseat_before_supplemental_rosters(current)
    if "alexandria_opening_placements" not in current:
        return current
    old = copy.deepcopy(current)
    old.pop("alexandria_opening_placements")
    old.pop("contract_sha256")
    old["contract_sha256"] = content_bundle._sha256(content_bundle._canonical_json(old))
    return old


def _legacy_hotseat_before_cairo(current):
    current = _legacy_hotseat_before_alexandria(current)
    if "cairo_opening_placements" not in current:
        return current
    old = copy.deepcopy(current)
    old.pop("cairo_opening_placements")
    old.pop("contract_sha256")
    old["contract_sha256"] = content_bundle._sha256(content_bundle._canonical_json(old))
    return old


def _legacy_hotseat_before_saharan(current):
    current = _legacy_hotseat_before_cairo(current)
    if "saharan_opening_placement" not in current:
        return current
    old = copy.deepcopy(current)
    old.pop("saharan_opening_placement")
    old.pop("contract_sha256")
    old["contract_sha256"] = content_bundle._sha256(content_bundle._canonical_json(old))
    return old


def _legacy_hotseat_before_cw_free(current):
    current = _legacy_hotseat_before_saharan(current)
    if "cw_free_placements" not in current:
        return current
    old = copy.deepcopy(current)
    old.pop("cw_free_placements")
    old.pop("contract_sha256")
    old["contract_sha256"] = content_bundle._sha256(content_bundle._canonical_json(old))
    return old


def _legacy_hotseat_before_free(current):
    current = _legacy_hotseat_before_cw_free(current)
    if "axis_free_placements" not in current:
        return current
    old = copy.deepcopy(current)
    old.pop("axis_free_placements")
    old.pop("contract_sha256")
    old["contract_sha256"] = content_bundle._sha256(content_bundle._canonical_json(old))
    return old


def verify_hotseat_contract(
    contract: Any,
    selection: HotseatSelection,
    **source_inputs: Any,
) -> str:
    """Recompute both sides, groups, bundle pins, and digest from source."""
    expected = _derive_hotseat_contract(selection, **source_inputs)
    effective = _effective_land_only_opening(
        expected, source_inputs["bundle_manifest"], source_inputs.get("root", ROOT)
    )
    reviewed = _refine_reviewed_opening_strength(
        effective, source_inputs["bundle_manifest"], source_inputs.get("root", ROOT)
    )
    conditional = _classify_conditional_opening_one(
        reviewed, source_inputs["bundle_manifest"], source_inputs.get("root", ROOT)
    )
    if contract == conditional:
        return conditional["contract_sha256"]
    if contract == reviewed:
        return reviewed["contract_sha256"]
    if contract == effective:
        return effective["contract_sha256"]
    if contract == expected:
        return expected["contract_sha256"]
    before_hq_na = _legacy_hotseat_before_opening_hq_na(expected)
    if contract == before_hq_na:
        return before_hq_na["contract_sha256"]
    before_materialization = _legacy_hotseat_before_opening_unit_materialization(
        expected
    )
    if contract == before_materialization:
        return before_materialization["contract_sha256"]
    before_fleet = _legacy_hotseat_before_opening_fleet(expected)
    if contract == before_fleet:
        return before_fleet["contract_sha256"]
    before_capabilities = _legacy_hotseat_before_opening_capabilities(expected)
    if contract == before_capabilities:
        return before_capabilities["contract_sha256"]
    before_logistics = _legacy_hotseat_before_opening_logistics(expected)
    if contract == before_logistics:
        return before_logistics["contract_sha256"]
    before_organisation = _legacy_hotseat_before_opening_organisation(expected)
    if contract == before_organisation:
        return before_organisation["contract_sha256"]
    before_registry = _legacy_hotseat_before_opening_unit_registry(expected)
    if contract == before_registry:
        return before_registry["contract_sha256"]
    before_completion = _legacy_hotseat_before_opening_completion(expected)
    if contract == before_completion:
        return before_completion["contract_sha256"]
    before_unattached = _legacy_hotseat_before_unattached_motorisation(expected)
    if contract == before_unattached:
        return before_unattached["contract_sha256"]
    before_remaining = _legacy_hotseat_before_remaining_distributions(expected)
    if contract == before_remaining:
        return before_remaining["contract_sha256"]
    before_distributions = _legacy_hotseat_before_motorisation_distributions(expected)
    if contract == before_distributions:
        return before_distributions["contract_sha256"]
    before_motorisation = _legacy_hotseat_before_motorisation(expected)
    if contract == before_motorisation:
        return before_motorisation["contract_sha256"]
    before_refinements = _legacy_hotseat_before_toe_refinements(expected)
    if contract == before_refinements:
        return before_refinements["contract_sha256"]
    before_toe = _legacy_hotseat_before_opening_toe(before_refinements)
    if contract == before_toe:
        return before_toe["contract_sha256"]
    before_rosters = _legacy_hotseat_before_supplemental_rosters(before_toe)
    if contract == before_rosters:
        return before_rosters["contract_sha256"]
    before_alexandria = _legacy_hotseat_before_alexandria(before_rosters)
    if contract == before_alexandria:
        return before_alexandria["contract_sha256"]
    before_cairo = _legacy_hotseat_before_cairo(before_alexandria)
    if contract == before_cairo:
        return before_cairo["contract_sha256"]
    before_saharan = _legacy_hotseat_before_saharan(before_cairo)
    if contract == before_saharan:
        return before_saharan["contract_sha256"]
    before_cw = _legacy_hotseat_before_cw_free(before_saharan)
    if contract == before_cw:
        return before_cw["contract_sha256"]
    before_free = _legacy_hotseat_before_free(before_cw)
    if contract == before_free:
        return before_free["contract_sha256"]
    before_el_grein = _legacy_hotseat_before_el_grein(before_free)
    if contract == before_el_grein:
        return before_el_grein["contract_sha256"]
    before_named = _legacy_hotseat_before_named_hq(before_el_grein)
    if contract == before_named:
        return before_named["contract_sha256"]
    before_hq = _legacy_hotseat_before_retained_hq(before_named)
    if contract == before_hq:
        return before_hq["contract_sha256"]
    before_garrisons = _legacy_hotseat_before_fixed_garrisons(before_hq)
    if contract == before_garrisons:
        return before_garrisons["contract_sha256"]
    prior = _legacy_hotseat_before_tripoli_group(before_garrisons)
    if contract == prior:
        return prior["contract_sha256"]
    legacy_before_tripolitania = _legacy_hotseat_v10_before_tripolitania_box(prior)
    if contract == legacy_before_tripolitania:
        return legacy_before_tripolitania["contract_sha256"]
    legacy_before_matruh_garrison = _legacy_hotseat_v10_before_matruh_garrison(
        legacy_before_tripolitania
    )
    if contract == legacy_before_matruh_garrison:
        return legacy_before_matruh_garrison["contract_sha256"]
    legacy_before_new_attachments = (
        _legacy_hotseat_v10_without_new_direct_opening_attachments(
            legacy_before_tripolitania
        )
    )
    if contract == legacy_before_new_attachments:
        return legacy_before_new_attachments["contract_sha256"]
    legacy_before_axis_dummy = _legacy_hotseat_v10_without_axis_dummy_groups(
        legacy_before_tripolitania
    )
    if contract == legacy_before_axis_dummy:
        return legacy_before_axis_dummy["contract_sha256"]
    legacy_before_axis_dump2 = _legacy_hotseat_v10_without_axis_dump2_group(
        legacy_before_tripolitania
    )
    if contract == legacy_before_axis_dump2:
        return legacy_before_axis_dump2["contract_sha256"]
    legacy_before_axis_dump1 = _legacy_hotseat_v10_without_axis_dump_groups(
        legacy_before_tripolitania
    )
    if contract == legacy_before_axis_dump1:
        return legacy_before_axis_dump1["contract_sha256"]
    legacy_without_rail = _legacy_hotseat_v10_without_opening_rail_terminal(
        legacy_before_axis_dump1
    )
    if contract == legacy_without_rail:
        return legacy_without_rail["contract_sha256"]
    legacy_base = _legacy_hotseat_v10_without_dummy_supply_groups(legacy_without_rail)
    if contract == legacy_base:
        return legacy_base["contract_sha256"]
    legacy_before_alexandria = (
        _legacy_hotseat_v10_before_alexandria_supply_group_contract(legacy_base)
    )
    if contract == legacy_before_alexandria:
        return legacy_before_alexandria["contract_sha256"]
    legacy_before_alexandria_named = _legacy_hotseat_v10_named_supply_contract(
        legacy_before_alexandria
    )
    if contract == legacy_before_alexandria_named:
        return legacy_before_alexandria_named["contract_sha256"]
    legacy_before_alexandria_tripoli = _legacy_hotseat_v10_tripoli_supply_contract(
        legacy_before_alexandria
    )
    if contract == legacy_before_alexandria_tripoli:
        return legacy_before_alexandria_tripoli["contract_sha256"]
    legacy_before_alexandria_player_supply = _legacy_hotseat_v10_player_supply_contract(
        legacy_before_alexandria
    )
    if contract == legacy_before_alexandria_player_supply:
        return legacy_before_alexandria_player_supply["contract_sha256"]
    legacy_v10_player_groups = _legacy_hotseat_v10_player_supply_groups_contract(
        legacy_base
    )
    if contract == legacy_v10_player_groups:
        return legacy_v10_player_groups["contract_sha256"]
    legacy_v10_named_player_groups = _legacy_hotseat_v10_named_supply_contract(
        legacy_v10_player_groups
    )
    if contract == legacy_v10_named_player_groups:
        return legacy_v10_named_player_groups["contract_sha256"]
    legacy_v10_tripoli_player_groups = _legacy_hotseat_v10_tripoli_supply_contract(
        legacy_v10_player_groups
    )
    if contract == legacy_v10_tripoli_player_groups:
        return legacy_v10_tripoli_player_groups["contract_sha256"]
    legacy_v10_initial_player_groups = _legacy_hotseat_v10_player_supply_contract(
        legacy_v10_player_groups
    )
    if contract == legacy_v10_initial_player_groups:
        return legacy_v10_initial_player_groups["contract_sha256"]
    legacy_v10_named_supply = _legacy_hotseat_v10_named_supply_contract(legacy_base)
    if contract == legacy_v10_named_supply:
        return legacy_v10_named_supply["contract_sha256"]
    legacy_v10_tripoli_supply = _legacy_hotseat_v10_tripoli_supply_contract(legacy_base)
    if contract == legacy_v10_tripoli_supply:
        return legacy_v10_tripoli_supply["contract_sha256"]
    legacy_v10_player_supply = _legacy_hotseat_v10_player_supply_contract(legacy_base)
    if contract == legacy_v10_player_supply:
        return legacy_v10_player_supply["contract_sha256"]
    legacy_v10 = _legacy_hotseat_v10_without_player_supply_groups(legacy_base)
    if contract == legacy_v10:
        return legacy_v10["contract_sha256"]
    legacy_v10_supply = _legacy_hotseat_v10_supply_contract(legacy_base)
    if contract == legacy_v10_supply:
        return legacy_v10_supply["contract_sha256"]
    legacy_v9 = _legacy_hotseat_v9_contract(legacy_base)
    if contract == legacy_v9:
        return legacy_v9["contract_sha256"]
    legacy_v8 = _legacy_hotseat_v8_contract(legacy_v9)
    if contract == legacy_v8:
        return legacy_v8["contract_sha256"]
    legacy_v7 = _legacy_hotseat_v7_contract(legacy_v8)
    if contract == legacy_v7:
        return legacy_v7["contract_sha256"]
    legacy_v7_reserve = _legacy_hotseat_v7_reserve_candidate_contract(legacy_v7)
    if legacy_v7_reserve is not None and contract == legacy_v7_reserve:
        return legacy_v7_reserve["contract_sha256"]
    raise SetupContractError(
        "contract differs from the recomputed source-backed hotseat result"
    )


def _legacy_hotseat_before_el_grein(current):
    current = _legacy_hotseat_before_free(current)
    legacy = copy.deepcopy(current)
    legacy.pop("opening_harbor", None)
    axis = legacy["side_inputs"]["axis"]
    requirements = axis["requirements"]
    old = [
        r for r in requirements if r["id"] != "setup.axis.deployment.18.unit.0.location"
    ]
    if len(old) == len(requirements):
        return current
    axis["requirements"] = old
    coverage = axis["coverage"]
    coverage["supported_requirement_count"] -= 1
    coverage["uninterpreted_row_indexes"] = sorted(
        [*coverage["uninterpreted_row_indexes"], 18]
    )
    axis.pop("contract_sha256")
    axis["contract_sha256"] = content_bundle._sha256(
        content_bundle._canonical_json(axis)
    )
    summary = legacy["coverage"]["by_side"]["axis"]
    summary["supported_rows"] -= 1
    summary["uninterpreted_rows"] += 1
    legacy.pop("contract_sha256")
    legacy["contract_sha256"] = content_bundle._sha256(
        content_bundle._canonical_json(legacy)
    )
    return legacy


def _legacy_hotseat_before_named_hq(current):
    current = _legacy_hotseat_before_el_grein(current)
    legacy = copy.deepcopy(current)
    groups = legacy["fixed_groups"]["by_side"]["axis"]
    old = [
        g
        for g in groups
        if (g["side"], int(g["source_pointer"].rsplit("/", 1)[1])) not in _NAMED_HQ_ROWS
        or "oa_members" not in g
    ]
    if old == groups:
        return current
    legacy["fixed_groups"]["by_side"]["axis"] = old
    legacy.pop("contract_sha256")
    legacy["contract_sha256"] = content_bundle._sha256(
        content_bundle._canonical_json(legacy)
    )
    return legacy


def _legacy_hotseat_before_retained_hq(current):
    current = _legacy_hotseat_before_named_hq(current)
    legacy = copy.deepcopy(current)
    groups_by_side = legacy.get("fixed_groups", {}).get("by_side", {})
    changed = False
    for side, groups in groups_by_side.items():
        old = [
            g
            for g in groups
            if (side, int(g["source_pointer"].rsplit("/", 1)[1]))
            not in _RETAINED_HQ_ROWS
            or "oa_members" not in g
        ]
        changed |= old != groups
        groups_by_side[side] = old
    if not changed:
        return current
    legacy.pop("contract_sha256")
    legacy["contract_sha256"] = content_bundle._sha256(
        content_bundle._canonical_json(legacy)
    )
    return legacy


def _legacy_hotseat_before_fixed_garrisons(current: dict[str, Any]) -> dict[str, Any]:
    current = _legacy_hotseat_before_retained_hq(current)
    if current.get("selection") != {
        "scenario_id": "scenario:grazianis-offensive",
        "mode": "land-only",
    }:
        return current
    legacy = copy.deepcopy(current)
    axis = legacy["side_inputs"]["axis"]
    groups = legacy["fixed_groups"]["by_side"]["axis"]
    requirements = axis["requirements"]
    old_groups = [
        g
        for g in groups
        if g["source_pointer"]
        not in {
            "/sides/axis/deployments/11",
            "/sides/axis/deployments/13",
            "/sides/axis/deployments/15",
        }
    ]
    old_requirements = [
        r for r in requirements if r["source_pointer"] != "/sides/axis/deployments/17"
    ]
    if old_groups == groups and old_requirements == requirements:
        return current
    legacy["fixed_groups"]["by_side"]["axis"] = old_groups
    if len(old_requirements) != len(requirements):
        axis["requirements"] = old_requirements
        coverage = axis["coverage"]
        coverage["supported_requirement_count"] -= 1
        coverage["uninterpreted_row_indexes"] = sorted(
            [*coverage["uninterpreted_row_indexes"], 17]
        )
        axis.pop("contract_sha256")
        axis["contract_sha256"] = content_bundle._sha256(
            content_bundle._canonical_json(axis)
        )
        summary = legacy["coverage"]["by_side"]["axis"]
        summary["supported_rows"] -= 1
        summary["uninterpreted_rows"] += 1
    legacy.pop("contract_sha256")
    legacy["contract_sha256"] = content_bundle._sha256(
        content_bundle._canonical_json(legacy)
    )
    return legacy


def _legacy_hotseat_before_tripoli_group(current: dict[str, Any]) -> dict[str, Any]:
    current = _legacy_hotseat_before_fixed_garrisons(current)
    groups = current.get("fixed_groups", {}).get("by_side", {}).get("axis", [])
    if not any(
        g.get("source_pointer") == "/sides/axis/deployments/24"
        and g.get("location") == {"kind": "holding-box", "id": "tripoli"}
        for g in groups
    ):
        return current
    legacy = copy.deepcopy(current)
    legacy["fixed_groups"]["by_side"]["axis"] = [
        g for g in groups if g.get("source_pointer") != "/sides/axis/deployments/24"
    ]
    legacy.pop("contract_sha256")
    legacy["contract_sha256"] = content_bundle._sha256(
        content_bundle._canonical_json(legacy)
    )
    return legacy


def _legacy_hotseat_v10_before_tripolitania_box(
    current: dict[str, Any],
) -> dict[str, Any]:
    """Reconstruct v10 before the direct Tripolitania box requirement."""
    current = _legacy_hotseat_before_tripoli_group(current)
    selection = current.get("selection")
    if not (
        current.get("schema_version") == HOTSEAT_CONTRACT_SCHEMA_VERSION
        and current.get("contract_kind") == HOTSEAT_CONTRACT_KIND
        and isinstance(selection, dict)
        and selection.get("scenario_id") == "scenario:grazianis-offensive"
        and selection.get("mode") == "land-only"
    ):
        return current
    side_inputs = current.get("side_inputs")
    axis = side_inputs.get("axis") if isinstance(side_inputs, dict) else None
    if not isinstance(axis, dict):
        raise SetupContractError(
            "current Tripolitania selection projection is malformed"
        )
    requirements = axis.get("requirements")
    coverage = axis.get("coverage")
    if not isinstance(requirements, list) or not isinstance(coverage, dict):
        raise SetupContractError(
            "current Tripolitania selection projection is malformed"
        )
    matching = [
        requirement
        for requirement in requirements
        if isinstance(requirement, dict)
        and requirement.get("source_pointer") == "/sides/axis/deployments/25"
    ]
    supported = coverage.get("supported_requirement_count")
    uninterpreted = coverage.get("uninterpreted_row_indexes")
    if not isinstance(supported, int) or not isinstance(uninterpreted, list):
        raise SetupContractError(
            "current Tripolitania coverage projection is malformed"
        )
    if not matching and 25 in uninterpreted:
        return current
    if len(matching) != 1 or matching[0] != {
        "id": "setup.axis.deployment.25.unit.0.location",
        "side": "axis",
        "unit_id": "unit:it:4th-fanterie-mtr-regt",
        "location": {"kind": "holding-box", "id": "tripolitania"},
        "source_pointer": "/sides/axis/deployments/25",
    }:
        raise SetupContractError("current Tripolitania requirement differs")
    legacy = copy.deepcopy(
        {key: value for key, value in current.items() if key != "contract_sha256"}
    )
    legacy_axis = legacy["side_inputs"]["axis"]
    legacy_axis["requirements"] = [
        requirement
        for requirement in legacy_axis["requirements"]
        if requirement.get("source_pointer") != "/sides/axis/deployments/25"
    ]
    legacy_coverage = legacy_axis["coverage"]
    if supported < 3 or 25 in uninterpreted:
        raise SetupContractError("prior Tripolitania coverage projection differs")
    legacy_coverage["supported_requirement_count"] = supported - 1
    legacy_coverage["uninterpreted_row_indexes"] = sorted([*uninterpreted, 25])
    legacy_axis["contract_sha256"] = content_bundle._sha256(
        content_bundle._canonical_json(
            {
                key: value
                for key, value in legacy_axis.items()
                if key != "contract_sha256"
            }
        )
    )
    top_coverage = legacy.get("coverage")
    by_side = top_coverage.get("by_side") if isinstance(top_coverage, dict) else None
    axis_summary = by_side.get("axis") if isinstance(by_side, dict) else None
    if (
        not isinstance(axis_summary, dict)
        or axis_summary.get("supported_rows") != supported
        or axis_summary.get("uninterpreted_rows") != len(uninterpreted)
    ):
        raise SetupContractError("prior Tripolitania summary coverage differs")
    axis_summary["supported_rows"] = supported - 1
    axis_summary["uninterpreted_rows"] = len(uninterpreted) + 1
    legacy["contract_sha256"] = content_bundle._sha256(
        content_bundle._canonical_json(legacy)
    )
    return legacy


def _legacy_hotseat_v10_before_matruh_garrison(
    current: dict[str, Any],
) -> dict[str, Any]:
    """Reconstruct v10 after all five Axis attachments but before Matruh."""
    current = _legacy_hotseat_before_tripoli_group(current)
    current = _legacy_hotseat_v10_before_tripolitania_box(current)
    if (
        current.get("schema_version") != HOTSEAT_CONTRACT_SCHEMA_VERSION
        or current.get("contract_kind") != HOTSEAT_CONTRACT_KIND
    ):
        raise SetupContractError("current hotseat contract is not schema v10")
    selection = current.get("selection", {})
    is_target = (
        isinstance(selection, dict)
        and selection.get("scenario_id") == "scenario:grazianis-offensive"
        and selection.get("mode") == "land-only"
    )
    if not is_target:
        return current

    fixed_groups = current.get("fixed_groups")
    by_side = fixed_groups.get("by_side") if isinstance(fixed_groups, dict) else None
    if (
        not isinstance(fixed_groups, dict)
        or fixed_groups.get("schema_version") != HOTSEAT_FIXED_GROUP_SCHEMA_VERSION
        or not isinstance(by_side, dict)
        or set(by_side) != SIDES
    ):
        raise SetupContractError("current fixed-group projection is malformed")

    attachment_pointers: set[str] = set()
    for groups in by_side.values():
        if not isinstance(groups, list):
            raise SetupContractError("current fixed-group side list is malformed")
        for group in groups:
            if not isinstance(group, dict):
                raise SetupContractError("current fixed-group row is malformed")
            attachments = group.get("attachments")
            if attachments:
                pointer = group.get("source_pointer")
                if not isinstance(pointer, str) or pointer in attachment_pointers:
                    raise SetupContractError("current attachment source is ambiguous")
                attachment_pointers.add(pointer)
    if attachment_pointers != (
        LEGACY_DIRECT_OPENING_ATTACHMENT_POINTERS
        | NEW_DIRECT_OPENING_ATTACHMENT_POINTERS
    ):
        raise SetupContractError("current five-attachment projection differs")

    garrison_groups = [
        group
        for group in by_side["cw"]
        if group.get("source_pointer") == MATRUH_GARRISON_OPENING_POINTER
    ]
    if (
        len(garrison_groups) != 1
        or garrison_groups[0].get("id") != "setup.cw.deployment.7.group.location"
        or garrison_groups[0].get("unit_ids")
        != [MATRUH_GARRISON_ID, *MATRUH_GARRISON_MEMBERS]
        or garrison_groups[0].get("location") != {"kind": "fixed-hex", "id": "D3714"}
    ):
        raise SetupContractError("current Matruh garrison projection differs")

    legacy = copy.deepcopy(
        {key: value for key, value in current.items() if key != "contract_sha256"}
    )
    legacy["fixed_groups"]["by_side"]["cw"] = [
        group
        for group in legacy["fixed_groups"]["by_side"]["cw"]
        if group.get("source_pointer") != MATRUH_GARRISON_OPENING_POINTER
    ]
    legacy["fixed_groups"].pop("schema_version", None)
    legacy["contract_sha256"] = content_bundle._sha256(
        content_bundle._canonical_json(legacy)
    )
    return legacy


def _legacy_hotseat_v10_without_new_direct_opening_attachments(
    current: dict[str, Any],
) -> dict[str, Any]:
    """Reconstruct v10 before the later Axis attachments and CW garrison group."""
    current = _legacy_hotseat_before_tripoli_group(current)
    current = _legacy_hotseat_v10_before_tripolitania_box(current)
    if (
        current.get("schema_version") != HOTSEAT_CONTRACT_SCHEMA_VERSION
        or current.get("contract_kind") != HOTSEAT_CONTRACT_KIND
    ):
        raise SetupContractError("current hotseat contract is not schema v10")
    selection = current.get("selection", {})
    is_target = (
        isinstance(selection, dict)
        and selection.get("scenario_id") == "scenario:grazianis-offensive"
        and selection.get("mode") == "land-only"
    )
    if not is_target:
        return current

    fixed_groups = current.get("fixed_groups")
    by_side = fixed_groups.get("by_side") if isinstance(fixed_groups, dict) else None
    if not isinstance(fixed_groups, dict) or not isinstance(by_side, dict):
        raise SetupContractError("current fixed-group projection is malformed")
    already_legacy = fixed_groups.get("schema_version") is None
    if fixed_groups.get("schema_version") not in {
        None,
        HOTSEAT_FIXED_GROUP_SCHEMA_VERSION,
    }:
        raise SetupContractError("current fixed-group projection is malformed")
    if already_legacy and any(
        not isinstance(group, dict)
        or group.get("source_pointer") == MATRUH_GARRISON_OPENING_POINTER
        or "opening_relationships" in group
        or "starting_attachment_rule" in group
        for groups in by_side.values()
        if isinstance(groups, list)
        for group in groups
    ):
        raise SetupContractError("current fixed-group projection is malformed")
    attachment_pointers: set[str] = set()
    for side, groups in by_side.items():
        if side not in SIDES or not isinstance(groups, list):
            raise SetupContractError("current fixed-group side list is malformed")
        for group in groups:
            if not isinstance(group, dict):
                raise SetupContractError("current fixed-group row is malformed")
            attachments = group.get("attachments")
            if attachments:
                pointer = group.get("source_pointer")
                if not isinstance(pointer, str) or pointer in attachment_pointers:
                    raise SetupContractError("current attachment source is ambiguous")
                attachment_pointers.add(pointer)
    expected_pointers = (
        LEGACY_DIRECT_OPENING_ATTACHMENT_POINTERS
        | NEW_DIRECT_OPENING_ATTACHMENT_POINTERS
    )
    if attachment_pointers not in {
        frozenset(LEGACY_DIRECT_OPENING_ATTACHMENT_POINTERS),
        frozenset(expected_pointers),
    }:
        raise SetupContractError("current direct-attachment projection differs")
    selection = current.get("selection", {})
    is_target = (
        isinstance(selection, dict)
        and selection.get("scenario_id") == "scenario:grazianis-offensive"
        and selection.get("mode") == "land-only"
    )
    garrison_groups = [
        group
        for group in by_side.get("cw", [])
        if isinstance(group, dict)
        and group.get("source_pointer") == MATRUH_GARRISON_OPENING_POINTER
    ]
    if len(garrison_groups) != (0 if already_legacy else int(is_target)):
        raise SetupContractError("prior v10 garrison-group projection differs")

    legacy = copy.deepcopy(
        {key: value for key, value in current.items() if key != "contract_sha256"}
    )
    legacy_by_side = legacy["fixed_groups"]["by_side"]
    legacy_by_side["cw"] = [
        group
        for group in legacy_by_side["cw"]
        if group.get("source_pointer") != MATRUH_GARRISON_OPENING_POINTER
    ]
    for side, groups in legacy_by_side.items():
        legacy_by_side[side] = [
            group
            for group in groups
            if group.get("source_pointer") not in NEW_DIRECT_OPENING_ATTACHMENT_POINTERS
        ]
    legacy["fixed_groups"].pop("schema_version", None)
    kept_pointers = {
        group["source_pointer"]
        for groups in legacy_by_side.values()
        for group in groups
        if group.get("attachments")
    }
    if kept_pointers != LEGACY_DIRECT_OPENING_ATTACHMENT_POINTERS:
        raise SetupContractError("prior v10 direct-attachment projection differs")
    legacy["contract_sha256"] = content_bundle._sha256(
        content_bundle._canonical_json(legacy)
    )
    return legacy


def _legacy_hotseat_v10_without_axis_dummy_groups(
    current: dict[str, Any],
) -> dict[str, Any]:
    """Preserve the earlier contract with only the Commonwealth dummy group."""
    current = _legacy_hotseat_before_tripoli_group(current)
    current = _legacy_hotseat_v10_without_new_direct_opening_attachments(current)
    if (
        current.get("schema_version") != HOTSEAT_CONTRACT_SCHEMA_VERSION
        or current.get("contract_kind") != HOTSEAT_CONTRACT_KIND
    ):
        raise SetupContractError("current hotseat contract is not schema v10")
    legacy = copy.deepcopy(
        {key: value for key, value in current.items() if key != "contract_sha256"}
    )
    projection = legacy.get("opening_dummy_supply_groups")
    if not isinstance(projection, dict) or projection.get("schema_version") != 1:
        raise SetupContractError("current opening dummy projection is malformed")
    groups = projection.get("groups")
    if not isinstance(groups, list):
        raise SetupContractError("current opening dummy group list is malformed")
    selection = legacy.get("selection", {})
    is_target = (
        isinstance(selection, dict)
        and selection.get("scenario_id") == "scenario:grazianis-offensive"
        and selection.get("mode") == "land-only"
    )
    if is_target:
        prior_groups = [
            group
            for group in groups
            if isinstance(group, dict)
            and group.get("source_pointer")
            == "/abstractions/air_and_logistics/replaces/cw/supply/3"
        ]
        if (
            len(groups) != 3
            or len(prior_groups) != 1
            or prior_groups[0].get("requirement_id")
            != "setup.cw.supply.replaces.3.dummy-location"
        ):
            raise SetupContractError("prior Commonwealth dummy contract shape differs")
    else:
        if groups:
            raise SetupContractError(
                "non-target contract unexpectedly has dummy groups"
            )
        return current
    projection["groups"] = prior_groups
    legacy["contract_sha256"] = content_bundle._sha256(
        content_bundle._canonical_json(legacy)
    )
    return legacy


def _legacy_hotseat_v10_without_axis_dump2_group(
    current: dict[str, Any],
) -> dict[str, Any]:
    """Preserve the v10 contract that already offered Dump 1 but not Dump 2."""
    current = _legacy_hotseat_before_tripoli_group(current)
    current = _legacy_hotseat_v10_without_new_direct_opening_attachments(current)
    if (
        current.get("schema_version") != HOTSEAT_CONTRACT_SCHEMA_VERSION
        or current.get("contract_kind") != HOTSEAT_CONTRACT_KIND
    ):
        raise SetupContractError("current hotseat contract is not schema v10")
    legacy = copy.deepcopy(
        {key: value for key, value in current.items() if key != "contract_sha256"}
    )
    projection = legacy.get("player_supply_groups")
    if not isinstance(projection, dict):
        raise SetupContractError("current player supply group projection is absent")
    groups = projection.get("groups")
    if not isinstance(groups, list):
        raise SetupContractError("current player supply group list is malformed")
    axis_dump2_pointer = "/abstractions/air_and_logistics/replaces/axis/supply/6"
    axis_dump2_groups = [
        group
        for group in groups
        if isinstance(group, dict) and group.get("source_pointer") == axis_dump2_pointer
    ]
    prior_groups = [group for group in groups if group not in axis_dump2_groups]
    selection = legacy.get("selection", {})
    is_target = (
        isinstance(selection, dict)
        and selection.get("scenario_id") == "scenario:grazianis-offensive"
        and selection.get("mode") == "land-only"
    )
    expected_current_count = 5 if is_target else 0
    expected_prior_count = 4 if is_target else 0
    if not (
        len(groups) == expected_current_count
        and len(axis_dump2_groups) == int(is_target)
        or len(groups) == expected_prior_count
        and not axis_dump2_groups
    ):
        raise SetupContractError("prior v10 Axis Dump 2 group count differs")
    if len(prior_groups) != expected_prior_count:
        raise SetupContractError("prior v10 Axis Dump 2 group count differs")
    if not axis_dump2_groups:
        return current
    projection["groups"] = prior_groups
    legacy["contract_sha256"] = content_bundle._sha256(
        content_bundle._canonical_json(legacy)
    )
    return legacy


def _legacy_hotseat_v10_without_axis_dump_groups(
    current: dict[str, Any],
) -> dict[str, Any]:
    """Preserve the v10 supply-group contract issued before Axis dump groups."""
    current = _legacy_hotseat_before_tripoli_group(current)
    current = _legacy_hotseat_v10_without_new_direct_opening_attachments(current)
    if (
        current.get("schema_version") != HOTSEAT_CONTRACT_SCHEMA_VERSION
        or current.get("contract_kind") != HOTSEAT_CONTRACT_KIND
    ):
        raise SetupContractError("current hotseat contract is not schema v10")
    legacy = copy.deepcopy(
        {key: value for key, value in current.items() if key != "contract_sha256"}
    )
    projection = legacy.get("player_supply_groups")
    if not isinstance(projection, dict):
        raise SetupContractError("current player supply group projection is absent")
    groups = projection.get("groups")
    if not isinstance(groups, list):
        raise SetupContractError("current player supply group list is malformed")
    axis_pointers = {
        "/abstractions/air_and_logistics/replaces/axis/supply/5",
        "/abstractions/air_and_logistics/replaces/axis/supply/6",
    }
    axis_groups = [
        group
        for group in groups
        if isinstance(group, dict) and group.get("source_pointer") in axis_pointers
    ]
    prior_groups = [group for group in groups if group not in axis_groups]
    selection = legacy.get("selection", {})
    is_target = (
        isinstance(selection, dict)
        and selection.get("scenario_id") == "scenario:grazianis-offensive"
        and selection.get("mode") == "land-only"
    )
    expected_current_count = 5 if is_target else 0
    expected_prior_count = 3 if is_target else 0
    if not (
        len(groups) == expected_current_count
        and len(axis_groups) == 2 * int(is_target)
        or len(groups) == expected_prior_count
        and not axis_groups
    ):
        raise SetupContractError("prior v10 Axis dump-group count differs")
    if len(prior_groups) != expected_prior_count:
        raise SetupContractError("prior v10 Axis dump-group count differs")
    if not axis_groups:
        return current
    projection["groups"] = prior_groups
    legacy["contract_sha256"] = content_bundle._sha256(
        content_bundle._canonical_json(legacy)
    )
    return legacy


def _legacy_hotseat_v10_without_opening_rail_terminal(
    current: dict[str, Any],
) -> dict[str, Any]:
    """Preserve v10 saves created before the operational terminal projection."""
    current = _legacy_hotseat_before_tripoli_group(current)
    if (
        current.get("schema_version") != HOTSEAT_CONTRACT_SCHEMA_VERSION
        or current.get("contract_kind") != HOTSEAT_CONTRACT_KIND
    ):
        raise SetupContractError("current hotseat contract is not schema v10")
    legacy = copy.deepcopy(
        {key: value for key, value in current.items() if key != "contract_sha256"}
    )
    legacy.pop("opening_rail_terminal", None)
    legacy["contract_sha256"] = content_bundle._sha256(
        content_bundle._canonical_json(legacy)
    )
    return legacy


def _legacy_hotseat_v10_without_dummy_supply_groups(
    current: dict[str, Any],
) -> dict[str, Any]:
    """Reconstruct the exact earlier v10 contract without the optional dummy choice."""
    current = _legacy_hotseat_before_tripoli_group(current)
    current = _legacy_hotseat_v10_without_axis_dump_groups(current)
    if (
        current.get("schema_version") != HOTSEAT_CONTRACT_SCHEMA_VERSION
        or current.get("contract_kind") != HOTSEAT_CONTRACT_KIND
        or "opening_dummy_supply_groups" not in current
    ):
        raise SetupContractError("current hotseat contract has no dummy extension")
    legacy = copy.deepcopy(
        {key: value for key, value in current.items() if key != "contract_sha256"}
    )
    legacy.pop("opening_dummy_supply_groups", None)
    legacy.pop("opening_rail_terminal", None)
    legacy["contract_sha256"] = content_bundle._sha256(
        content_bundle._canonical_json(legacy)
    )
    return legacy


def _legacy_hotseat_v10_supply_contract(current: dict[str, Any]) -> dict[str, Any]:
    """Reconstruct v10's original one-row supply schema for existing saves."""
    current = _legacy_hotseat_before_tripoli_group(current)
    if (
        current.get("schema_version") != HOTSEAT_CONTRACT_SCHEMA_VERSION
        or current.get("contract_kind") != HOTSEAT_CONTRACT_KIND
    ):
        raise SetupContractError("current hotseat contract is not schema v10")
    legacy = copy.deepcopy(
        {key: value for key, value in current.items() if key != "contract_sha256"}
    )
    legacy.pop("opening_dummy_supply_groups", None)
    legacy.pop("opening_rail_terminal", None)
    legacy["initial_supply_state_schema_version"] = (
        LEGACY_HOTSEAT_INITIAL_SUPPLY_STATE_SCHEMA_VERSION
    )
    legacy.pop("player_supply_groups", None)
    legacy["contract_sha256"] = content_bundle._sha256(
        content_bundle._canonical_json(legacy)
    )
    return legacy


def _legacy_hotseat_v10_player_supply_groups_contract(
    current: dict[str, Any],
) -> dict[str, Any]:
    """Reconstruct v10's single together-choice groups before Cairo support."""
    current = _legacy_hotseat_before_tripoli_group(current)
    current = _legacy_hotseat_v10_without_axis_dump_groups(current)
    if (
        current.get("schema_version") != HOTSEAT_CONTRACT_SCHEMA_VERSION
        or current.get("contract_kind") != HOTSEAT_CONTRACT_KIND
    ):
        raise SetupContractError("current hotseat contract is not schema v10")
    legacy = copy.deepcopy(
        {key: value for key, value in current.items() if key != "contract_sha256"}
    )
    legacy.pop("opening_dummy_supply_groups", None)
    legacy.pop("opening_rail_terminal", None)
    group_projection = legacy.get("player_supply_groups")
    if not isinstance(group_projection, dict):
        raise SetupContractError("current player supply group projection is absent")
    groups = group_projection.get("groups")
    prior_groups = (
        [
            group
            for group in groups
            if isinstance(group, dict)
            and group.get("source_pointer")
            == "/abstractions/air_and_logistics/replaces/cw/supply/2"
        ]
        if isinstance(groups, list)
        else []
    )
    selection = legacy.get("selection", {})
    is_target = (
        isinstance(selection, dict)
        and selection.get("scenario_id") == "scenario:grazianis-offensive"
        and selection.get("mode") == "land-only"
    )
    if len(prior_groups) != int(is_target):
        raise SetupContractError("prior v10 together-supply group count differs")
    previous_groups = copy.deepcopy(prior_groups)
    for previous_group in previous_groups:
        previous_group.pop("distribution_options", None)
    legacy["player_supply_groups"] = {
        "schema_version": 1,
        "kind": "direct-together-player-supply-group-placements",
        "groups": previous_groups,
        "complete": False,
        "start_eligible": False,
    }
    legacy["contract_sha256"] = content_bundle._sha256(
        content_bundle._canonical_json(legacy)
    )
    return legacy


def _legacy_hotseat_v10_before_alexandria_supply_group_contract(
    current: dict[str, Any],
) -> dict[str, Any]:
    """Reconstruct the v10 group contract before Alexandria was selectable."""
    current = _legacy_hotseat_before_tripoli_group(current)
    current = _legacy_hotseat_v10_without_axis_dump_groups(current)
    if (
        current.get("schema_version") != HOTSEAT_CONTRACT_SCHEMA_VERSION
        or current.get("contract_kind") != HOTSEAT_CONTRACT_KIND
    ):
        raise SetupContractError("current hotseat contract is not schema v10")
    legacy = copy.deepcopy(
        {key: value for key, value in current.items() if key != "contract_sha256"}
    )
    legacy.pop("opening_dummy_supply_groups", None)
    legacy.pop("opening_rail_terminal", None)
    group_projection = legacy.get("player_supply_groups")
    if not isinstance(group_projection, dict):
        raise SetupContractError("current player supply group projection is absent")
    groups = group_projection.get("groups")
    previous_groups = (
        [
            group
            for group in groups
            if isinstance(group, dict)
            and group.get("source_pointer")
            != "/abstractions/air_and_logistics/adds/cw/supply/0"
        ]
        if isinstance(groups, list)
        else []
    )
    selection = legacy.get("selection", {})
    is_target = (
        isinstance(selection, dict)
        and selection.get("scenario_id") == "scenario:grazianis-offensive"
        and selection.get("mode") == "land-only"
    )
    if len(previous_groups) != (2 if is_target else 0):
        raise SetupContractError("prior v10 player supply group count differs")
    group_projection["groups"] = previous_groups
    legacy["contract_sha256"] = content_bundle._sha256(
        content_bundle._canonical_json(legacy)
    )
    return legacy


def _legacy_hotseat_v10_player_supply_contract(
    current: dict[str, Any],
) -> dict[str, Any]:
    """Reconstruct the v10 player-choice contract before fixed Axis stock v3."""
    current = _legacy_hotseat_before_tripoli_group(current)
    if (
        current.get("schema_version") != HOTSEAT_CONTRACT_SCHEMA_VERSION
        or current.get("contract_kind") != HOTSEAT_CONTRACT_KIND
    ):
        raise SetupContractError("current hotseat contract is not schema v10")
    legacy = copy.deepcopy(
        {key: value for key, value in current.items() if key != "contract_sha256"}
    )
    legacy.pop("opening_dummy_supply_groups", None)
    legacy.pop("opening_rail_terminal", None)
    legacy["initial_supply_state_schema_version"] = (
        LEGACY_HOTSEAT_V10_INITIAL_SUPPLY_STATE_SCHEMA_VERSION
    )
    legacy["contract_sha256"] = content_bundle._sha256(
        content_bundle._canonical_json(legacy)
    )
    return legacy


def _legacy_hotseat_v10_named_supply_contract(
    current: dict[str, Any],
) -> dict[str, Any]:
    """Reconstruct v10's named-city supply schema for existing save replay."""
    current = _legacy_hotseat_before_tripoli_group(current)
    if (
        current.get("schema_version") != HOTSEAT_CONTRACT_SCHEMA_VERSION
        or current.get("contract_kind") != HOTSEAT_CONTRACT_KIND
    ):
        raise SetupContractError("current hotseat contract is not schema v10")
    legacy = copy.deepcopy(
        {key: value for key, value in current.items() if key != "contract_sha256"}
    )
    legacy.pop("opening_dummy_supply_groups", None)
    legacy.pop("opening_rail_terminal", None)
    legacy["initial_supply_state_schema_version"] = 3
    legacy["contract_sha256"] = content_bundle._sha256(
        content_bundle._canonical_json(legacy)
    )
    return legacy


def _legacy_hotseat_v10_tripoli_supply_contract(
    current: dict[str, Any],
) -> dict[str, Any]:
    """Reconstruct v10's Tripoli-box schema without the later C0716 row."""
    current = _legacy_hotseat_before_tripoli_group(current)
    if (
        current.get("schema_version") != HOTSEAT_CONTRACT_SCHEMA_VERSION
        or current.get("contract_kind") != HOTSEAT_CONTRACT_KIND
    ):
        raise SetupContractError("current hotseat contract is not schema v10")
    legacy = copy.deepcopy(
        {key: value for key, value in current.items() if key != "contract_sha256"}
    )
    legacy.pop("opening_dummy_supply_groups", None)
    legacy.pop("opening_rail_terminal", None)
    legacy["initial_supply_state_schema_version"] = (
        LEGACY_HOTSEAT_V10_TRIPOLI_SUPPLY_STATE_SCHEMA_VERSION
    )
    legacy["contract_sha256"] = content_bundle._sha256(
        content_bundle._canonical_json(legacy)
    )
    return legacy


def _legacy_hotseat_v10_without_player_supply_groups(
    current: dict[str, Any],
) -> dict[str, Any]:
    """Reconstruct the pre-choice v10 contract without changing its policy."""
    current = _legacy_hotseat_before_tripoli_group(current)
    legacy = copy.deepcopy(
        {key: value for key, value in current.items() if key != "contract_sha256"}
    )
    legacy.pop("opening_dummy_supply_groups", None)
    legacy.pop("opening_rail_terminal", None)
    legacy["initial_supply_state_schema_version"] = (
        LEGACY_HOTSEAT_V10_INITIAL_SUPPLY_STATE_SCHEMA_VERSION
    )
    legacy.pop("player_supply_groups", None)
    legacy["contract_sha256"] = content_bundle._sha256(
        content_bundle._canonical_json(legacy)
    )
    return legacy


def _legacy_hotseat_v9_contract(current: dict[str, Any]) -> dict[str, Any]:
    """Reconstruct schema v9, which predates typed fixed-group attachments."""
    current = _legacy_hotseat_v10_without_new_direct_opening_attachments(current)
    if (
        current.get("schema_version") != HOTSEAT_CONTRACT_SCHEMA_VERSION
        or current.get("contract_kind") != HOTSEAT_CONTRACT_KIND
    ):
        raise SetupContractError("current hotseat contract is not schema v10")
    legacy = copy.deepcopy(
        {key: value for key, value in current.items() if key != "contract_sha256"}
    )
    legacy.pop("opening_dummy_supply_groups", None)
    legacy.pop("opening_rail_terminal", None)
    legacy.pop("player_supply_groups", None)
    for groups in legacy.get("fixed_groups", {}).get("by_side", {}).values():
        for group in groups:
            group.pop("attachments", None)
    legacy["schema_version"] = LEGACY_HOTSEAT_V9_SCHEMA_VERSION
    legacy["contract_kind"] = LEGACY_HOTSEAT_V9_KIND
    legacy["contract_sha256"] = content_bundle._sha256(
        content_bundle._canonical_json(
            {key: value for key, value in legacy.items() if key != "contract_sha256"}
        )
    )
    return legacy


def _legacy_hotseat_v8_contract(current: dict[str, Any]) -> dict[str, Any]:
    """Reconstruct the exact v8 contract without the HQ opening projection."""
    if current.get("schema_version") == HOTSEAT_CONTRACT_SCHEMA_VERSION:
        current = _legacy_hotseat_v9_contract(current)
    if (
        current.get("schema_version") != LEGACY_HOTSEAT_V9_SCHEMA_VERSION
        or current.get("contract_kind") != LEGACY_HOTSEAT_V9_KIND
    ):
        raise SetupContractError("legacy hotseat contract is not schema v9")
    legacy = {
        key: value
        for key, value in current.items()
        if key not in {"contract_sha256", "opening_headquarters"}
    }
    legacy["schema_version"] = LEGACY_HOTSEAT_V8_SCHEMA_VERSION
    legacy["contract_kind"] = LEGACY_HOTSEAT_V8_KIND
    legacy["contract_sha256"] = content_bundle._sha256(
        content_bundle._canonical_json(
            {key: value for key, value in legacy.items() if key != "contract_sha256"}
        )
    )
    return legacy


def _legacy_hotseat_v7_contract(current: dict[str, Any]) -> dict[str, Any]:
    """Reconstruct the prior v7 projection without the new truck-split field."""
    if current.get("schema_version") == HOTSEAT_CONTRACT_SCHEMA_VERSION:
        current = _legacy_hotseat_v8_contract(_legacy_hotseat_v9_contract(current))
    if (
        current.get("schema_version") != LEGACY_HOTSEAT_V8_SCHEMA_VERSION
        or current.get("contract_kind") != LEGACY_HOTSEAT_V8_KIND
    ):
        raise SetupContractError("current hotseat contract is not schema v8")
    legacy = {
        key: value
        for key, value in current.items()
        if key not in {"contract_sha256", "first_line_truck_splits"}
    }
    legacy["schema_version"] = LEGACY_HOTSEAT_V7_SCHEMA_VERSION
    legacy["contract_kind"] = LEGACY_HOTSEAT_V7_KIND
    legacy["contract_sha256"] = content_bundle._sha256(
        content_bundle._canonical_json(
            {key: value for key, value in legacy.items() if key != "contract_sha256"}
        )
    )
    return legacy


def _legacy_hotseat_v7_reserve_candidate_contract(
    current: dict[str, Any],
) -> dict[str, Any] | None:
    """Reconstruct the prior nested reserve-candidate v1 projection exactly."""
    if current.get("schema_version") == HOTSEAT_CONTRACT_SCHEMA_VERSION:
        current = _legacy_hotseat_v7_contract(current)
    candidates = current.get("conditional_opening_reserve_candidates")
    if not isinstance(candidates, list) or len(candidates) != 1:
        return None
    legacy = copy.deepcopy(current)
    candidate = legacy["conditional_opening_reserve_candidates"][0]
    if candidate.get("schema_version") != HOTSEAT_CONDITIONAL_RESERVE_SCHEMA_VERSION:
        return None
    candidate["schema_version"] = LEGACY_HOTSEAT_CONDITIONAL_RESERVE_SCHEMA_VERSION
    candidate["unresolved_reason"] = "attachment-recipient-branch-not-yet-verifiable"
    candidate.pop("recipient_identities", None)
    for key in ("rule_path", "rule_sha256", "oa_path", "oa_sha256"):
        candidate["source"].pop(key, None)
    legacy["contract_sha256"] = content_bundle._sha256(
        content_bundle._canonical_json(
            {key: value for key, value in legacy.items() if key != "contract_sha256"}
        )
    )
    return legacy


def _hotseat_fixed_hex_ids(contract: dict[str, Any]) -> list[str]:
    """Collect fixed hexes and source-derived offered locations in a contract."""
    locations: set[str] = set()
    for side in sorted(SIDES):
        side_contract = contract["side_inputs"][side]
        for requirement in side_contract["requirements"]:
            location = requirement["location"]
            if location["kind"] == "fixed-hex":
                locations.add(location["id"])
            elif not (
                location == {"kind": "holding-box", "id": "tripolitania"}
                and contract["selection"]
                == {
                    "scenario_id": "scenario:grazianis-offensive",
                    "mode": "land-only",
                }
                and side == "axis"
                and requirement["id"] == "setup.axis.deployment.25.unit.0.location"
                and requirement["unit_id"] == "unit:it:4th-fanterie-mtr-regt"
                and requirement["source_pointer"] == "/sides/axis/deployments/25"
            ):
                raise SetupContractError(
                    "hotseat map lookup found an unsupported location"
                )
        for group in contract.get("fixed_groups", {}).get("by_side", {}).get(side, []):
            if group["location"]["kind"] == "fixed-hex":
                locations.add(group["location"]["id"])
            elif (
                group["location"] != {"kind": "holding-box", "id": "tripoli"}
                or group["id"] != "setup.axis.deployment.24.group.location"
                or group["source_pointer"] != "/sides/axis/deployments/24"
                or side != "axis"
                or contract["selection"]
                != {
                    "scenario_id": "scenario:grazianis-offensive",
                    "mode": "land-only",
                }
            ):
                raise SetupContractError("unsupported fixed group location")
    for group in contract.get("player_supply_groups", {}).get("groups", []):
        options = group.get("location_options") if isinstance(group, dict) else None
        if not isinstance(options, list):
            raise SetupContractError("player supply choice has no map options")
        locations.update(options)
    for group in contract.get("opening_dummy_supply_groups", {}).get("groups", []):
        options = group.get("location_options") if isinstance(group, dict) else None
        if not isinstance(options, list):
            raise SetupContractError("opening dummy choice has no map options")
        locations.update(options)
    terminal = contract.get("opening_rail_terminal")
    if isinstance(terminal, dict):
        locations.add(terminal.get("hex_id"))
    if any(
        not isinstance(location, str) or HEX_ID.fullmatch(location) is None
        for location in locations
    ):
        raise SetupContractError("hotseat map lookup found an unsupported location")
    return sorted(locations)


def _derive_conditional_opening_reserve_candidates(
    selection: HotseatSelection,
    scenario: dict[str, Any],
    scenario_source: dict[str, Any],
    bundle: dict[str, Any],
    axis_requirements: list[dict[str, Any]] | None = None,
    *,
    root: Path,
) -> list[dict[str, Any]]:
    """Resolve the exact §60.31 alternatives as a pending candidate, never stock.

    The supported source form is deliberately narrow: both branches must be
    present in the same pinned special-rule row, and the named reserve place
    must resolve uniquely through the bundle-bound place and map ledgers. Any
    source drift blocks this projection instead of falling back to a default.
    """
    if (
        selection.scenario_id != "scenario:grazianis-offensive"
        or selection.mode != "land-only"
    ):
        return []

    axis = scenario.get("sides", {}).get("axis")
    special = axis.get("special") if isinstance(axis, dict) else None
    if not isinstance(special, list):
        raise SetupContractError("§60.31 special-rule source is absent")
    references = [
        (index, row)
        for index, row in enumerate(special)
        if isinstance(row, str) and "(60.31)" in row
    ]
    if len(references) != 1:
        raise SetupContractError(
            "§60.31 must resolve to one directly authored special-rule row"
        )
    index, row = references[0]
    match = MAP_RESERVE_RULE.fullmatch(row)
    if match is None or match.group("points") != "Two":
        raise SetupContractError(
            "§60.31 special-rule text is outside the verified typed form"
        )

    scenario_path = scenario_source.get("path")
    scenario_sha256 = scenario_source.get("sha256")
    if (
        not isinstance(scenario_path, str)
        or not isinstance(scenario_sha256, str)
        or not re.fullmatch(r"[0-9a-f]{64}", scenario_sha256)
        or scenario_path != "data/scenarios/grazianis-offensive.json"
    ):
        raise SetupContractError("§60.31 scenario provenance is malformed")

    scenario_bytes, scenario_ledger = _verified_bundle_bytes(
        bundle, root, scenario_path, "§60.31 scenario source"
    )
    if content_bundle._sha256(scenario_bytes) != scenario_sha256:
        raise SetupContractError(
            "§60.31 scenario bytes differ from the verified source"
        )

    place_id = re.sub(r"[^a-z0-9]+", "-", match.group("place").lower()).strip("-")
    named_places = _verified_single_cell_named_places(bundle, root)
    resolved_place = named_places.get(place_id)
    places_bytes, places_ledger = _verified_bundle_bytes(
        bundle, root, MAP_PLACES_PATH, "§60.31 bundle-bound named-place catalog"
    )
    map_bytes, map_ledger = _verified_bundle_bytes(
        bundle, root, MAP_HEXES_PATH, "§60.31 bundle-bound map catalog"
    )
    places = _strict_json_bytes(places_bytes, "§60.31 named-place catalog")
    map_document = _strict_json_bytes(map_bytes, "§60.31 map catalog")
    place_rows = places.get("places") if isinstance(places, dict) else None
    hex_rows = map_document.get("hexes") if isinstance(map_document, dict) else None
    if not isinstance(place_rows, list) or not isinstance(hex_rows, list):
        raise SetupContractError("§60.31 map source catalogs are malformed")
    place_matches = [
        item
        for item in place_rows
        if isinstance(item, dict) and item.get("id") == place_id
    ]
    if len(place_matches) != 1:
        raise SetupContractError("§60.31 reserve place is not uniquely mapped")
    place = place_matches[0]
    location_id = resolved_place[1] if resolved_place is not None else None
    cell_matches = [
        item
        for item in hex_rows
        if isinstance(item, dict) and item.get("id") == location_id
    ]
    if (
        resolved_place is None
        or len(cell_matches) != 1
        or place.get("hex") != location_id
        or place.get("hexes") is not None
        or place.get("kind") != "major-city"
        or not isinstance(place.get("name"), str)
        or place["name"].casefold() != match.group("place").casefold()
        or not isinstance(cell_matches[0].get("terrain"), str)
        or cell_matches[0].get("sheet") != location_id[0]
    ):
        raise SetupContractError(
            "§60.31 reserve place does not resolve to its unique verified opening map cell"
        )

    rule_path = "rules/scenarios/10-the-italians.md"
    _rule_bytes, rule_ledger = _verified_bundle_bytes(
        bundle, root, rule_path, "§60.31 rule reference"
    )
    oa_path = "data/oa/it.json"
    oa_bytes, oa_ledger = _verified_bundle_bytes(
        bundle, root, oa_path, "§60.31 Italian order of appearance"
    )
    try:
        oa_manifest.check_output(
            root.resolve() / "docs/data/oa-manifest.json",
            root.resolve() / "vendor/cna/data",
        )
        oa_catalog = oa_manifest.load_catalog(root.resolve() / "vendor/cna/data")
    except oa_manifest.OAManifestError as exc:
        raise SetupContractError(
            f"§60.31 recipient organization catalog is unavailable: {exc}"
        ) from exc
    if oa_catalog.source_pin != bundle.get("source_pin"):
        raise SetupContractError(
            "§60.31 recipient organization catalog and bundle pins differ"
        )
    oa_document = _strict_json_bytes(oa_bytes, "§60.31 Italian order of appearance")
    if not isinstance(oa_document.get("formations"), list):
        raise SetupContractError("§60.31 Italian order of appearance is malformed")
    oa_by_id = {record.unit_id: record for record in oa_catalog.records}
    if len(oa_by_id) != len(oa_catalog.records):
        raise SetupContractError("§60.31 organization catalog has duplicate unit IDs")

    axis = scenario.get("sides", {}).get("axis")
    deployments = axis.get("deployments") if isinstance(axis, dict) else None
    if not isinstance(deployments, list):
        raise SetupContractError("§60.31 opening Axis roster is absent")
    requirement_by_unit: dict[str, dict[str, Any]] = {}
    for requirement in axis_requirements or []:
        unit_id = requirement.get("unit_id")
        if not isinstance(unit_id, str) or unit_id in requirement_by_unit:
            raise SetupContractError(
                "§60.31 verified Axis setup requirements contain duplicate units"
            )
        requirement_by_unit[unit_id] = requirement

    source_unit_counts: dict[str, int] = {}
    for side_name in sorted(SIDES):
        side = scenario.get("sides", {}).get(side_name)
        rows = side.get("deployments") if isinstance(side, dict) else None
        if not isinstance(rows, list):
            continue
        for deployment in rows:
            units = deployment.get("units") if isinstance(deployment, dict) else None
            if not isinstance(units, list):
                continue
            for unit_ref in units:
                unit_id = unit_ref.get("unit") if isinstance(unit_ref, dict) else None
                if isinstance(unit_id, str):
                    source_unit_counts[unit_id] = source_unit_counts.get(unit_id, 0) + 1

    place_locations = _verified_single_cell_named_places(bundle, root)
    recipient_identities: list[dict[str, Any]] = []
    for deployment_index, deployment in enumerate(deployments):
        if not isinstance(deployment, dict):
            continue
        unit_refs = deployment.get("units")
        placement = deployment.get("placement")
        if not isinstance(unit_refs, list) or len(unit_refs) != 1:
            continue
        unit_ref = unit_refs[0]
        unit_id = unit_ref.get("unit") if isinstance(unit_ref, dict) else None
        if (
            not isinstance(unit_id, str)
            or set(unit_ref) != {"unit"}
            or source_unit_counts.get(unit_id) != 1
            or unit_id not in requirement_by_unit
        ):
            continue
        record = oa_by_id.get(unit_id)
        if (
            record is None
            or record.nation != "it"
            or record.payload.get("arrives") != "deployed"
            or record.payload.get("parent") is not None
            or "parent" not in record.payload
            or record.payload.get("shifts")
            or record.special_kind is not None
            or record.payload.get("echelon") is not None
            or not isinstance(record.payload.get("id_code"), str)
            or record.payload.get("id_code") in {"ss", "tt", "uu"}
        ):
            # §32.81 removes Italian AA units from Land-only play. Other
            # cases remain outside this deliberately narrow identity subset.
            continue
        if not isinstance(placement, dict):
            continue
        recipient_location_id: str | None = None
        if (
            set(placement) == {"hexes"}
            and isinstance(placement["hexes"], list)
            and len(placement["hexes"]) == 1
            and isinstance(placement["hexes"][0], str)
            and HEX_ID.fullmatch(placement["hexes"][0])
        ):
            recipient_location_id = placement["hexes"][0]
        elif set(placement) == {"place"} and isinstance(placement["place"], str):
            place_id_for_unit = re.sub(
                r"[^a-z0-9]+", "-", placement["place"].lower()
            ).strip("-")
            mapped_place = place_locations.get(place_id_for_unit)
            if mapped_place is not None:
                recipient_location_id = mapped_place[1]
        requirement = requirement_by_unit.get(unit_id)
        if (
            recipient_location_id is None
            or requirement is None
            or requirement.get("location")
            != {"kind": "fixed-hex", "id": recipient_location_id}
        ):
            continue
        recipient_identities.append(
            {
                "unit_id": unit_id,
                "side": "axis",
                "owner": record.nation,
                "id_code": record.payload["id_code"],
                "identity_status": "verified-opening-recipient-identity-only",
                "opening_status": "deployed",
                "assigned_parent": None,
                "current_strength_status": "not-derived",
                "location_id": recipient_location_id,
                "source_pointer": f"/sides/axis/deployments/{deployment_index}/units/0",
                "oa_formation_id": record.formation_id,
            }
        )
    recipient_identities.sort(key=lambda item: item["unit_id"])
    if len(recipient_identities) < 2 or len(
        {item["unit_id"] for item in recipient_identities}
    ) != len(recipient_identities):
        raise SetupContractError(
            "§60.31 requires at least two distinct source-verified opening recipient identities"
        )

    points = {"Two": 2}[match.group("points")]
    source_pointer = f"/sides/axis/special/{index}"
    return [
        {
            "schema_version": HOTSEAT_CONDITIONAL_RESERVE_SCHEMA_VERSION,
            "candidate_id": "setup.axis.rule.60.31.autoblinda-40.reserve-candidate",
            "owner": "axis",
            "state": "conditional",
            "allocation_status": "unresolved",
            "unresolved_reason": "recipient-identities-verified; attachment-not-selected-and-current-state-unresolved",
            "selected_alternative": None,
            "rule_reference": "CNA1979:60.31",
            "source_pointer": source_pointer,
            "replacement_class": match.group("class"),
            "equipment_model": match.group("equipment"),
            "equipment_id_code": match.group("id_code"),
            "points": points,
            "location": {
                "kind": "named-place",
                "place_id": place_id,
                "hex_id": location_id,
                "terrain": cell_matches[0]["terrain"],
            },
            "trained": True,
            "fuelled": True,
            "active": False,
            "alternatives": [
                {
                    "kind": "attach-to-distinct-units",
                    "points": points,
                    "points_per_recipient": 1,
                    "recipient_count": points,
                    "composition_limits_ignored": True,
                },
                {
                    "kind": "tobruk-replacement-reserve",
                    "points": points,
                    "replacement_class": match.group("class"),
                    "trained": True,
                    "fuelled": True,
                },
            ],
            "recipient_identities": recipient_identities,
            "source": {
                "scenario_path": scenario_path,
                "scenario_sha256": scenario_ledger["sha256"],
                "rule_path": rule_path,
                "rule_sha256": rule_ledger["sha256"],
                "oa_path": oa_path,
                "oa_sha256": oa_ledger["sha256"],
                "places_path": MAP_PLACES_PATH,
                "places_sha256": places_ledger["sha256"],
                "map_path": MAP_HEXES_PATH,
                "map_sha256": map_ledger["sha256"],
            },
        }
    ]


def _resolve_hotseat_map_cells(
    contract: dict[str, Any], bundle: dict[str, Any], root: Path
) -> tuple[list[dict[str, Any]], dict[str, Any]]:
    """Resolve fixed setup and directly named supply hexes from the bundle map.

    This establishes cell identity and authored terrain only. It does not
    establish placement legality, stacking, or unit readiness.
    """
    data_dir = root.resolve() / "vendor/cna/data"
    map_path = _project_file(
        root.resolve(), f"vendor/cna/{MAP_HEXES_PATH}", "map hex catalog"
    )
    ledger_record = _ledger_record(bundle, MAP_HEXES_PATH)
    try:
        map_bytes = map_path.read_bytes()
    except OSError as exc:
        raise SetupContractError("bundle-bound map hex catalog cannot be read") from exc
    digest = content_bundle._sha256(map_bytes)
    if digest != ledger_record.get("sha256") or len(map_bytes) != ledger_record.get(
        "size_bytes"
    ):
        raise SetupContractError(
            "map hex catalog differs from the verified bundle ledger"
        )
    map_errors = map_build.check(data_dir)
    if map_errors:
        raise SetupContractError(
            "map hex catalog is stale against its pinned raw sheets/corrections"
        )
    document = _strict_json_bytes(map_bytes, "bundle-bound map hex catalog")
    rows = document.get("hexes") if isinstance(document, dict) else None
    if not isinstance(rows, list):
        raise SetupContractError("bundle-bound map hex catalog has no validated cells")
    by_id: dict[str, dict[str, Any]] = {}
    for row in rows:
        cell_id = row.get("id") if isinstance(row, dict) else None
        if (
            not isinstance(cell_id, str)
            or HEX_ID.fullmatch(cell_id) is None
            or cell_id in by_id
        ):
            raise SetupContractError(
                "bundle-bound map catalog contains an invalid or duplicate cell"
            )
        by_id[cell_id] = row

    result: list[dict[str, Any]] = []
    cell_ids = set(_hotseat_fixed_hex_ids(contract))
    for candidate in contract.get("conditional_opening_reserve_candidates", []):
        location = candidate.get("location") if isinstance(candidate, dict) else None
        cell_id = location.get("hex_id") if isinstance(location, dict) else None
        if not isinstance(cell_id, str) or HEX_ID.fullmatch(cell_id) is None:
            raise SetupContractError("conditional reserve has an invalid map location")
        cell_ids.add(cell_id)
    supply_resolution = _resolve_hotseat_initial_supplies(contract, bundle, root)
    cell_ids.update(
        supply["location_id"]
        for supply in supply_resolution["units"]
        if supply.get("location_kind", "hex") == "hex"
    )
    for cell_id in sorted(cell_ids):
        row = by_id.get(cell_id)
        if row is None:
            raise SetupContractError(
                "a fixed setup location is absent from the verified map"
            )
        terrain = row.get("terrain")
        if (
            row.get("id") != cell_id
            or row.get("sheet") != cell_id[0]
            or not isinstance(terrain, str)
            or not terrain
            or row.get("settlement")
            not in {None, "major-city", "village", "bir", "oasis"}
        ):
            raise SetupContractError(
                "a fixed setup location has no valid authored terrain"
            )
        result.append(
            {"id": cell_id, "terrain": terrain, "settlement": row.get("settlement")}
        )
    return result, ledger_record


def _verified_bundle_bytes(
    bundle: dict[str, Any], root: Path, source_path: str, label: str
) -> tuple[bytes, dict[str, Any]]:
    """Read one source file only when its bytes match the verified bundle ledger."""
    ledger_record = _ledger_record(bundle, source_path)
    project_path = _project_file(root.resolve(), f"vendor/cna/{source_path}", label)
    try:
        source_bytes = project_path.read_bytes()
    except OSError as exc:
        raise SetupContractError(f"{label}: cannot read verified source") from exc
    if content_bundle._sha256(source_bytes) != ledger_record.get("sha256") or len(
        source_bytes
    ) != ledger_record.get("size_bytes"):
        raise SetupContractError(
            f"{label}: bytes differ from the verified bundle ledger"
        )
    return source_bytes, ledger_record


def _verified_direct_parent_deployments(
    scope: SelectionScope,
    *,
    scenario_record: scenario_manifest.ScenarioRecord,
    scenario_catalog: scenario_manifest.ScenarioCatalog,
    scenario_source_pin: dict[str, str],
    source_document: dict[str, Any],
    source_bytes: bytes,
    bundle_manifest: dict[str, Any],
    root: Path,
) -> tuple[list[dict[str, Any]], dict[str, Any]]:
    """Resolve one unchanged deployment block from its exact direct parent."""
    try:
        content_bundle.validate_manifest(bundle_manifest)
    except content_bundle.ContentBundleError as exc:
        raise SetupContractError(f"invalid content bundle manifest: {exc}") from exc
    if (
        scenario_record.scenario_id != scope.scenario_id
        or scenario_catalog.source_pin != scenario_source_pin
        or bundle_manifest["source_pin"] != scenario_source_pin
        or source_document.get("id") != scope.scenario_id
    ):
        raise SetupContractError("inherited selection does not match its source pins")

    child_path = str(_safe_source_path(scenario_record.source_file))
    expected_child_path = (
        f"data/scenarios/{scope.scenario_id.removeprefix('scenario:')}.json"
    )
    child_digest = content_bundle._sha256(source_bytes)
    child_ledger = _ledger_record(bundle_manifest, child_path)
    if (
        child_path != expected_child_path
        or child_digest != scenario_record.source_sha256
        or child_ledger.get("sha256") != child_digest
        or child_ledger.get("size_bytes") != len(source_bytes)
    ):
        raise SetupContractError(
            "inherited recipient bytes do not match the scenario catalog and bundle ledger"
        )

    parent_id = source_document.get("extends")
    if (
        not isinstance(parent_id, str)
        or scenario_record.parent_id != parent_id
        or scenario_record.inheritance_chain != (parent_id, scope.scenario_id)
        or "sides" in source_document
    ):
        raise SetupContractError(
            "inherited deployment block is not an unmodified direct-parent selection"
        )
    parent_matches = [
        record for record in scenario_catalog.records if record.scenario_id == parent_id
    ]
    if len(parent_matches) != 1:
        raise SetupContractError("inherited deployment parent is not unique")
    parent_record = parent_matches[0]
    parent_path = str(_safe_source_path(parent_record.source_file))
    expected_parent_path = f"data/scenarios/{parent_id.removeprefix('scenario:')}.json"
    if (
        parent_record.parent_id is not None
        or parent_record.inheritance_chain != (parent_id,)
        or parent_path != expected_parent_path
        or scenario_record.effective.get("start")
        != parent_record.effective.get("start")
        or source_document.get("start") != parent_record.effective.get("start")
    ):
        raise SetupContractError(
            "inherited deployment parent is not the exact direct opening source"
        )
    parent_bytes, parent_ledger = _verified_bundle_bytes(
        bundle_manifest, root, parent_path, "inherited deployment parent source"
    )
    parent_document = _strict_json_bytes(
        parent_bytes, "inherited deployment parent source"
    )
    if (
        parent_document.get("id") != parent_id
        or "extends" in parent_document
        or content_bundle._sha256(parent_bytes) != parent_record.source_sha256
    ):
        raise SetupContractError(
            "inherited deployment parent bytes do not match their direct source record"
        )

    parent_side = parent_document.get("sides", {}).get(scope.side)
    resolved_parent_side = parent_record.effective.get("sides", {}).get(scope.side)
    resolved_child_side = scenario_record.effective.get("sides", {}).get(scope.side)
    parent_rows = (
        parent_side.get("deployments") if isinstance(parent_side, dict) else None
    )
    parent_provenance = parent_record.block_provenance.get("sides", {}).get(
        scope.side, {}
    )
    child_provenance = scenario_record.block_provenance.get("sides", {}).get(
        scope.side, {}
    )
    if (
        not isinstance(parent_rows, list)
        or not isinstance(resolved_parent_side, dict)
        or not isinstance(resolved_child_side, dict)
        or parent_provenance.get("deployments") != parent_id
        or child_provenance.get("deployments") != parent_id
        or resolved_parent_side.get("deployments") != parent_rows
        or resolved_child_side.get("deployments") != parent_rows
    ):
        raise SetupContractError(
            "inherited deployment rows do not match the exact parent block"
        )

    return parent_rows, {
        "scenario_id": parent_id,
        "path": parent_path,
        "sha256": parent_ledger["sha256"],
        "size_bytes": parent_ledger["size_bytes"],
    }


def _verified_single_cell_named_places(
    bundle: dict[str, Any], root: Path
) -> dict[str, tuple[str, str]]:
    """Load exact canonical place IDs whose authored location is one map cell."""
    places_bytes, _places_ledger = _verified_bundle_bytes(
        bundle, root, MAP_PLACES_PATH, "bundle-bound named place catalog"
    )
    map_bytes, _map_ledger = _verified_bundle_bytes(
        bundle, root, MAP_HEXES_PATH, "bundle-bound map hex catalog"
    )
    data_dir = root.resolve() / "vendor/cna/data"
    map_errors = map_build.check(data_dir)
    if map_errors:
        raise SetupContractError(
            "map hex catalog is stale against its pinned raw sheets/corrections"
        )

    map_document = _strict_json_bytes(map_bytes, "bundle-bound map hex catalog")
    hex_rows = map_document.get("hexes") if isinstance(map_document, dict) else None
    if not isinstance(hex_rows, list):
        raise SetupContractError("bundle-bound map catalog has no validated cells")
    map_hexes: set[str] = set()
    for row in hex_rows:
        cell_id = row.get("id") if isinstance(row, dict) else None
        if (
            not isinstance(cell_id, str)
            or HEX_ID.fullmatch(cell_id) is None
            or cell_id in map_hexes
        ):
            raise SetupContractError(
                "bundle-bound map catalog contains an invalid or duplicate cell"
            )
        map_hexes.add(cell_id)

    document = _strict_json_bytes(places_bytes, "bundle-bound named place catalog")
    if (
        not isinstance(document, dict)
        or set(document) != {"sources", "places"}
        or not isinstance(document.get("sources"), list)
        or not document["sources"]
        or any(
            not isinstance(source, str) or not source for source in document["sources"]
        )
        or not isinstance(document.get("places"), list)
    ):
        raise SetupContractError("bundle-bound named place catalog is malformed")

    locations: dict[str, tuple[str, str]] = {}
    seen_ids: set[str] = set()
    allowed_kinds = {"major-city", "village", "bir", "oasis", "feature"}
    for place in document["places"]:
        if not isinstance(place, dict):
            raise SetupContractError("bundle-bound named place row is malformed")
        required = {"id", "hex", "name", "kind", "port"}
        if not required.issubset(place) or not set(place).issubset(
            required | {"hexes"}
        ):
            raise SetupContractError("bundle-bound named place row is malformed")
        place_id = place["id"]
        primary_hex = place["hex"]
        name = place["name"]
        kind = place["kind"]
        if (
            not isinstance(place_id, str)
            or PLACE_ID.fullmatch(place_id) is None
            or place_id in seen_ids
            or not isinstance(primary_hex, str)
            or HEX_ID.fullmatch(primary_hex) is None
            or primary_hex not in map_hexes
            or not isinstance(name, str)
            or not name.strip()
            or not isinstance(kind, str)
            or kind not in allowed_kinds
            or not isinstance(place.get("port"), bool)
        ):
            raise SetupContractError(
                "bundle-bound named place catalog contains an invalid or duplicate entry"
            )
        seen_ids.add(place_id)
        all_hexes = place.get("hexes")
        if all_hexes is not None:
            if (
                not isinstance(all_hexes, list)
                or len(all_hexes) < 2
                or any(not isinstance(hex_id, str) for hex_id in all_hexes)
                or len(set(all_hexes)) != len(all_hexes)
                or primary_hex not in all_hexes
                or any(
                    HEX_ID.fullmatch(hex_id) is None or hex_id not in map_hexes
                    for hex_id in all_hexes
                )
            ):
                raise SetupContractError(
                    "bundle-bound named place has an invalid multi-cell definition"
                )
            continue
        locations[place_id] = (name, primary_hex)
    return locations


def _derive_initial_unit_projection(
    requirement: dict[str, Any],
    oa_record: oa_manifest.OARecord,
    characteristic: dict[str, Any],
    *,
    child_count: int,
    source_digest: str,
    characteristics_digest: str,
) -> dict[str, Any] | None:
    """Project only a self-contained unit with an explicit understrength mark.

    This intentionally does not treat a maximum as current strength, expand
    parents/children, infer a weapon system, or accept an OA row without a
    numeric source-authored current TOE mark.
    """
    unit = oa_record.payload
    mark = unit.get("toe_mark")
    if not isinstance(mark, str) or not mark.startswith("U@"):
        return None
    match = re.fullmatch(r"U@([1-9][0-9]*)", mark)
    if match is None:
        raise SetupContractError("OA understrength mark is malformed")
    current_points = int(match.group(1))
    maximum_points = characteristic.get("max_toe")
    if (
        oa_record.unit_id != requirement.get("unit_id")
        or oa_record.nation not in {"cw", "it", "de"}
        or not oa_record.unit_id.startswith(f"unit:{oa_record.nation}:")
        or unit.get("arrives") != "deployed"
        or unit.get("id_code") is None
        or oa_record.characteristics_ref
        != f"unit-characteristics:{oa_record.nation}:{unit.get('id_code')}"
    ):
        raise SetupContractError(
            "OA or characteristics do not support an unambiguous initial-unit state"
        )
    if (
        unit.get("parent") is not None
        or unit.get("toe") != []
        or unit.get("assigns")
        or unit.get("replaces")
        or unit.get("shifts")
        or oa_record.special_kind is not None
        or child_count != 0
        or not isinstance(unit.get("fills"), list)
        or len(unit["fills"]) != 1
        or not isinstance(unit.get("infantry_type"), str)
        or unit.get("infantry_type") not in {"machine-gun", "heavy-weapons"}
        or oa_record.weapon_refs
    ):
        return None
    if (
        not isinstance(maximum_points, int)
        or isinstance(maximum_points, bool)
        or maximum_points < current_points
        or current_points <= 0
        or not isinstance(characteristic.get("unit_type"), str)
        or not isinstance(characteristic.get("equivalent"), str)
        or not isinstance(requirement.get("side"), str)
        or not isinstance(requirement.get("location", {}).get("id"), str)
        or not isinstance(requirement.get("source_pointer"), str)
        or not re.fullmatch(r"[0-9a-f]{64}", source_digest)
        or not re.fullmatch(r"[0-9a-f]{64}", characteristics_digest)
    ):
        raise SetupContractError(
            "explicit initial TOE points conflict with the source characteristics"
        )

    return {
        "unit_id": oa_record.unit_id,
        "side": requirement["side"],
        "nation": oa_record.nation,
        "location_id": requirement["location"]["id"],
        "source_pointer": requirement["source_pointer"],
        "characteristics": {
            "id_code": unit["id_code"],
            "reference": oa_record.characteristics_ref,
            "unit_type": characteristic["unit_type"],
            "equivalent": characteristic["equivalent"],
            "maximum_toe_points": maximum_points,
        },
        "organization": {
            "chart_slots_filled": unit["fills"],
            "infantry_type": unit["infantry_type"],
            "assigned_parent": None,
        },
        "strength": {
            "basis": "oa-understrength-mark",
            "current_toe_points": current_points,
        },
        "weapon_system_points_status": "not-derived",
        "weapon_system_points": [],
        "source": {
            "oa_path": oa_record.source_file,
            "oa_sha256": source_digest,
            "characteristics_path": "data/tables/unit-characteristics.json",
            "characteristics_sha256": characteristics_digest,
        },
    }


def _printed_cell_projection(value: Any) -> dict[str, Any]:
    """Preserve a chart cell without interpreting a printed mark as a number."""
    if value is None:
        return {"kind": "blank"}
    if isinstance(value, int) and not isinstance(value, bool):
        return {"kind": "numeric", "value": value}
    if isinstance(value, str) and value and value.strip() == value:
        return {"kind": "printed", "value": value}
    raise SetupContractError("HQ characteristics contain an invalid printed cell")


def _derive_opening_headquarters(
    selection: HotseatSelection,
    scenario_record: scenario_manifest.ScenarioRecord,
    source_document: dict[str, Any],
    bundle_manifest: dict[str, Any],
    oa_records: dict[str, dict[str, Any]],
    named_place_locations: dict[str, tuple[str, str]] | None,
    *,
    root: Path,
) -> dict[str, Any]:
    """Resolve direct HQ-counter-only openings with explicit OA strength.

    This first source-backed scope is Graziani's Offensive, Land-only. It does
    not promote the row to a setup requirement, expand OA children, derive a
    numeric maximum from printed notation, or establish stacking legality.
    """
    result: dict[str, Any] = {
        "schema_version": HOTSEAT_OPENING_HEADQUARTERS_SCHEMA_VERSION,
        "kind": "direct-fixed-hq-counter-only-opening-state",
        "units": [],
        "complete": False,
        "start_eligible": False,
    }
    if (
        selection.scenario_id != "scenario:grazianis-offensive"
        or selection.mode != "land-only"
    ):
        return result

    side_provenance = scenario_record.block_provenance.get("sides", {})
    axis_provenance = (
        side_provenance.get("axis", {}) if isinstance(side_provenance, dict) else {}
    )
    if (
        scenario_record.scenario_id != selection.scenario_id
        or axis_provenance.get("deployments") != selection.scenario_id
    ):
        return result

    placements_by_unit: dict[str, list[tuple[int, int, dict[str, Any], str]]] = {}
    unit_counts: dict[str, int] = {}
    for side in sorted(SIDES):
        side_document = source_document.get("sides", {}).get(side)
        rows = (
            side_document.get("deployments")
            if isinstance(side_document, dict)
            else None
        )
        if not isinstance(rows, list):
            continue
        for row_index, row in enumerate(rows):
            units = row.get("units") if isinstance(row, dict) else None
            if not isinstance(units, list):
                continue
            for unit_index, unit in enumerate(units):
                unit_id = unit.get("unit") if isinstance(unit, dict) else None
                if not isinstance(unit_id, str) or UNIT_ID.fullmatch(unit_id) is None:
                    continue
                unit_counts[unit_id] = unit_counts.get(unit_id, 0) + 1
                if side == "axis" and unit.get("alone") is True:
                    pointer = (
                        f"/sides/{side}/deployments/{row_index}/units/{unit_index}"
                    )
                    placements_by_unit.setdefault(unit_id, []).append(
                        (row_index, unit_index, row, pointer)
                    )

    scenario_path = str(_safe_source_path(scenario_record.source_file))
    scenario_ledger = _ledger_record(bundle_manifest, scenario_path)
    oa_path = "data/oa/it.json"
    _oa_bytes, oa_ledger = _verified_bundle_bytes(
        bundle_manifest, root, oa_path, "Italian organization table"
    )
    characteristics_path = "data/tables/unit-characteristics.json"
    _characteristics_bytes, characteristics_ledger = _verified_bundle_bytes(
        bundle_manifest, root, characteristics_path, "unit characteristics table"
    )
    map_path = MAP_HEXES_PATH
    _map_bytes, map_ledger = _verified_bundle_bytes(
        bundle_manifest, root, map_path, "map hex catalog"
    )
    places_path = MAP_PLACES_PATH
    _places_bytes, places_ledger = _verified_bundle_bytes(
        bundle_manifest, root, places_path, "named-place catalog"
    )
    rule_paths = [
        ("CNA1979:59.2", "rules/scenarios/00-reading-scenarios.md"),
        ("CNA1979:3.3", "rules/10-units-and-state.md"),
        ("CNA1979:3.31", "rules/10-units-and-state.md"),
        ("CNA1979:3.34", "rules/10-units-and-state.md"),
        ("CNA1979:3.5", "rules/10-units-and-state.md"),
    ]
    rule_sources: list[dict[str, str]] = []
    for reference, source_path in rule_paths:
        _rule_bytes, ledger = _verified_bundle_bytes(
            bundle_manifest, root, source_path, "headquarters source rule"
        )
        rule_sources.append(
            {"reference": reference, "path": source_path, "sha256": ledger["sha256"]}
        )

    projections: list[dict[str, Any]] = []
    for unit_id, placements in sorted(placements_by_unit.items()):
        if len(placements) != 1 or unit_counts.get(unit_id) != 1:
            continue
        _row_index, _unit_index, row, pointer = placements[0]
        unit_items = row.get("units")
        placement = row.get("placement")
        if not isinstance(unit_items, list) or not isinstance(placement, dict):
            continue
        unit_item = next(
            (
                item
                for item in unit_items
                if isinstance(item, dict) and item.get("unit") == unit_id
            ),
            None,
        )
        if unit_item is None or set(unit_item) != {"unit", "alone"}:
            continue
        location_id: str | None = None
        if (
            set(placement) == {"hexes"}
            and isinstance(placement["hexes"], list)
            and len(placement["hexes"]) == 1
            and isinstance(placement["hexes"][0], str)
            and HEX_ID.fullmatch(placement["hexes"][0])
        ):
            location_id = placement["hexes"][0]
        elif (
            set(placement) == {"place"}
            and isinstance(placement["place"], str)
            and named_place_locations is not None
            and placement["place"] in named_place_locations
        ):
            location_id = named_place_locations[placement["place"]][1]
        if location_id is None:
            continue

        record = oa_records.get(unit_id)
        if not isinstance(record, dict):
            continue
        payload = record.get("payload")
        characteristics = record.get("characteristics")
        weapon_refs = record.get("weapon_refs")
        toe = payload.get("toe") if isinstance(payload, dict) else None
        if (
            record.get("nation") != "it"
            or record.get("source_file") != oa_path
            or record.get("special_kind") is not None
            or not isinstance(payload, dict)
            or payload.get("arrives") != "deployed"
            or payload.get("parent") is not None
            or not isinstance(payload.get("id_code"), str)
            or not isinstance(payload.get("echelon"), str)
            or not payload["echelon"]
            or not isinstance(characteristics, dict)
            or characteristics.get("unit_type") != "Headquarters"
            or characteristics.get("equivalent") != "hq"
            or "max_toe" not in characteristics
            or "cpa" not in characteristics
            or "assign_note" not in characteristics
            or not isinstance(toe, list)
            or not toe
            or not isinstance(weapon_refs, list)
            or len(weapon_refs) != len(toe)
        ):
            continue

        current_toe_points = 0
        resolved_weapons: list[dict[str, Any]] = []
        for line, reference in zip(toe, weapon_refs, strict=True):
            if (
                not isinstance(line, dict)
                or set(line) != {"weapon", "points"}
                or not isinstance(line.get("weapon"), str)
                or not isinstance(line.get("points"), int)
                or isinstance(line.get("points"), bool)
                or line["points"] <= 0
                or not isinstance(reference, dict)
                or reference.get("source_name") != line["weapon"]
                or not isinstance(reference.get("weapon_id"), str)
                or not reference["weapon_id"].startswith("weapon:it:")
                or reference.get("points") != line["points"]
                or reference.get("disposition") != "resolved"
            ):
                resolved_weapons = []
                break
            current_toe_points += line["points"]
            resolved_weapons.append(
                {"weapon_id": reference["weapon_id"], "points": line["points"]}
            )
        if not resolved_weapons or current_toe_points <= 0:
            continue

        rating_fields = (
            "anti_air",
            "barrage",
            "anti_armour",
            "vulnerability",
            "armour_protection",
            "close_assault_offence",
            "close_assault_defence",
        )
        if any(field not in characteristics for field in rating_fields):
            continue
        projections.append(
            {
                "unit_id": unit_id,
                "side": "axis",
                "nation": "it",
                "location_id": location_id,
                "source_pointer": pointer,
                "scenario_scope": "headquarters-counter-only",
                "characteristics": {
                    "id_code": payload["id_code"],
                    "reference": f"unit-characteristics:it:{payload['id_code']}",
                    "unit_type": characteristics["unit_type"],
                    "equivalent": characteristics["equivalent"],
                    "echelon": payload["echelon"],
                    "cpa": _printed_cell_projection(characteristics["cpa"]),
                    "combat_ratings": {
                        field: _printed_cell_projection(characteristics[field])
                        for field in rating_fields
                    },
                    "maximum_toe": _printed_cell_projection(characteristics["max_toe"]),
                    "assignment_note": characteristics["assign_note"],
                },
                "organization": {
                    "assigned_parent": payload.get("parent"),
                    "formation_id": record.get("formation_id"),
                    "included_unit_ids": [unit_id],
                    "included_subordinate_unit_ids": [],
                },
                "strength": {
                    "status": "explicit-current",
                    "basis": "oa-explicit-toe-lines",
                    "current_toe_points": current_toe_points,
                    "weapon_system_points": resolved_weapons,
                },
                "source": {
                    "scenario_path": scenario_path,
                    "scenario_sha256": scenario_ledger["sha256"],
                    "oa_path": oa_path,
                    "oa_sha256": oa_ledger["sha256"],
                    "characteristics_path": characteristics_path,
                    "characteristics_sha256": characteristics_ledger["sha256"],
                    "map_path": map_path,
                    "map_sha256": map_ledger["sha256"],
                    "places_path": places_path,
                    "places_sha256": places_ledger["sha256"],
                    "rules": rule_sources,
                },
            }
        )

    result["units"] = projections
    return result


def _resolve_hotseat_initial_units(
    contract: dict[str, Any], bundle: dict[str, Any], root: Path
) -> dict[str, Any]:
    """Resolve the narrow, fully source-backed initial-unit subset."""
    contract_sha = contract.get("contract_sha256")
    selection = contract.get("selection")
    if (
        contract.get("schema_version")
        not in {
            HOTSEAT_CONTRACT_SCHEMA_VERSION,
            LEGACY_HOTSEAT_V9_SCHEMA_VERSION,
            LEGACY_HOTSEAT_V8_SCHEMA_VERSION,
            LEGACY_HOTSEAT_V6_SCHEMA_VERSION,
            LEGACY_HOTSEAT_V5_SCHEMA_VERSION,
        }
        or contract.get("initial_unit_state_schema_version")
        != HOTSEAT_INITIAL_UNIT_STATE_SCHEMA_VERSION
        or not isinstance(selection, dict)
        or not isinstance(contract_sha, str)
    ):
        raise SetupContractError(
            "initial-unit state requires a verified hotseat contract"
        )

    try:
        oa_manifest.check_output(
            root.resolve() / "docs/data/oa-manifest.json",
            root.resolve() / "vendor/cna/data",
        )
        catalog = oa_manifest.load_catalog(root.resolve() / "vendor/cna/data")
    except oa_manifest.OAManifestError as exc:
        raise SetupContractError(
            f"validated organization catalog is unavailable: {exc}"
        ) from exc
    if catalog.source_pin != bundle.get("source_pin"):
        raise SetupContractError(
            "organization catalog and content bundle source pins differ"
        )

    characteristic_bytes, characteristic_ledger = _verified_bundle_bytes(
        bundle,
        root,
        "data/tables/unit-characteristics.json",
        "unit characteristics table",
    )
    characteristic_document = _strict_json_bytes(
        characteristic_bytes, "unit characteristics table"
    )
    characteristic_rows = characteristic_document.get("rows")
    if not isinstance(characteristic_rows, list):
        raise SetupContractError("unit characteristics table has no rows")
    characteristic_by_id: dict[tuple[str, str], dict[str, Any]] = {}
    for row in characteristic_rows:
        key = (row.get("nation"), row.get("id_code")) if isinstance(row, dict) else None
        if key is None or key in characteristic_by_id:
            raise SetupContractError(
                "unit characteristics contain a duplicate or malformed key"
            )
        characteristic_by_id[key] = row

    oa_file_digests: dict[str, str] = {}
    for nation in sorted({record.nation for record in catalog.records}):
        path = f"data/oa/{nation}.json"
        _oa_bytes, ledger = _verified_bundle_bytes(
            bundle, root, path, f"{nation} organization table"
        )
        oa_file_digests[nation] = str(ledger["sha256"])

    record_by_id = {record.unit_id: record for record in catalog.records}
    child_counts: dict[str, int] = {}
    for record in catalog.records:
        parent = record.payload.get("parent")
        if isinstance(parent, str):
            child_counts[parent] = child_counts.get(parent, 0) + 1

    scenario_path = str(contract["source"]["path"])
    scenario_bytes, _scenario_ledger = _verified_bundle_bytes(
        bundle, root, scenario_path, "selected scenario source"
    )
    scenario_source = _strict_json_bytes(scenario_bytes, "selected scenario source")
    try:
        scenario_catalog = scenario_manifest.load_catalog(
            root.resolve() / "vendor/cna/data"
        )
    except scenario_manifest.ScenarioManifestError as exc:
        raise SetupContractError(
            f"validated scenario catalog is unavailable: {exc}"
        ) from exc
    if scenario_catalog.source_pin != bundle.get("source_pin"):
        raise SetupContractError(
            "scenario catalog and content bundle source pins differ"
        )
    scenario_record = next(
        (
            item
            for item in scenario_catalog.records
            if item.scenario_id == contract["selection"]["scenario_id"]
        ),
        None,
    )
    if scenario_record is None:
        raise SetupContractError(
            "selected scenario is absent from the validated catalog"
        )
    has_inherited_deployments = any(
        "inherited_block" in contract["side_inputs"][side]["coverage"]
        for side in sorted(SIDES)
    )
    scenario = (
        scenario_record.effective if has_inherited_deployments else scenario_source
    )
    unit_counts: dict[str, int] = {}
    for side in SIDES:
        side_document = scenario.get("sides", {}).get(side, {})
        rows = (
            side_document.get("deployments", [])
            if isinstance(side_document, dict)
            else []
        )
        if not isinstance(rows, list):
            raise SetupContractError("selected scenario deployments are malformed")
        for row in rows:
            members = row.get("units", []) if isinstance(row, dict) else []
            if not isinstance(members, list):
                continue
            for member in members:
                member_id = member.get("unit") if isinstance(member, dict) else None
                if isinstance(member_id, str):
                    unit_counts[member_id] = unit_counts.get(member_id, 0) + 1

    initial_units: list[dict[str, Any]] = []
    for side in sorted(SIDES):
        side_contract = contract["side_inputs"][side]
        for requirement in side_contract["requirements"]:
            if requirement["location"]["kind"] != "fixed-hex":
                continue
            unit_id = requirement["unit_id"]
            record = record_by_id.get(unit_id)
            if record is None:
                continue
            mark = record.payload.get("toe_mark")
            if not isinstance(mark, str) or not mark.startswith("U@"):
                continue
            if unit_counts.get(unit_id) != 1:
                raise SetupContractError(
                    "initial-unit identity is repeated in the scenario source"
                )
            char_key = (record.nation, str(record.payload.get("id_code")))
            characteristic = characteristic_by_id.get(char_key)
            if characteristic is None:
                raise SetupContractError("initial-unit characteristics row is absent")
            projection = _derive_initial_unit_projection(
                requirement,
                record,
                characteristic,
                child_count=child_counts.get(unit_id, 0),
                source_digest=oa_file_digests[record.nation],
                characteristics_digest=str(characteristic_ledger["sha256"]),
            )
            if projection is not None:
                initial_units.append(projection)

    return {
        "schema_version": HOTSEAT_INITIAL_UNIT_STATE_SCHEMA_VERSION,
        "scenario_id": selection["scenario_id"],
        "mode": selection["mode"],
        "contract_sha256": contract_sha,
        "bundle_id": bundle["bundle_id"],
        "units": initial_units,
    }


def _resolve_hotseat_initial_supplies(
    contract: dict[str, Any], bundle: dict[str, Any], root: Path
) -> dict[str, Any]:
    """Resolve unambiguous fixed Land-only opening-supply rows.

    Ordinary rows must identify one fixed regular supply unit. One complete
    source-forced fixed group above the per-hex cap is supported separately
    with §59.65 provenance. The current schema also resolves only the exact
    eight-counter Tripoli holding-box row. Other boxes, pooled, ranged, dummy,
    and other grouped rows remain unresolved. This is immutable opening stock,
    not a supply-use or convoy operation.
    """
    selection = contract.get("selection")
    contract_sha = contract.get("contract_sha256")
    contract_version = contract.get("schema_version")
    supply_schema_version = contract.get("initial_supply_state_schema_version")
    legacy_supply_contract = (
        contract_version
        in {
            LEGACY_HOTSEAT_V9_SCHEMA_VERSION,
            LEGACY_HOTSEAT_V8_SCHEMA_VERSION,
            LEGACY_HOTSEAT_V7_SCHEMA_VERSION,
            LEGACY_HOTSEAT_V6_SCHEMA_VERSION,
            HOTSEAT_CONTRACT_SCHEMA_VERSION,
        }
        and supply_schema_version == LEGACY_HOTSEAT_INITIAL_SUPPLY_STATE_SCHEMA_VERSION
    )
    current_supply_contract = (
        contract_version == HOTSEAT_CONTRACT_SCHEMA_VERSION
        and supply_schema_version
        in {
            LEGACY_HOTSEAT_V10_INITIAL_SUPPLY_STATE_SCHEMA_VERSION,
            3,
            LEGACY_HOTSEAT_V10_TRIPOLI_SUPPLY_STATE_SCHEMA_VERSION,
            HOTSEAT_INITIAL_SUPPLY_STATE_SCHEMA_VERSION,
        }
    )
    resolves_axis_fixed_named_supply = (
        contract_version == HOTSEAT_CONTRACT_SCHEMA_VERSION
        and supply_schema_version
        in {
            3,
            LEGACY_HOTSEAT_V10_TRIPOLI_SUPPLY_STATE_SCHEMA_VERSION,
            HOTSEAT_INITIAL_SUPPLY_STATE_SCHEMA_VERSION,
        }
        and isinstance(selection, dict)
        and selection.get("scenario_id") == "scenario:grazianis-offensive"
    )
    resolution_schema_version = (
        supply_schema_version
        if supply_schema_version
        in {
            LEGACY_HOTSEAT_V10_INITIAL_SUPPLY_STATE_SCHEMA_VERSION,
            3,
            LEGACY_HOTSEAT_V10_TRIPOLI_SUPPLY_STATE_SCHEMA_VERSION,
            HOTSEAT_INITIAL_SUPPLY_STATE_SCHEMA_VERSION,
            LEGACY_HOTSEAT_INITIAL_SUPPLY_STATE_SCHEMA_VERSION,
        }
        else HOTSEAT_INITIAL_SUPPLY_STATE_SCHEMA_VERSION
    )
    if (
        not (legacy_supply_contract or current_supply_contract)
        or not isinstance(selection, dict)
        or not isinstance(contract_sha, str)
    ):
        return {
            "schema_version": resolution_schema_version,
            "scenario_id": selection.get("scenario_id")
            if isinstance(selection, dict)
            else "",
            "mode": selection.get("mode") if isinstance(selection, dict) else "",
            "contract_sha256": contract_sha if isinstance(contract_sha, str) else "",
            "bundle_id": bundle.get("bundle_id", ""),
            "complete": False,
            "units": [],
        }

    if selection.get("mode") != "land-only":
        return {
            "schema_version": resolution_schema_version,
            "scenario_id": selection["scenario_id"],
            "mode": selection["mode"],
            "contract_sha256": contract_sha,
            "bundle_id": bundle["bundle_id"],
            "complete": False,
            "units": [],
        }

    scenario_path = str(contract["source"]["path"])
    scenario_bytes, scenario_ledger = _verified_bundle_bytes(
        bundle, root, scenario_path, "selected scenario source"
    )
    scenario = _strict_json_bytes(scenario_bytes, "selected scenario source")
    abstractions = scenario.get("abstractions")
    block = (
        abstractions.get("air_and_logistics")
        if isinstance(abstractions, dict)
        else None
    )
    if not isinstance(block, dict) or "CNA1979:60.92" not in block.get("sources", []):
        return {
            "schema_version": resolution_schema_version,
            "scenario_id": selection["scenario_id"],
            "mode": selection["mode"],
            "contract_sha256": contract_sha,
            "bundle_id": bundle["bundle_id"],
            "complete": False,
            "units": [],
        }

    replacement = block.get("replaces")
    added = block.get("adds", {})
    if not isinstance(replacement, dict) or not isinstance(added, dict):
        raise SetupContractError("Land-only supply side rows are malformed")
    cw_replacement = replacement.get("cw") if isinstance(replacement, dict) else None
    cw_added = added.get("cw") if isinstance(added, dict) else {}
    replacement_rows = (
        cw_replacement.get("supply") if isinstance(cw_replacement, dict) else None
    )
    added_rows = cw_added.get("supply", []) if isinstance(cw_added, dict) else None
    if not isinstance(replacement_rows, list) or not isinstance(added_rows, list):
        raise SetupContractError("Land-only Commonwealth supply rows are malformed")
    all_source_supply_rows: list[list[Any]] = []
    for side_rows in (replacement, added):
        if not isinstance(side_rows, dict):
            continue
        for side_data in side_rows.values():
            if not isinstance(side_data, dict):
                return {
                    "schema_version": resolution_schema_version,
                    "scenario_id": selection["scenario_id"],
                    "mode": selection["mode"],
                    "contract_sha256": contract_sha,
                    "bundle_id": bundle["bundle_id"],
                    "complete": False,
                    "units": [],
                }
            rows = side_data.get("supply", [])
            if not isinstance(rows, list):
                return {
                    "schema_version": resolution_schema_version,
                    "scenario_id": selection["scenario_id"],
                    "mode": selection["mode"],
                    "contract_sha256": contract_sha,
                    "bundle_id": bundle["bundle_id"],
                    "complete": False,
                    "units": [],
                }
            all_source_supply_rows.append(rows)

    named_places = _verified_single_cell_named_places(bundle, root)
    map_places_bytes, places_ledger = _verified_bundle_bytes(
        bundle, root, MAP_PLACES_PATH, "bundle-bound named place catalog"
    )
    map_hexes_bytes, map_ledger = _verified_bundle_bytes(
        bundle, root, MAP_HEXES_PATH, "bundle-bound map hex catalog"
    )
    place_document = _strict_json_bytes(
        map_places_bytes, "bundle-bound named place catalog"
    )
    hex_document = _strict_json_bytes(map_hexes_bytes, "bundle-bound map hex catalog")
    places_by_id = {row["id"]: row for row in place_document["places"]}
    hexes_by_id = {row["id"]: row for row in hex_document["hexes"]}

    candidates: list[tuple[int, dict[str, Any], str, dict[str, Any]]] = []
    for index, row in enumerate(replacement_rows):
        if not isinstance(row, dict):
            raise SetupContractError("Land-only Commonwealth supply row is malformed")
        placement = row.get("placement")
        if (
            row.get("kind") == "supply-unit"
            and row.get("count") == 1
            and not isinstance(row.get("count"), bool)
            and isinstance(row.get("ammo"), int)
            and not isinstance(row.get("ammo"), bool)
            and isinstance(row.get("fuel"), int)
            and not isinstance(row.get("fuel"), bool)
            and row["ammo"] >= 0
            and row["ammo"] <= 40
            and row["fuel"] >= 0
            and row["fuel"] <= 60
            and (row["ammo"] > 0 or row["fuel"] > 0)
            and set(row) == {"placement", "kind", "count", "ammo", "fuel"}
            and isinstance(placement, dict)
            and set(placement) == {"place"}
            and isinstance(placement["place"], str)
        ):
            place_id = placement["place"]
            resolved = named_places.get(place_id)
            place = places_by_id.get(place_id)
            if resolved is None or place is None or place.get("hexes") is not None:
                continue
            candidates.append((index, row, place_id, place))

    # Do not choose among several source rows for the ordinary one-counter path.
    if len(candidates) != 1:
        return {
            "schema_version": resolution_schema_version,
            "scenario_id": selection["scenario_id"],
            "mode": selection["mode"],
            "contract_sha256": contract_sha,
            "bundle_id": bundle["bundle_id"],
            "complete": False,
            "units": [],
        }

    index, row, place_id, place = candidates[0]
    _place_name, location_id = named_places[place_id]
    cell = hexes_by_id.get(location_id)
    if (
        not isinstance(cell, dict)
        or cell.get("id") != location_id
        or cell.get("sheet") != location_id[0]
        or location_id not in _hotseat_fixed_hex_ids(contract)
        or place.get("hex") != location_id
        or not isinstance(place.get("kind"), str)
        or not isinstance(cell.get("terrain"), str)
    ):
        return {
            "schema_version": resolution_schema_version,
            "scenario_id": selection["scenario_id"],
            "mode": selection["mode"],
            "contract_sha256": contract_sha,
            "bundle_id": bundle["bundle_id"],
            "complete": False,
            "units": [],
        }

    limit = 5 if place["kind"] == "major-city" else 3
    occupied = 1
    for rows in (replacement_rows, added_rows):
        for other_index, other in enumerate(rows):
            if rows is replacement_rows and other_index == index:
                continue
            if not isinstance(other, dict) or other.get("kind") not in {
                "supply-unit",
                "dummy-supply-unit",
            }:
                continue
            other_count = other.get("count")
            if (
                not isinstance(other_count, int)
                or isinstance(other_count, bool)
                or other_count < 1
            ):
                return {
                    "schema_version": resolution_schema_version,
                    "scenario_id": selection["scenario_id"],
                    "mode": selection["mode"],
                    "contract_sha256": contract_sha,
                    "bundle_id": bundle["bundle_id"],
                    "complete": False,
                    "units": [],
                }
            placement = other.get("placement")
            if not isinstance(placement, dict):
                return {
                    "schema_version": resolution_schema_version,
                    "scenario_id": selection["scenario_id"],
                    "mode": selection["mode"],
                    "contract_sha256": contract_sha,
                    "bundle_id": bundle["bundle_id"],
                    "complete": False,
                    "units": [],
                }
            if set(placement) == {"place"} and isinstance(placement["place"], str):
                other_place = places_by_id.get(placement["place"])
                if other_place is None:
                    return {
                        "schema_version": resolution_schema_version,
                        "scenario_id": selection["scenario_id"],
                        "mode": selection["mode"],
                        "contract_sha256": contract_sha,
                        "bundle_id": bundle["bundle_id"],
                        "complete": False,
                        "units": [],
                    }
                other_place_hexes = other_place.get("hexes", [other_place.get("hex")])
                if not isinstance(other_place_hexes, list) or any(
                    not isinstance(hex_id, str) for hex_id in other_place_hexes
                ):
                    return {
                        "schema_version": resolution_schema_version,
                        "scenario_id": selection["scenario_id"],
                        "mode": selection["mode"],
                        "contract_sha256": contract_sha,
                        "bundle_id": bundle["bundle_id"],
                        "complete": False,
                        "units": [],
                    }
                if location_id in other_place_hexes:
                    occupied += other_count
            elif set(placement) == {"hexes"} and isinstance(placement["hexes"], list):
                if location_id in placement["hexes"]:
                    occupied += other_count
            elif (
                set(placement) == {"box"}
                or isinstance(placement.get("sheets"), list)
                and location_id[0] not in placement["sheets"]
            ):
                continue
            else:
                return {
                    "schema_version": resolution_schema_version,
                    "scenario_id": selection["scenario_id"],
                    "mode": selection["mode"],
                    "contract_sha256": contract_sha,
                    "bundle_id": bundle["bundle_id"],
                    "complete": False,
                    "units": [],
                }
    if occupied > limit:
        return {
            "schema_version": resolution_schema_version,
            "scenario_id": selection["scenario_id"],
            "mode": selection["mode"],
            "contract_sha256": contract_sha,
            "bundle_id": bundle["bundle_id"],
            "complete": False,
            "units": [],
        }

    supply_id = f"starting-supply-cw-replaces-{index}-1"
    pointer = f"/abstractions/air_and_logistics/replaces/cw/supply/{index}"
    resolved_units = [
        {
            "inventory_id": supply_id,
            "owner": "cw",
            "kind": "regular-supply-unit",
            "location_kind": "hex",
            "location_id": location_id,
            "place_id": place_id,
            "place_kind": place["kind"],
            "terrain": cell["terrain"],
            "ammo_points": row["ammo"],
            "fuel_points": row["fuel"],
            "supply_limit": limit,
            "source_pointer": pointer,
            "source": {
                "scenario_path": scenario_path,
                "scenario_sha256": scenario_ledger["sha256"],
                "places_path": MAP_PLACES_PATH,
                "places_sha256": places_ledger["sha256"],
                "map_path": MAP_HEXES_PATH,
                "map_sha256": map_ledger["sha256"],
            },
        }
    ]
    if current_supply_contract:
        resolved_units.extend(
            _resolve_hotseat_forced_fixed_supply_groups(
                replacement_rows,
                all_source_supply_rows,
                places_by_id,
                hexes_by_id,
                named_places,
                scenario_path,
                scenario_ledger["sha256"],
                places_ledger["sha256"],
                map_ledger["sha256"],
            )
        )
    if resolves_axis_fixed_named_supply:
        axis_replacement = replacement.get("axis")
        axis_rows = (
            axis_replacement.get("supply")
            if isinstance(axis_replacement, dict)
            else None
        )
        if isinstance(axis_rows, list):
            resolved_units.extend(
                _resolve_hotseat_axis_fixed_named_supply_groups(
                    axis_rows,
                    all_source_supply_rows,
                    places_by_id,
                    hexes_by_id,
                    named_places,
                    scenario_path,
                    scenario_ledger["sha256"],
                    places_ledger["sha256"],
                    map_ledger["sha256"],
                )
            )
            if supply_schema_version in {
                LEGACY_HOTSEAT_V10_TRIPOLI_SUPPLY_STATE_SCHEMA_VERSION,
                HOTSEAT_INITIAL_SUPPLY_STATE_SCHEMA_VERSION,
            }:
                resolved_units.extend(
                    _resolve_hotseat_axis_tripoli_box_supply(
                        axis_rows,
                        scenario_path,
                        scenario_ledger["sha256"],
                        places_ledger["sha256"],
                        map_ledger["sha256"],
                    )
                )
            if supply_schema_version == HOTSEAT_INITIAL_SUPPLY_STATE_SCHEMA_VERSION:
                resolved_units.extend(
                    _resolve_hotseat_axis_fixed_hex_supply(
                        axis_rows,
                        all_source_supply_rows,
                        places_by_id,
                        hexes_by_id,
                        scenario_path,
                        scenario_ledger["sha256"],
                        places_ledger["sha256"],
                        map_ledger["sha256"],
                    )
                )
    if supply_schema_version not in {
        LEGACY_HOTSEAT_V10_TRIPOLI_SUPPLY_STATE_SCHEMA_VERSION,
        HOTSEAT_INITIAL_SUPPLY_STATE_SCHEMA_VERSION,
    }:
        # Preserve the exact prior v1-v3 serialized form for replay. The
        # tagged location field is introduced with the v4 box support.
        for unit in resolved_units:
            unit.pop("location_kind", None)
    return {
        "schema_version": resolution_schema_version,
        "scenario_id": selection["scenario_id"],
        "mode": selection["mode"],
        "contract_sha256": contract_sha,
        "bundle_id": bundle["bundle_id"],
        "complete": False,
        "units": resolved_units,
    }


def _resolve_hotseat_axis_fixed_named_supply_groups(
    replacement_rows: list[Any],
    all_source_supply_rows: list[list[Any]],
    places_by_id: dict[str, dict[str, Any]],
    hexes_by_id: dict[str, dict[str, Any]],
    named_places: dict[str, tuple[str, str]],
    scenario_path: str,
    scenario_sha256: str,
    places_sha256: str,
    map_sha256: str,
) -> list[dict[str, Any]]:
    """Resolve the source-fixed Axis city stocks in Graziani's Land-only setup.

    Only complete, single-place, non-pooled rows below the ordinary §32.11
    limit are expanded. Ranged, off-map, dummy, and incomplete rows remain
    unresolved; this never grants a setup-overfill exception.
    """
    fixed_places = {"tobruk", "bardia", "benghazi"}
    candidate_rows: dict[str, list[tuple[int, dict[str, Any]]]] = {
        place_id: [] for place_id in fixed_places
    }
    for index, row in enumerate(replacement_rows):
        if not isinstance(row, dict):
            continue
        placement = row.get("placement")
        if (
            isinstance(placement, dict)
            and set(placement) == {"place"}
            and isinstance(placement["place"], str)
            and placement["place"] in fixed_places
        ):
            candidate_rows[placement["place"]].append((index, row))

    result: list[dict[str, Any]] = []
    for place_id in ("tobruk", "bardia", "benghazi"):
        candidates = candidate_rows[place_id]
        if len(candidates) != 1:
            continue
        index, row = candidates[0]
        if (
            row.get("kind") != "supply-unit"
            or set(row) != {"placement", "kind", "count", "ammo", "fuel"}
            or not isinstance(row.get("count"), int)
            or isinstance(row.get("count"), bool)
            or not 1 <= row["count"] <= 5
            or not isinstance(row.get("ammo"), int)
            or isinstance(row.get("ammo"), bool)
            or not 0 <= row["ammo"] <= 40
            or not isinstance(row.get("fuel"), int)
            or isinstance(row.get("fuel"), bool)
            or not 0 <= row["fuel"] <= 60
            or row["ammo"] == 0
            and row["fuel"] == 0
        ):
            continue

        place = places_by_id.get(place_id)
        resolved = named_places.get(place_id)
        if place is None or resolved is None or place.get("hexes") is not None:
            continue
        location_id = resolved[1]
        cell = hexes_by_id.get(location_id)
        if (
            place.get("hex") != location_id
            or place.get("kind") != "major-city"
            or not isinstance(cell, dict)
            or cell.get("id") != location_id
            or cell.get("sheet") != location_id[0]
            or cell.get("terrain") != "major-city"
            or cell.get("settlement") != "major-city"
        ):
            continue

        occupied = 0
        overlapping_row_is_unresolved = False
        for rows in all_source_supply_rows:
            for other_index, other in enumerate(rows):
                if rows is replacement_rows and other_index == index:
                    continue
                if not isinstance(other, dict) or other.get("kind") not in {
                    "supply-unit",
                    "dummy-supply-unit",
                }:
                    continue
                placement = other.get("placement")
                if not isinstance(placement, dict):
                    continue
                other_locations: list[str] | None = None
                if set(placement) == {"place"} and isinstance(placement["place"], str):
                    other_place = places_by_id.get(placement["place"])
                    if other_place is None:
                        overlapping_row_is_unresolved = True
                        break
                    places = other_place.get("hexes", [other_place.get("hex")])
                    if not isinstance(places, list) or any(
                        not isinstance(hex_id, str) for hex_id in places
                    ):
                        overlapping_row_is_unresolved = True
                        break
                    other_locations = places
                elif set(placement) == {"hexes"} and isinstance(
                    placement["hexes"], list
                ):
                    if any(
                        not isinstance(hex_id, str) for hex_id in placement["hexes"]
                    ):
                        overlapping_row_is_unresolved = True
                        break
                    other_locations = placement["hexes"]
                elif (
                    set(placement) == {"box"}
                    or "sheets" in placement
                    or "air_facility" in placement
                ):
                    # These source rows are not a fixed on-map location.
                    continue
                else:
                    # A non-fixed placement is still pending, not current stock.
                    continue
                if location_id in other_locations:
                    other_count = other.get("count", 1)
                    if (
                        not isinstance(other_count, int)
                        or isinstance(other_count, bool)
                        or other_count < 1
                    ):
                        overlapping_row_is_unresolved = True
                        break
                    occupied += other_count
            if overlapping_row_is_unresolved:
                break
        if overlapping_row_is_unresolved or occupied + row["count"] > 5:
            continue

        pointer = f"/abstractions/air_and_logistics/replaces/axis/supply/{index}"
        for group_index in range(1, row["count"] + 1):
            supply = {
                "inventory_id": f"starting-supply-axis-replaces-{index}-{group_index}",
                "owner": "axis",
                "kind": "regular-supply-unit",
                "location_kind": "hex",
                "location_id": location_id,
                "place_id": place_id,
                "place_kind": place["kind"],
                "terrain": cell["terrain"],
                "ammo_points": row["ammo"],
                "fuel_points": row["fuel"],
                "supply_limit": 5,
                "source_pointer": pointer,
                "source": {
                    "scenario_path": scenario_path,
                    "scenario_sha256": scenario_sha256,
                    "places_path": MAP_PLACES_PATH,
                    "places_sha256": places_sha256,
                    "map_path": MAP_HEXES_PATH,
                    "map_sha256": map_sha256,
                },
            }
            if row["count"] > 1:
                supply["source_group_count"] = row["count"]
                supply["source_group_index"] = group_index
            result.append(supply)
    return result


def _resolve_hotseat_axis_tripoli_box_supply(
    replacement_rows: list[Any],
    scenario_path: str,
    scenario_sha256: str,
    places_sha256: str,
    map_sha256: str,
) -> list[dict[str, Any]]:
    """Resolve only the directly authored eight-counter Tripoli box stock.

    A holding box is a typed off-map node, not a map cell. The source's exact
    eight-counter row and the printed no-capacity box rule are retained; this
    does not resolve any other box or any transport/arrival state.
    """
    candidates = [
        (index, row)
        for index, row in enumerate(replacement_rows)
        if isinstance(row, dict)
        and isinstance(row.get("placement"), dict)
        and row["placement"] == {"box": "tripoli"}
    ]
    if len(candidates) != 1:
        return []
    index, row = candidates[0]
    if row != {
        "placement": {"box": "tripoli"},
        "kind": "supply-unit",
        "count": 8,
        "ammo": 5,
        "fuel": 60,
    }:
        return []

    pointer = f"/abstractions/air_and_logistics/replaces/axis/supply/{index}"
    source = {
        "scenario_path": scenario_path,
        "scenario_sha256": scenario_sha256,
        "places_path": MAP_PLACES_PATH,
        "places_sha256": places_sha256,
        "map_path": MAP_HEXES_PATH,
        "map_sha256": map_sha256,
    }
    return [
        {
            "inventory_id": f"starting-supply-axis-replaces-{index}-{group_index}",
            "owner": "axis",
            "kind": "regular-supply-unit",
            "location_kind": "holding-box",
            "location_id": "tripoli",
            "place_id": "tripoli",
            "place_kind": "holding-box",
            "terrain": "off-map",
            "ammo_points": 5,
            "fuel_points": 60,
            "supply_limit": 0,
            "source_pointer": pointer,
            "source_group_count": 8,
            "source_group_index": group_index,
            "source": source,
        }
        for group_index in range(1, 9)
    ]


def _resolve_hotseat_axis_fixed_hex_supply(
    replacement_rows: list[Any],
    all_source_supply_rows: list[list[Any]],
    places_by_id: dict[str, dict[str, Any]],
    hexes_by_id: dict[str, dict[str, Any]],
    scenario_path: str,
    scenario_sha256: str,
    places_sha256: str,
    map_sha256: str,
) -> list[dict[str, Any]]:
    """Resolve the one directly fixed C0716 Axis regular-supply counter.

    This exact one-counter row is kept separate from the unresolved ranged
    dumps and dummy groups. Its ordinary three-counter non-city limit is
    checked against other fully fixed rows before it is admitted.
    """
    candidates = [
        (index, row)
        for index, row in enumerate(replacement_rows)
        if isinstance(row, dict)
        and isinstance(row.get("placement"), dict)
        and row["placement"] == {"hexes": ["C0716"]}
    ]
    if len(candidates) != 1:
        return []
    index, row = candidates[0]
    if row != {
        "placement": {"hexes": ["C0716"]},
        "kind": "supply-unit",
        "count": 1,
        "ammo": 20,
        "fuel": 6,
    }:
        return []

    place_id = "el-qaqa"
    place = places_by_id.get(place_id)
    location_id = "C0716"
    cell = hexes_by_id.get(location_id)
    if (
        not isinstance(place, dict)
        or place.get("id") != place_id
        or place.get("hex") != location_id
        or place.get("kind") != "oasis"
        or place.get("hexes") is not None
        or not isinstance(cell, dict)
        or cell.get("id") != location_id
        or cell.get("sheet") != "C"
        or cell.get("terrain") != "clear"
        or cell.get("settlement") != "oasis"
    ):
        return []

    occupied = 0
    for rows in all_source_supply_rows:
        for other in rows:
            if other is row or not isinstance(other, dict):
                continue
            if other.get("kind") != "supply-unit":
                continue
            placement = other.get("placement")
            if not isinstance(placement, dict):
                return []
            other_locations: list[str] | None = None
            if set(placement) == {"place"} and isinstance(placement["place"], str):
                other_place = places_by_id.get(placement["place"])
                if other_place is None:
                    return []
                place_hexes = other_place.get("hexes", [other_place.get("hex")])
                if not isinstance(place_hexes, list) or any(
                    not isinstance(hex_id, str) for hex_id in place_hexes
                ):
                    return []
                other_locations = place_hexes
            elif set(placement) == {"hexes"} and isinstance(placement["hexes"], list):
                if any(not isinstance(hex_id, str) for hex_id in placement["hexes"]):
                    return []
                other_locations = placement["hexes"]
            elif set(placement) == {"box"} or isinstance(placement.get("sheets"), list):
                # An off-map or player-ranged row has no fixed opening hex.
                continue
            else:
                return []

            if location_id in other_locations:
                count = other.get("count")
                if type(count) is not int or count < 1:
                    return []
                occupied += count

    if occupied + row["count"] > 3:
        return []

    pointer = f"/abstractions/air_and_logistics/replaces/axis/supply/{index}"
    return [
        {
            "inventory_id": f"starting-supply-axis-replaces-{index}-1",
            "owner": "axis",
            "kind": "regular-supply-unit",
            "location_kind": "hex",
            "location_id": location_id,
            "place_id": place_id,
            "place_kind": place["kind"],
            "terrain": cell["terrain"],
            "ammo_points": row["ammo"],
            "fuel_points": row["fuel"],
            "supply_limit": 3,
            "source_pointer": pointer,
            "source": {
                "scenario_path": scenario_path,
                "scenario_sha256": scenario_sha256,
                "places_path": MAP_PLACES_PATH,
                "places_sha256": places_sha256,
                "map_path": MAP_HEXES_PATH,
                "map_sha256": map_sha256,
            },
        }
    ]


def _resolve_hotseat_forced_fixed_supply_groups(
    replacement_rows: list[Any],
    all_source_supply_rows: list[list[Any]],
    places_by_id: dict[str, dict[str, Any]],
    hexes_by_id: dict[str, dict[str, Any]],
    named_places: dict[str, tuple[str, str]],
    scenario_path: str,
    scenario_sha256: str,
    places_sha256: str,
    map_sha256: str,
) -> list[dict[str, Any]]:
    """Resolve exact, source-forced fixed supply stacks above the §32.11 cap.

    A multi-counter row is admitted only when its source names one unique
    single-hex place, its own count is the complete forced overfill, and no
    other source row can occupy that hex. The §59.65 provenance is retained
    on every counter so ordinary later additions remain subject to the cap.
    """
    result: list[dict[str, Any]] = []
    candidates: list[tuple[int, dict[str, Any], str, dict[str, Any], str]] = []
    for index, row in enumerate(replacement_rows):
        if not isinstance(row, dict) or set(row) != {
            "placement",
            "kind",
            "count",
            "ammo",
            "fuel",
        }:
            continue
        placement = row.get("placement")
        count = row.get("count")
        ammo = row.get("ammo")
        fuel = row.get("fuel")
        if (
            row.get("kind") != "supply-unit"
            or type(count) is not int
            or not 1 <= count <= 5
            or type(ammo) is not int
            or not 0 <= ammo <= 40
            or type(fuel) is not int
            or not 0 <= fuel <= 60
            or ammo == 0
            and fuel == 0
            or not isinstance(placement, dict)
            or set(placement) != {"place"}
            or not isinstance(placement["place"], str)
        ):
            continue
        place_id = placement["place"]
        resolved = named_places.get(place_id)
        place = places_by_id.get(place_id)
        if resolved is None or place is None or place.get("hexes") is not None:
            continue
        location_id = resolved[1]
        cell = hexes_by_id.get(location_id)
        if (
            not isinstance(cell, dict)
            or place.get("hex") != location_id
            or cell.get("id") != location_id
            or cell.get("sheet") != location_id[0]
            or not isinstance(place.get("kind"), str)
            or not isinstance(cell.get("terrain"), str)
        ):
            continue
        limit = 5 if place["kind"] == "major-city" else 3
        if count > limit:
            candidates.append((index, row, place_id, place, location_id))

    # Keep this source coverage deliberately narrow until other forced groups
    # have their own compiled evidence and tests.
    if len(candidates) != 1:
        return result

    index, row, place_id, place, location_id = candidates[0]
    occupied_by_other_rows = 0
    for rows in all_source_supply_rows:
        for other in rows:
            if other is row:
                continue
            if not isinstance(other, dict) or other.get("kind") not in {
                "supply-unit",
                "dummy-supply-unit",
            }:
                continue
            other_count = other.get("count")
            placement = other.get("placement")
            if (
                type(other_count) is not int
                or other_count < 1
                or not isinstance(placement, dict)
            ):
                return result
            if set(placement) == {"place"} and isinstance(placement["place"], str):
                other_place = places_by_id.get(placement["place"])
                if other_place is None:
                    return result
                other_hexes = other_place.get("hexes", [other_place.get("hex")])
                if not isinstance(other_hexes, list) or any(
                    not isinstance(hex_id, str) for hex_id in other_hexes
                ):
                    return result
                if location_id in other_hexes:
                    occupied_by_other_rows += other_count
            elif set(placement) == {"hexes"} and isinstance(placement["hexes"], list):
                if any(not isinstance(hex_id, str) for hex_id in placement["hexes"]):
                    return result
                if location_id in placement["hexes"]:
                    occupied_by_other_rows += other_count
            elif set(placement) == {"box"} or (
                isinstance(placement.get("sheets"), list)
                and location_id[0] not in placement["sheets"]
            ):
                continue
            elif (
                isinstance(placement.get("sheets"), list)
                and placement.get("west_of") == location_id
            ):
                # A placement strictly west of the named endpoint cannot use
                # that endpoint itself.
                continue
            else:
                return result

    limit = 5 if place["kind"] == "major-city" else 3
    count = row["count"]
    if count <= limit or occupied_by_other_rows != 0:
        return result
    pointer = f"/abstractions/air_and_logistics/replaces/cw/supply/{index}"
    for ordinal in range(1, count + 1):
        result.append(
            {
                "inventory_id": f"starting-supply-cw-replaces-{index}-{ordinal}",
                "owner": "cw",
                "kind": "regular-supply-unit",
                "location_kind": "hex",
                "location_id": location_id,
                "place_id": place_id,
                "place_kind": place["kind"],
                "terrain": hexes_by_id[location_id]["terrain"],
                "ammo_points": row["ammo"],
                "fuel_points": row["fuel"],
                "supply_limit": limit,
                "source_pointer": pointer,
                "source_group_count": count,
                "source_group_index": ordinal,
                "forced_setup_rule": "CNA1979:59.65",
                "source": {
                    "scenario_path": scenario_path,
                    "scenario_sha256": scenario_sha256,
                    "places_path": MAP_PLACES_PATH,
                    "places_sha256": places_sha256,
                    "map_path": MAP_HEXES_PATH,
                    "map_sha256": map_sha256,
                },
            }
        )
    return result


def _resolve_hotseat_scheduled_opening_arrivals(
    contract: dict[str, Any], bundle: dict[str, Any], root: Path
) -> dict[str, Any]:
    """Bind later land arrivals to directly fixed opening rows, without applying them."""
    selection = contract["selection"]
    scenario_id = selection["scenario_id"]
    mode = selection["mode"]
    result: dict[str, Any] = {
        "schema_version": 1,
        "scenario_id": scenario_id,
        "mode": mode,
        "contract_sha256": contract["contract_sha256"],
        "bundle_id": bundle["bundle_id"],
        "source_pin": dict(bundle["source_pin"]),
        "supported": mode == "land-only",
        "scenario_start": None,
        "events": [],
    }
    # This narrow consumer is intentionally limited to the already qualified
    # Land-only setup path. Other modes keep their schedule catalog untouched.
    if mode != "land-only":
        return result

    scenario_path = contract["source"]["path"]
    scenario_bytes, scenario_ledger = _verified_bundle_bytes(
        bundle, root, scenario_path, "selected scenario source"
    )
    if scenario_ledger["sha256"] != contract["source"]["sha256"]:
        raise SetupContractError(
            "scheduled-arrival scenario pin differs from setup contract"
        )
    scenario = _strict_json_bytes(scenario_bytes, "selected scenario source")
    start = scenario.get("start") if isinstance(scenario, dict) else None
    if (
        not isinstance(start, dict)
        or type(start.get("game_turn")) is not int
        or type(start.get("opstage")) is not int
        or start["game_turn"] < 1
        or start["opstage"] not in (1, 2, 3)
    ):
        raise SetupContractError("scheduled-arrival scenario start is unsupported")
    start_time = (start["game_turn"], start["opstage"])
    result["scenario_start"] = {
        "game_turn": start_time[0],
        "opstage": start_time[1],
    }

    try:
        schedule = schedule_manifest.load_catalog(
            root / "vendor/cna/data",
            source_hashes_path=root / "docs/evidence/P00-02-source-file-hashes.csv",
            rule_root=root / "vendor/cna",
        )
        oa_catalog = oa_manifest.load_catalog(data_dir=root / "vendor/cna/data")
    except (
        schedule_manifest.ScheduleManifestError,
        oa_manifest.OAManifestError,
    ) as exc:
        raise SetupContractError(
            f"scheduled-arrival source catalog is unavailable: {exc}"
        ) from exc
    if (
        schedule.source_pin != bundle["source_pin"]
        or oa_catalog.source_pin != bundle["source_pin"]
    ):
        raise SetupContractError(
            "scheduled-arrival catalogs and content bundle source pins differ"
        )

    schedule_path = "data/tables/reinforcement-schedule.json"
    schedule_bytes, schedule_ledger = _verified_bundle_bytes(
        bundle, root, schedule_path, "land reinforcement schedule"
    )
    schedule_document = _strict_json_bytes(
        schedule_bytes, "land reinforcement schedule"
    )
    schedule_rows = (
        schedule_document.get("rows") if isinstance(schedule_document, dict) else None
    )
    if not isinstance(schedule_rows, list):
        raise SetupContractError("land reinforcement schedule has no source rows")
    schedule_summary = next(
        (
            item
            for item in schedule.source_tables
            if item["table_id"] == "reinforcement-schedule"
        ),
        None,
    )
    if (
        schedule_summary is None
        or schedule_summary["source_path"] != schedule_path
        or schedule_summary["source_sha256"] != schedule_ledger["sha256"]
    ):
        raise SetupContractError(
            "land schedule source differs from the verified content bundle"
        )

    ruling_path = "rulings/R-096.md"
    ruling_bytes, ruling_ledger = _verified_bundle_bytes(
        bundle, root, ruling_path, "opening-placement arrival ruling"
    )
    try:
        ruling_text = ruling_bytes.decode("utf-8")
    except UnicodeDecodeError as exc:
        raise SetupContractError(
            "opening-placement arrival ruling is not UTF-8"
        ) from exc
    header = re.match(r"\A---\n(.*?)\n---\n", ruling_text, re.DOTALL)
    if (
        header is None
        or re.search(r"(?m)^id: R-096\s*$", header.group(1)) is None
        or re.search(r"(?m)^status: accepted\s*$", header.group(1)) is None
    ):
        raise SetupContractError(
            "opening-placement arrival ruling is not accepted R-096"
        )

    oa_records = {record.unit_id: record for record in oa_catalog.records}
    oa_documents: dict[str, tuple[dict[str, Any], dict[str, Any]]] = {}

    requirements_by_unit: dict[str, list[dict[str, Any]]] = {}
    for side, side_input in contract["side_inputs"].items():
        if side not in SIDES or not isinstance(side_input, dict):
            raise SetupContractError(
                "hotseat side input is malformed for arrival resolution"
            )
        requirements = side_input.get("requirements")
        if not isinstance(requirements, list):
            raise SetupContractError(
                "hotseat requirements are unavailable for arrival resolution"
            )
        for requirement in requirements:
            if not isinstance(requirement, dict):
                raise SetupContractError(
                    "hotseat requirement is malformed for arrival resolution"
                )
            location = requirement.get("location")
            if not isinstance(location, dict) or location.get("kind") != "fixed-hex":
                continue
            if requirement.get("side") != side:
                raise SetupContractError(
                    "hotseat requirement owner differs from its side input"
                )
            pointer = requirement.get("source_pointer")
            pointer_match = (
                re.fullmatch(rf"/sides/{side}/deployments/(\d+)", pointer)
                if isinstance(pointer, str)
                else None
            )
            source_side = scenario.get("sides", {}).get(side)
            rows = (
                source_side.get("deployments")
                if isinstance(source_side, dict)
                else None
            )
            if pointer_match is None or not isinstance(rows, list):
                continue
            row_index = int(pointer_match.group(1))
            if row_index >= len(rows):
                continue
            authored = rows[row_index]
            unit_id = requirement.get("unit_id")
            location_id = location.get("id")
            # A directly fixed row may also carry an independently modeled
            # first-line truck pool. This projection consumes only its exact
            # unit/location pair and never interprets that separate field.
            if (
                not isinstance(authored, dict)
                or set(authored)
                not in (
                    {"placement", "units"},
                    {"placement", "units", "trucks"},
                )
                or authored.get("placement") != {"hexes": [location_id]}
                or authored.get("units") != [{"unit": unit_id}]
            ):
                continue
            requirements_by_unit.setdefault(requirement.get("unit_id"), []).append(
                requirement
            )

    events_by_unit: dict[str, list[dict[str, Any]]] = {}
    for event in schedule.land_events:
        if event["kind"] != "arrives":
            continue
        referenced = [
            *event["unit_references"],
            *event["less_unit_references"],
            *event["hq_only_unit_references"],
        ]
        for unit_id in set(referenced) & requirements_by_unit.keys():
            events_by_unit.setdefault(unit_id, []).append(event)

    projected: list[dict[str, Any]] = []
    seen_ids: set[str] = set()
    for unit_id, matching_events in events_by_unit.items():
        requirements = requirements_by_unit[unit_id]
        if len(requirements) != 1 or len(matching_events) != 1:
            continue
        event = matching_events[0]
        requirement = requirements[0]
        event_time = event["original_time"]
        game_turn = event_time.get("game_turn")
        opstage = event_time.get("opstage")
        source_row_number = event.get("source_row")
        source_row = (
            schedule_rows[source_row_number - 1]
            if type(source_row_number) is int
            and 1 <= source_row_number <= len(schedule_rows)
            else None
        )
        if (
            event["unit_references"] != [unit_id]
            or event["less_unit_references"]
            or event["hq_only_unit_references"]
            or event["transport_from"]
            or event["side"] != requirement["side"]
            or type(game_turn) is not int
            or type(opstage) is not int
            or opstage not in (1, 2, 3)
            or (game_turn, opstage) <= start_time
            or not isinstance(source_row, dict)
            or event["event_id"] != f"reinforcement-schedule:row-{source_row_number:04}"
            or event["source_pointer"] != f"/rows/{source_row_number - 1}"
            or source_row.get("kind") != "arrives"
            or source_row.get("side") != event["side"]
            or source_row.get("units") != [unit_id]
            or source_row.get("less", [])
            or source_row.get("hq_only", [])
            or source_row.get("transport_from", [])
            or (source_row.get("game_turn"), source_row.get("opstage"))
            != (game_turn, opstage)
        ):
            continue
        oa_record = oa_records.get(unit_id)
        if oa_record is None:
            continue
        oa_path = oa_record.source_file
        if oa_path not in oa_documents:
            oa_bytes, oa_ledger = _verified_bundle_bytes(
                bundle, root, oa_path, "organization source"
            )
            oa_document = _strict_json_bytes(oa_bytes, "organization source")
            if not isinstance(oa_document, dict) or not isinstance(
                oa_document.get("formations"), list
            ):
                raise SetupContractError("organization source has no formations")
            oa_documents[oa_path] = (oa_document, oa_ledger)
        oa_document, oa_ledger = oa_documents[oa_path]
        oa_matches = []
        for formation_index, formation in enumerate(oa_document["formations"]):
            if not isinstance(formation, dict) or not isinstance(
                formation.get("units"), list
            ):
                continue
            for unit_index, row in enumerate(formation["units"]):
                if isinstance(row, dict) and row.get("id") == unit_id:
                    if (
                        row != oa_record.payload
                        or formation.get("id") != oa_record.formation_id
                    ):
                        raise SetupContractError(
                            "organization row differs from validated catalog"
                        )
                    oa_matches.append(
                        {
                            "source_pointer": f"/formations/{formation_index}/units/{unit_index}",
                            "payload": row,
                        }
                    )
        if oa_record is None or len(oa_matches) != 1:
            continue
        oa_row = oa_matches[0]
        if (
            oa_record.nation not in {"cw", "de", "it"}
            or ("cw" if oa_record.nation == "cw" else "axis") != event["side"]
            or oa_row["payload"].get("arrives") != event_time
        ):
            continue
        event_id = event["event_id"]
        if not isinstance(event_id, str) or event_id in seen_ids:
            raise SetupContractError("scheduled opening event identity is duplicated")
        seen_ids.add(event_id)
        projected.append(
            {
                "event_id": event_id,
                "side": event["side"],
                "unit_id": unit_id,
                "game_turn": game_turn,
                "opstage": opstage,
                "setup_requirement_id": requirement["id"],
                "opening_location": requirement["location"]["id"],
                "setup_source_pointer": requirement["source_pointer"],
                "setup_source": {
                    "path": scenario_path,
                    "sha256": scenario_ledger["sha256"],
                    "pointer": requirement["source_pointer"],
                },
                "schedule_source": {
                    "path": schedule_path,
                    "sha256": schedule_ledger["sha256"],
                    "pointer": event["source_pointer"],
                },
                "oa_source": {
                    "path": oa_path,
                    "sha256": oa_ledger["sha256"],
                    "pointer": oa_row["source_pointer"],
                },
                "ruling": {
                    "reference": "R-096",
                    "path": ruling_path,
                    "sha256": ruling_ledger["sha256"],
                },
            }
        )
    projected.sort(key=lambda event: event["event_id"])
    if len(projected) > 128:
        raise SetupContractError(
            "scheduled opening arrival projection exceeds its bounded size"
        )
    result["events"] = projected
    return result


def _resolve_hotseat_opening_initiative(
    contract: dict[str, Any], bundle: dict[str, Any], root: Path
) -> dict[str, Any]:
    """Resolve a directly authored fixed opening initiative holder.

    This is authority for the first stage's later first/second choice only. It
    does not start the session or select an order for either player.
    """
    selection = contract["selection"]
    scenario_path = contract["source"]["path"]
    scenario_bytes, ledger = _verified_bundle_bytes(
        bundle, root, scenario_path, "selected scenario source"
    )
    if ledger["sha256"] != contract["source"]["sha256"]:
        raise SetupContractError(
            "opening-initiative scenario pin differs from setup contract"
        )
    scenario = _strict_json_bytes(scenario_bytes, "selected scenario source")
    if not isinstance(scenario, dict):
        raise SetupContractError("opening-initiative scenario source is malformed")

    result: dict[str, Any] = {
        "schema_version": 1,
        "scenario_id": selection["scenario_id"],
        "mode": selection["mode"],
        "contract_sha256": contract["contract_sha256"],
        "bundle_id": bundle["bundle_id"],
        "supported": False,
        "holder_side": None,
        "opening_stage": None,
        "fixed_through": None,
        "source": None,
    }
    initiative = scenario.get("initiative")
    if initiative is None:
        return result
    if not isinstance(initiative, dict) or set(initiative) != {"side", "through"}:
        raise SetupContractError(
            "opening-initiative declaration has an unsupported shape"
        )
    start = scenario.get("start")
    through = initiative.get("through")
    holder_side = initiative.get("side")
    if (
        not isinstance(start, dict)
        or set(start) != {"game_turn", "opstage"}
        or type(start.get("game_turn")) is not int
        or type(start.get("opstage")) is not int
        or not isinstance(through, dict)
        or set(through) != {"game_turn", "opstage"}
        or type(through.get("game_turn")) is not int
        or type(through.get("opstage")) is not int
        or not isinstance(holder_side, str)
        or holder_side not in SIDES
        or start["game_turn"] < 1
        or through["game_turn"] < 1
        or start["opstage"] not in (1, 2, 3)
        or through["opstage"] not in (1, 2, 3)
    ):
        raise SetupContractError("opening-initiative declaration is malformed")
    opening_position = (start["game_turn"], start["opstage"])
    through_position = (through["game_turn"], through["opstage"])
    if through_position < opening_position:
        raise SetupContractError("opening initiative ends before the scenario starts")

    result.update(
        {
            "supported": True,
            "holder_side": holder_side,
            "opening_stage": {
                "game_turn": opening_position[0],
                "opstage": opening_position[1],
            },
            "fixed_through": {
                "game_turn": through_position[0],
                "opstage": through_position[1],
            },
            "source": {
                "path": scenario_path,
                "sha256": ledger["sha256"],
                "pointer": "/initiative",
            },
        }
    )
    return result


def _legacy_hotseat_v6_contract(contract_v7: dict[str, Any]) -> dict[str, Any]:
    """Reconstruct the exact v6 contract for read-only legacy sessions."""
    if (
        contract_v7.get("schema_version") != LEGACY_HOTSEAT_V7_SCHEMA_VERSION
        or contract_v7.get("contract_kind") != LEGACY_HOTSEAT_V7_KIND
    ):
        raise SetupContractError("legacy hotseat contract is not schema v7")
    body = {
        key: value for key, value in contract_v7.items() if key != "contract_sha256"
    }
    body.pop("conditional_opening_reserve_candidates", None)
    body["schema_version"] = LEGACY_HOTSEAT_V6_SCHEMA_VERSION
    body["contract_kind"] = LEGACY_HOTSEAT_V6_KIND
    body["contract_sha256"] = content_bundle._sha256(
        content_bundle._canonical_json(body)
    )
    return body


def _legacy_hotseat_v5_contract(contract_v6: dict[str, Any]) -> dict[str, Any]:
    """Reconstruct the exact v5 contract for read-only legacy sessions."""
    if (
        contract_v6.get("schema_version") != LEGACY_HOTSEAT_V6_SCHEMA_VERSION
        or contract_v6.get("contract_kind") != LEGACY_HOTSEAT_V6_KIND
    ):
        raise SetupContractError("legacy hotseat contract is not schema v6")
    body = {
        key: value for key, value in contract_v6.items() if key != "contract_sha256"
    }
    body.pop("initial_supply_state_schema_version", None)
    body["schema_version"] = LEGACY_HOTSEAT_V5_SCHEMA_VERSION
    body["contract_kind"] = LEGACY_HOTSEAT_V5_KIND
    body["contract_sha256"] = content_bundle._sha256(
        content_bundle._canonical_json(body)
    )
    return body


def _legacy_hotseat_v4_contract(contract_v5: dict[str, Any]) -> dict[str, Any]:
    """Reconstruct the prior v4 contract for read-only legacy sessions."""
    if (
        contract_v5.get("schema_version") != LEGACY_HOTSEAT_V5_SCHEMA_VERSION
        or contract_v5.get("contract_kind") != LEGACY_HOTSEAT_V5_KIND
    ):
        raise SetupContractError("legacy hotseat contract is not schema v5")
    body = {
        key: value for key, value in contract_v5.items() if key != "contract_sha256"
    }
    body.pop("initial_unit_state_schema_version", None)
    body["schema_version"] = LEGACY_HOTSEAT_V4_SCHEMA_VERSION
    body["contract_kind"] = LEGACY_HOTSEAT_V4_KIND
    body["contract_sha256"] = content_bundle._sha256(
        content_bundle._canonical_json(body)
    )
    return body


def _legacy_hotseat_v3_contract(contract_v4: dict[str, Any]) -> dict[str, Any]:
    """Reconstruct the exact v3 contract from its preserved v4 representation."""
    if (
        contract_v4.get("schema_version") != LEGACY_HOTSEAT_V4_SCHEMA_VERSION
        or contract_v4.get("contract_kind") != LEGACY_HOTSEAT_V4_KIND
    ):
        raise SetupContractError("legacy hotseat contract is not schema v4")
    body = {
        key: value for key, value in contract_v4.items() if key != "contract_sha256"
    }
    body.pop("fixed_groups", None)
    body["schema_version"] = LEGACY_HOTSEAT_CONTRACT_SCHEMA_VERSION
    body["contract_kind"] = LEGACY_HOTSEAT_CONTRACT_KIND
    body["contract_sha256"] = content_bundle._sha256(
        content_bundle._canonical_json(body)
    )
    return body


def _produce_hotseat_from_project(
    selection: HotseatSelection,
    root: Path = ROOT,
    *,
    include_named_places: bool = True,
) -> tuple[dict[str, Any], dict[str, Any]]:
    _hotseat_selection_dict(selection)
    catalog, bundle = _validated_project_inputs(root)
    record = next(
        (item for item in catalog.records if item.scenario_id == selection.scenario_id),
        None,
    )
    if record is None:
        raise SetupContractError("selected scenario is not in the validated catalog")
    relative = str(_safe_source_path(record.source_file))
    source_path = _project_file(
        root.resolve(), f"vendor/cna/{relative}", "selected scenario source"
    )
    try:
        source_bytes = source_path.read_bytes()
    except OSError as exc:
        raise SetupContractError("selected scenario source cannot be read") from exc
    source_document = _strict_json_bytes(source_bytes, "selected scenario source")
    if not isinstance(source_document, dict):
        raise SetupContractError("selected scenario source must be an object")
    mode_authority = _validated_mode_authority(
        selection,
        scenario_record=record,
        source_document=source_document,
        root=root,
    )
    oa_data_dir = root.resolve() / "vendor/cna/data"
    try:
        oa_manifest.check_output(
            root.resolve() / "docs/data/oa-manifest.json", oa_data_dir
        )
        oa_catalog = oa_manifest.load_catalog(oa_data_dir)
    except oa_manifest.OAManifestError as exc:
        raise SetupContractError(
            f"validated organization catalog is unavailable: {exc}"
        ) from exc
    if oa_catalog.source_pin != bundle["source_pin"]:
        raise SetupContractError(
            "organization catalog and content bundle source pins differ"
        )
    characteristic_path = "data/tables/unit-characteristics.json"
    characteristic_bytes, _characteristic_ledger = _verified_bundle_bytes(
        bundle, root, characteristic_path, "unit characteristics table"
    )
    characteristic_document = _strict_json_bytes(
        characteristic_bytes, "unit characteristics table"
    )
    characteristic_rows = characteristic_document.get("rows")
    if not isinstance(characteristic_rows, list):
        raise SetupContractError("unit characteristics table has no rows")
    characteristics = {
        (row.get("nation"), row.get("id_code")): row
        for row in characteristic_rows
        if isinstance(row, dict)
    }
    oa_records = {}
    oa_attachment_relations: dict[str, list[dict[str, Any]]] = {}
    oa_source_documents: dict[str, dict[str, Any]] = {}
    oa_source_formation_indices: dict[str, dict[str, int]] = {}
    for formation in oa_catalog.formations:
        relation_path = formation.get("source_file")
        relations = formation.get("attached")
        if not isinstance(relation_path, str) or not isinstance(relations, list):
            continue
        if relation_path not in oa_source_documents:
            relation_bytes, _relation_ledger = _verified_bundle_bytes(
                bundle, root, relation_path, "organization attachment source"
            )
            relation_document = _strict_json_bytes(
                relation_bytes, "organization attachment source"
            )
            source_formations = relation_document.get("formations")
            if not isinstance(source_formations, list):
                raise SetupContractError(
                    "organization attachment source has no formations"
                )
            source_indices: dict[str, int] = {}
            for source_index, source_formation in enumerate(source_formations):
                formation_id = (
                    source_formation.get("id")
                    if isinstance(source_formation, dict)
                    else None
                )
                if not isinstance(formation_id, str) or formation_id in source_indices:
                    raise SetupContractError(
                        "organization attachment source has an invalid formation identity"
                    )
                source_indices[formation_id] = source_index
            oa_source_documents[relation_path] = relation_document
            oa_source_formation_indices[relation_path] = source_indices
        formation_id = formation.get("id")
        source_index = oa_source_formation_indices[relation_path].get(formation_id)
        if source_index is None:
            raise SetupContractError(
                "organization attachment formation is absent from its pinned source"
            )
        source_formation = oa_source_documents[relation_path]["formations"][
            source_index
        ]
        if source_formation.get("attached", []) != relations:
            raise SetupContractError(
                "organization attachment rows differ from their pinned source"
            )
        relation_ledger = _ledger_record(bundle, relation_path)
        for relation_index, relation in enumerate(relations):
            if not isinstance(relation, dict):
                continue
            child_id = relation.get("unit")
            attached_to = relation.get("to")
            if (
                not isinstance(child_id, str)
                or UNIT_ID.fullmatch(child_id) is None
                or not isinstance(attached_to, str)
                or UNIT_ID.fullmatch(attached_to) is None
            ):
                continue
            oa_attachment_relations.setdefault(child_id, []).append(
                {
                    "attached_to": attached_to,
                    "source_path": relation_path,
                    "source_sha256": relation_ledger["sha256"],
                    "source_pointer": (
                        f"/formations/{source_index}/attached/{relation_index}"
                    ),
                }
            )
    for oa_record in oa_catalog.records:
        code = oa_record.payload.get("id_code")
        characteristic = characteristics.get((oa_record.nation, code))
        oa_records[oa_record.unit_id] = {
            "nation": oa_record.nation,
            "formation_id": oa_record.formation_id,
            "parent": oa_record.payload.get("parent"),
            "arrives": oa_record.payload.get("arrives"),
            "payload": oa_record.payload,
            "source_file": oa_record.source_file,
            "characteristics": characteristic,
            "weapon_refs": list(oa_record.weapon_refs),
            "special_kind": oa_record.special_kind,
            "opening_attachment_relations": oa_attachment_relations.get(
                oa_record.unit_id, []
            ),
        }
    named_place_locations = (
        _verified_single_cell_named_places(bundle, root)
        if include_named_places
        else None
    )
    contract = _derive_hotseat_contract(
        selection,
        scenario_record=record,
        scenario_catalog=catalog,
        scenario_source_pin=catalog.source_pin,
        source_document=source_document,
        source_bytes=source_bytes,
        bundle_manifest=bundle,
        mode_authority=mode_authority,
        oa_records=oa_records,
        named_place_locations=named_place_locations,
        root=root,
    )
    return contract, bundle


def verify_contract(
    contract: Any,
    selection: Selection,
    *,
    scenario_record: scenario_manifest.ScenarioRecord,
    scenario_source_pin: dict[str, str],
    source_document: dict[str, Any],
    source_bytes: bytes,
    bundle_manifest: dict[str, Any],
) -> str:
    """Recompute a contract and require exact equality, including its digest."""
    expected = _derive_contract(
        selection,
        scenario_record=scenario_record,
        scenario_source_pin=scenario_source_pin,
        source_document=source_document,
        source_bytes=source_bytes,
        bundle_manifest=bundle_manifest,
    )
    if contract != expected:
        raise SetupContractError(
            "contract differs from the recomputed source-backed result"
        )
    return expected["contract_sha256"]


def _validated_project_inputs(
    root: Path,
) -> tuple[scenario_manifest.ScenarioCatalog, dict[str, Any]]:
    root = root.resolve()
    try:
        cna_source_import.verify_source_tree(root)
        bundle_report = content_bundle.check_bundle(root)
        pointer_path = _project_file(
            root,
            "docs/data/content-bundle-current.json",
            "current content bundle pointer",
        )
        pointer = _read_json(pointer_path, "current content bundle pointer")
        relative = pointer.get("manifest_path")
        if (
            not isinstance(relative, str)
            or relative.startswith("/")
            or "\\" in relative
            or ".." in PurePosixPath(relative).parts
        ):
            raise SetupContractError("current content bundle path is unsafe")
        manifest_path = _project_file(
            root, f"docs/data/{relative}", "current content bundle manifest"
        )
        bundle = _read_json(manifest_path, "current content bundle manifest")
        content_bundle.validate_manifest(bundle)
        if pointer.get("bundle_id") != bundle["bundle_id"] or bundle[
            "bundle_id"
        ] != bundle_report.get("candidate_bundle_id"):
            raise SetupContractError(
                "current content bundle is not the verified candidate"
            )
        catalog = scenario_manifest.load_catalog(root / "vendor/cna/data")
        generated_scenario_catalog = _project_file(
            root, "docs/data/scenario-manifest.json", "generated scenario catalog"
        )
        scenario_manifest.check_output(
            generated_scenario_catalog, root / "vendor/cna/data"
        )
        if catalog.source_pin != bundle["source_pin"]:
            raise SetupContractError("scenario catalog and bundle source pins differ")
        return catalog, bundle
    except (
        cna_source_import.SourceImportError,
        content_bundle.ContentBundleError,
        scenario_manifest.ScenarioManifestError,
        OSError,
    ) as exc:
        raise SetupContractError(
            f"validated source inputs are unavailable: {exc}"
        ) from exc


def _produce_from_project(
    selection: Selection, root: Path = ROOT
) -> tuple[dict[str, Any], dict[str, Any]]:
    catalog, bundle = _validated_project_inputs(root)
    record = next(
        (item for item in catalog.records if item.scenario_id == selection.scenario_id),
        None,
    )
    if record is None:
        raise SetupContractError("selected scenario is not in the validated catalog")
    relative = str(_safe_source_path(record.source_file))
    source_path = _project_file(
        root.resolve(), f"vendor/cna/{relative}", "selected scenario source"
    )
    try:
        source_bytes = source_path.read_bytes()
    except OSError as exc:
        raise SetupContractError("selected scenario source cannot be read") from exc
    source_document = _strict_json_bytes(source_bytes, "selected scenario source")
    if not isinstance(source_document, dict):
        raise SetupContractError("selected scenario source must be an object")
    contract = _derive_contract(
        selection,
        scenario_record=record,
        scenario_source_pin=catalog.source_pin,
        source_document=source_document,
        source_bytes=source_bytes,
        bundle_manifest=bundle,
    )
    return contract, bundle


def _produce_selection_from_project(
    scope: SelectionScope, root: Path = ROOT
) -> tuple[dict[str, Any], dict[str, Any]]:
    catalog, bundle = _validated_project_inputs(root)
    record = next(
        (item for item in catalog.records if item.scenario_id == scope.scenario_id),
        None,
    )
    if record is None:
        raise SetupContractError("selected scenario is not in the validated catalog")
    relative = str(_safe_source_path(record.source_file))
    source_path = _project_file(
        root.resolve(), f"vendor/cna/{relative}", "selected scenario source"
    )
    try:
        source_bytes = source_path.read_bytes()
    except OSError as exc:
        raise SetupContractError("selected scenario source cannot be read") from exc
    source_document = _strict_json_bytes(source_bytes, "selected scenario source")
    if not isinstance(source_document, dict):
        raise SetupContractError("selected scenario source must be an object")
    contract = _derive_selection_contract(
        scope,
        scenario_record=record,
        scenario_source_pin=catalog.source_pin,
        source_document=source_document,
        source_bytes=source_bytes,
        bundle_manifest=bundle,
    )
    return contract, bundle


def _write_contract(path: Path, payload: dict[str, Any], root: Path) -> None:
    path = path.expanduser()
    if path.is_symlink():
        raise SetupContractError("refusing to write through a symlink")
    parent = path.parent.resolve()
    path = parent / path.name
    if path == root.resolve() or root.resolve() in path.parents:
        raise SetupContractError(
            "refusing to write generated scenario data inside the repository"
        )
    encoded = (json.dumps(payload, indent=2, ensure_ascii=False) + "\n").encode("utf-8")
    if path.exists():
        try:
            existing = path.read_bytes()
        except OSError as exc:
            raise SetupContractError("existing contract cannot be read") from exc
        if existing != encoded:
            raise SetupContractError(
                "refusing to replace an existing contract with different bytes"
            )
    try:
        content_bundle._write_atomic(path, encoded, immutable=True)
    except (OSError, content_bundle.ContentBundleError) as exc:
        raise SetupContractError(f"cannot write contract: {exc}") from exc


def _selection_args(parser: argparse.ArgumentParser) -> None:
    parser.add_argument("--scenario", required=True, help="validated scenario ID")
    parser.add_argument("--side", required=True, choices=sorted(SIDES))
    parser.add_argument("--deployment-index", required=True, type=int)


def _selection_from_args(args: argparse.Namespace) -> Selection:
    selection = Selection(args.scenario, args.side, args.deployment_index)
    _selection_dict(selection)
    return selection


def _selection_scope_args(parser: argparse.ArgumentParser) -> None:
    parser.add_argument("--scenario", required=True, help="validated scenario ID")
    parser.add_argument("--side", required=True, choices=sorted(SIDES))


def _selection_scope_from_args(args: argparse.Namespace) -> SelectionScope:
    scope = SelectionScope(args.scenario, args.side)
    _selection_scope_dict(scope)
    return scope


def _hotseat_selection_args(parser: argparse.ArgumentParser) -> None:
    parser.add_argument("--scenario", required=True, help="validated scenario ID")
    parser.add_argument("--mode", required=True, choices=sorted(MODULE_MODES))


def _hotseat_selection_from_args(args: argparse.Namespace) -> HotseatSelection:
    selection = HotseatSelection(args.scenario, args.mode)
    _hotseat_selection_dict(selection)
    return selection


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    subparsers = parser.add_subparsers(dest="command", required=True)
    produce = subparsers.add_parser("produce", help="derive a partial contract")
    _selection_args(produce)
    produce.add_argument("--out", required=True, type=Path)
    verify = subparsers.add_parser("verify", help="recompute and verify a contract")
    _selection_args(verify)
    verify.add_argument("--contract", required=True, type=Path)
    verify.add_argument(
        "--json",
        action="store_true",
        help="write the recomputed verified contract as JSON on stdout",
    )
    produce_selection = subparsers.add_parser(
        "produce-selection",
        help="derive all directly authored fixed single-unit rows for a selection",
    )
    _selection_scope_args(produce_selection)
    produce_selection.add_argument("--out", required=True, type=Path)
    verify_selection = subparsers.add_parser(
        "verify-selection",
        help="recompute and verify a selection contract",
    )
    _selection_scope_args(verify_selection)
    verify_selection.add_argument("--contract", required=True, type=Path)
    verify_selection.add_argument("--json", action="store_true")
    produce_hotseat = subparsers.add_parser(
        "produce-hotseat",
        help="derive both sides for one product-scope-validated scenario and mode",
    )
    _hotseat_selection_args(produce_hotseat)
    produce_hotseat.add_argument("--out", required=True, type=Path)
    produce_hotseat.add_argument(
        "--historical-v37",
        action="store_true",
        help="derive the previous fenced contract for save compatibility tests",
    )
    produce_hotseat.add_argument(
        "--historical-v38",
        action="store_true",
        help="derive the previous effective fenced contract for save compatibility tests",
    )
    produce_hotseat.add_argument(
        "--historical-v39",
        action="store_true",
        help="derive the previous reviewed fenced contract for save compatibility tests",
    )
    verify_hotseat = subparsers.add_parser(
        "verify-hotseat",
        help="recompute and verify both sides for one scenario and mode",
    )
    _hotseat_selection_args(verify_hotseat)
    verify_hotseat.add_argument("--contract", required=True, type=Path)
    verify_hotseat.add_argument("--json", action="store_true")
    verify_hotseat.add_argument(
        "--resolve-map-cells",
        action="store_true",
        help="also resolve fixed setup hexes from the verified current content bundle",
    )
    args = parser.parse_args(argv)
    try:
        if args.command in {"produce-hotseat", "verify-hotseat"}:
            selection = _hotseat_selection_from_args(args)
            if args.command == "produce-hotseat":
                contract, _bundle = _produce_hotseat_from_project(selection)
                if not args.historical_v37:
                    contract = _effective_land_only_opening(contract, _bundle, ROOT)
                    if not args.historical_v38:
                        contract = _refine_reviewed_opening_strength(
                            contract, _bundle, ROOT
                        )
                        if not args.historical_v39:
                            contract = _classify_conditional_opening_one(
                                contract, _bundle, ROOT
                            )
                _write_contract(args.out, contract, ROOT)
                print(
                    f"Produced schema v{HOTSEAT_CONTRACT_SCHEMA_VERSION} partial two-side setup contract; "
                    f"mode={selection.mode}; "
                    f"axis_requirements={contract['coverage']['by_side']['axis']['supported_rows']}; "
                    f"cw_requirements={contract['coverage']['by_side']['cw']['supported_rows']}; "
                    f"fixed_groups={sum(len(groups) for groups in contract['fixed_groups']['by_side'].values())}; "
                    "start_eligible=false; "
                    f"sha256:{contract['contract_sha256']}"
                )
                return 0
            contract_path = args.contract.expanduser()
            submitted = _read_json(contract_path, "hotseat setup contract")
            computed, bundle = _produce_hotseat_from_project(selection)
            effective = _effective_land_only_opening(computed, bundle, ROOT)
            reviewed = _refine_reviewed_opening_strength(effective, bundle, ROOT)
            conditional = _classify_conditional_opening_one(reviewed, bundle, ROOT)
            verified = computed
            before_refinements = _legacy_hotseat_before_toe_refinements(computed)
            before_toe = _legacy_hotseat_before_opening_toe(before_refinements)
            before_rosters = _legacy_hotseat_before_supplemental_rosters(before_toe)
            before_alexandria = _legacy_hotseat_before_alexandria(before_rosters)
            before_cairo = _legacy_hotseat_before_cairo(before_alexandria)
            before_saharan = _legacy_hotseat_before_saharan(before_cairo)
            before_cw = _legacy_hotseat_before_cw_free(before_saharan)
            before_free = _legacy_hotseat_before_free(before_cw)
            before_el_grein = _legacy_hotseat_before_el_grein(before_free)
            before_named = _legacy_hotseat_before_named_hq(before_el_grein)
            before_hq = _legacy_hotseat_before_retained_hq(before_named)
            before_garrisons = _legacy_hotseat_before_fixed_garrisons(before_hq)
            legacy_before_tripoli = _legacy_hotseat_before_tripoli_group(
                before_garrisons
            )
            before_motorisation = _legacy_hotseat_before_motorisation(computed)
            before_distributions = _legacy_hotseat_before_motorisation_distributions(
                computed
            )
            before_remaining = _legacy_hotseat_before_remaining_distributions(computed)
            before_unattached = _legacy_hotseat_before_unattached_motorisation(computed)
            before_completion = _legacy_hotseat_before_opening_completion(computed)
            before_registry = _legacy_hotseat_before_opening_unit_registry(computed)
            before_organisation = _legacy_hotseat_before_opening_organisation(computed)
            before_logistics = _legacy_hotseat_before_opening_logistics(computed)
            before_capabilities = _legacy_hotseat_before_opening_capabilities(computed)
            before_fleet = _legacy_hotseat_before_opening_fleet(computed)
            before_materialization = (
                _legacy_hotseat_before_opening_unit_materialization(computed)
            )
            before_hq_na = _legacy_hotseat_before_opening_hq_na(computed)
            if submitted == conditional:
                verified = conditional
            elif submitted == reviewed:
                verified = reviewed
            elif submitted == effective:
                verified = effective
            elif submitted == before_hq_na:
                verified = before_hq_na
            elif submitted == before_materialization:
                verified = before_materialization
            elif submitted == before_fleet:
                verified = before_fleet
            elif submitted == before_capabilities:
                verified = before_capabilities
            elif submitted == before_logistics:
                verified = before_logistics
            elif submitted == before_organisation:
                verified = before_organisation
            elif submitted == before_registry:
                verified = before_registry
            elif submitted == before_completion:
                verified = before_completion
            elif submitted == before_unattached:
                verified = before_unattached
            elif submitted == before_remaining:
                verified = before_remaining
            elif submitted == before_distributions:
                verified = before_distributions
            elif submitted == before_motorisation:
                verified = before_motorisation
            elif submitted == before_refinements:
                verified = before_refinements
            elif submitted == before_toe:
                verified = before_toe
            elif submitted == before_rosters:
                verified = before_rosters
            elif submitted == before_alexandria:
                verified = before_alexandria
            elif submitted == before_cairo:
                verified = before_cairo
            elif submitted == before_saharan:
                verified = before_saharan
            elif submitted == before_cw:
                verified = before_cw
            elif submitted == before_free:
                verified = before_free
            elif submitted == before_el_grein:
                verified = before_el_grein
            elif submitted == before_named:
                verified = before_named
            elif submitted == before_hq:
                verified = before_hq
            elif submitted == before_garrisons:
                verified = before_garrisons
            elif submitted == legacy_before_tripoli:
                verified = legacy_before_tripoli
            elif submitted != computed:
                legacy_before_tripolitania = (
                    _legacy_hotseat_v10_before_tripolitania_box(legacy_before_tripoli)
                )
                legacy_before_matruh_garrison = (
                    _legacy_hotseat_v10_before_matruh_garrison(
                        legacy_before_tripolitania
                    )
                )
                legacy_before_new_attachments = (
                    _legacy_hotseat_v10_without_new_direct_opening_attachments(
                        legacy_before_tripolitania
                    )
                )
                legacy_before_axis_dummy = (
                    _legacy_hotseat_v10_without_axis_dummy_groups(
                        legacy_before_tripolitania
                    )
                )
                legacy_before_axis_dump2 = _legacy_hotseat_v10_without_axis_dump2_group(
                    legacy_before_tripolitania
                )
                legacy_before_axis_dump1 = _legacy_hotseat_v10_without_axis_dump_groups(
                    legacy_before_tripolitania
                )
                legacy_without_rail = _legacy_hotseat_v10_without_opening_rail_terminal(
                    legacy_before_axis_dump1
                )
                legacy_base = _legacy_hotseat_v10_without_dummy_supply_groups(
                    legacy_without_rail
                )
                legacy_before_alexandria = (
                    _legacy_hotseat_v10_before_alexandria_supply_group_contract(
                        legacy_base
                    )
                )
                legacy_before_alexandria_named = (
                    _legacy_hotseat_v10_named_supply_contract(legacy_before_alexandria)
                )
                legacy_before_alexandria_tripoli = (
                    _legacy_hotseat_v10_tripoli_supply_contract(
                        legacy_before_alexandria
                    )
                )
                legacy_before_alexandria_player_supply = (
                    _legacy_hotseat_v10_player_supply_contract(legacy_before_alexandria)
                )
                legacy_v10_player_groups = (
                    _legacy_hotseat_v10_player_supply_groups_contract(legacy_base)
                )
                legacy_v10_named_player_groups = (
                    _legacy_hotseat_v10_named_supply_contract(legacy_v10_player_groups)
                )
                legacy_v10_tripoli_player_groups = (
                    _legacy_hotseat_v10_tripoli_supply_contract(
                        legacy_v10_player_groups
                    )
                )
                legacy_v10_initial_player_groups = (
                    _legacy_hotseat_v10_player_supply_contract(legacy_v10_player_groups)
                )
                legacy_v10_tripoli_supply = _legacy_hotseat_v10_tripoli_supply_contract(
                    legacy_base
                )
                legacy_v10_named_supply = _legacy_hotseat_v10_named_supply_contract(
                    legacy_base
                )
                legacy_v10_player_supply = _legacy_hotseat_v10_player_supply_contract(
                    legacy_base
                )
                legacy_v10 = _legacy_hotseat_v10_without_player_supply_groups(
                    legacy_base
                )
                legacy_v10_supply = _legacy_hotseat_v10_supply_contract(legacy_base)
                legacy_v9 = _legacy_hotseat_v9_contract(legacy_base)
                legacy_v8 = _legacy_hotseat_v8_contract(legacy_v9)
                legacy_v7 = _legacy_hotseat_v7_contract(legacy_v8)
                legacy_v7_reserve = _legacy_hotseat_v7_reserve_candidate_contract(
                    legacy_v7
                )
                if submitted == legacy_before_tripolitania:
                    verified = legacy_before_tripolitania
                elif submitted == legacy_before_matruh_garrison:
                    verified = legacy_before_matruh_garrison
                elif submitted == legacy_before_new_attachments:
                    verified = legacy_before_new_attachments
                elif submitted == legacy_before_axis_dummy:
                    verified = legacy_before_axis_dummy
                elif submitted == legacy_before_axis_dump2:
                    verified = legacy_before_axis_dump2
                elif submitted == legacy_before_axis_dump1:
                    verified = legacy_before_axis_dump1
                elif submitted == legacy_without_rail:
                    verified = legacy_without_rail
                elif submitted == legacy_base:
                    verified = legacy_base
                elif submitted == legacy_before_alexandria:
                    verified = legacy_before_alexandria
                elif submitted == legacy_before_alexandria_named:
                    verified = legacy_before_alexandria_named
                elif submitted == legacy_before_alexandria_tripoli:
                    verified = legacy_before_alexandria_tripoli
                elif submitted == legacy_before_alexandria_player_supply:
                    verified = legacy_before_alexandria_player_supply
                elif submitted == legacy_v10_player_groups:
                    verified = legacy_v10_player_groups
                elif submitted == legacy_v10_named_player_groups:
                    verified = legacy_v10_named_player_groups
                elif submitted == legacy_v10_tripoli_player_groups:
                    verified = legacy_v10_tripoli_player_groups
                elif submitted == legacy_v10_initial_player_groups:
                    verified = legacy_v10_initial_player_groups
                elif submitted == legacy_v10_tripoli_supply:
                    verified = legacy_v10_tripoli_supply
                elif submitted == legacy_v10_named_supply:
                    verified = legacy_v10_named_supply
                elif submitted == legacy_v10_player_supply:
                    verified = legacy_v10_player_supply
                elif submitted == legacy_v10:
                    verified = legacy_v10
                elif submitted == legacy_v10_supply:
                    verified = legacy_v10_supply
                elif submitted == legacy_v9:
                    verified = legacy_v9
                elif submitted == legacy_v8:
                    verified = legacy_v8
                elif submitted == legacy_v7:
                    verified = legacy_v7
                elif legacy_v7_reserve is not None and submitted == legacy_v7_reserve:
                    verified = legacy_v7_reserve
                else:
                    previous_v6_named = _legacy_hotseat_v6_contract(legacy_v7)
                    previous_v6_without_named, _previous_bundle = (
                        _produce_hotseat_from_project(
                            selection, include_named_places=False
                        )
                    )
                    previous_v6_without_named = _legacy_hotseat_v6_contract(
                        _legacy_hotseat_v7_contract(previous_v6_without_named)
                    )
                    previous_v5_named = _legacy_hotseat_v5_contract(previous_v6_named)
                    previous_v5_without_named = _legacy_hotseat_v5_contract(
                        previous_v6_without_named
                    )
                    legacy_v4 = _legacy_hotseat_v4_contract(previous_v5_without_named)
                    legacy_v3 = _legacy_hotseat_v3_contract(legacy_v4)
                    if submitted == previous_v6_named:
                        verified = previous_v6_named
                    elif submitted == previous_v6_without_named:
                        verified = previous_v6_without_named
                    elif submitted == previous_v5_named:
                        verified = previous_v5_named
                    elif submitted == previous_v5_without_named:
                        verified = previous_v5_without_named
                    elif submitted == legacy_v4:
                        verified = legacy_v4
                    elif submitted == legacy_v3:
                        verified = legacy_v3
                    else:
                        raise SetupContractError(
                            "contract differs from the recomputed source-backed hotseat result"
                        )
            if args.resolve_map_cells:
                cells, map_record = _resolve_hotseat_map_cells(verified, bundle, ROOT)
                if verified["schema_version"] in {
                    HOTSEAT_CONTRACT_SCHEMA_VERSION,
                    LEGACY_HOTSEAT_V9_SCHEMA_VERSION,
                    LEGACY_HOTSEAT_V8_SCHEMA_VERSION,
                    LEGACY_HOTSEAT_V6_SCHEMA_VERSION,
                    LEGACY_HOTSEAT_V5_SCHEMA_VERSION,
                }:
                    initial_units = _resolve_hotseat_initial_units(
                        verified, bundle, ROOT
                    )
                else:
                    initial_units = {
                        "schema_version": 0,
                        "scenario_id": selection.scenario_id,
                        "mode": selection.mode,
                        "contract_sha256": verified["contract_sha256"],
                        "bundle_id": bundle["bundle_id"],
                        "units": [],
                    }
                if verified["schema_version"] in {
                    HOTSEAT_CONTRACT_SCHEMA_VERSION,
                    LEGACY_HOTSEAT_V9_SCHEMA_VERSION,
                    LEGACY_HOTSEAT_V8_SCHEMA_VERSION,
                    LEGACY_HOTSEAT_V6_SCHEMA_VERSION,
                }:
                    initial_supplies = _resolve_hotseat_initial_supplies(
                        verified, bundle, ROOT
                    )
                else:
                    initial_supplies = {
                        "schema_version": 0,
                        "scenario_id": selection.scenario_id,
                        "mode": selection.mode,
                        "contract_sha256": verified["contract_sha256"],
                        "bundle_id": bundle["bundle_id"],
                        "complete": False,
                        "units": [],
                    }
                scheduled_opening_arrivals = (
                    _resolve_hotseat_scheduled_opening_arrivals(verified, bundle, ROOT)
                )
                opening_initiative = _resolve_hotseat_opening_initiative(
                    verified, bundle, ROOT
                )
                result = {
                    "contract": verified,
                    "map": {
                        "scenario_id": selection.scenario_id,
                        "mode": selection.mode,
                        "contract_sha256": verified["contract_sha256"],
                        "bundle_id": bundle["bundle_id"],
                        "path": MAP_HEXES_PATH,
                        "sha256": map_record["sha256"],
                        "cells": cells,
                    },
                    "initial_units": initial_units,
                    "initial_supplies": initial_supplies,
                    "scheduled_opening_arrivals": scheduled_opening_arrivals,
                    "opening_initiative": opening_initiative,
                }
                if args.json:
                    print(json.dumps(result, sort_keys=True, separators=(",", ":")))
                else:
                    print(
                        f"Verified map cells={len(cells)}; scenario={selection.scenario_id}; "
                        f"mode={selection.mode}; bundle_id={bundle['bundle_id']}"
                    )
            elif args.json:
                print(json.dumps(verified, sort_keys=True, separators=(",", ":")))
            else:
                print(
                    f"Verified schema v{verified['schema_version']} partial two-side setup contract; "
                    f"mode={selection.mode}; start_eligible=false; "
                    f"sha256:{verified['contract_sha256']}"
                )
            return 0
        if args.command in {"produce-selection", "verify-selection"}:
            scope = _selection_scope_from_args(args)
            if args.command == "produce-selection":
                contract, _bundle = _produce_selection_from_project(scope)
                _write_contract(args.out, contract, ROOT)
                print(
                    "Produced schema v2 partial setup-selection contract; "
                    f"requirements={len(contract['requirements'])}; "
                    f"start_eligible=false; sha256:{contract['contract_sha256']}"
                )
                return 0
            contract_path = args.contract.expanduser()
            contract = _read_json(contract_path, "setup selection contract")
            computed, _bundle = _produce_selection_from_project(scope)
            if contract != computed:
                raise SetupContractError(
                    "contract differs from the recomputed source-backed selection result"
                )
            if args.json:
                print(json.dumps(computed, sort_keys=True, separators=(",", ":")))
            else:
                print(
                    "Verified schema v2 partial setup-selection contract; "
                    f"requirements={len(computed['requirements'])}; "
                    f"start_eligible=false; sha256:{computed['contract_sha256']}"
                )
            return 0
        selection = _selection_from_args(args)
        if args.command == "produce":
            contract, _bundle = _produce_from_project(selection)
            _write_contract(args.out, contract, ROOT)
            print(
                "Produced schema v1 partial setup contract; "
                f"start_eligible=false; sha256:{contract['contract_sha256']}"
            )
            return 0
        contract_path = args.contract.expanduser()
        contract = _read_json(contract_path, "setup contract")
        computed, _bundle = _produce_from_project(selection)
        if contract != computed:
            raise SetupContractError(
                "contract differs from the recomputed source-backed result"
            )
        digest = computed["contract_sha256"]
        if args.json:
            print(json.dumps(computed, sort_keys=True, separators=(",", ":")))
        else:
            print(
                f"Verified schema v1 partial setup contract; start_eligible=false; sha256:{digest}"
            )
        return 0
    except (
        SetupContractError,
        StopIteration,
        cna_source_import.SourceImportError,
        content_bundle.ContentBundleError,
        scenario_manifest.ScenarioManifestError,
    ) as exc:
        print(f"setup contract: {exc}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
