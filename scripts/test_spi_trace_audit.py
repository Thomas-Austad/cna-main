"""Source and trace-register conformance tests for the P01-08 SPI audit."""

from __future__ import annotations

import copy
import csv
import json
import pathlib
import sys
from typing import Any

import pytest

ROOT = pathlib.Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))
import spi_trace_audit as audit

GOLDEN_PATH = ROOT / "docs/evidence/P01-08-spi-golden.json"


def _source_inputs() -> tuple[
    dict[str, Any],
    dict[str, list[dict[str, Any]]],
    list[dict[str, str]],
    dict[str, str],
]:
    cases = audit._read_json(audit.CASES_PATH, "data/spi-cases.json")
    badges = audit.parse_badges(audit.RULES_DIR)
    rows = audit.read_register(audit.REGISTER_PATH)
    manifest = audit._read_json(audit.AUDIT_MANIFEST_PATH, "Audit_Manifest.json")
    pin = {
        "commit": manifest["source_commit"],
        "source_tree_sha1": manifest["source_tree_sha1"],
    }
    return cases, badges, rows, pin


def _build(
    cases: dict[str, Any],
    badges: dict[str, list[dict[str, Any]]],
    rows: list[dict[str, str]],
    pin: dict[str, str],
) -> dict[str, Any]:
    return audit.build_audit(cases, badges, rows, pin, {})


def test_source_badges_and_register_match_frozen_golden() -> None:
    expected = json.loads(GOLDEN_PATH.read_text(encoding="utf-8"))
    actual = audit.build_report()

    assert actual == expected
    assert expected["summary"] == {
        "case_count": 1736,
        "primary_case_count": 1572,
        "omitted_case_count": 164,
        "primary_duplicate_case_count": 0,
        "primary_omission_overlap_count": 10,
        "omission_badge_case_count": 174,
        "cross_reference_badge_count": 39,
        "cross_reference_unique_case_count": 36,
        "uncovered_case_count": 0,
        "omission_classifications": {
            "covered_elsewhere": 135,
            "digital_ui_or_reporting": 14,
            "documentary": 14,
            "source_data_blocked": 1,
        },
    }
    assert len(expected["omissions"]) == 164


def test_duplicate_primary_badge_fails() -> None:
    cases, badges, rows, pin = _source_inputs()
    badges = copy.deepcopy(badges)
    badges["rules/10-units-and-state.md"].append(
        {
            "kind": "spi",
            "cases": ["3.3"],
            "reason": None,
            "line": 999,
        }
    )

    with pytest.raises(audit.TraceAuditError, match="duplicate primary badges"):
        _build(cases, badges, rows, pin)


def test_case_without_primary_or_omission_fails() -> None:
    cases, badges, rows, pin = _source_inputs()
    badges = copy.deepcopy(badges)
    for entries in badges.values():
        for entry in entries:
            if entry["kind"] == "spi" and "3.3" in entry["cases"]:
                entry["cases"].remove("3.3")

    with pytest.raises(audit.TraceAuditError, match="unclassified SPI cases: 3.3"):
        _build(cases, badges, rows, pin)


def test_unknown_reference_case_fails() -> None:
    cases, badges, rows, pin = _source_inputs()
    badges = copy.deepcopy(badges)
    badges["rules/00-overview.md"].append(
        {"kind": "spi-ref", "cases": ["99.99"], "reason": None, "line": 999}
    )

    with pytest.raises(audit.TraceAuditError, match="unknown SPI case 99.99"):
        _build(cases, badges, rows, pin)


def test_omission_without_reason_fails() -> None:
    cases, badges, rows, pin = _source_inputs()
    badges = copy.deepcopy(badges)
    badges["rules/00-overview.md"][0]["reason"] = None

    with pytest.raises(audit.TraceAuditError, match="requires a reason"):
        _build(cases, badges, rows, pin)


def test_trace_location_reason_module_and_rule_version_are_checked() -> None:
    cases, badges, rows, pin = _source_inputs()
    rows = copy.deepcopy(rows)
    next(row for row in rows if row["case"] == "1.0")["rule_version"] = "unknown"

    with pytest.raises(audit.TraceAuditError, match="rule_version does not match"):
        _build(cases, badges, rows, pin)


def test_bad_omission_classification_fails() -> None:
    cases, badges, rows, pin = _source_inputs()
    rows = copy.deepcopy(rows)
    next(row for row in rows if row["case"] == "1.0")["requirement_kind"] = "unreviewed"

    with pytest.raises(audit.TraceAuditError, match="omission is not classified"):
        _build(cases, badges, rows, pin)


def test_register_fingerprint_ignores_csv_checkout_line_endings(
    tmp_path: pathlib.Path,
) -> None:
    rows = audit.read_register(audit.REGISTER_PATH)
    fields = list(rows[0])
    crlf_path = tmp_path / "register-crlf.csv"
    with crlf_path.open("w", encoding="utf-8-sig", newline="") as stream:
        writer = csv.DictWriter(stream, fieldnames=fields, lineterminator="\r\n")
        writer.writeheader()
        writer.writerows(rows)

    parsed_crlf = audit.read_register(crlf_path)
    assert parsed_crlf == rows
    assert audit.hash_register_rows(parsed_crlf) == audit.hash_register_rows(rows)


def test_missing_source_file_fails_without_mutation(
    monkeypatch: pytest.MonkeyPatch, tmp_path: pathlib.Path
) -> None:
    missing = tmp_path / "spi-cases.json"
    monkeypatch.setattr(audit, "CASES_PATH", missing)

    with pytest.raises(audit.TraceAuditError, match="unable to read valid JSON"):
        audit.build_report()

    assert not missing.exists()


def test_tampered_case_list_fails_as_unclassified() -> None:
    cases, badges, rows, pin = _source_inputs()
    tampered = copy.deepcopy(cases)
    tampered["cases"].append({"id": "65.99"})

    with pytest.raises(audit.TraceAuditError, match="unclassified SPI cases: 65.99"):
        _build(tampered, badges, rows, pin)
