"""Schedule catalog tests with independent source-derived values."""

from __future__ import annotations

import copy
import json
import shutil
from pathlib import Path

import oa_manifest
import pytest
import table_manifest
from schedule_manifest import (
    DATA,
    ROOT,
    ScheduleManifestError,
    _calendar_rows,
    _normalize_air_events,
    _normalize_land_events,
    load_catalog,
    write_manifest,
)

GOLDEN_PATH = ROOT / "docs" / "evidence" / "P01-07-schedule-golden.json"


def _golden() -> dict:
    return json.loads(GOLDEN_PATH.read_text(encoding="utf-8"))


def _calendar() -> tuple[list[dict], dict[int, dict[str, int]]]:
    table = table_manifest.load_table("calendar")
    return _calendar_rows(dict(table.document))


def test_january_1942_br20_count_stays_unresolved_in_catalog() -> None:
    source = table_manifest.load_table("axis-air-reinforcement-schedule")
    source_row = source.document["rows"][16]
    source_item = source_row["arrivals"][11]

    assert source_row["period"] == "Jan, 1942 (GT 63...66)"
    assert source_item["aircraft"] == "BR20"
    assert source_item["count_as_printed"] == "B"
    assert source_item["count"] is None

    manifest = load_catalog().manifest()
    events = [
        event
        for event in manifest["air_events"]
        if event["source_pointer"] == "/rows/16/arrivals/11"
        and event["source_path"]
        == "data/tables/axis-air-reinforcement-schedule.json"
    ]

    assert len(events) == 1
    assert events[0]["aircraft_reference"] == "aircraft:it:b-r-20-cicogna"
    assert events[0]["source_nation"] == "italian"
    assert events[0]["count"] is None


def test_schedule_catalog_matches_independent_source_golden() -> None:
    golden = _golden()
    catalog = load_catalog()
    manifest = catalog.manifest()
    summary = manifest["summary"]

    assert manifest["source_pin"] == golden["source_pin"]
    assert {
        row["table_id"]: row["source_sha256"] for row in manifest["source_tables"]
    } == golden["source_table_sha256"]
    expected = golden["expected_source_counts"]
    for key in (
        "calendar_turns",
        "land_event_rows",
        "land_events_by_kind",
        "land_events_by_side",
        "air_periods_by_side",
        "air_events_by_side_and_kind",
        "event_definition_count",
    ):
        assert summary[key] == expected[key], key
    assert (
        sum(len(event["unit_references"]) for event in manifest["land_events"])
        == expected["land_unit_references"]
    )
    assert (
        sum(len(event["less_unit_references"]) for event in manifest["land_events"])
        == expected["land_exclusion_unit_references"]
    )
    assert (
        sum(len(event["hq_only_unit_references"]) for event in manifest["land_events"])
        == expected["land_hq_only_unit_references"]
    )
    transport_refs = [
        reference
        for event in manifest["land_events"]
        for reference in event["transport_from"]
    ]
    assert len(transport_refs) == expected["transport_source_references"]
    assert (
        sum(bool(event["transport_from"]) for event in manifest["land_events"])
        == expected["transport_reference_rows"]
    )
    withdrawal_ids = {
        event["event_id"]
        for event in manifest["land_events"]
        if event["kind"] == "withdraws"
    }
    assert all(
        set(reference["withdrawal_event_ids"]).issubset(withdrawal_ids)
        for reference in transport_refs
    )
    assert summary["pilot_nations"] == ["cw", "it", "de"]
    assert summary["fixed_pilot_events"] == 1
    assert summary["production_source_tables"] == 2

    actual_pilots = {
        row["nation_code"]: {
            "from": row["month_from"],
            "to": row["month_to"],
            "dice_rows": len(row["dice_rows"]),
        }
        for row in manifest["pilot_arrivals"]["monthly_tables"]
    }
    assert actual_pilots == {
        nation: {key: value for key, value in expected_row.items() if key != "fixed"}
        for nation, expected_row in expected["pilot_tables"].items()
    }
    fixed = manifest["pilot_arrivals"]["fixed_events"]
    assert [
        {
            "game_turn": event["original_time"]["game_turn"],
            "pilot": event["source_record"]["pilot"],
        }
        for event in fixed
    ] == expected["pilot_tables"]["de"]["fixed"]

    production_counts = {
        table["table_id"]: table["record_count"]
        for table in manifest["source_tables"]
        if table["table_id"] in ("cw-production", "axis-replacement-pool")
    }
    assert production_counts == expected["production_rows"]

    first, last = (
        manifest["calendar"][0]["normalized_date"],
        manifest["calendar"][-1]["normalized_date"],
    )
    assert {"game_turn": 1, **first} == golden["calendar_boundaries"]["first"]
    assert {"game_turn": 111, **last} == golden["calendar_boundaries"]["last"]
    assert manifest["runtime_consumer"] is None
    assert "exactly-once persistence" in manifest["runtime_disposition"]


def test_catalog_events_keep_source_time_phase_and_nationality_distinct() -> None:
    manifest = load_catalog().manifest()
    events = [
        *manifest["land_events"],
        *manifest["air_events"],
        *manifest["pilot_arrivals"]["fixed_events"],
    ]
    event_ids = [event["event_id"] for event in events]
    assert len(event_ids) == len(set(event_ids)) == 887

    land_arrival = next(
        event for event in manifest["land_events"] if event["kind"] == "arrives"
    )
    land_withdrawal = next(
        event for event in manifest["land_events"] if event["kind"] == "withdraws"
    )
    assert land_arrival["timing"]["phase"] == "naval-convoy-arrival"
    assert land_arrival["source_pointer"].startswith("/rows/")
    assert (
        land_arrival["normalized_time"]["game_turn"]
        == land_arrival["original_time"]["game_turn"]
    )
    assert land_withdrawal["timing"]["phase"] == "end-of-operations-stage"

    cw_air = next(event for event in manifest["air_events"] if event["side"] == "cw")
    axis_air = next(
        event for event in manifest["air_events"] if event["side"] == "axis"
    )
    assert cw_air["nation_code"] is None
    periods = {period["period_id"]: period for period in manifest["air_periods"]}
    assert periods[cw_air["period_id"]]["normalized_time"]["opstage"] is None
    assert axis_air["nation_code"] in {"de", "it"}
    assert axis_air["source_nation"] in {"german", "italian"}
    assert "source_pointer" in axis_air

    pilot_by_nation = {
        row["nation_code"]: row for row in manifest["pilot_arrivals"]["monthly_tables"]
    }
    assert set(pilot_by_nation) == {"cw", "de", "it"}
    assert pilot_by_nation["de"]["trigger"]["rulings"] == ["R-115"]


def test_calendar_rejects_gaps_or_month_week_discontinuities() -> None:
    table = table_manifest.load_table("calendar")
    document = copy.deepcopy(dict(table.document))
    document["rows"][1]["game_turn"] = 4
    with pytest.raises(ScheduleManifestError, match="expected 2, got 4"):
        _calendar_rows(document)

    document = copy.deepcopy(dict(table.document))
    document["rows"][4]["week"] = 2
    with pytest.raises(ScheduleManifestError, match="contiguous four-week sequence"):
        _calendar_rows(document)


def test_unknown_unit_and_aircraft_references_are_rejected() -> None:
    _, calendar_by_turn = _calendar()
    land = copy.deepcopy(
        dict(table_manifest.load_table("reinforcement-schedule").document)
    )
    oa = oa_manifest.load_catalog()
    unit_ids = {record.unit_id for record in oa.records}
    land["rows"][0]["units"] = ["unit:cw:not-in-the-pinned-oa"]
    with pytest.raises(ScheduleManifestError, match="unknown unit references"):
        _normalize_land_events(land, calendar_by_turn, unit_ids)

    land = copy.deepcopy(
        dict(table_manifest.load_table("reinforcement-schedule").document)
    )
    land["rows"][0]["transport_from"] = [{"game_turn": 1, "opstage": 1}]
    with pytest.raises(ScheduleManifestError, match="no withdrawal is scheduled"):
        _normalize_land_events(land, calendar_by_turn, unit_ids)

    air_tables = {
        table_id: table_manifest.load_table(table_id)
        for table_id in (
            "air-reinforcement-schedule",
            "axis-air-reinforcement-schedule",
        )
    }
    broken = copy.deepcopy(dict(air_tables["air-reinforcement-schedule"].document))
    item = next(
        event
        for row in broken["rows"]
        for event in row["arrivals"]
        if "aircraft_id" in event
    )
    item["aircraft_id"] = "aircraft:cw:not-in-the-pinned-catalog"
    air_tables["air-reinforcement-schedule"] = table_manifest.ValidatedTable(
        table_id="air-reinforcement-schedule",
        source_path="data/tables/air-reinforcement-schedule.json",
        schema_path="data/schema/air-reinforcement-schedule.schema.json",
        sha256="test-only",
        document=broken,
    )
    aircraft = {
        row["id"]
        for row in table_manifest.load_table("aircraft-characteristics").document[
            "rows"
        ]
    }
    with pytest.raises(ScheduleManifestError, match="unknown aircraft"):
        _normalize_air_events(air_tables, calendar_by_turn, aircraft)


def _copy_catalog_inputs(destination: Path) -> Path:
    target = destination / "data"
    shutil.copytree(DATA, target)
    return target


def test_missing_and_tampered_inputs_fail_without_replacing_output(
    tmp_path: Path,
) -> None:
    data_dir = _copy_catalog_inputs(tmp_path)
    output = tmp_path / "schedule.json"
    output.write_text("previous-good-snapshot\n", encoding="utf-8")

    pilot_path = data_dir / "tables" / "pilot-arrival.json"
    original = pilot_path.read_bytes()
    pilot_path.unlink()
    with pytest.raises(ScheduleManifestError, match="pilot-arrival.json.*missing"):
        write_manifest(output, data_dir)
    assert output.read_text(encoding="utf-8") == "previous-good-snapshot\n"

    pilot_path.write_bytes(original)
    calendar_path = data_dir / "tables" / "calendar.json"
    calendar_path.write_bytes(calendar_path.read_bytes() + b" ")
    with pytest.raises(ScheduleManifestError, match="calendar.json.*hash mismatch"):
        write_manifest(output, data_dir)
    assert output.read_text(encoding="utf-8") == "previous-good-snapshot\n"


def test_generation_is_deterministic_and_check_mode_does_not_mutate(
    tmp_path: Path,
) -> None:
    output = tmp_path / "schedule.json"
    assert write_manifest(output) is True
    first = output.read_bytes()
    assert write_manifest(output) is False
    assert output.read_bytes() == first
    assert write_manifest(output, check=True) is False
