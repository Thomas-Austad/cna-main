"""Positive and negative tests for the P01-09A source quarantine inventory."""

from __future__ import annotations

import copy
import json
import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))
import source_quarantine as quarantine


def _document() -> dict[str, object]:
    return json.loads(
        (ROOT / "docs/data/source-conflict-quarantine.json").read_text(encoding="utf-8")
    )


def test_checked_in_quarantine_is_typed_pinned_and_complete() -> None:
    result = quarantine.validate_quarantine(ROOT)
    assert result["records"] == 12
    assert result["observations"] >= 40


def test_changed_source_value_fails_closed() -> None:
    document = _document()
    records = document["records"]
    br20 = next(item for item in records if item["id"] == "br20-january-1942")
    br20["observations"][0]["expected_fields"]["count"] = 0
    with pytest.raises(quarantine.QuarantineError, match="source observation changed"):
        quarantine.validate_quarantine(ROOT, document)


def test_unknown_conflict_kind_or_resolved_state_fails_closed() -> None:
    for field, value in (("kind", "numeric_default"), ("state", "resolved")):
        document = copy.deepcopy(_document())
        document["records"][0][field] = value
        with pytest.raises(quarantine.QuarantineError, match="unrecognized"):
            quarantine.validate_quarantine(ROOT, document)


def test_source_pin_must_match_verified_upstream_pin() -> None:
    document = _document()
    document["source_pin"]["commit"] = "0" * 40
    with pytest.raises(quarantine.QuarantineError, match="source pin"):
        quarantine.validate_quarantine(ROOT, document)


def test_missing_conflict_group_fails_closed() -> None:
    document = _document()
    document["records"] = [
        record for record in document["records"] if record["id"] != "german-c-d-cpa"
    ]
    with pytest.raises(quarantine.QuarantineError, match="coverage mismatch"):
        quarantine.validate_quarantine(ROOT, document)


def test_runtime_calculation_guard_cannot_be_claimed_by_stage_a() -> None:
    document = _document()
    document["runtime_calculation_guard"] = "passed"
    with pytest.raises(quarantine.QuarantineError, match="outside P01-09A"):
        quarantine.validate_quarantine(ROOT, document)


def test_adaptation_only_sgsu_values_cannot_be_reinterpreted_as_final() -> None:
    document = _document()
    record = next(item for item in document["records"] if item["id"] == "sgsu-cpa")
    record["observations"][0]["values"][0]["cpa"] = 0
    with pytest.raises(quarantine.QuarantineError, match="keep them quarantined"):
        quarantine.validate_quarantine(ROOT, document)
