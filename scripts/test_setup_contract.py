"""Synthetic-only tests for the partial source-bound setup contract."""

from __future__ import annotations

import copy
import json
import sys
from dataclasses import replace
from pathlib import Path
from typing import Any

import pytest

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))
import content_bundle
import scenario_manifest
import setup_contract

SOURCE_PIN = {
    "commit": "0123456789abcdef0123456789abcdef01234567",
    "tree": "89abcdef0123456789abcdef0123456789abcdef",
}
SYNTHETIC_NOTICES = {
    "LICENSE": b"synthetic license\n",
    "LICENSE-CODE": b"synthetic code notice\n",
    "LICENSE-DATA": b"synthetic data notice\n",
    "LICENSE-TEXT": b"synthetic text notice\n",
    "ATTRIBUTION.md": b"synthetic attribution\n",
    "EXTRACTION.md": b"synthetic provenance\n",
}


def _manifest(files: list[dict[str, Any]]) -> dict[str, Any]:
    files = sorted(files, key=lambda entry: entry["path"])
    content_hash = content_bundle._sha256(content_bundle._canonical_json(files))
    identity = {
        "bundle_schema_version": 1,
        "content_sha256": content_hash,
        "source_pin": SOURCE_PIN,
    }
    return {
        **identity,
        "bundle_id": "sha256:"
        + content_bundle._sha256(content_bundle._canonical_json(identity)),
        "files": files,
        "summary": {
            "file_count": len(files),
            "total_bytes": sum(entry["size_bytes"] for entry in files),
        },
    }


def _file_record(path: str, data: bytes) -> dict[str, Any]:
    return {
        "path": path,
        "sha256": content_bundle._sha256(data),
        "size_bytes": len(data),
    }


def _fixture(
    *,
    row: dict[str, Any] | None = None,
    inherited: bool = False,
    third_row: dict[str, Any] | None = None,
) -> tuple[
    setup_contract.Selection,
    scenario_manifest.ScenarioRecord,
    dict[str, Any],
    bytes,
    dict[str, Any],
]:
    first = row or {
        "placement": {"hexes": ["A0001"]},
        "units": [{"unit": "unit:it:fixture-one"}],
    }
    second = {
        "placement": {"hexes": ["B0002"]},
        "units": [{"unit": "unit:cw:fixture-two"}],
    }
    deployments = [first, second]
    if third_row is not None:
        deployments.append(third_row)
    document = {
        "id": "scenario:fixture-a",
        "sides": {"axis": {"deployments": deployments}, "cw": {}},
    }
    source_bytes = (
        json.dumps(document, sort_keys=True, separators=(",", ":")) + "\n"
    ).encode()
    path = "data/scenarios/fixture-a.json"
    record = scenario_manifest.ScenarioRecord(
        scenario_id="scenario:fixture-a",
        source_file=path,
        source_sha256=content_bundle._sha256(source_bytes),
        parent_id=None,
        inheritance_chain=("scenario:fixture-a",),
        provided_blocks=("sides.axis.deployments",),
        effective=copy.deepcopy(document),
        block_provenance={
            "sides": {
                "axis": {
                    "deployments": (
                        "scenario:fixture-parent" if inherited else "scenario:fixture-a"
                    )
                }
            }
        },
        counts={},
    )
    files = [_file_record(name, data) for name, data in SYNTHETIC_NOTICES.items()]
    files.append(_file_record(path, source_bytes))
    manifest = _manifest(files)
    return (
        setup_contract.Selection("scenario:fixture-a", "axis", 0),
        record,
        document,
        source_bytes,
        manifest,
    )


def _derive(
    fixture: tuple[
        setup_contract.Selection,
        scenario_manifest.ScenarioRecord,
        dict[str, Any],
        bytes,
        dict[str, Any],
    ],
) -> dict[str, Any]:
    selection, record, document, source_bytes, manifest = fixture
    return setup_contract._derive_contract(
        selection,
        scenario_record=record,
        scenario_source_pin=SOURCE_PIN,
        source_document=document,
        source_bytes=source_bytes,
        bundle_manifest=manifest,
    )


def _derive_selection(
    fixture: tuple[
        setup_contract.Selection,
        scenario_manifest.ScenarioRecord,
        dict[str, Any],
        bytes,
        dict[str, Any],
    ],
) -> dict[str, Any]:
    _selection, record, document, source_bytes, manifest = fixture
    return setup_contract._derive_selection_contract(
        setup_contract.SelectionScope("scenario:fixture-a", "axis"),
        scenario_record=record,
        scenario_source_pin=SOURCE_PIN,
        source_document=document,
        source_bytes=source_bytes,
        bundle_manifest=manifest,
    )


def _reseal(contract: dict[str, Any]) -> None:
    body = {key: value for key, value in contract.items() if key != "contract_sha256"}
    contract["contract_sha256"] = content_bundle._sha256(
        content_bundle._canonical_json(body)
    )


def test_contract_is_deterministic_partial_and_recomputable() -> None:
    fixture = _fixture()
    contract = _derive(fixture)
    assert contract == _derive(fixture)
    assert contract["schema_version"] == 1
    assert contract["contract_kind"] == "cna.setup.fixed-single-unit.v1"
    assert contract["requirements"] == [
        {
            "id": "setup.axis.deployment.0.unit.0.location",
            "side": "axis",
            "unit_id": "unit:it:fixture-one",
            "location": {"kind": "fixed-hex", "id": "A0001"},
            "source_pointer": "/sides/axis/deployments/0",
        }
    ]
    assert contract["coverage"] == {
        "kind": "single-fixed-unit-row",
        "complete": False,
        "start_eligible": False,
    }
    selection, record, document, source_bytes, manifest = fixture
    assert (
        setup_contract.verify_contract(
            contract,
            selection,
            scenario_record=record,
            scenario_source_pin=SOURCE_PIN,
            source_document=document,
            source_bytes=source_bytes,
            bundle_manifest=manifest,
        )
        == contract["contract_sha256"]
    )


def test_selection_contract_covers_multiple_rows_from_one_direct_selection() -> None:
    fixture = _fixture(
        row={
            "placement": {"hexes": ["A0001"]},
            "units": [{"unit": "unit:it:fixture-one"}],
            "notes": "not interpreted",
            "trucks": {"synthetic": 1},
        },
        third_row={
            "placement": {"hexes": ["C0003"]},
            "units": [
                {"unit": "unit:it:fixture-three-a"},
                {"unit": "unit:it:fixture-three-b"},
            ],
        },
    )
    contract = _derive_selection(fixture)
    assert contract == _derive_selection(fixture)
    assert contract["schema_version"] == 2
    assert (
        contract["contract_kind"] == "cna.setup.direct-fixed-single-unit-selection.v2"
    )
    assert [item["unit_id"] for item in contract["requirements"]] == [
        "unit:it:fixture-one",
        "unit:cw:fixture-two",
    ]
    assert [item["source_pointer"] for item in contract["requirements"]] == [
        "/sides/axis/deployments/0",
        "/sides/axis/deployments/1",
    ]
    assert contract["coverage"] == {
        "kind": "direct-fixed-single-unit-rows",
        "deployment_row_count": 3,
        "supported_requirement_count": 2,
        "uninterpreted_row_indexes": [2],
        "ignored_fields": ["notes", "trucks"],
        "complete": False,
        "start_eligible": False,
    }
    _selection, record, document, source_bytes, manifest = fixture
    scope = setup_contract.SelectionScope("scenario:fixture-a", "axis")
    assert (
        setup_contract.verify_selection_contract(
            contract,
            scope,
            scenario_record=record,
            scenario_source_pin=SOURCE_PIN,
            source_document=document,
            source_bytes=source_bytes,
            bundle_manifest=manifest,
        )
        == contract["contract_sha256"]
    )


def test_selection_contract_rejects_resealed_edits_and_duplicate_units() -> None:
    fixture = _fixture()
    contract = _derive_selection(fixture)
    contract["requirements"][0]["unit_id"] = "unit:it:fixture-two"
    _reseal(contract)
    _selection, record, document, source_bytes, manifest = fixture
    with pytest.raises(setup_contract.SetupContractError, match="recomputed"):
        setup_contract.verify_selection_contract(
            contract,
            setup_contract.SelectionScope("scenario:fixture-a", "axis"),
            scenario_record=record,
            scenario_source_pin=SOURCE_PIN,
            source_document=document,
            source_bytes=source_bytes,
            bundle_manifest=manifest,
        )

    duplicate = _fixture(
        third_row={
            "placement": {"hexes": ["C0003"]},
            "units": [{"unit": "unit:it:fixture-one"}],
        }
    )
    with pytest.raises(
        setup_contract.SetupContractError,
        match="fewer than two unambiguous",
    ):
        _derive_selection(duplicate)


def test_selection_contract_rejects_changed_source_or_inherited_scope() -> None:
    fixture = _fixture()
    _selection, record, document, source_bytes, manifest = fixture
    scope = setup_contract.SelectionScope("scenario:fixture-a", "axis")
    with pytest.raises(setup_contract.SetupContractError, match="bytes"):
        setup_contract._derive_selection_contract(
            scope,
            scenario_record=record,
            scenario_source_pin=SOURCE_PIN,
            source_document=document,
            source_bytes=source_bytes + b" ",
            bundle_manifest=manifest,
        )
    inherited = replace(
        record,
        block_provenance={
            "sides": {"axis": {"deployments": "scenario:fixture-parent"}}
        },
    )
    with pytest.raises(setup_contract.SetupContractError, match="directly authored"):
        setup_contract._derive_selection_contract(
            scope,
            scenario_record=inherited,
            scenario_source_pin=SOURCE_PIN,
            source_document=document,
            source_bytes=source_bytes,
            bundle_manifest=manifest,
        )


def test_edited_requirement_rejected_even_when_caller_rehashes_it() -> None:
    fixture = _fixture()
    contract = _derive(fixture)
    contract["requirements"][0]["unit_id"] = "unit:it:fixture-two"
    _reseal(contract)
    selection, record, document, source_bytes, manifest = fixture
    with pytest.raises(setup_contract.SetupContractError, match="recomputed"):
        setup_contract.verify_contract(
            contract,
            selection,
            scenario_record=record,
            scenario_source_pin=SOURCE_PIN,
            source_document=document,
            source_bytes=source_bytes,
            bundle_manifest=manifest,
        )


def test_mismatched_explicit_selection_rejected() -> None:
    fixture = _fixture()
    contract = _derive(fixture)
    selection, record, document, source_bytes, manifest = fixture
    different_selection = replace(selection, deployment_index=1)
    with pytest.raises(setup_contract.SetupContractError, match="recomputed"):
        setup_contract.verify_contract(
            contract,
            different_selection,
            scenario_record=record,
            scenario_source_pin=SOURCE_PIN,
            source_document=document,
            source_bytes=source_bytes,
            bundle_manifest=manifest,
        )


def test_changed_source_bytes_or_bundle_ledger_are_rejected() -> None:
    fixture = _fixture()
    selection, record, document, source_bytes, manifest = fixture
    with pytest.raises(setup_contract.SetupContractError, match="bytes"):
        setup_contract._derive_contract(
            selection,
            scenario_record=record,
            scenario_source_pin=SOURCE_PIN,
            source_document=document,
            source_bytes=source_bytes + b" ",
            bundle_manifest=manifest,
        )

    without_source = _manifest(
        [entry for entry in manifest["files"] if entry["path"] != record.source_file]
    )
    with pytest.raises(setup_contract.SetupContractError, match="ledger"):
        setup_contract._derive_contract(
            selection,
            scenario_record=record,
            scenario_source_pin=SOURCE_PIN,
            source_document=document,
            source_bytes=source_bytes,
            bundle_manifest=without_source,
        )


def test_tampered_ledger_hash_and_substituted_scenario_path_rejected() -> None:
    fixture = _fixture()
    selection, record, document, source_bytes, manifest = fixture
    changed_records = copy.deepcopy(manifest["files"])
    source_record = next(
        entry for entry in changed_records if entry["path"] == record.source_file
    )
    source_record["sha256"] = "f" * 64
    changed_ledger = _manifest(changed_records)
    with pytest.raises(setup_contract.SetupContractError, match="content ledger"):
        setup_contract._derive_contract(
            selection,
            scenario_record=record,
            scenario_source_pin=SOURCE_PIN,
            source_document=document,
            source_bytes=source_bytes,
            bundle_manifest=changed_ledger,
        )

    substituted = replace(record, source_file="data/scenarios/fixture-other.json")
    with pytest.raises(setup_contract.SetupContractError, match="path does not match"):
        setup_contract._derive_contract(
            selection,
            scenario_record=substituted,
            scenario_source_pin=SOURCE_PIN,
            source_document=document,
            source_bytes=source_bytes,
            bundle_manifest=manifest,
        )


def test_source_pin_mismatch_rejected() -> None:
    fixture = _fixture()
    selection, record, document, source_bytes, manifest = fixture
    with pytest.raises(setup_contract.SetupContractError, match="source pins"):
        setup_contract._derive_contract(
            selection,
            scenario_record=record,
            scenario_source_pin={**SOURCE_PIN, "commit": "f" * 40},
            source_document=document,
            source_bytes=source_bytes,
            bundle_manifest=manifest,
        )


def test_inherited_and_unsupported_deployment_rows_rejected() -> None:
    base = _fixture()
    selection, record, document, source_bytes, manifest = base
    inherited = replace(
        record,
        block_provenance={
            "sides": {"axis": {"deployments": "scenario:fixture-parent"}}
        },
    )
    with pytest.raises(setup_contract.SetupContractError, match="inherited"):
        setup_contract._derive_contract(
            selection,
            scenario_record=inherited,
            scenario_source_pin=SOURCE_PIN,
            source_document=document,
            source_bytes=source_bytes,
            bundle_manifest=manifest,
        )

    unsupported_rows = [
        {
            "placement": {"hexes": ["A0001"]},
            "units": [
                {"unit": "unit:it:fixture-one"},
                {"unit": "unit:it:fixture-two"},
            ],
        },
        {
            "placement": {"hexes": ["A0001", "A0002"]},
            "units": [{"unit": "unit:it:fixture-one"}],
        },
        {
            "placement": {"place": "place:fixture"},
            "units": [{"unit": "unit:it:fixture-one"}],
        },
    ]
    for row in unsupported_rows:
        fixture = _fixture(row=row)
        with pytest.raises(setup_contract.SetupContractError):
            _derive(fixture)


def test_start_eligibility_cannot_be_promoted_by_contract_editor() -> None:
    fixture = _fixture()
    contract = _derive(fixture)
    contract["coverage"]["complete"] = True
    contract["coverage"]["start_eligible"] = True
    _reseal(contract)
    selection, record, document, source_bytes, manifest = fixture
    with pytest.raises(setup_contract.SetupContractError, match="recomputed"):
        setup_contract.verify_contract(
            contract,
            selection,
            scenario_record=record,
            scenario_source_pin=SOURCE_PIN,
            source_document=document,
            source_bytes=source_bytes,
            bundle_manifest=manifest,
        )


def test_strict_contract_json_rejects_duplicate_keys() -> None:
    with pytest.raises(setup_contract.SetupContractError, match="duplicate JSON key"):
        setup_contract._strict_json_bytes(
            b'{"schema_version":1,"schema_version":2}', "fixture"
        )


def test_cli_exports_and_verifies_only_the_recomputed_synthetic_contract(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    fixture = _fixture()
    expected = _derive(fixture)
    monkeypatch.setattr(
        setup_contract,
        "_produce_from_project",
        lambda _selection: (expected, {}),
    )
    contract_path = tmp_path / "synthetic-contract.json"
    args = [
        "--scenario",
        "scenario:fixture-a",
        "--side",
        "axis",
        "--deployment-index",
        "0",
    ]
    assert setup_contract.main(["produce", *args, "--out", str(contract_path)]) == 0
    produced = json.loads(contract_path.read_text(encoding="utf-8"))
    assert produced == expected
    assert setup_contract.main(["verify", *args, "--contract", str(contract_path)]) == 0
    assert "start_eligible=false" in capsys.readouterr().out

    assert (
        setup_contract.main(
            ["verify", *args, "--contract", str(contract_path), "--json"]
        )
        == 0
    )
    assert json.loads(capsys.readouterr().out) == expected

    produced["requirements"][0]["location"]["id"] = "C0003"
    contract_path.write_text(json.dumps(produced), encoding="utf-8")
    assert setup_contract.main(["verify", *args, "--contract", str(contract_path)]) == 1
    assert "recomputed source-backed result" in capsys.readouterr().err


def test_selection_cli_exports_and_verifies_only_recomputed_synthetic_coverage(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    fixture = _fixture()
    expected = _derive_selection(fixture)
    monkeypatch.setattr(
        setup_contract,
        "_produce_selection_from_project",
        lambda _scope: (expected, {}),
    )
    contract_path = tmp_path / "synthetic-selection.json"
    args = ["--scenario", "scenario:fixture-a", "--side", "axis"]
    assert (
        setup_contract.main(["produce-selection", *args, "--out", str(contract_path)])
        == 0
    )
    assert json.loads(contract_path.read_text(encoding="utf-8")) == expected
    output = capsys.readouterr().out
    assert "requirements=2" in output and "start_eligible=false" in output
    assert (
        setup_contract.main(
            ["verify-selection", *args, "--contract", str(contract_path)]
        )
        == 0
    )
    assert "requirements=2" in capsys.readouterr().out

    edited = copy.deepcopy(expected)
    edited["coverage"]["start_eligible"] = True
    _reseal(edited)
    contract_path.write_text(json.dumps(edited), encoding="utf-8")
    assert (
        setup_contract.main(
            ["verify-selection", *args, "--contract", str(contract_path)]
        )
        == 1
    )
    assert "recomputed source-backed selection result" in capsys.readouterr().err


def test_cli_rejects_negative_deployment_index_cleanly(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    output = tmp_path / "must-not-exist.json"
    assert (
        setup_contract.main(
            [
                "produce",
                "--scenario",
                "scenario:fixture-a",
                "--side",
                "axis",
                "--deployment-index",
                "-1",
                "--out",
                str(output),
            ]
        )
        == 1
    )
    assert not output.exists()
    assert "invalid scenario, side, or deployment selection" in capsys.readouterr().err
