"""Validate and normalize the pinned campaign schedule source data."""

from __future__ import annotations

import argparse
import csv
import hashlib
import json
import os
import re
import tempfile
from collections import Counter
from dataclasses import dataclass
from pathlib import Path
from typing import Any

import oa_manifest
import table_manifest

ROOT = Path(__file__).resolve().parents[1]
VENDOR_ROOT = ROOT / "vendor" / "cna"
DATA = VENDOR_ROOT / "data"
OUTPUT_PATH = ROOT / "docs" / "data" / "schedule-manifest.json"
SOURCE_HASHES_PATH = ROOT / "docs" / "evidence" / "P00-02-source-file-hashes.csv"
AUDIT_MANIFEST_PATH = ROOT / "docs" / "planning" / "Audit_Manifest.json"
TABLE_MANIFEST_PATH = ROOT / "docs" / "data" / "table-manifest.json"

LAND_TABLE = "reinforcement-schedule"
AIR_TABLE_SIDES = {
    "air-reinforcement-schedule": "cw",
    "axis-air-reinforcement-schedule": "axis",
}
PILOT_TABLE = "pilot-arrival"
PRODUCTION_TABLES = ("cw-production", "axis-replacement-pool")
TABLE_IDS = (
    LAND_TABLE,
    *AIR_TABLE_SIDES,
    "calendar",
    PILOT_TABLE,
    *PRODUCTION_TABLES,
    "aircraft-characteristics",
)
NATION_ALIASES = {"commonwealth": "cw", "german": "de", "italian": "it"}
UNIT_ID = re.compile(r"^unit:(cw|de|it):[a-z0-9][a-z0-9-]*$")
RULE_INPUTS = (
    "rules/20-sequence-of-play.md",
    "rules/70-organisation.md",
    "rules/90-special.md",
    "rules/air/10-aircraft-and-sgsus.md",
    "rulings/R-100.md",
    "rulings/R-115.md",
    "rulings/R-154.md",
    "rulings/R-155.md",
    "rulings/R-156.md",
    "rulings/R-157.md",
    "data/errata/E-014.json",
)


class ScheduleManifestError(ValueError):
    """Actionable source, schema, schedule, or reference failure."""


@dataclass(frozen=True)
class ScheduleCatalog:
    source_pin: dict[str, str]
    source_tables: tuple[dict[str, Any], ...]
    validation_inputs: tuple[dict[str, str], ...]
    calendar: tuple[dict[str, Any], ...]
    land_events: tuple[dict[str, Any], ...]
    air_periods: tuple[dict[str, Any], ...]
    air_events: tuple[dict[str, Any], ...]
    pilot_arrivals: dict[str, Any]
    production_tables: tuple[dict[str, Any], ...]
    summary: dict[str, Any]

    def manifest(self) -> dict[str, Any]:
        return {
            "schema_version": 1,
            "source_pin": self.source_pin,
            "normalization_contract": {
                "calendar": "Game-Turn is the source key; year/month/week are copied from the validated calendar row.",
                "land_schedule": "Keep the source Game-Turn and OpStage unchanged. Arrivals are due when the stated stage's naval-convoy arrival phase opens (20.11-20.15). Withdrawals are checked after the stated Operations Stage's last phase (R-155).",
                "air_schedule": "Keep the printed period and Game-Turn range. Monthly totals may be spread across the month's Game-Turns; each chosen arrival is at a naval-convoy arrival phase (34.84-34.87). A source row without an OpStage does not receive an invented OpStage.",
                "pilots": "Keep each nation-specific month range and die table. Pilot arrivals use the first Operations Stage's naval-convoy arrival phase (34.83, 34.88, 34.89); the fixed Marseille record remains at its source Game-Turn.",
                "production": "Keep the full source production tables. Planning, dice, allocation, arrival delays and resource effects are not resolved by this catalog.",
                "event_ids": "Stable source-row and item indexes identify catalog records for a later idempotent runtime; the catalog does not execute or deduplicate game events.",
                "air_event_timing_refs": {
                    "air-monthly-arrival": "At a naval-convoy arrival phase; the source month total may be spread across its Game-Turns, with all of a Game-Turn's aircraft allowed in its first Operations Stage (34.84, 34.86, 34.87).",
                    "air-monthly-withdrawal": "At the start of the source month; the rule text does not specify a finer phase (34.85).",
                },
            },
            "source_tables": list(self.source_tables),
            "validation_inputs": list(self.validation_inputs),
            "calendar": list(self.calendar),
            "land_events": list(self.land_events),
            "air_periods": list(self.air_periods),
            "air_events": list(self.air_events),
            "pilot_arrivals": self.pilot_arrivals,
            "production_tables": list(self.production_tables),
            "summary": self.summary,
            "runtime_consumer": None,
            "runtime_disposition": (
                "Validated source catalog only; runtime event execution, exactly-once "
                "persistence, and production resolution remain unimplemented."
            ),
            "runtime_dependencies": ["P02-05", "P02-07", "P02-10"],
        }


def _sha256(path: Path) -> str:
    try:
        return hashlib.sha256(path.read_bytes()).hexdigest()
    except OSError as exc:
        raise ScheduleManifestError(f"{path}: unable to read input: {exc}") from exc


def _read_json(path: Path, label: str) -> dict[str, Any]:
    try:
        value = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, UnicodeError, json.JSONDecodeError) as exc:
        raise ScheduleManifestError(f"{label}: invalid or missing JSON: {exc}") from exc
    if not isinstance(value, dict):
        raise ScheduleManifestError(f"{label} /: expected an object")
    return value


def _source_hashes(path: Path) -> dict[str, str]:
    try:
        with path.open(encoding="utf-8", newline="") as stream:
            reader = csv.DictReader(stream)
            if reader.fieldnames is None or not {"path", "sha256"}.issubset(
                reader.fieldnames
            ):
                raise ScheduleManifestError(f"{path}: expected path and sha256 columns")
            hashes: dict[str, str] = {}
            for row in reader:
                item_path = row["path"]
                if item_path in hashes:
                    raise ScheduleManifestError(
                        f"{path}: duplicate source path {item_path}"
                    )
                hashes[item_path] = row["sha256"]
    except OSError as exc:
        raise ScheduleManifestError(
            f"{path}: unable to read source ledger: {exc}"
        ) from exc
    return hashes


def _verify_hash(path: Path, label: str, expected: str | None) -> str:
    actual = _sha256(path)
    if expected is None:
        raise ScheduleManifestError(f"{label}: path is absent from source hash ledger")
    if actual != expected:
        raise ScheduleManifestError(
            f"{label}: source hash mismatch; expected {expected}, got {actual}"
        )
    return actual


def _load_table(table_id: str, data_dir: Path) -> table_manifest.ValidatedTable:
    try:
        return table_manifest.load_table(table_id, data_dir=data_dir)
    except table_manifest.TableLoadError as exc:
        raise ScheduleManifestError(str(exc)) from exc


def _calendar_rows(
    document: dict[str, Any],
) -> tuple[list[dict[str, Any]], dict[int, dict[str, int]]]:
    rows = document.get("rows")
    if not isinstance(rows, list) or len(rows) != 111:
        raise ScheduleManifestError("calendar/rows: expected exactly 111 turns")
    by_turn: dict[int, dict[str, int]] = {}
    for expected_turn, row in enumerate(rows, start=1):
        label = f"calendar/rows/{expected_turn - 1}"
        turn = row["game_turn"]
        if turn != expected_turn:
            raise ScheduleManifestError(
                f"{label}/game_turn: expected {expected_turn}, got {turn}"
            )
        if row["week"] not in (1, 2, 3, 4):
            raise ScheduleManifestError(f"{label}/week: expected 1..4")
        if not 1 <= row["month"] <= 12 or row["year"] < 1940:
            raise ScheduleManifestError(f"{label}: invalid year/month")
        by_turn[turn] = row
        if expected_turn == 1:
            continue
        previous = rows[expected_turn - 2]
        expected_week = previous["week"] + 1
        expected_month = previous["month"]
        expected_year = previous["year"]
        if expected_week == 5:
            expected_week = 1
            expected_month += 1
            if expected_month == 13:
                expected_month = 1
                expected_year += 1
        if (row["week"], row["month"], row["year"]) != (
            expected_week,
            expected_month,
            expected_year,
        ):
            raise ScheduleManifestError(
                f"{label}: calendar is not a contiguous four-week sequence"
            )
    return [dict(row) for row in rows], by_turn


def _normalize_land_events(
    document: dict[str, Any],
    calendar_by_turn: dict[int, dict[str, int]],
    unit_ids: set[str],
) -> list[dict[str, Any]]:
    withdrawal_ids_by_stage: dict[tuple[int, int], list[str]] = {}
    for row_index, row in enumerate(document["rows"], start=1):
        if row["kind"] == "withdraws":
            stage = (row["game_turn"], row["opstage"])
            withdrawal_ids_by_stage.setdefault(stage, []).append(
                f"reinforcement-schedule:row-{row_index:04d}"
            )

    events: list[dict[str, Any]] = []
    for row_index, row in enumerate(document["rows"], start=1):
        event_id = f"reinforcement-schedule:row-{row_index:04d}"
        game_turn = row["game_turn"]
        if game_turn not in calendar_by_turn:
            raise ScheduleManifestError(
                f"reinforcement-schedule/rows/{row_index - 1}/game_turn: "
                f"unknown Game-Turn {game_turn}"
            )
        unit_fields = {
            field: list(row.get(field, [])) for field in ("units", "less", "hq_only")
        }
        for field, references in unit_fields.items():
            unknown = [unit_id for unit_id in references if unit_id not in unit_ids]
            if unknown:
                raise ScheduleManifestError(
                    f"reinforcement-schedule/rows/{row_index - 1}/{field}: "
                    f"unknown unit references {unknown}"
                )
        nations = sorted(
            {
                match.group(1)
                for unit_id in unit_fields["units"]
                if (match := UNIT_ID.fullmatch(unit_id)) is not None
            }
        )
        transport_sources: list[dict[str, Any]] = []
        for reference_index, reference in enumerate(row.get("transport_from", [])):
            source_stage = (reference["game_turn"], reference["opstage"])
            source_label = (
                f"reinforcement-schedule/rows/{row_index - 1}/"
                f"transport_from/{reference_index}"
            )
            if source_stage[0] not in calendar_by_turn or source_stage[1] not in (
                1,
                2,
                3,
            ):
                raise ScheduleManifestError(
                    f"{source_label}: invalid source stage {reference}"
                )
            if source_stage >= (game_turn, row["opstage"]):
                raise ScheduleManifestError(
                    f"{source_label}: transport source is not earlier"
                )
            withdrawal_ids = withdrawal_ids_by_stage.get(source_stage, [])
            if not withdrawal_ids:
                raise ScheduleManifestError(
                    f"{source_label}: no withdrawal is scheduled at {source_stage}"
                )
            transport_sources.append(
                {
                    "original_time": dict(reference),
                    "withdrawal_event_ids": list(withdrawal_ids),
                }
            )
        kind = row["kind"]
        if kind == "arrives":
            timing = {
                "phase": "naval-convoy-arrival",
                "when": "the stated Operations Stage opens",
                "source_cases": ["20.11", "20.12", "20.13", "20.14", "20.15"],
                "rulings": ["R-100"],
            }
        elif kind == "withdraws":
            timing = {
                "phase": "end-of-operations-stage",
                "when": "after the stated Operations Stage's last phase",
                "source_cases": ["20.8", "20.81", "20.82", "20.83", "20.84", "20.85"],
                "rulings": ["R-154", "R-155", "R-156", "R-157"],
            }
        else:
            raise ScheduleManifestError(
                f"reinforcement-schedule/rows/{row_index - 1}/kind: "
                f"unsupported kind {kind!r}"
            )
        events.append(
            {
                "event_id": event_id,
                "kind": kind,
                "side": row["side"],
                "nation_codes": nations,
                "original_time": {
                    "game_turn": game_turn,
                    "opstage": row["opstage"],
                },
                "normalized_time": {
                    "game_turn": game_turn,
                    "opstage": row["opstage"],
                    "calendar": dict(calendar_by_turn[game_turn]),
                },
                "timing": timing,
                "unit_references": unit_fields["units"],
                "less_unit_references": unit_fields["less"],
                "hq_only_unit_references": unit_fields["hq_only"],
                "transport_from": transport_sources,
                "source_path": "data/tables/reinforcement-schedule.json",
                "source_row": row_index,
                "source_pointer": f"/rows/{row_index - 1}",
            }
        )
    return events


def _normalize_air_events(
    tables: dict[str, table_manifest.ValidatedTable],
    calendar_by_turn: dict[int, dict[str, int]],
    aircraft_ids: set[str],
) -> tuple[list[dict[str, Any]], list[dict[str, Any]]]:
    periods: list[dict[str, Any]] = []
    events: list[dict[str, Any]] = []
    for table_id, side in AIR_TABLE_SIDES.items():
        document = tables[table_id].document
        for row_index, row in enumerate(document["rows"], start=1):
            game_turns = row["game_turns"]
            start, end = game_turns["from"], game_turns["to"]
            if (
                start > end
                or start not in calendar_by_turn
                or end not in calendar_by_turn
            ):
                raise ScheduleManifestError(
                    f"{table_id}/rows/{row_index - 1}/game_turns: invalid range {game_turns}"
                )
            period_id = f"{table_id}:row-{row_index:04d}"
            event_ids: dict[str, list[str]] = {"arrives": [], "withdraws": []}
            for source_kind, action in (
                ("arrivals", "arrives"),
                ("withdrawals", "withdraws"),
            ):
                for item_index, item in enumerate(row.get(source_kind, []), start=1):
                    aircraft_id = item.get("aircraft_id")
                    if aircraft_id is not None and aircraft_id not in aircraft_ids:
                        raise ScheduleManifestError(
                            f"{table_id}/rows/{row_index - 1}/{source_kind}/{item_index - 1}/aircraft_id: "
                            f"unknown aircraft {aircraft_id}"
                        )
                    source_nation = item.get("nation")
                    nation = (
                        NATION_ALIASES.get(source_nation) if source_nation else None
                    )
                    if source_nation is not None and nation is None:
                        raise ScheduleManifestError(
                            f"{table_id}/rows/{row_index - 1}/{source_kind}/{item_index - 1}/nation: "
                            f"unknown nation {source_nation!r}"
                        )
                    event_id = f"{period_id}:{action}-{item_index:03d}"
                    event_ids[action].append(event_id)
                    events.append(
                        {
                            "event_id": event_id,
                            "kind": action,
                            "side": side,
                            "nation_code": nation,
                            "source_nation": source_nation,
                            "period_id": period_id,
                            "timing_ref": (
                                "air-monthly-arrival"
                                if action == "arrives"
                                else "air-monthly-withdrawal"
                            ),
                            "aircraft_reference": aircraft_id,
                            "source_path": f"data/tables/{table_id}.json",
                            "source_row": row_index,
                            "source_item": item_index,
                            "count": item.get("count"),
                            "source_pointer": (
                                f"/rows/{row_index - 1}/{source_kind}/{item_index - 1}"
                            ),
                        }
                    )
            periods.append(
                {
                    "period_id": period_id,
                    "side": side,
                    "original_period": row["period"],
                    "original_game_turns": dict(game_turns),
                    "normalized_time": {
                        "game_turn_from": start,
                        "game_turn_to": end,
                        "opstage": None,
                        "calendar_start": dict(calendar_by_turn[start]),
                        "calendar_end": dict(calendar_by_turn[end]),
                    },
                    "event_ids": event_ids,
                    "source_path": f"data/tables/{table_id}.json",
                    "source_row": row_index,
                    "source_pointer": f"/rows/{row_index - 1}",
                }
            )
    return periods, events


def _month_turn_range(
    month_label: str, calendar_by_turn: dict[int, dict[str, int]], label: str
) -> tuple[int, int]:
    try:
        year_text, month_text = month_label.split("-", 1)
        year, month = int(year_text), int(month_text)
    except (AttributeError, ValueError) as exc:
        raise ScheduleManifestError(
            f"{label}: invalid month label {month_label!r}"
        ) from exc
    turns = [
        turn
        for turn, row in calendar_by_turn.items()
        if row["year"] == year and row["month"] == month
    ]
    if not turns:
        raise ScheduleManifestError(
            f"{label}: month {month_label!r} is absent from calendar"
        )
    return min(turns), max(turns)


def _normalize_pilots(
    table: table_manifest.ValidatedTable,
    calendar_by_turn: dict[int, dict[str, int]],
) -> dict[str, Any]:
    document = table.document
    nation_rows: list[dict[str, Any]] = []
    fixed_events: list[dict[str, Any]] = []
    seen_nations: set[str] = set()
    for nation_record in document["nations"]:
        nation = nation_record["nation"]
        if nation in seen_nations:
            raise ScheduleManifestError(
                f"pilot-arrival/nations: duplicate nation {nation}"
            )
        seen_nations.add(nation)
        expected_dice = list(range(2, 13))
        actual_dice = [row["dice"] for row in nation_record["rows"]]
        if actual_dice != expected_dice:
            raise ScheduleManifestError(
                f"pilot-arrival/nations/{nation}/rows: expected dice 2..12 exactly once"
            )
        start_turn, _ = _month_turn_range(
            nation_record["from"], calendar_by_turn, f"pilot-arrival/{nation}/from"
        )
        _, end_turn = _month_turn_range(
            nation_record["to"], calendar_by_turn, f"pilot-arrival/{nation}/to"
        )
        if start_turn > end_turn:
            raise ScheduleManifestError(
                f"pilot-arrival/{nation}: month range ends before it starts"
            )
        nation_rows.append(
            {
                "nation_code": nation,
                "month_from": nation_record["from"],
                "month_to": nation_record["to"],
                "normalized_time": {
                    "game_turn_from": start_turn,
                    "game_turn_to": end_turn,
                    "opstage": None,
                },
                "trigger": {
                    "phase": "first-operations-stage-naval-convoy-arrival",
                    "source_cases": ["34.83", "34.88", "34.89"],
                    "rulings": ["R-115"],
                },
                "dice_rows": [dict(row) for row in nation_record["rows"]],
                "fixed_source_records": [
                    dict(row) for row in nation_record.get("fixed", [])
                ],
            }
        )
        for fixed_index, fixed in enumerate(nation_record.get("fixed", []), start=1):
            turn = fixed["game_turn"]
            if turn not in calendar_by_turn:
                raise ScheduleManifestError(
                    f"pilot-arrival/{nation}/fixed/{fixed_index - 1}/game_turn: "
                    f"unknown Game-Turn {turn}"
                )
            fixed_events.append(
                {
                    "event_id": f"pilot-arrival:{nation}:fixed-{fixed_index:03d}",
                    "nation_code": nation,
                    "kind": "fixed-pilot-arrival",
                    "original_time": {"game_turn": turn},
                    "normalized_time": {
                        "game_turn": turn,
                        "opstage": None,
                        "calendar": dict(calendar_by_turn[turn]),
                    },
                    "timing": {
                        "phase": "first-operations-stage-naval-convoy-arrival",
                        "source_cases": ["34.83", "34.88", "34.89"],
                        "rulings": ["R-115"],
                    },
                    "source_path": "data/tables/pilot-arrival.json",
                    "source_nation": nation,
                    "source_record": dict(fixed),
                }
            )
    if seen_nations != {"cw", "de", "it"}:
        raise ScheduleManifestError(
            f"pilot-arrival/nations: expected cw, de and it; found {sorted(seen_nations)}"
        )
    return {
        "source_path": table.source_path,
        "source_sha256": table.sha256,
        "source_references": sorted(document["sources"]),
        "source_notes": list(document.get("notes", [])),
        "monthly_tables": nation_rows,
        "fixed_events": fixed_events,
    }


def _table_summary(
    table: table_manifest.ValidatedTable, schema_sha: str
) -> dict[str, Any]:
    document = table.document
    rows = document.get("rows")
    if isinstance(rows, list):
        row_count: int | None = len(rows)
    elif table.table_id == "cw-production":
        row_count = sum(
            len(document[section]["rows"])
            for section in ("trucks", "infantry", "chart")
        )
    elif table.table_id == "axis-replacement-pool":
        row_count = sum(
            len(document[section]["rows"])
            for section in ("trucks", "german", "italian")
        )
    elif table.table_id == "pilot-arrival":
        row_count = sum(len(nation["rows"]) for nation in document["nations"])
    else:
        row_count = None
    return {
        "table_id": table.table_id,
        "source_path": table.source_path,
        "source_sha256": table.sha256,
        "schema_path": table.schema_path,
        "schema_sha256": schema_sha,
        "source_references": sorted(
            {
                source
                for value in _walk(document)
                for source in (
                    value
                    if isinstance(value, list)
                    and all(isinstance(x, str) for x in value)
                    else []
                )
            }
        ),
        "top_level_keys": sorted(document),
        "record_count": row_count,
    }


def _walk(value: Any):
    if isinstance(value, dict):
        for key, child in value.items():
            if key == "sources" and isinstance(child, list):
                yield child
            yield from _walk(child)
    elif isinstance(value, list):
        for child in value:
            yield from _walk(child)


def load_catalog(
    data_dir: Path = DATA,
    source_hashes_path: Path = SOURCE_HASHES_PATH,
    rule_root: Path = VENDOR_ROOT,
) -> ScheduleCatalog:
    """Schema-check schedule sources, pin them to the ledger, and normalize timing."""
    data_dir = Path(data_dir)
    rule_root = Path(rule_root)
    if not (data_dir / "tables").is_dir():
        raise ScheduleManifestError(
            f"{data_dir / 'tables'}: source table directory is missing"
        )
    ledger = _source_hashes(Path(source_hashes_path))
    audit = _read_json(AUDIT_MANIFEST_PATH, "docs/planning/Audit_Manifest.json")
    table_manifest_doc = _read_json(
        TABLE_MANIFEST_PATH, "docs/data/table-manifest.json"
    )
    if (
        table_manifest_doc["source_pin"]["commit"] != audit["source_commit"]
        or table_manifest_doc["source_pin"]["git_tree"] != audit["source_tree_sha1"]
    ):
        raise ScheduleManifestError("table manifest and archive audit pin disagree")

    loaded = {table_id: _load_table(table_id, data_dir) for table_id in TABLE_IDS}
    manifest_entries = {
        entry["id"]: entry for entry in table_manifest_doc.get("entries", [])
    }
    source_rows: list[dict[str, Any]] = []
    validation: dict[str, str] = {}
    for table_id in TABLE_IDS:
        table = loaded[table_id]
        table_path = data_dir / "tables" / f"{table_id}.json"
        schema_path = data_dir / "schema" / f"{table_id}.schema.json"
        source_sha = _verify_hash(
            table_path, table.source_path, ledger.get(table.source_path)
        )
        schema_relative = f"data/schema/{table_id}.schema.json"
        schema_sha = _verify_hash(
            schema_path, schema_relative, ledger.get(schema_relative)
        )
        entry = manifest_entries.get(table_id)
        if (
            entry is None
            or entry["source_sha256"] != source_sha
            or entry["schema_sha256"] != schema_sha
        ):
            raise ScheduleManifestError(
                f"table-manifest.json: {table_id} source or schema hash disagrees"
            )
        source_rows.append(_table_summary(table, schema_sha))
        validation[table.source_path] = source_sha
        validation[table.schema_path] = schema_sha

    oa_catalog = oa_manifest.load_catalog(data_dir=data_dir)
    unit_ids = {record.unit_id for record in oa_catalog.records}
    for table_input in oa_catalog.validation_tables:
        source_path = table_input["path"]
        path = data_dir / source_path.removeprefix("data/")
        verified = _verify_hash(path, source_path, ledger.get(source_path))
        if verified != table_input["sha256"]:
            raise ScheduleManifestError(
                f"{source_path}: OA reference-table hash disagrees"
            )
        validation[source_path] = verified
    for source_file in oa_catalog.source_files:
        source_path = source_file["path"]
        path = data_dir / source_path.removeprefix("data/")
        verified = _verify_hash(path, source_path, ledger.get(source_path))
        if verified != source_file["sha256"]:
            raise ScheduleManifestError(f"{source_path}: OA catalog hash disagrees")
        validation[source_path] = verified

    for relative_path in RULE_INPUTS:
        path = rule_root / relative_path
        digest = _verify_hash(path, relative_path, ledger.get(relative_path))
        validation[relative_path] = digest

    calendar_rows, calendar_by_turn = _calendar_rows(dict(loaded["calendar"].document))
    calendar = [
        {
            "game_turn": row["game_turn"],
            "original_notation": dict(row),
            "normalized_date": {
                "year": row["year"],
                "month": row["month"],
                "week": row["week"],
            },
        }
        for row in calendar_rows
    ]
    land_events = _normalize_land_events(
        dict(loaded[LAND_TABLE].document), calendar_by_turn, unit_ids
    )
    aircraft_ids = {
        row["id"] for row in loaded["aircraft-characteristics"].document["rows"]
    }
    air_periods, air_events = _normalize_air_events(
        loaded, calendar_by_turn, aircraft_ids
    )
    pilot_arrivals = _normalize_pilots(loaded[PILOT_TABLE], calendar_by_turn)
    production_tables: list[dict[str, Any]] = []
    for table_id in PRODUCTION_TABLES:
        table = loaded[table_id]
        production_tables.append(
            {
                "table_id": table_id,
                "source_path": table.source_path,
                "source_sha256": table.sha256,
                "source_references": sorted(table.document["sources"]),
                "source_document": dict(table.document),
            }
        )

    event_ids = [
        event["event_id"]
        for event in (*land_events, *air_events, *pilot_arrivals["fixed_events"])
    ]
    if len(event_ids) != len(set(event_ids)):
        raise ScheduleManifestError("normalized event IDs are not unique")
    counts = {
        "calendar_turns": len(calendar),
        "land_event_rows": len(land_events),
        "land_events_by_kind": dict(Counter(event["kind"] for event in land_events)),
        "land_events_by_side": dict(Counter(event["side"] for event in land_events)),
        "air_periods_by_side": dict(Counter(period["side"] for period in air_periods)),
        "air_events_by_side_and_kind": {
            side: dict(
                Counter(event["kind"] for event in air_events if event["side"] == side)
            )
            for side in ("cw", "axis")
        },
        "pilot_nations": [
            row["nation_code"] for row in pilot_arrivals["monthly_tables"]
        ],
        "fixed_pilot_events": len(pilot_arrivals["fixed_events"]),
        "production_source_tables": len(production_tables),
        "event_definition_count": len(event_ids),
    }
    return ScheduleCatalog(
        source_pin={
            "commit": audit["source_commit"],
            "tree": audit["source_tree_sha1"],
        },
        source_tables=tuple(source_rows),
        validation_inputs=tuple(
            {"path": path, "sha256": digest}
            for path, digest in sorted(validation.items())
        ),
        calendar=tuple(calendar),
        land_events=tuple(land_events),
        air_periods=tuple(air_periods),
        air_events=tuple(air_events),
        pilot_arrivals=pilot_arrivals,
        production_tables=tuple(production_tables),
        summary=counts,
    )


def manifest_text(data_dir: Path = DATA) -> str:
    return (
        json.dumps(load_catalog(data_dir).manifest(), indent=2, ensure_ascii=False)
        + "\n"
    )


def write_manifest(
    output_path: Path = OUTPUT_PATH, data_dir: Path = DATA, check: bool = False
) -> bool:
    """Check or atomically write the catalog; return True when it changed."""
    output_path = Path(output_path)
    content = manifest_text(data_dir)
    if check:
        try:
            current = output_path.read_text(encoding="utf-8")
        except OSError as exc:
            raise ScheduleManifestError(
                f"{output_path}: cannot read generated manifest: {exc}"
            ) from exc
        if current != content:
            raise ScheduleManifestError(
                f"{output_path}: stale; regenerate the schedule manifest"
            )
        return False
    try:
        current = output_path.read_text(encoding="utf-8")
    except FileNotFoundError:
        current = None
    except OSError as exc:
        raise ScheduleManifestError(
            f"{output_path}: cannot read generated manifest: {exc}"
        ) from exc
    if current == content:
        return False
    output_path.parent.mkdir(parents=True, exist_ok=True)
    descriptor, temporary_name = tempfile.mkstemp(
        prefix=f".{output_path.name}.", suffix=".tmp", dir=output_path.parent
    )
    try:
        with os.fdopen(descriptor, "w", encoding="utf-8", newline="\n") as stream:
            stream.write(content)
            stream.flush()
            os.fsync(stream.fileno())
        os.replace(temporary_name, output_path)
    finally:
        if os.path.exists(temporary_name):
            os.unlink(temporary_name)
    return True


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--check", action="store_true", help="check the generated artifact"
    )
    parser.add_argument("--data-dir", type=Path, default=DATA)
    parser.add_argument("--output", type=Path, default=OUTPUT_PATH)
    args = parser.parse_args()
    try:
        changed = write_manifest(args.output, args.data_dir, check=args.check)
    except ScheduleManifestError as exc:
        parser.exit(1, f"schedule_manifest: {exc}\n")
    action = "check" if args.check else ("write" if changed else "unchanged")
    print(f"schedule-manifest --{action}: OK")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
