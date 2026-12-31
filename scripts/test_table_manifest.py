"""Independent inventory and malformed-input tests for every source table."""

from __future__ import annotations

import copy
import csv
import json
import pathlib
import sys
from collections import Counter, defaultdict
from typing import Any

import pytest

ROOT = pathlib.Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))
import table_manifest as manifest

DATA = ROOT / "vendor" / "cna" / "data"
SCHEMAS = DATA / "schema"
TABLES = DATA / "tables"
HASH_FIXTURE = ROOT / "docs" / "evidence" / "P00-02-source-file-hashes.csv"
NO_ENUM_TABLES = {
    "air-reconnaissance",
    "anti-aircraft-results",
    "anti-armour-results",
    "axis-coastal-ships",
    "axis-convoy-level",
    "axis-malta-availability",
    "axis-malta-commitment",
    "calendar",
    "chariot-raid",
    "equivalent-weights",
    "harbour-mining",
    "malta-construction",
    "maneuver-adjustment",
    "morale-modifier",
    "motorisation-losses",
    "objective-loss",
    "patrol-reconnaissance",
    "patrol-survival",
    "port-capacity",
    "prisoners-captured",
    "sas-raid",
    "scramble",
    "tacair-kill",
}


def _independent_type(value: Any) -> str:
    if value is None:
        return "null"
    if isinstance(value, bool):
        return "boolean"
    if isinstance(value, int):
        return "integer"
    if isinstance(value, float):
        return "number"
    if isinstance(value, str):
        return "string"
    return "object" if isinstance(value, dict) else "array"


def _independent_inventory(value: Any) -> tuple[dict[str, list[str]], dict[str, int]]:
    """Enumerate observed types and list counts without using the catalog code."""
    observed: defaultdict[str, set[str]] = defaultdict(set)
    rows: Counter[str] = Counter()

    def visit(node: Any, pointer: str) -> None:
        observed[pointer].add(_independent_type(node))
        if isinstance(node, dict):
            for key in sorted(node):
                escaped = str(key).replace("~", "~0").replace("/", "~1")
                visit(node[key], f"{pointer}/{escaped}")
        elif isinstance(node, list):
            rows[pointer] += len(node)
            for child in node:
                visit(child, f"{pointer}/*")

    visit(value, "")
    return (
        {path: sorted(types) for path, types in sorted(observed.items())},
        dict(sorted(rows.items())),
    )


def _source_hashes() -> dict[str, str]:
    with HASH_FIXTURE.open(encoding="utf-8", newline="") as source:
        return {
            row["path"]: row["sha256"]
            for row in csv.DictReader(source)
            if row["path"].startswith("data/tables/")
            or row["path"].startswith("data/schema/")
        }


def _independent_sources(document: Any) -> list[str]:
    found: set[str] = set()

    def visit(node: Any) -> None:
        if isinstance(node, dict):
            for key, child in node.items():
                if key == "sources" and isinstance(child, list):
                    found.update(str(value) for value in child)
                visit(child)
        elif isinstance(node, list):
            for child in node:
                visit(child)

    visit(document)
    return sorted(found)


def _manifest_entries() -> dict[str, dict[str, Any]]:
    value = json.loads(manifest.MANIFEST_PATH.read_text(encoding="utf-8"))
    return {entry["id"]: entry for entry in value["entries"]}


def _independent_overlays() -> dict[str, list[dict[str, Any]]]:
    result: defaultdict[str, list[dict[str, Any]]] = defaultdict(list)
    for errata_path in sorted((DATA / "errata").glob("*.json")):
        errata = json.loads(errata_path.read_text(encoding="utf-8"))
        table_id = errata.get("table")
        if not isinstance(table_id, str):
            continue
        for patch in errata.get("patches", []):
            result[table_id].append(
                {
                    "errata_id": errata.get("id", errata_path.stem),
                    "operation": patch.get("op"),
                    "pointer": patch.get("path"),
                    "affects": sorted(errata.get("affects", [])),
                    "source_references": sorted(errata.get("sources", [])),
                }
            )
    for table_id in result:
        result[table_id].sort(key=lambda item: (item["errata_id"], item["pointer"]))
    return dict(result)


def test_independent_inventory_matches_every_table_path_key_hash_type_and_row_count() -> (
    None
):
    entries = _manifest_entries()
    source_hashes = _source_hashes()
    overlays = _independent_overlays()
    table_files = sorted(TABLES.glob("*.json"))

    assert len(table_files) == 78
    assert set(entries) == {path.stem for path in table_files}
    for path in table_files:
        table_id = path.stem
        entry = entries[table_id]
        document = json.loads(path.read_text(encoding="utf-8"))
        schema_path = SCHEMAS / f"{table_id}.schema.json"
        schema = json.loads(schema_path.read_text(encoding="utf-8"))
        observed_types, array_counts = _independent_inventory(document)

        assert entry["source_path"] == f"data/tables/{path.name}"
        assert entry["schema_path"] == f"data/schema/{schema_path.name}"
        assert entry["source_sha256"] == source_hashes[f"data/tables/{path.name}"]
        assert (
            entry["schema_sha256"] == source_hashes[f"data/schema/{schema_path.name}"]
        )
        assert entry["top_level_keys"] == sorted(document)
        assert entry["required_top_level_keys"] == sorted(schema["required"])
        assert entry["observed_json_types"] == observed_types
        assert entry["array_counts"] == array_counts
        assert entry["source_references"] == _independent_sources(document)
        assert entry["overlay_targets"] == overlays.get(table_id, [])
        assert entry["schema_contracts"]
        assert (
            entry["consumer"]["strict_catalog_loader"]
            == "scripts/table_manifest.py::load_table"
        )
        assert entry["consumer"]["source_validator"] == "vendor/cna/tools/check_data.py"
        assert entry["consumer"]["runtime_modules"] == []
        assert (
            "No game runtime module consumes"
            in entry["consumer"]["runtime_disposition"]
        )

    assert manifest.build_manifest() == json.loads(
        manifest.MANIFEST_PATH.read_text(encoding="utf-8")
    )


def test_rule_trace_register_links_table_sources_without_claiming_rule_implementation() -> (
    None
):
    references: defaultdict[str, set[str]] = defaultdict(set)

    def collect(node: Any, table_id: str) -> None:
        if isinstance(node, str) and node.startswith("CNA1979:"):
            references[node.removeprefix("CNA1979:")].add(table_id)
        elif isinstance(node, dict):
            for child in node.values():
                collect(child, table_id)
        elif isinstance(node, list):
            for child in node:
                collect(child, table_id)

    for path in sorted(TABLES.glob("*.json")):
        collect(json.loads(path.read_text(encoding="utf-8")), path.stem)

    with (ROOT / "docs/planning/Rule_Traceability_Register.csv").open(
        encoding="utf-8-sig", newline=""
    ) as source:
        rows = list(csv.DictReader(source))
    by_case = {row["case"]: row for row in rows}

    assert len(rows) == 1736
    clock_cases = {"5.1", "5.2"}
    opening_initiative_cases = {"7.11", "60.6"}
    opening_rail_terminal_cases = {"60.7"}
    opening_axis_attachment_cases = {"60.31"}
    materialization_cases = {"60.3", "60.31", "60.4", "60.41"}
    materialization_owner = "P07-01/P07-03 (#18/#19/#86/#88; confirmed opening unit identity/location/own-strength materialization only)"
    materialization_code = "scripts/setup_contract.py; runtime/src/session_handoff.rs; runtime/src/source_setup_contract.rs"
    materialization_tests = "scripts/test_setup_contract.py::test_opening_unit_materialization_actual_predecessor; runtime/tests/source_bound_session.rs::compiled_durable_opening_materialization_atomic_replay; runtime/tests/source_bound_session.rs::compiled_opening_completion_all_modeled_records_and_source_blockers"
    materialization_evidence = (
        "docs/evidence/P07-03-durable-opening-unit-materialization.md"
    )
    opening_direct_supply_cases = {"32.16", "32.21", "32.24"}
    stage_weather_cases = {"29.1", "29.6", "29.7"}
    organisation_cases = {"4.25", "6.3", "19.4"}
    training_cases = {"17.3", "17.32", "17.35"}
    reinforcement_cases = {"4.42", "20.11"}
    forward_supply_cases = {f"32.4{i}" for i in range(1, 8)}
    motorisation_cases = {"20.2", "20.66", "20.78", "32.51", "60.47", "60.92"}
    fleet_cases = {"30.59", "60.45"}
    naval_allowance_cases = {f"32.7{i}" for i in range(1, 6)}
    fleet_owner = "P07-01/P07-03 (#86/#88; opening CW fleet port assignment only)"
    fleet_code = "scripts/setup_contract.py::_derive_opening_fleet; runtime/src/session_handoff.rs; runtime/src/source_setup_contract.rs; client/src/HotseatSideView.tsx"
    fleet_tests = "scripts/test_setup_contract.py; runtime/tests/source_bound_session.rs::compiled_opening_fleet_exact_choices_and_privacy"
    fleet_evidence = "docs/evidence/P07-01-opening-commonwealth-fleet-ports.md"
    motorisation_owner = (
        "P04-22 (#58; controlled GT1 motorisation planning and TOE eligibility only)"
    )
    motorisation_code = (
        "runtime/src/motorisation_planning.rs; runtime/src/naval_supply_planning.rs"
    )
    motorisation_tests = "runtime/tests/motorisation_planning.rs"
    motorisation_evidence = (
        "docs/evidence/P04-controlled-opening-motorisation-planning.md"
    )
    prelude_owner = "controlled GT1 I/II forward supply prelude (#24/#27/#58)"
    supply_owner = "P04-22 (#58; controlled opening forward supply entitlement only)"
    prelude_code = "runtime/src/naval_supply_planning.rs"
    prelude_tests = "runtime/tests/naval_supply_planning.rs"
    prelude_evidence = "docs/evidence/P04-controlled-opening-forward-supply.md"
    partially_implemented = (
        clock_cases
        | opening_initiative_cases
        | opening_rail_terminal_cases
        | opening_axis_attachment_cases
        | materialization_cases
        | {"3.5", "32.81", "32.83", "32.53", "32.54", "59.63", "59.66"}
        | {"3.4", "3.33", "23.0"}
        | opening_direct_supply_cases
        | stage_weather_cases
        | organisation_cases
        | training_cases
        | reinforcement_cases
        | forward_supply_cases
        | motorisation_cases
        | fleet_cases
        | naval_allowance_cases
        | {"32.11", "32.18", "59.2", "59.65", "60.92"}
    )
    assert {
        case
        for case, row in by_case.items()
        if row["implementation_status"] == "partial"
    } == partially_implemented
    assert all(
        row["implementation_status"]
        == ("partial" if case in partially_implemented else "unassessed")
        for case, row in by_case.items()
    )
    for case in clock_cases:
        row = by_case[case]
        suffix = (
            "; controlled GT1 A-B-C cursor (#23/#24/#57); controlled joint C completion (#24/#55); "
            + prelude_owner
            if case == "5.2"
            else ""
        )
        assert row["owner_or_issue"] == "P02-05 (#22)" + suffix
        assert row["code_path"] == "engine/src/lib.rs" + (
            "; runtime/src/stage_cursor.rs; runtime/src/stage_joint_c.rs; "
            + prelude_code
            if case == "5.2"
            else ""
        )
        assert row["tests"] == "engine/tests/clock.rs" + (
            "; runtime/tests/stage_cursor.rs; runtime/tests/stage_joint_c.rs; "
            + prelude_tests
            if case == "5.2"
            else ""
        )
        assert row[
            "review_evidence"
        ] == "docs/evidence/P02-05-turn-clock-2026-12-04.md" + (
            "; docs/evidence/P02-controlled-stage-declaration-weather.md; docs/evidence/P02-controlled-joint-c-completion.md; "
            + prelude_evidence
            if case == "5.2"
            else ""
        )
    for case in opening_initiative_cases:
        row = by_case[case]
        assert row["owner_or_issue"].startswith("P02-06 (#23;")
        expected_code_tokens = {
            "7.11": ("apply_first_order_choice", "hotseat_choose_order"),
            "60.6": (
                "_resolve_hotseat_opening_initiative",
                "verify_setup_hotseat_contract",
            ),
        }
        assert all(token in row["code_path"] for token in expected_code_tokens[case])
        assert row["owner_or_issue"].endswith(
            "; controlled GT1 A-B-C cursor (#23/#24/#57)"
            + ("; " + prelude_owner if case == "60.6" else "")
        )
        assert row["code_path"].endswith(
            "; runtime/src/stage_cursor.rs"
            + ("; " + prelude_code if case == "60.6" else "")
        )
        assert "source_bound_session.rs" in row["tests"]
        assert row["tests"].endswith(
            "; runtime/tests/stage_cursor.rs"
            + ("; " + prelude_tests if case == "60.6" else "")
        )
        assert row["review_evidence"] == (
            "docs/evidence/P02-06-source-bound-opening-order-2026-12-20.md"
            "; docs/evidence/P02-controlled-stage-declaration-weather.md"
            + ("; " + prelude_evidence if case == "60.6" else "")
        )
    for case in forward_supply_cases - {"32.46", "32.47"}:
        row = by_case[case]
        assert row["owner_or_issue"] == supply_owner
        assert row["code_path"] == prelude_code
        assert row["tests"] == prelude_tests
        assert row["review_evidence"] == prelude_evidence
    for case in motorisation_cases - {"20.66", "20.78", "60.92"}:
        row = by_case[case]
        assert row["owner_or_issue"] == motorisation_owner
        assert row["code_path"] == motorisation_code
        assert row["tests"] == motorisation_tests
        assert row["review_evidence"] == motorisation_evidence
    row = by_case["60.92"]
    assert row["owner_or_issue"].endswith("; " + motorisation_owner)
    assert row["code_path"].endswith("; " + motorisation_code)
    assert row["tests"].endswith("; " + motorisation_tests)
    assert row["review_evidence"].endswith("; " + motorisation_evidence)
    for case in naval_allowance_cases:
        row = by_case[case]
        assert row["owner_or_issue"] == (
            "P04-22 (#58; controlled secret scenario-start allowance only; remaining grouped rules deferred)"
        )
        assert row["code_path"] == prelude_code
        assert row["tests"] == "runtime/tests/opening_naval_allowance.rs"
        assert (
            row["review_evidence"]
            == "docs/evidence/P04-controlled-opening-naval-allowance.md"
        )
    row = by_case["60.45"]
    assert row["owner_or_issue"] == fleet_owner
    assert row["code_path"] == fleet_code
    assert row["tests"] == fleet_tests
    assert row["review_evidence"] == fleet_evidence
    assert row["ruling_or_errata"] == "R-095; E-034"
    for case in reinforcement_cases:
        row = by_case[case]
        prefix = "P01-07 (#14), source catalog only; " if case == "20.11" else ""
        assert (
            row["owner_or_issue"]
            == prefix + "P04-22 (#58; controlled scheduled Polish arrival only)"
        )
        assert (
            row["code_path"]
            == ("scripts/schedule_manifest.py; " if case == "20.11" else "")
            + "runtime/src/stage_arrival.rs; runtime/src/stage_cursor.rs"
        )
        assert (
            row["tests"]
            == ("scripts/test_schedule_manifest.py; " if case == "20.11" else "")
            + "runtime/tests/stage_arrival.rs"
        )
        assert (
            row["review_evidence"]
            == (
                "docs/data/schedule-manifest.json; docs/evidence/P01-07-schedule-validation.md; "
                if case == "20.11"
                else ""
            )
            + "docs/evidence/P04-controlled-polish-arrival.md"
        )
    for case in training_cases:
        row = by_case[case]
        assert (
            row["owner_or_issue"]
            == "P04-19 (#55; controlled CW training declaration only)"
        )
        assert (
            row["code_path"]
            == "runtime/src/stage_joint_c.rs; runtime/src/stage_cursor.rs"
        )
        assert row["tests"] == "runtime/tests/stage_joint_c.rs"
        assert (
            row["review_evidence"]
            == "docs/evidence/P02-controlled-joint-c-completion.md"
        )
    for case in organisation_cases - {"6.3"}:
        row = by_case[case]
        assert (
            row["owner_or_issue"]
            == "P04-06 (#42; controlled assigned-unit organisation only)"
        )
        assert (
            row["code_path"]
            == "runtime/src/stage_organisation.rs; runtime/src/stage_cursor.rs; runtime/src/abstract_fuel.rs"
        )
        assert row["tests"] == "runtime/tests/stage_organisation.rs"
        assert (
            row["review_evidence"]
            == "docs/evidence/P04-controlled-assigned-organisation.md"
        )
    for case in opening_rail_terminal_cases:
        row = by_case[case]
        assert row["owner_or_issue"] == (
            "P07-01 (#86; opening rail endpoint fact only)"
        )
        assert all(
            token in row["code_path"]
            for token in (
                "scripts/setup_contract.py::_derive_opening_rail_terminal",
                "runtime/src/source_setup_contract.rs::validate_opening_rail_terminal",
                "runtime/src/session_handoff.rs::SessionState::local_hotseat_side_view",
                "client/src/HotseatSideView.tsx",
            )
        )
        assert row["tests"] == (
            "runtime/tests/source_bound_session.rs::"
            "compiled_hotseat_records_and_reopens_three_nonspendable_dummy_markers_after_real_supply; "
            "client/test/hotseatSideView.test.mjs"
        )
        assert row["review_evidence"] == (
            "docs/evidence/P07-01-opening-rail-terminus-2026-12-21.md"
        )
    for case in opening_axis_attachment_cases:
        row = by_case[case]
        assert row["owner_or_issue"] == (
            "P07-01 (#86; source-bound typed projection of five directly attached "
            "opening tank battalions; the separate two-point Autoblinda alternative "
            "and complete formation state remain unresolved; the pre-Matruh v10 "
            "attachment projection is replay compatibility only)"
            + "; "
            + materialization_owner
        )
        assert row["code_path"] == (
            "scripts/setup_contract.py::_project_direct_opening_attachment; "
            "scripts/setup_contract.py::_derive_atomic_fixed_groups; "
            "runtime/src/source_setup_contract.rs::verify_setup_hotseat_contract"
            + "; "
            + materialization_code
        )
        assert row["tests"] == (
            "scripts/test_setup_contract.py::"
            "test_hotseat_derives_all_source_pinned_graziani_tank_attachments; "
            "scripts/test_setup_contract.py::"
            "test_hotseat_legacy_v10_keeps_its_original_attachment_projection; "
            "scripts/test_setup_contract.py::"
            "test_hotseat_legacy_v10_before_matruh_keeps_all_five_axis_attachments; "
            "runtime/tests/source_bound_session.rs::"
            "compiled_hotseat_records_all_source_verified_axis_attachment_groups; "
            "runtime/tests/source_bound_session.rs::"
            "compiled_hotseat_reopens_exact_sixec_five_axis_attachment_contract"
            + "; "
            + materialization_tests
        )
        assert row["review_evidence"] == (
            "docs/evidence/P07-01-axis-fixed-opening-attachments-2026-12-27.md; "
            "docs/evidence/P07-01-legacy-v10-five-axis-attachment-reopen-2026-12-27.md"
            + "; "
            + materialization_evidence
        )
    for case in materialization_cases - opening_axis_attachment_cases:
        row = by_case[case]
        assert row["owner_or_issue"] == materialization_owner
        assert row["code_path"] == materialization_code
        assert row["tests"] == materialization_tests
        assert row["review_evidence"] == materialization_evidence
    hq_applicability = by_case["3.5"]
    assert hq_applicability["owner_or_issue"] == (
        "P07-03 (#18/#19/#86/#88; HQ intrinsic TOE applicability and five reviewed opening strengths only)"
    )
    assert hq_applicability["code_path"] == (
        "scripts/setup_contract.py::_derive_opening_hq_na; "
        "runtime/src/session_handoff.rs; runtime/src/source_setup_contract.rs; "
        "scripts/setup_contract.py::_refine_reviewed_opening_strength"
    )
    assert hq_applicability["tests"] == (
        "scripts/test_setup_contract.py::test_opening_hq_na_actual_predecessor; "
        "runtime/tests/source_bound_session.rs::compiled_durable_opening_materialization_atomic_replay; "
        "runtime/tests/source_bound_session.rs::compiled_opening_completion_all_modeled_records_and_source_blockers; "
        "scripts/test_setup_contract.py::test_reviewed_opening_strength_actual_v38_predecessor; "
        "runtime/tests/source_bound_session.rs::effective_land_mode_rehashed_tamper_rejected_by_raw_policy; "
        "runtime/tests/source_bound_session.rs::compiled_opening_completion_all_modeled_records_and_source_blockers"
    )
    assert hq_applicability["review_evidence"] == (
        "docs/evidence/P07-03-opening-hq-own-toe-applicability.md; "
        "docs/evidence/P07-03-reviewed-opening-strength.md"
    )
    for case in ("32.53", "32.54", "59.63", "59.66"):
        row = by_case[case]
        assert row["owner_or_issue"] == (
            "P07-03 (#18/#19/#86/#88; reviewed opening strength and four eligible first-line recipients only)"
        )
        assert row["code_path"] == (
            "scripts/setup_contract.py::_refine_reviewed_opening_strength; "
            "runtime/src/source_setup_contract.rs; runtime/src/session_handoff.rs"
        )
        assert row["tests"] == (
            "scripts/test_setup_contract.py::test_reviewed_opening_strength_actual_v38_predecessor; "
            "runtime/tests/source_bound_session.rs::effective_land_mode_rehashed_tamper_rejected_by_raw_policy; "
            "runtime/tests/source_bound_session.rs::compiled_opening_completion_all_modeled_records_and_source_blockers"
        )
        assert row["ruling_or_errata"] == "R-123"
        assert (
            row["review_evidence"]
            == "docs/evidence/P07-03-reviewed-opening-strength.md"
        )
    for case in ("3.4", "3.33", "23.0"):
        row = by_case[case]
        assert row["owner_or_issue"] == (
            "P07-03 (#18/#19/#86/#88; conditional opening rating and dormant defense eligibility only)"
        )
        assert row["code_path"] == (
            "scripts/setup_contract.py::_classify_conditional_opening_one; "
            "runtime/src/opening_conditional_defense.rs; runtime/src/session_handoff.rs"
        )
        assert row["tests"] == (
            "scripts/test_setup_contract.py::test_conditional_normal_one_actual_v39_predecessor; "
            "runtime/src/opening_conditional_defense.rs::fallback_one_requires_authenticated_defense_and_specific_presence; "
            "runtime/tests/source_bound_session.rs::compiled_opening_completion_all_modeled_records_and_source_blockers"
        )
        assert row["ruling_or_errata"] == ("E-019" if case == "23.0" else "")
        assert (
            row["review_evidence"]
            == "docs/evidence/P07-03-conditional-opening-strength.md"
        )
    for case in ("32.81", "32.83"):
        row = by_case[case]
        assert row["owner_or_issue"] == (
            "P07-03 (#18/#19/#86/#88; Graziani Land-only opening AA eligibility and retained TOE only)"
        )
        assert row["code_path"] == (
            "scripts/setup_contract.py::_effective_land_only_opening; runtime/src/source_setup_contract.rs; "
            "runtime/src/session_handoff.rs; client/src/HotseatSideView.tsx"
        )
        assert row["tests"] == (
            "scripts/test_setup_contract.py::test_effective_land_only_opening_matches_prior_and_conserves_eligible; "
            "runtime/tests/source_bound_session.rs::compiled_opening_completion_all_modeled_records_and_source_blockers; "
            "runtime/tests/source_bound_session.rs::effective_land_mode_rehashed_tamper_rejected_by_raw_policy"
        )
        assert (
            row["review_evidence"]
            == "docs/evidence/P07-03-land-only-opening-aa-mode.md"
        )
    for case in opening_direct_supply_cases:
        row = by_case[case]
        assert row["owner_or_issue"] == (
            "P04-22 (#58; direct opening candidate and conditional tariff inspection only)"
        )
        assert row["code_path"] == (
            "runtime/src/opening_supply.rs; "
            "runtime/src/session_handoff.rs::opening_map_preview"
        )
        assert row["tests"] == (
            "runtime/src/opening_supply.rs::tests; "
            "runtime/tests/source_bound_session.rs::"
            "compiled_opening_completion_all_modeled_records_and_source_blockers; "
            "client/test/openingMapPreview.test.mjs"
        )
        assert (
            row["ruling_or_errata"]
            == {
                "32.16": "R-119",
                "32.21": "R-013; R-121",
                "32.24": "R-121; 9.28",
            }[case]
        )
        assert row["review_evidence"] == (
            "docs/evidence/P04-22-opening-direct-supply-affordability-2026-12-29.md"
        )
    assert len(references) == 119
    overlay_cases = {
        "4.43": "reinforcement-schedule",
        "8.37": "terrain-effects",
        "15.79": "close-assault-results",
        "20.3": "replacement-conversion",
        "20.66": "axis-replacement-pool",
        "29.6": "weather",
        "54.17": "supply-dump-demolition",
    }
    schedule_source_cases = {
        "4.43",
        "20.66",
        "20.78",
        "29.1",
        "34.83",
        "34.84",
        "34.88",
        "34.89",
    }
    overlay_evidence = "docs/evidence/P01-03-overlay-validation.md"
    for case, table_ids in references.items():
        row = by_case[case]
        expected_owner = "P01-02 (#9), source catalog only"
        expected_code = "scripts/table_manifest.py::load_table"
        expected_tests = "scripts/test_table_manifest.py"
        expected_evidence = "docs/data/table-manifest.json; tables: " + ", ".join(
            sorted(table_ids)
        )
        if case in overlay_cases:
            assert overlay_cases[case] in table_ids
            expected_evidence += "; " + overlay_evidence
        if case == "8.37":
            expected_owner += "; P01-04 (#11), map-data provenance only"
            expected_code += (
                "; vendor/cna/tools/map_build.py; vendor/cna/tools/map_seams.py; "
                "vendor/cna/tools/map_render.py"
            )
            expected_tests += "; scripts/test_map_pipeline.py"
            expected_evidence += "; docs/evidence/P01-04-map-validation.md"
        if case in schedule_source_cases:
            expected_owner += "; P01-07 (#14), source catalog only"
            expected_code += "; scripts/schedule_manifest.py"
            expected_tests += "; scripts/test_schedule_manifest.py"
            expected_evidence += (
                "; docs/data/schedule-manifest.json; "
                "docs/evidence/P01-07-schedule-validation.md"
            )
        if case == "6.3":
            expected_owner += (
                "; P04-06 (#42; controlled assigned-unit organisation only)"
            )
            expected_code += "; runtime/src/stage_organisation.rs; runtime/src/stage_cursor.rs; runtime/src/abstract_fuel.rs"
            expected_tests += "; runtime/tests/stage_organisation.rs"
            expected_evidence += (
                "; docs/evidence/P04-controlled-assigned-organisation.md"
            )
        if case in stage_weather_cases:
            expected_owner += (
                "; P04-21 (#57; controlled stage weather determination only)"
            )
            expected_code += "; runtime/src/stage_weather.rs"
            expected_tests += "; runtime/tests/stage_weather.rs"
            expected_evidence += "; docs/evidence/P04-stage-weather.md"
            assert (
                row["ruling_or_errata"]
                == {"29.1": "E-024", "29.6": "E-025", "29.7": ""}[case]
            )
        if case in forward_supply_cases:
            expected_owner += "; " + supply_owner
            expected_code += "; " + prelude_code
            expected_tests += "; " + prelude_tests
            expected_evidence += "; " + prelude_evidence
        if case in motorisation_cases:
            expected_owner += "; " + motorisation_owner
            expected_code += "; " + motorisation_code
            expected_tests += "; " + motorisation_tests
            expected_evidence += "; " + motorisation_evidence
        if case in fleet_cases:
            expected_owner += "; " + fleet_owner
            expected_code += "; " + fleet_code
            expected_tests += "; " + fleet_tests
            expected_evidence += "; " + fleet_evidence
        assert row["owner_or_issue"] == expected_owner
        assert row["code_path"] == expected_code
        assert row["tests"] == expected_tests
        assert row["review_evidence"] == expected_evidence


def _load_mutated(
    tmp_path: pathlib.Path, table_id: str, document: Any
) -> manifest.ValidatedTable:
    table_dir = tmp_path / "tables"
    table_dir.mkdir(exist_ok=True)
    path = table_dir / f"{table_id}.json"
    path.write_text(json.dumps(document), encoding="utf-8")
    return manifest.load_table(table_id, tmp_path, SCHEMAS)


def _assert_rejected(
    tmp_path: pathlib.Path, table_id: str, document: Any, key: str
) -> str:
    with pytest.raises(manifest.TableLoadError) as error:
        _load_mutated(tmp_path, table_id, document)
    message = str(error.value)
    assert f"tables/{table_id}.json" in message
    assert key in message
    return message


def test_valid_reader_and_required_field_extra_field_and_wrong_type_for_all_78_tables(
    tmp_path: pathlib.Path,
) -> None:
    loaded = manifest.load_all_tables()
    assert len(loaded) == 78
    for table in loaded:
        table_id = table.table_id
        source = json.loads((TABLES / f"{table_id}.json").read_text(encoding="utf-8"))
        schema = json.loads(
            (SCHEMAS / f"{table_id}.schema.json").read_text(encoding="utf-8")
        )

        # The valid read is the immutable checked-in source file; mutate only deep copies.
        assert table.document["table"] == table_id

        missing_key = schema["required"][0]
        missing = copy.deepcopy(source)
        del missing[missing_key]
        _assert_rejected(tmp_path, table_id, missing, missing_key)

        extra = copy.deepcopy(source)
        extra["__p01_02_unexpected_field__"] = None
        _assert_rejected(tmp_path, table_id, extra, "__p01_02_unexpected_field__")

        wrong_type = copy.deepcopy(source)
        wrong_type["table"] = 107
        _assert_rejected(tmp_path, table_id, wrong_type, "table")


def _resolve_schema_ref(ref: str, current: pathlib.Path) -> tuple[pathlib.Path, Any]:
    filename, _, pointer = ref.partition("#")
    target = (SCHEMAS / filename).resolve() if filename else current.resolve()
    node: Any = json.loads(target.read_text(encoding="utf-8"))
    if pointer:
        for token in pointer.lstrip("/").split("/"):
            token = token.replace("~1", "/").replace("~0", "~")
            node = node[int(token)] if isinstance(node, list) else node[token]
    return target, node


def _enum_paths(
    schema: Any, value: Any, current: pathlib.Path
) -> list[tuple[list[Any], list[Any]]]:
    """Find data-backed enum slots by walking JSON Schema independently."""
    output: list[tuple[list[Any], list[Any]]] = []

    def visit(
        node: Any,
        item: Any,
        path: list[Any],
        schema_file: pathlib.Path,
        seen: set[tuple[str, str, tuple[Any, ...]]],
    ) -> None:
        if not isinstance(node, dict):
            return
        ref = node.get("$ref")
        if ref:
            key = (str(schema_file), str(ref), tuple(path))
            if key not in seen:
                seen.add(key)
                ref_file, ref_node = _resolve_schema_ref(str(ref), schema_file)
                visit(ref_node, item, path, ref_file, seen)
        if "enum" in node:
            output.append((path, node["enum"]))
        for key, child_schema in node.get("properties", {}).items():
            if isinstance(item, dict) and key in item:
                visit(child_schema, item[key], [*path, key], schema_file, seen)
        if "items" in node and isinstance(item, list):
            for index, child in enumerate(item):
                visit(node["items"], child, [*path, index], schema_file, seen)
        for keyword in ("anyOf", "oneOf", "allOf"):
            for child_schema in node.get(keyword, []):
                visit(child_schema, item, path, schema_file, seen)

    visit(schema, value, [], current, set())
    return output


def _get_path(document: Any, path: list[Any]) -> Any:
    current = document
    for part in path:
        current = current[part]
    return current


def _set_path(document: Any, path: list[Any], value: Any) -> None:
    current = document
    for part in path[:-1]:
        current = current[part]
    current[path[-1]] = value


def test_unknown_enum_is_rejected_for_each_table_with_an_applicable_enum(
    tmp_path: pathlib.Path,
) -> None:
    seen_tables: set[str] = set()
    for table_path in sorted(TABLES.glob("*.json")):
        table_id = table_path.stem
        schema_path = SCHEMAS / f"{table_id}.schema.json"
        source = json.loads(table_path.read_text(encoding="utf-8"))
        schema = json.loads(schema_path.read_text(encoding="utf-8"))
        choices = _enum_paths(schema, source, schema_path)
        if not choices:
            continue
        seen_tables.add(table_id)
        path, allowed = choices[0]
        changed = copy.deepcopy(source)
        unknown: Any = "__p01_02_unknown_enum__"
        while unknown in allowed:
            unknown += "_"
        _set_path(changed, path, unknown)
        key = str(path[-1]) if path else "table"
        _assert_rejected(tmp_path, table_id, changed, key)

    all_tables = {path.stem for path in TABLES.glob("*.json")}
    assert len(all_tables) == 78
    assert all_tables - seen_tables == NO_ENUM_TABLES
