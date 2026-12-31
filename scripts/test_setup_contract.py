"""Tests for the partial source-bound setup contract."""

from __future__ import annotations

import copy
import io
import json
import re
import subprocess
import sys
import tarfile
from dataclasses import replace
from pathlib import Path
from typing import Any

import pytest

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))
import content_bundle
import oa_manifest
import scenario_manifest
import schedule_manifest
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
LEGACY_HOTSEAT_PRODUCER_COMMIT = "6ec196ea144f028c2457414037e211a9e91aaf36"
PRE_EL_GREIN_PRODUCER_COMMIT = "44eea92d1530a65008b5245bc04434acc8f7b4ea"


def _produce_hotseat_contract_from_commit(
    tmp_path: Path, commit: str = LEGACY_HOTSEAT_PRODUCER_COMMIT
) -> dict[str, Any]:
    archive = subprocess.run(
        ["git", "archive", "--format=tar", commit],
        cwd=ROOT,
        check=False,
        capture_output=True,
    )
    assert archive.returncode == 0, archive.stderr.decode("utf-8", errors="replace")
    historical_root = tmp_path / "historical-producer"
    historical_root.mkdir()
    with tarfile.open(fileobj=io.BytesIO(archive.stdout), mode="r:") as source:
        source.extractall(historical_root, filter="data")

    output = tmp_path / "historical-hotseat-contract.json"
    producer = subprocess.run(
        [
            sys.executable,
            str(historical_root / "scripts/setup_contract.py"),
            "produce-hotseat",
            "--scenario",
            "scenario:grazianis-offensive",
            "--mode",
            "land-only",
            "--out",
            str(output),
        ],
        cwd=historical_root / "vendor/cna",
        check=False,
        capture_output=True,
        text=True,
        encoding="utf-8",
    )
    assert producer.returncode == 0, producer.stderr
    return json.loads(output.read_text(encoding="utf-8"))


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
    cw_deployments: list[dict[str, Any]] | None = None,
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
    cw_side: dict[str, Any] = {}
    if cw_deployments is not None:
        cw_side["deployments"] = cw_deployments
    document = {
        "id": "scenario:fixture-a",
        "name": "Fixture A",
        "start": {"game_turn": 1, "opstage": 1},
        "end": {"game_turn": 1, "opstage": 1},
        "sides": {"axis": {"deployments": deployments}, "cw": cw_side},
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
        provided_blocks=(
            ("sides.axis.deployments", "sides.cw.deployments")
            if cw_deployments is not None
            else ("sides.axis.deployments",)
        ),
        effective=copy.deepcopy(document),
        block_provenance={
            "sides": {
                "axis": {
                    "deployments": (
                        "scenario:fixture-parent" if inherited else "scenario:fixture-a"
                    )
                },
                **(
                    {"cw": {"deployments": "scenario:fixture-a"}}
                    if cw_deployments is not None
                    else {}
                ),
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


def _inherited_fixture(
    root: Path,
) -> tuple[
    setup_contract.SelectionScope,
    scenario_manifest.ScenarioRecord,
    scenario_manifest.ScenarioCatalog,
    dict[str, Any],
    bytes,
    dict[str, Any],
    dict[str, dict[str, Any]],
    Path,
]:
    parent_id = "scenario:fixture-parent"
    child_id = "scenario:fixture-child"
    start = {"game_turn": 1, "opstage": 1}
    end = {"game_turn": 1, "opstage": 1}

    def row(hex_id: str, unit_id: str) -> dict[str, Any]:
        return {"placement": {"hexes": [hex_id]}, "units": [{"unit": unit_id}]}

    deployments = {
        "axis": [
            row("A0001", "unit:it:fixture-one"),
            row("A0002", "unit:de:fixture-two"),
            row("A0003", "unit:it:fixture-future"),
            row("A0004", "unit:cw:fixture-wrong-side"),
        ],
        "cw": [
            row("B0001", "unit:cw:fixture-three"),
            row("B0002", "unit:cw:fixture-four"),
        ],
    }
    parent_document = {
        "id": parent_id,
        "name": "Synthetic parent",
        "start": start,
        "end": end,
        "sides": {side: {"deployments": rows} for side, rows in deployments.items()},
    }
    child_document = {
        "id": child_id,
        "name": "Synthetic child",
        "extends": parent_id,
        "start": start,
        "end": end,
    }
    parent_bytes = (
        json.dumps(parent_document, sort_keys=True, separators=(",", ":")) + "\n"
    ).encode()
    child_bytes = (
        json.dumps(child_document, sort_keys=True, separators=(",", ":")) + "\n"
    ).encode()
    parent_path = "data/scenarios/fixture-parent.json"
    child_path = "data/scenarios/fixture-child.json"
    parent_file = root / "vendor/cna" / parent_path
    child_file = root / "vendor/cna" / child_path
    parent_file.parent.mkdir(parents=True, exist_ok=True)
    parent_file.write_bytes(parent_bytes)
    child_file.write_bytes(child_bytes)

    parent_record = scenario_manifest.ScenarioRecord(
        scenario_id=parent_id,
        source_file=parent_path,
        source_sha256=content_bundle._sha256(parent_bytes),
        parent_id=None,
        inheritance_chain=(parent_id,),
        provided_blocks=("sides.axis.deployments", "sides.cw.deployments"),
        effective=copy.deepcopy(parent_document),
        block_provenance={
            "sides": {side: {"deployments": parent_id} for side in deployments}
        },
        counts={},
    )
    child_effective = {
        "id": child_id,
        "name": child_document["name"],
        "start": start,
        "end": end,
        "sides": copy.deepcopy(parent_document["sides"]),
    }
    child_provenance = {
        "sides": {side: {"deployments": parent_id} for side in deployments}
    }
    child_record = scenario_manifest.ScenarioRecord(
        scenario_id=child_id,
        source_file=child_path,
        source_sha256=content_bundle._sha256(child_bytes),
        parent_id=parent_id,
        inheritance_chain=(parent_id, child_id),
        provided_blocks=(),
        effective=child_effective,
        block_provenance=child_provenance,
        counts={},
    )
    catalog = scenario_manifest.ScenarioCatalog(
        source_pin=SOURCE_PIN,
        source_files=(),
        validation_inputs=(),
        records=(parent_record, child_record),
        counts={},
    )
    files = [_file_record(name, data) for name, data in SYNTHETIC_NOTICES.items()]
    files.extend(
        [_file_record(parent_path, parent_bytes), _file_record(child_path, child_bytes)]
    )
    manifest = _manifest(files)
    oa_records = {
        "unit:it:fixture-one": {"nation": "it", "arrives": "deployed"},
        "unit:de:fixture-two": {"nation": "de", "arrives": "deployed"},
        "unit:it:fixture-future": {"nation": "it", "arrives": {"game_turn": 2}},
        "unit:cw:fixture-wrong-side": {"nation": "cw", "arrives": "deployed"},
        "unit:cw:fixture-three": {"nation": "cw", "arrives": "deployed"},
        "unit:cw:fixture-four": {"nation": "cw", "arrives": "deployed"},
    }
    return (
        setup_contract.SelectionScope(child_id, "axis"),
        child_record,
        catalog,
        child_document,
        child_bytes,
        manifest,
        oa_records,
        root,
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
    named_place_locations: dict[str, tuple[str, str]] | None = None,
) -> dict[str, Any]:
    _selection, record, document, source_bytes, manifest = fixture
    return setup_contract._derive_selection_contract(
        setup_contract.SelectionScope("scenario:fixture-a", "axis"),
        scenario_record=record,
        scenario_source_pin=SOURCE_PIN,
        source_document=document,
        source_bytes=source_bytes,
        bundle_manifest=manifest,
        named_place_locations=named_place_locations,
    )


def _derive_hotseat(
    fixture: tuple[
        setup_contract.Selection,
        scenario_manifest.ScenarioRecord,
        dict[str, Any],
        bytes,
        dict[str, Any],
    ],
    root: Path,
    oa_records: dict[str, dict[str, Any]] | None = None,
) -> dict[str, Any]:
    _selection, record, document, source_bytes, manifest = fixture
    selection = setup_contract.HotseatSelection("scenario:fixture-a", "land-only")
    matrix = root / setup_contract.MODE_MATRIX_PATH
    matrix.parent.mkdir(parents=True, exist_ok=True)
    matrix.write_text(
        """| Scenario ID | Scenario | Source interval | Land only<br>§32 abstract | Land + Air<br>§47 abstract logistics | Land + Logistics<br>§58 abstract air | Land + Air + Logistics<br>full modules | G4 Land-only alpha |
|---|---|---|---|---|---|---|---|
| `scenario:fixture-a` | Fixture A | GT 1/1–1/1 | **In scope** | Required | Required | Required | **In scope** |
""",
        encoding="utf-8",
    )
    authority = setup_contract._validated_mode_authority(
        selection,
        scenario_record=record,
        source_document=document,
        root=root,
    )
    return setup_contract._derive_hotseat_contract(
        selection,
        scenario_record=record,
        scenario_source_pin=SOURCE_PIN,
        source_document=document,
        source_bytes=source_bytes,
        bundle_manifest=manifest,
        mode_authority=authority,
        oa_records=oa_records or {},
        root=root,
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
    with pytest.raises(setup_contract.SetupContractError, match="requires a validated"):
        setup_contract._derive_selection_contract(
            scope,
            scenario_record=inherited,
            scenario_source_pin=SOURCE_PIN,
            source_document=document,
            source_bytes=source_bytes,
            bundle_manifest=manifest,
        )


def test_inherited_selection_requires_exact_ledger_bound_direct_parent(
    tmp_path: Path,
) -> None:
    (
        scope,
        child_record,
        catalog,
        document,
        source_bytes,
        manifest,
        oa_records,
        root,
    ) = _inherited_fixture(tmp_path)
    inputs = {
        "scenario_record": child_record,
        "scenario_catalog": catalog,
        "scenario_source_pin": SOURCE_PIN,
        "source_document": document,
        "source_bytes": source_bytes,
        "bundle_manifest": manifest,
        "oa_records": oa_records,
        "root": root,
    }
    contract = setup_contract._derive_selection_contract(scope, **inputs)
    assert contract["coverage"]["kind"] == "inherited-fixed-single-unit-rows"
    assert contract["coverage"]["deployment_row_count"] == 4
    assert contract["coverage"]["supported_requirement_count"] == 2
    assert contract["coverage"]["uninterpreted_row_indexes"] == [2, 3]
    assert contract["coverage"]["complete"] is False
    assert contract["coverage"]["start_eligible"] is False
    parent = contract["coverage"]["inherited_block"]
    assert parent == {
        "scenario_id": "scenario:fixture-parent",
        "path": "data/scenarios/fixture-parent.json",
        "sha256": content_bundle._sha256(
            (root / "vendor/cna/data/scenarios/fixture-parent.json").read_bytes()
        ),
        "size_bytes": len(
            (root / "vendor/cna/data/scenarios/fixture-parent.json").read_bytes()
        ),
    }
    assert (
        setup_contract.verify_selection_contract(contract, scope, **inputs)
        == contract["contract_sha256"]
    )

    wrong_ancestor = {
        **inputs,
        "scenario_record": replace(child_record, parent_id="scenario:other-parent"),
    }
    with pytest.raises(setup_contract.SetupContractError, match="direct-parent"):
        setup_contract._derive_selection_contract(scope, **wrong_ancestor)

    overlay_document = copy.deepcopy(document)
    overlay_document["sides"] = {"axis": {"deployments": []}}
    overlay_bytes = (
        json.dumps(overlay_document, sort_keys=True, separators=(",", ":")) + "\n"
    ).encode()
    child_path = root / "vendor/cna/data/scenarios/fixture-child.json"
    child_path.write_bytes(overlay_bytes)
    overlay_record = replace(
        child_record, source_sha256=content_bundle._sha256(overlay_bytes)
    )
    overlay_catalog = replace(
        catalog,
        records=(catalog.records[0], overlay_record),
    )
    overlay_manifest = _manifest(
        [_file_record(name, data) for name, data in SYNTHETIC_NOTICES.items()]
        + [
            _file_record(
                "data/scenarios/fixture-parent.json",
                (root / "vendor/cna/data/scenarios/fixture-parent.json").read_bytes(),
            ),
            _file_record("data/scenarios/fixture-child.json", overlay_bytes),
        ]
    )
    with pytest.raises(
        setup_contract.SetupContractError, match="unmodified direct-parent"
    ):
        setup_contract._derive_selection_contract(
            scope,
            **{
                **inputs,
                "scenario_record": overlay_record,
                "scenario_catalog": overlay_catalog,
                "source_document": overlay_document,
                "source_bytes": overlay_bytes,
                "bundle_manifest": overlay_manifest,
            },
        )

    parent_path = root / "vendor/cna/data/scenarios/fixture-parent.json"
    original_parent = parent_path.read_bytes()
    try:
        parent_path.write_bytes(original_parent + b" ")
        with pytest.raises(setup_contract.SetupContractError, match="bundle ledger"):
            setup_contract._derive_selection_contract(scope, **inputs)
    finally:
        parent_path.write_bytes(original_parent)


def test_named_place_rows_require_exact_single_cell_catalog_identity() -> None:
    row = {
        "placement": {"place": "sample-town"},
        "units": [{"unit": "unit:it:fixture-named"}],
        "notes": ["Printed as Sample Town (A0003)."],
    }
    mapping = {"sample-town": ("Sample Town", "A0003")}
    assert setup_contract._fixed_single_named_place_values(row, mapping) == (
        "unit:it:fixture-named",
        "A0003",
    )
    assert (
        setup_contract._fixed_single_named_place_values(
            {**row, "placement": {"place": "Sample Town"}}, mapping
        )
        is None
    )
    assert (
        setup_contract._fixed_single_named_place_values(
            {**row, "notes": ["Printed as Sample Town (A0004)."]}, mapping
        )
        is None
    )
    assert (
        setup_contract._fixed_single_named_place_values(
            row, {"sample-town": ("Sample Town", "A0004")}
        )
        is None
    )
    assert setup_contract._fixed_single_named_place_values(row, {}) is None


def test_tripolitania_single_unit_is_a_typed_exact_source_exception() -> None:
    scenario_path = ROOT / "vendor/cna/data/scenarios/grazianis-offensive.json"
    scenario = json.loads(scenario_path.read_text(encoding="utf-8"))
    row = scenario["sides"]["axis"]["deployments"][25]
    assert setup_contract._graziani_tripolitania_single_unit_values(
        "scenario:grazianis-offensive", "axis", 25, row
    ) == ("unit:it:4th-fanterie-mtr-regt", "tripolitania")
    assert (
        setup_contract._graziani_tripolitania_single_unit_values(
            "scenario:grazianis-offensive", "axis", 24, row
        )
        is None
    )
    assert (
        setup_contract._graziani_tripolitania_single_unit_values(
            "scenario:grazianis-offensive", "cw", 25, row
        )
        is None
    )
    assert (
        setup_contract._graziani_tripolitania_single_unit_values(
            "scenario:other", "axis", 25, row
        )
        is None
    )
    altered = copy.deepcopy(row)
    altered["units"][0]["unit"] = "unit:it:unverified"
    assert (
        setup_contract._graziani_tripolitania_single_unit_values(
            "scenario:grazianis-offensive", "axis", 25, altered
        )
        is None
    )

    catalog = oa_manifest.load_catalog(ROOT / "vendor/cna/data")
    record = next(
        item
        for item in catalog.records
        if item.unit_id == "unit:it:4th-fanterie-mtr-regt"
    )
    assert record.payload["arrives"] == "deployed"
    assert record.payload["parent"] is None
    assert not any(
        candidate.payload.get("parent") == record.unit_id
        for candidate in catalog.records
    )


def test_selection_contract_resolves_only_verified_named_place_rows() -> None:
    named_row = {
        "placement": {"place": "sample-town"},
        "units": [{"unit": "unit:it:fixture-named"}],
        "notes": ["Printed as Sample Town (A0003)."],
    }
    fixture = _fixture(third_row=named_row)
    contract = _derive_selection(fixture, {"sample-town": ("Sample Town", "A0003")})
    assert contract["requirements"][-1] == {
        "id": "setup.axis.deployment.2.unit.0.location",
        "side": "axis",
        "unit_id": "unit:it:fixture-named",
        "location": {"kind": "fixed-hex", "id": "A0003"},
        "source_pointer": "/sides/axis/deployments/2",
    }
    assert contract["coverage"]["uninterpreted_row_indexes"] == []

    unresolved = _derive_selection(fixture, {})
    assert len(unresolved["requirements"]) == 2
    assert unresolved["coverage"]["uninterpreted_row_indexes"] == [2]


def test_named_place_catalog_is_bundle_bound_and_multicell_places_stay_unresolved(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    data_dir = tmp_path / "vendor/cna/data"
    (data_dir / "map").mkdir(parents=True)
    map_bytes = json.dumps(
        {"hexes": [{"id": "A0001"}, {"id": "A0002"}, {"id": "A0003"}]}
    ).encode()
    places_bytes = json.dumps(
        {
            "sources": ["scan:p1"],
            "places": [
                {
                    "id": "sample-town",
                    "hex": "A0001",
                    "name": "Sample Town",
                    "kind": "village",
                    "port": False,
                },
                {
                    "id": "sample-city",
                    "hex": "A0002",
                    "name": "Sample City",
                    "kind": "major-city",
                    "port": False,
                    "hexes": ["A0002", "A0003"],
                },
            ],
        }
    ).encode()
    (data_dir / "map/hexes.json").write_bytes(map_bytes)
    (data_dir / "map/places.json").write_bytes(places_bytes)
    bundle = _manifest(
        [
            _file_record(setup_contract.MAP_HEXES_PATH, map_bytes),
            _file_record(setup_contract.MAP_PLACES_PATH, places_bytes),
        ]
    )
    monkeypatch.setattr(setup_contract.map_build, "check", lambda _data: [])

    assert setup_contract._verified_single_cell_named_places(bundle, tmp_path) == {
        "sample-town": ("Sample Town", "A0001")
    }

    changed = places_bytes.replace(b"A0001", b"A0099")
    (data_dir / "map/places.json").write_bytes(changed)
    with pytest.raises(setup_contract.SetupContractError, match="ledger"):
        setup_contract._verified_single_cell_named_places(bundle, tmp_path)


def test_hotseat_contract_binds_both_sides_to_one_checked_mode_and_bundle(
    tmp_path: Path,
) -> None:
    fixture = _fixture(
        cw_deployments=[
            {
                "placement": {"hexes": ["D0004"]},
                "units": [{"unit": "unit:cw:fixture-cw-one"}],
            },
            {
                "placement": {"hexes": ["E0005"]},
                "units": [{"unit": "unit:cw:fixture-cw-two"}],
            },
        ]
    )
    contract = _derive_hotseat(fixture, tmp_path)
    assert contract == _derive_hotseat(fixture, tmp_path)
    assert contract["schema_version"] == 10
    assert (
        contract["contract_kind"]
        == "cna.setup.two-side-fixed-selection-groups-initial-units-supply-reserves-truck-splits-opening-hq-and-attachments.v10"
    )
    assert contract["initial_unit_state_schema_version"] == 1
    assert contract["initial_supply_state_schema_version"] == 5
    _selection, record, source_document, source_bytes, bundle = fixture
    hotseat_selection = setup_contract.HotseatSelection(
        "scenario:fixture-a", "land-only"
    )
    mode_authority = setup_contract._validated_mode_authority(
        hotseat_selection,
        scenario_record=record,
        source_document=source_document,
        root=tmp_path,
    )
    legacy_v10_without_dummy = (
        setup_contract._legacy_hotseat_v10_without_dummy_supply_groups(contract)
    )
    assert "opening_dummy_supply_groups" not in legacy_v10_without_dummy
    assert (
        setup_contract.verify_hotseat_contract(
            legacy_v10_without_dummy,
            hotseat_selection,
            scenario_record=record,
            scenario_source_pin=SOURCE_PIN,
            source_document=source_document,
            source_bytes=source_bytes,
            bundle_manifest=bundle,
            mode_authority=mode_authority,
            oa_records={},
            root=tmp_path,
        )
        == legacy_v10_without_dummy["contract_sha256"]
    )
    legacy_v10_supply = setup_contract._legacy_hotseat_v10_supply_contract(contract)
    assert legacy_v10_supply["schema_version"] == 10
    assert legacy_v10_supply["initial_supply_state_schema_version"] == 1
    assert (
        setup_contract.verify_hotseat_contract(
            legacy_v10_supply,
            hotseat_selection,
            scenario_record=record,
            scenario_source_pin=SOURCE_PIN,
            source_document=source_document,
            source_bytes=source_bytes,
            bundle_manifest=bundle,
            mode_authority=mode_authority,
            oa_records={},
            root=tmp_path,
        )
        == legacy_v10_supply["contract_sha256"]
    )
    assert contract["conditional_opening_reserve_candidates"] == []
    assert contract["first_line_truck_splits"] == {
        "schema_version": 1,
        "kind": "direct-fixed-first-line-truck-motorisation-splits",
        "allocations": [],
        "complete": False,
        "start_eligible": False,
    }
    assert contract["opening_headquarters"] == {
        "schema_version": 1,
        "kind": "direct-fixed-hq-counter-only-opening-state",
        "units": [],
        "complete": False,
        "start_eligible": False,
    }
    assert contract["selection"] == {
        "scenario_id": "scenario:fixture-a",
        "mode": "land-only",
    }
    assert set(contract["side_inputs"]) == {"axis", "cw"}
    assert [
        len(contract["side_inputs"][side]["requirements"]) for side in ("axis", "cw")
    ] == [
        2,
        2,
    ]
    assert all(
        contract["side_inputs"][side]["content_bundle"] == contract["content_bundle"]
        and contract["side_inputs"][side]["source"] == contract["source"]
        for side in ("axis", "cw")
    )
    assert contract["coverage"] == {
        "kind": "paired-side-fixed-single-unit-rows",
        "by_side": {
            "axis": {
                "deployment_rows": 2,
                "supported_rows": 2,
                "uninterpreted_rows": 0,
            },
            "cw": {
                "deployment_rows": 2,
                "supported_rows": 2,
                "uninterpreted_rows": 0,
            },
        },
        "complete": False,
        "start_eligible": False,
    }
    assert contract["fixed_groups"] == {
        "kind": "direct-fixed-multi-unit-row-groups",
        "by_side": {"axis": [], "cw": []},
        "complete": False,
        "start_eligible": False,
    }

    edited = copy.deepcopy(contract)
    edited["side_inputs"]["cw"]["selection"]["side"] = "axis"
    _reseal(edited)
    assert edited != _derive_hotseat(fixture, tmp_path)

    matrix = tmp_path / setup_contract.MODE_MATRIX_PATH
    matrix.write_text(
        matrix.read_text(encoding="utf-8").replace("**In scope**", "Not in scope"),
        encoding="utf-8",
    )
    with pytest.raises(
        setup_contract.SetupContractError,
        match="not authorized for this scenario",
    ):
        _selection, record, document, _source_bytes, _manifest = fixture
        setup_contract._validated_mode_authority(
            setup_contract.HotseatSelection("scenario:fixture-a", "land-only"),
            scenario_record=record,
            source_document=document,
            root=tmp_path,
        )


def test_first_line_truck_recipient_accepts_unspecialized_foot_infantry_only() -> None:
    ordinary_infantry = {
        "payload": {"infantry_type": None, "vehicle": None},
        "characteristics": {"unit_type": "Infantry Bn-Eq", "cpa": 10},
        "special_kind": None,
    }
    assert setup_contract._first_line_truck_recipient_eligible(ordinary_infantry)

    non_foot_or_special_cases = [
        {
            **ordinary_infantry,
            "payload": {"infantry_type": None, "vehicle": "camel"},
        },
        {
            **ordinary_infantry,
            "payload": {"infantry_type": "other", "vehicle": None},
        },
        {
            **ordinary_infantry,
            "characteristics": {"unit_type": "Infantry Bn-Eq", "cpa": "10+"},
        },
    ]
    assert not any(
        setup_contract._first_line_truck_recipient_eligible(record)
        for record in non_foot_or_special_cases
    )


def test_hotseat_contract_adds_only_unambiguous_atomic_fixed_groups(
    tmp_path: Path,
) -> None:
    group_a = "unit:cw:fixture-group-a"
    group_b = "unit:cw:fixture-group-b"
    child_parent = "unit:cw:fixture-child-parent"
    child_unit = "unit:cw:fixture-child-unit"
    wrong_nation = "unit:cw:fixture-wrong-nation"
    fixture = _fixture(
        cw_deployments=[
            {
                "placement": {"hexes": ["D0004"]},
                "units": [{"unit": "unit:cw:fixture-cw-one"}],
            },
            {
                "placement": {"hexes": ["E0005"]},
                "units": [{"unit": "unit:cw:fixture-cw-two"}],
            },
            {
                "placement": {"hexes": ["C0006"]},
                "units": [{"unit": group_a}, {"unit": group_b}],
                "trucks": {"pool": "synthetic"},
            },
            {
                "placement": {"hexes": ["C0007"]},
                "units": [
                    {"unit": "unit:cw:fixture-note-a"},
                    {"unit": "unit:cw:fixture-note-b"},
                ],
                "notes": "unsupported prose",
            },
            {
                "placement": {"hexes": ["C0008"]},
                "units": [
                    {"unit": "unit:cw:fixture-cw-one"},
                    {"unit": "unit:cw:fixture-duplicate"},
                ],
            },
            {
                "placement": {"hexes": ["C0009"]},
                "units": [
                    {"unit": child_parent},
                    {"unit": "unit:cw:fixture-child-peer"},
                ],
            },
            {
                "placement": {"hexes": ["C0010"]},
                "units": [
                    {"unit": "unit:cw:fixture-nation-peer"},
                    {"unit": wrong_nation},
                ],
            },
            {
                "placement": {"hexes": ["C0011", "C0012"]},
                "units": [
                    {"unit": "unit:cw:fixture-multi-hex-a"},
                    {"unit": "unit:cw:fixture-multi-hex-b"},
                ],
            },
        ]
    )
    contract = _derive_hotseat(
        fixture,
        tmp_path,
        {
            group_a: {"nation": "cw", "parent": None},
            group_b: {"nation": "cw", "parent": None},
            "unit:cw:fixture-note-a": {"nation": "cw", "parent": None},
            "unit:cw:fixture-note-b": {"nation": "cw", "parent": None},
            "unit:cw:fixture-duplicate": {"nation": "cw", "parent": None},
            child_parent: {"nation": "cw", "parent": None},
            child_unit: {"nation": "cw", "parent": child_parent},
            "unit:cw:fixture-child-peer": {"nation": "cw", "parent": None},
            "unit:cw:fixture-nation-peer": {"nation": "cw", "parent": None},
            wrong_nation: {"nation": "it", "parent": None},
            "unit:cw:fixture-multi-hex-a": {"nation": "cw", "parent": None},
            "unit:cw:fixture-multi-hex-b": {"nation": "cw", "parent": None},
        },
    )
    assert contract == _derive_hotseat(
        fixture,
        tmp_path,
        {
            group_a: {"nation": "cw", "parent": None},
            group_b: {"nation": "cw", "parent": None},
            "unit:cw:fixture-note-a": {"nation": "cw", "parent": None},
            "unit:cw:fixture-note-b": {"nation": "cw", "parent": None},
            "unit:cw:fixture-duplicate": {"nation": "cw", "parent": None},
            child_parent: {"nation": "cw", "parent": None},
            child_unit: {"nation": "cw", "parent": child_parent},
            "unit:cw:fixture-child-peer": {"nation": "cw", "parent": None},
            "unit:cw:fixture-nation-peer": {"nation": "cw", "parent": None},
            wrong_nation: {"nation": "it", "parent": None},
            "unit:cw:fixture-multi-hex-a": {"nation": "cw", "parent": None},
            "unit:cw:fixture-multi-hex-b": {"nation": "cw", "parent": None},
        },
    )
    groups = contract["fixed_groups"]["by_side"]["cw"]
    assert groups == [
        {
            "id": "setup.cw.deployment.2.group.location",
            "side": "cw",
            "unit_ids": [group_a, group_b],
            "location": {"kind": "fixed-hex", "id": "C0006"},
            "source_pointer": "/sides/cw/deployments/2",
            "ignored_fields": ["trucks"],
            "attachments": [],
        }
    ]
    assert contract["fixed_groups"]["complete"] is False
    assert contract["fixed_groups"]["start_eligible"] is False

    edited = copy.deepcopy(contract)
    edited["fixed_groups"]["by_side"]["cw"][0]["unit_ids"].pop()
    _reseal(edited)
    _selection, record, document, source_bytes, manifest = fixture
    with pytest.raises(setup_contract.SetupContractError, match="recomputed"):
        setup_contract.verify_hotseat_contract(
            edited,
            setup_contract.HotseatSelection("scenario:fixture-a", "land-only"),
            scenario_record=record,
            scenario_source_pin=SOURCE_PIN,
            source_document=document,
            source_bytes=source_bytes,
            bundle_manifest=manifest,
            mode_authority=contract["mode_authority"],
            root=tmp_path,
            oa_records={
                group_a: {"nation": "cw", "parent": None},
                group_b: {"nation": "cw", "parent": None},
            },
        )


def test_hotseat_projects_one_direct_attachment_without_expanding_oa_children(
    tmp_path: Path,
) -> None:
    parent = "unit:it:fixture-parent"
    attached = "unit:it:fixture-attached"
    assigned_parent = "unit:it:fixture-assigned-parent"
    fixture = _fixture(
        row={
            "placement": {"hexes": ["C0001"]},
            "units": [{"unit": parent, "attached": [attached]}],
        },
        third_row={
            "placement": {"hexes": ["C0003"]},
            "units": [{"unit": assigned_parent, "detached": [attached]}],
        },
    )
    oa_records = {
        parent: {
            "nation": "it",
            "parent": None,
            "arrives": "deployed",
        },
        attached: {
            "nation": "it",
            "parent": assigned_parent,
            "arrives": "deployed",
            "source_file": "data/oa/it.json",
            "opening_attachment_relations": [
                {
                    "attached_to": parent,
                    "source_path": "data/oa/it.json",
                    "source_sha256": "a" * 64,
                    "source_pointer": "/formations/4/attached/0",
                }
            ],
        },
        assigned_parent: {
            "nation": "it",
            "parent": None,
            "arrives": "deployed",
        },
    }
    _selection, _record, source_document, _source_bytes, _manifest = fixture
    group = setup_contract._derive_atomic_fixed_groups(
        source_document,
        "axis",
        oa_records=oa_records,
        duplicate_source_units=set(),
        already_supported_units=set(),
        attached_source_pointers={"/sides/axis/deployments/0"},
    )[0]
    assert group["unit_ids"] == [parent, attached]
    assert group["location"] == {"kind": "fixed-hex", "id": "C0001"}
    assert group["attachments"] == [
        {
            "unit_id": attached,
            "attached_to": parent,
            "assigned_parent": assigned_parent,
            "scenario_source_pointer": "/sides/axis/deployments/0/units/0/attached/0",
            "oa_source": {
                "path": "data/oa/it.json",
                "sha256": "a" * 64,
                "pointer": "/formations/4/attached/0",
            },
        }
    ]
    assert setup_contract._scenario_detachment_source_matches(
        source_document, "axis", assigned_parent, attached
    ) == ["/sides/axis/deployments/2/units/0/detached/0"]
    rejected_rows = [
        {
            "placement": {"hexes": ["C0001"]},
            "units": [{"unit": parent, "detached": [attached]}],
        },
        {
            "placement": {"hexes": ["C0001"]},
            "units": [{"unit": parent, "alone": True}],
        },
        {
            "placement": {"hexes": ["C0001"]},
            "units": [{"unit": parent, "alone": True, "attached": [attached]}],
        },
        {
            "placement": {"hexes": ["C0001"]},
            "units": [{"unit": parent, "attached": [attached, attached]}],
        },
    ]
    for row in rejected_rows:
        rejected_fixture = _fixture(row=row)
        _, _, rejected_document, _, _ = rejected_fixture
        assert not setup_contract._derive_atomic_fixed_groups(
            rejected_document,
            "axis",
            oa_records=oa_records,
            duplicate_source_units=set(),
            already_supported_units=set(),
            attached_source_pointers={"/sides/axis/deployments/0"},
        )

    no_detachment = _fixture(
        row={
            "placement": {"hexes": ["C0001"]},
            "units": [{"unit": parent, "attached": [attached]}],
        },
        third_row={
            "placement": {"hexes": ["C0003"]},
            "units": [{"unit": assigned_parent}],
        },
    )
    _, _, no_detachment_document, _, _ = no_detachment
    assert not setup_contract._derive_atomic_fixed_groups(
        no_detachment_document,
        "axis",
        oa_records=oa_records,
        duplicate_source_units=set(),
        already_supported_units=set(),
        attached_source_pointers={"/sides/axis/deployments/0"},
    )

    ambiguous_detachment = _fixture(
        row={
            "placement": {"hexes": ["C0001"]},
            "units": [{"unit": parent, "attached": [attached]}],
        },
        third_row={
            "placement": {"hexes": ["C0003"]},
            "units": [{"unit": assigned_parent, "detached": [attached, attached]}],
        },
    )
    _, _, ambiguous_document, _, _ = ambiguous_detachment
    assert not setup_contract._derive_atomic_fixed_groups(
        ambiguous_document,
        "axis",
        oa_records=oa_records,
        duplicate_source_units=set(),
        already_supported_units=set(),
        attached_source_pointers={"/sides/axis/deployments/0"},
    )


def test_hotseat_derives_all_source_pinned_graziani_tank_attachments() -> None:
    selection = setup_contract.HotseatSelection(
        "scenario:grazianis-offensive", "land-only"
    )
    contract, _bundle = setup_contract._produce_hotseat_from_project(selection)
    groups = contract["fixed_groups"]["by_side"]["axis"]
    attachments = {
        group["source_pointer"]: group for group in groups if group["attachments"]
    }
    expected_pointers = {
        "/sides/axis/deployments/0",
        "/sides/axis/deployments/1",
        "/sides/axis/deployments/3",
        "/sides/axis/deployments/5",
        "/sides/axis/deployments/6",
    }
    assert set(attachments) == expected_pointers
    assert contract["fixed_groups"]["complete"] is False
    assert contract["fixed_groups"]["start_eligible"] is False
    assert contract["fixed_groups"]["schema_version"] == 2
    assert [
        group["source_pointer"]
        for group in contract["first_line_truck_splits"]["allocations"]
    ] == ["/sides/cw/deployments/0", "/sides/cw/deployments/3"]

    scenario = json.loads(
        (
            setup_contract.ROOT / "vendor/cna/data/scenarios/grazianis-offensive.json"
        ).read_text(encoding="utf-8")
    )
    for source_pointer, group in attachments.items():
        row = scenario["sides"]["axis"]["deployments"][
            int(source_pointer.rsplit("/", 1)[1])
        ]
        parent = row["units"][0]["unit"]
        child = row["units"][0]["attached"][0]
        attachment = group["attachments"][0]
        assert group["unit_ids"] == [parent, child]
        assert group["location"] == {
            "kind": "fixed-hex",
            "id": row["placement"]["hexes"][0],
        }
        assert attachment["attached_to"] == parent
        assert attachment["unit_id"] == child
        assert attachment["scenario_source_pointer"] == (
            f"{source_pointer}/units/0/attached/0"
        )
        nominal_matches = []
        for deployment_index, deployment in enumerate(
            scenario["sides"]["axis"]["deployments"]
        ):
            for unit_index, unit in enumerate(deployment.get("units", [])):
                if unit.get("unit") != attachment["assigned_parent"]:
                    continue
                for detached_index, detached in enumerate(unit.get("detached", [])):
                    if detached == child:
                        nominal_matches.append(
                            f"/sides/axis/deployments/{deployment_index}/units/"
                            f"{unit_index}/detached/{detached_index}"
                        )
        assert len(nominal_matches) == 1

    marmarica = attachments["/sides/axis/deployments/5"]
    aresca_parent = scenario["sides"]["axis"]["deployments"][4]["units"][0]["unit"]
    assert scenario["sides"]["axis"]["deployments"][5]["units"][0]["notes"] == [
        setup_contract.MARMARICA_OPENING_ATTACHMENT_NOTE
    ]
    assert marmarica["attachments"][0]["assigned_parent"] == aresca_parent

    garrison = next(
        group
        for group in contract["fixed_groups"]["by_side"]["cw"]
        if group["source_pointer"] == setup_contract.MATRUH_GARRISON_OPENING_POINTER
    )
    assert garrison["unit_ids"] == [
        setup_contract.MATRUH_GARRISON_ID,
        *setup_contract.MATRUH_GARRISON_MEMBERS,
    ]
    assert garrison["location"] == {"kind": "fixed-hex", "id": "D3714"}
    assert garrison["attachments"] == []
    assert [
        (
            relation["unit_id"],
            relation["scenario_relation"],
            relation["active_parent"],
            relation["oa_assigned_parent"],
        )
        for relation in garrison["opening_relationships"]
    ] == [
        (
            "unit:cw:1-essex",
            "attached",
            setup_contract.MATRUH_GARRISON_ID,
            "unit:cw:23rd-infantry-bde-hq",
        ),
        (
            "unit:cw:1-dur-lt",
            "attached",
            setup_contract.MATRUH_GARRISON_ID,
            "unit:cw:23rd-infantry-bde-hq",
        ),
        (
            "unit:cw:1-sostff",
            "attached",
            setup_contract.MATRUH_GARRISON_ID,
            None,
        ),
        (
            "unit:cw:1-buffs",
            "assigned",
            setup_contract.MATRUH_GARRISON_ID,
            None,
        ),
        (
            "unit:cw:1-hamp",
            "assigned",
            setup_contract.MATRUH_GARRISON_ID,
            None,
        ),
    ]
    assert [
        relation["scenario_source_pointer"]
        for relation in garrison["opening_relationships"]
    ] == [
        "/sides/cw/deployments/7/units/0/attached/0",
        "/sides/cw/deployments/7/units/0/attached/1",
        "/sides/cw/deployments/7/units/0/attached/2",
        "/sides/cw/deployments/7/units/0/assigned/0",
        "/sides/cw/deployments/7/units/0/assigned/1",
    ]
    assert [
        relation["oa_source"]["pointer"]
        for relation in garrison["opening_relationships"]
    ] == [
        "/formations/3/units/12",
        "/formations/3/units/13",
        "/formations/7/units/4",
        "/formations/7/units/0",
        "/formations/7/units/2",
    ]
    assert garrison["starting_attachment_rule"]["reference"] == "CNA1979:4.25"
    assert garrison["starting_attachment_rule"]["path"] == "rules/70-organisation.md"
    assert all(
        relation["oa_source"]["sha256"]
        == "456fce8a1e2917cb3ad2488ba8cde5f5f418a8bd08190fdf0e25c70202fdebe2"
        for relation in garrison["opening_relationships"]
    )
    assert setup_contract.MATRUH_GARRISON_ID not in {
        unit_id
        for side_groups in contract["fixed_groups"]["by_side"].values()
        for group in side_groups
        for unit_id in group["unit_ids"]
        if group["source_pointer"] != setup_contract.MATRUH_GARRISON_OPENING_POINTER
    }


def test_hotseat_legacy_v10_keeps_its_original_attachment_projection(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    selection = setup_contract.HotseatSelection(
        "scenario:grazianis-offensive", "land-only"
    )
    current, _bundle = setup_contract._produce_hotseat_from_project(selection)
    previous = (
        setup_contract._legacy_hotseat_v10_without_new_direct_opening_attachments(
            current
        )
    )
    previous_pointers = {
        group["source_pointer"]
        for groups in previous["fixed_groups"]["by_side"].values()
        for group in groups
        if group["attachments"]
    }
    assert previous_pointers == setup_contract.LEGACY_DIRECT_OPENING_ATTACHMENT_POINTERS
    contract_path = tmp_path / "previous-v10-hotseat.json"
    contract_path.write_text(json.dumps(previous), encoding="utf-8")
    assert (
        setup_contract.main(
            [
                "verify-hotseat",
                "--scenario",
                selection.scenario_id,
                "--mode",
                selection.mode,
                "--contract",
                str(contract_path),
            ]
        )
        == 0
    )
    assert "Verified schema v10" in capsys.readouterr().out


def test_hotseat_legacy_v10_before_matruh_keeps_all_five_axis_attachments(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    selection = setup_contract.HotseatSelection(
        "scenario:grazianis-offensive", "land-only"
    )
    current, _bundle = setup_contract._produce_hotseat_from_project(selection)
    previous = setup_contract._legacy_hotseat_v10_before_matruh_garrison(current)
    produced_by_6ec = _produce_hotseat_contract_from_commit(tmp_path)
    tripolitania_pointer = "/sides/axis/deployments/25"
    assert any(
        requirement["source_pointer"] == tripolitania_pointer
        and requirement["location"] == {"kind": "holding-box", "id": "tripolitania"}
        for requirement in current["side_inputs"]["axis"]["requirements"]
    )
    assert not any(
        requirement["source_pointer"] == tripolitania_pointer
        for requirement in previous["side_inputs"]["axis"]["requirements"]
    )
    assert (
        25 in previous["side_inputs"]["axis"]["coverage"]["uninterpreted_row_indexes"]
    )
    assert previous == produced_by_6ec, (
        "the compatibility projection must equal the actual 6ec producer result "
        f"(producer sha={produced_by_6ec['contract_sha256']}, "
        f"projection sha={previous['contract_sha256']})"
    )
    assert previous["fixed_groups"].get("schema_version") is None
    assert len(previous["fixed_groups"]["by_side"]["axis"]) == 5
    assert not any(
        group["source_pointer"] == setup_contract.MATRUH_GARRISON_OPENING_POINTER
        for groups in previous["fixed_groups"]["by_side"].values()
        for group in groups
    )
    assert {
        group["source_pointer"]
        for group in previous["fixed_groups"]["by_side"]["axis"]
        if group["attachments"]
    } == (
        setup_contract.LEGACY_DIRECT_OPENING_ATTACHMENT_POINTERS
        | setup_contract.NEW_DIRECT_OPENING_ATTACHMENT_POINTERS
    )
    contract_path = tmp_path / "previous-v10-before-matruh.json"
    contract_path.write_text(json.dumps(previous), encoding="utf-8")
    assert (
        setup_contract.main(
            [
                "verify-hotseat",
                "--scenario",
                selection.scenario_id,
                "--mode",
                selection.mode,
                "--contract",
                str(contract_path),
            ]
        )
        == 0
    )
    assert "Verified schema v10" in capsys.readouterr().out

    omitted_group = copy.deepcopy(previous)
    omitted_group["fixed_groups"]["by_side"]["axis"].pop()
    omitted_group.pop("contract_sha256")
    omitted_group["contract_sha256"] = content_bundle._sha256(
        content_bundle._canonical_json(omitted_group)
    )
    contract_path.write_text(json.dumps(omitted_group), encoding="utf-8")
    assert (
        setup_contract.main(
            [
                "verify-hotseat",
                "--scenario",
                selection.scenario_id,
                "--mode",
                selection.mode,
                "--contract",
                str(contract_path),
            ]
        )
        == 1
    )
    assert capsys.readouterr().err.startswith("setup contract: ")


def test_hotseat_cli_exports_and_recomputes_two_side_contract(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    fixture = _fixture(
        cw_deployments=[
            {
                "placement": {"hexes": ["D0004"]},
                "units": [{"unit": "unit:cw:fixture-cw-one"}],
            },
            {
                "placement": {"hexes": ["E0005"]},
                "units": [{"unit": "unit:cw:fixture-cw-two"}],
            },
        ]
    )
    expected = _derive_hotseat(fixture, tmp_path / "synthetic-project")
    monkeypatch.setattr(
        setup_contract,
        "_produce_hotseat_from_project",
        lambda _selection, **_kwargs: (expected, {}),
    )
    contract_path = tmp_path / "synthetic-hotseat.json"
    args = ["--scenario", "scenario:fixture-a", "--mode", "land-only"]
    assert (
        setup_contract.main(["produce-hotseat", *args, "--out", str(contract_path)])
        == 0
    )
    assert json.loads(contract_path.read_text(encoding="utf-8")) == expected
    assert "axis_requirements=2" in capsys.readouterr().out
    assert (
        setup_contract.main(["verify-hotseat", *args, "--contract", str(contract_path)])
        == 0
    )
    assert "start_eligible=false" in capsys.readouterr().out

    legacy_v8 = setup_contract._legacy_hotseat_v8_contract(expected)
    contract_path.write_text(json.dumps(legacy_v8), encoding="utf-8")
    assert (
        setup_contract.main(["verify-hotseat", *args, "--contract", str(contract_path)])
        == 0
    )
    assert "Verified schema v8" in capsys.readouterr().out

    legacy_v7 = setup_contract._legacy_hotseat_v7_contract(expected)
    contract_path.write_text(json.dumps(legacy_v7), encoding="utf-8")
    assert (
        setup_contract.main(["verify-hotseat", *args, "--contract", str(contract_path)])
        == 0
    )
    assert "Verified schema v7" in capsys.readouterr().out

    legacy_v6 = setup_contract._legacy_hotseat_v6_contract(legacy_v7)
    contract_path.write_text(json.dumps(legacy_v6), encoding="utf-8")
    assert (
        setup_contract.main(["verify-hotseat", *args, "--contract", str(contract_path)])
        == 0
    )
    assert "Verified schema v6" in capsys.readouterr().out

    legacy_v5 = setup_contract._legacy_hotseat_v5_contract(legacy_v6)
    contract_path.write_text(json.dumps(legacy_v5), encoding="utf-8")
    assert (
        setup_contract.main(["verify-hotseat", *args, "--contract", str(contract_path)])
        == 0
    )
    assert "Verified schema v5" in capsys.readouterr().out

    legacy_v4 = setup_contract._legacy_hotseat_v4_contract(legacy_v5)
    contract_path.write_text(json.dumps(legacy_v4), encoding="utf-8")
    assert (
        setup_contract.main(["verify-hotseat", *args, "--contract", str(contract_path)])
        == 0
    )
    assert "Verified schema v4" in capsys.readouterr().out

    legacy = setup_contract._legacy_hotseat_v3_contract(legacy_v4)
    contract_path.write_text(json.dumps(legacy), encoding="utf-8")
    assert (
        setup_contract.main(["verify-hotseat", *args, "--contract", str(contract_path)])
        == 0
    )
    assert "Verified schema v3" in capsys.readouterr().out

    edited = copy.deepcopy(expected)
    edited["selection"]["mode"] = "land-air"
    _reseal(edited)
    contract_path.write_text(json.dumps(edited), encoding="utf-8")
    assert (
        setup_contract.main(["verify-hotseat", *args, "--contract", str(contract_path)])
        == 1
    )
    assert "recomputed source-backed hotseat result" in capsys.readouterr().err


def test_hotseat_verifier_resolves_pinned_later_arrival_against_fixed_opening(
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    selection = setup_contract.HotseatSelection(
        "scenario:grazianis-offensive", "land-only"
    )
    contract, bundle = setup_contract._produce_hotseat_from_project(selection)
    contract_path = tmp_path / "verified-hotseat.json"
    contract_path.write_text(json.dumps(contract), encoding="utf-8")
    before_schedule = schedule_manifest.load_catalog(
        setup_contract.ROOT / "vendor/cna/data",
        source_hashes_path=setup_contract.ROOT
        / "docs/evidence/P00-02-source-file-hashes.csv",
        rule_root=setup_contract.ROOT / "vendor/cna",
    ).land_events

    assert (
        setup_contract.main(
            [
                "verify-hotseat",
                "--scenario",
                selection.scenario_id,
                "--mode",
                selection.mode,
                "--contract",
                str(contract_path),
                "--json",
                "--resolve-map-cells",
            ]
        )
        == 0
    )
    output = json.loads(capsys.readouterr().out)
    projection = output["scheduled_opening_arrivals"]
    assert projection["supported"] is True
    assert projection["scenario_id"] == selection.scenario_id
    assert projection["mode"] == selection.mode
    assert projection["contract_sha256"] == contract["contract_sha256"]
    assert projection["bundle_id"] == bundle["bundle_id"]
    assert projection["source_pin"] == bundle["source_pin"]
    assert projection["scenario_start"] == {"game_turn": 1, "opstage": 1}
    assert projection["events"], (
        "the pinned selected scenario has a verified direct opening match"
    )
    initiative = output["opening_initiative"]
    assert initiative == {
        "schema_version": 1,
        "scenario_id": selection.scenario_id,
        "mode": selection.mode,
        "contract_sha256": contract["contract_sha256"],
        "bundle_id": bundle["bundle_id"],
        "supported": True,
        "holder_side": "axis",
        "opening_stage": {"game_turn": 1, "opstage": 1},
        "fixed_through": {"game_turn": 1, "opstage": 3},
        "source": {
            "path": contract["source"]["path"],
            "sha256": contract["source"]["sha256"],
            "pointer": "/initiative",
        },
    }
    requirements = {
        requirement["id"]: (side, requirement)
        for side, side_input in contract["side_inputs"].items()
        for requirement in side_input["requirements"]
    }
    for event in projection["events"]:
        side, requirement = requirements[event["setup_requirement_id"]]
        assert side == event["side"]
        assert requirement["unit_id"] == event["unit_id"]
        assert requirement["location"]["id"] == event["opening_location"]
        assert requirement["source_pointer"] == event["setup_source_pointer"]
        assert event["setup_source"]["path"] == contract["source"]["path"]
        assert event["setup_source"]["sha256"] == contract["source"]["sha256"]
        assert event["setup_source"]["pointer"] == requirement["source_pointer"]
        assert (
            event["schedule_source"]["path"]
            == "data/tables/reinforcement-schedule.json"
        )
        assert event["oa_source"]["path"].startswith("data/oa/")
        assert event["ruling"] == {
            "reference": "R-096",
            "path": "rulings/R-096.md",
            "sha256": setup_contract._ledger_record(bundle, "rulings/R-096.md")[
                "sha256"
            ],
        }
        assert (event["game_turn"], event["opstage"]) > (1, 1)

    after_schedule = schedule_manifest.load_catalog(
        setup_contract.ROOT / "vendor/cna/data",
        source_hashes_path=setup_contract.ROOT
        / "docs/evidence/P00-02-source-file-hashes.csv",
        rule_root=setup_contract.ROOT / "vendor/cna",
    ).land_events
    assert after_schedule == before_schedule, (
        "read-only resolution leaves the full catalog unchanged"
    )

    edited_source = copy.deepcopy(contract)
    edited_source["source"]["sha256"] = "0" * 64
    with pytest.raises(setup_contract.SetupContractError, match="scenario pin differs"):
        setup_contract._resolve_hotseat_scheduled_opening_arrivals(
            edited_source, bundle, setup_contract.ROOT
        )

    source_catalog = schedule_manifest.load_catalog(
        setup_contract.ROOT / "vendor/cna/data",
        source_hashes_path=setup_contract.ROOT
        / "docs/evidence/P00-02-source-file-hashes.csv",
        rule_root=setup_contract.ROOT / "vendor/cna",
    )
    for alteration in ("entity", "clock"):
        rows = [copy.deepcopy(event) for event in source_catalog.land_events]
        target = next(
            event
            for event in rows
            if event["event_id"] == projection["events"][0]["event_id"]
        )
        if alteration == "entity":
            target["unit_references"] = []
        else:
            target["original_time"]["game_turn"] -= 1
        monkeypatch.setattr(
            setup_contract.schedule_manifest,
            "load_catalog",
            lambda *_args, _rows=tuple(rows), **_kwargs: replace(
                source_catalog, land_events=_rows
            ),
        )
        mismatched = setup_contract._resolve_hotseat_scheduled_opening_arrivals(
            contract, bundle, setup_contract.ROOT
        )
        assert mismatched["events"] == [], (
            f"mismatched source {alteration} is not projected"
        )
    monkeypatch.setattr(
        setup_contract.schedule_manifest,
        "load_catalog",
        lambda *_args, **_kwargs: source_catalog,
    )
    changed_mode = copy.deepcopy(contract)
    changed_mode["selection"]["mode"] = "land-air"
    unsupported_mode = setup_contract._resolve_hotseat_scheduled_opening_arrivals(
        changed_mode, bundle, setup_contract.ROOT
    )
    assert unsupported_mode["supported"] is False
    assert unsupported_mode["events"] == []


def test_hotseat_player_supply_group_options_are_source_complete_and_atomic(
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
) -> None:
    selection = setup_contract.HotseatSelection(
        "scenario:grazianis-offensive", "land-only"
    )
    contract, bundle = setup_contract._produce_hotseat_from_project(selection)
    groups = contract["player_supply_groups"]["groups"]
    assert len(groups) == 5
    dummy_groups = contract["opening_dummy_supply_groups"]["groups"]
    assert [group["source_pointer"] for group in dummy_groups] == [
        "/abstractions/air_and_logistics/replaces/cw/supply/3",
        "/abstractions/air_and_logistics/replaces/axis/supply/8",
        "/abstractions/air_and_logistics/replaces/axis/supply/9",
    ]
    assert [group["location_options"] for group in dummy_groups] == [
        ["D3613"],
        ["C0103"],
        ["C0104"],
    ]
    assert all(group["count"] == 3 for group in dummy_groups)
    assert all(group["placement"]["together"] is True for group in dummy_groups)
    group = next(
        item
        for item in groups
        if item["requirement_id"] == "setup.cw.supply.replaces.2.together-location"
    )
    assert group["requirement_id"] == "setup.cw.supply.replaces.2.together-location"
    assert group["owner"] == "cw"
    assert (
        group["source_pointer"]
        == "/abstractions/air_and_logistics/replaces/cw/supply/2"
    )
    assert group["placement"] == {
        "sheets": ["D"],
        "west_of": "D3714",
        "together": True,
    }
    assert group["count"] == 3
    assert group["ammo_points"] == 40
    assert group["fuel_points"] == 30

    source = json.loads(
        (
            setup_contract.ROOT / "vendor/cna/data/scenarios/grazianis-offensive.json"
        ).read_text(encoding="utf-8")
    )
    rows = source["abstractions"]["air_and_logistics"]
    map_document = json.loads(
        (setup_contract.ROOT / "vendor/cna/data/map/hexes.json").read_text(
            encoding="utf-8"
        )
    )
    map_cells = {cell["id"]: cell for cell in map_document["hexes"]}
    places = setup_contract._verified_single_cell_named_places(
        bundle, setup_contract.ROOT
    )
    places_document = json.loads(
        (setup_contract.ROOT / "vendor/cna/data/map/places.json").read_text(
            encoding="utf-8"
        )
    )
    all_places = {place["id"]: place for place in places_document["places"]}
    occupied: dict[str, int] = {}
    target_pointer = group["source_pointer"]
    for block_name in ("replaces", "adds"):
        sides = rows.get(block_name, {})
        for side, side_rows in sides.items():
            for index, row in enumerate(side_rows.get("supply", [])):
                pointer = f"/abstractions/air_and_logistics/{block_name}/{side}/supply/{index}"
                if pointer == target_pointer or row.get("kind") not in {
                    "supply-unit",
                    "dummy-supply-unit",
                }:
                    continue
                placement = row.get("placement", {})
                locations: list[str] = []
                if set(placement) == {"place"}:
                    resolved = places.get(placement["place"])
                    if resolved is not None:
                        locations = [resolved[1]]
                elif set(placement) == {"hexes"} and len(placement["hexes"]) == 1:
                    locations = placement["hexes"]
                for location in locations:
                    occupied[location] = occupied.get(location, 0) + row.get("count", 1)

    expected = {
        location
        for location, cell in map_cells.items()
        if location[0] == "D"
        and int(location[3:5]) < 14
        and occupied.get(location, 0) + group["count"]
        <= (5 if cell.get("settlement") == "major-city" else 3)
    }
    assert set(group["location_options"]) == expected
    assert group["location_options"] == sorted(expected)
    assert "D3713" in expected
    assert "D3714" not in expected
    assert "D3715" not in expected
    assert "C3713" not in expected
    assert "D3613" in expected
    assert "D3614" not in expected
    assert "D3813" in expected
    assert "D3814" not in expected

    alexandria = next(
        item
        for item in groups
        if item["requirement_id"] == "setup.cw.supply.adds.0.alexandria-distribution"
    )
    alexandria_cells = ["E3613", "E3714"]
    assert (
        alexandria["source_pointer"]
        == "/abstractions/air_and_logistics/adds/cw/supply/0"
    )
    assert alexandria["placement"] == {"hexes": alexandria_cells}
    assert alexandria["location_options"] == alexandria_cells
    assert alexandria["distribution_options"] == [
        "E3613x1.E3714x2",
        "E3613x2.E3714x1",
        "E3613x3",
        "E3714x3",
    ]
    assert alexandria["count"] == 3
    assert alexandria["ammo_points"] == 40
    assert alexandria["fuel_points"] == 60

    cairo = next(
        item
        for item in groups
        if item["requirement_id"] == "setup.cw.supply.adds.1.cairo-distribution"
    )
    cairo_cells = ["E1730", "E1829", "E1830", "E1930", "E1931"]
    assert cairo["source_pointer"] == "/abstractions/air_and_logistics/adds/cw/supply/1"
    assert cairo["placement"] == {"place": "cairo"}
    assert cairo["location_options"] == cairo_cells
    assert len(cairo["distribution_options"]) == 35
    assert "E1730x2.E1829x1" in cairo["distribution_options"]
    assert "E1730x3" in cairo["distribution_options"]
    assert all(
        sum(int(entry.rsplit("x", 1)[1]) for entry in choice.split(".")) == 3
        and all(entry.split("x", 1)[0] in cairo_cells for entry in choice.split("."))
        for choice in cairo["distribution_options"]
    )
    assert cairo["fuel_points"] == 60

    axis_dump1 = next(
        item
        for item in groups
        if item["requirement_id"] == "setup.axis.supply.replaces.5.dump1-location"
    )
    assert axis_dump1["owner"] == "axis"
    assert (
        axis_dump1["source_pointer"]
        == "/abstractions/air_and_logistics/replaces/axis/supply/5"
    )
    assert axis_dump1["placement"] == {
        "sheets": ["C"],
        "not_within": {"of": "enemy-unit", "hexes": 4},
        "region": "libya",
        "together": True,
    }
    assert axis_dump1["location_options"] == ["C0101"]
    assert axis_dump1["count"] == 3
    assert axis_dump1["ammo_points"] == 40
    assert axis_dump1["fuel_points"] == 50
    assert axis_dump1["source"]["rule_references"] == [
        "CNA1979:60.92",
        "CNA1979:59.2",
        "CNA1979:32.11",
        "R-189",
    ]
    axis_row = source["abstractions"]["air_and_logistics"]["replaces"]["axis"][
        "supply"
    ][5]
    assert axis_row["kind"] == "supply-unit"
    assert axis_row["notes"] == ["Dump 1."]
    axis_dump2 = next(
        item
        for item in groups
        if item["requirement_id"] == "setup.axis.supply.replaces.6.dump2-location"
    )
    assert axis_dump2["owner"] == "axis"
    assert (
        axis_dump2["source_pointer"]
        == "/abstractions/air_and_logistics/replaces/axis/supply/6"
    )
    assert axis_dump2["placement"] == axis_dump1["placement"]
    assert axis_dump2["location_options"] == ["C0102"]
    assert axis_dump2["count"] == 3
    assert axis_dump2["ammo_points"] == 40
    assert axis_dump2["fuel_points"] == 50
    assert (
        axis_dump2["source"]["rule_references"]
        == axis_dump1["source"]["rule_references"]
    )
    axis_dump2_row = source["abstractions"]["air_and_logistics"]["replaces"]["axis"][
        "supply"
    ][6]
    assert axis_dump2_row["kind"] == "supply-unit"
    assert axis_dump2_row["notes"] == ["Dump 2."]
    regions = json.loads(
        (setup_contract.ROOT / "vendor/cna/data/map/regions.json").read_text(
            encoding="utf-8"
        )
    )
    sheets = json.loads(
        (setup_contract.ROOT / "vendor/cna/data/map/sheets.json").read_text(
            encoding="utf-8"
        )
    )["sheets"]
    assert setup_contract.map_geom.country("C0101", regions) == "libya"
    assert map_cells["C0101"]["sheet"] == "C"
    assert map_cells["C0101"]["terrain"] == "desert"
    assert map_cells["C0101"].get("settlement") != "major-city"
    assert setup_contract.map_geom.country("C0102", regions) == "libya"
    assert map_cells["C0102"]["sheet"] == "C"
    assert map_cells["C0102"]["terrain"] == "desert"
    assert map_cells["C0102"].get("settlement") != "major-city"
    cw_cells = set()
    for deployment in source["sides"]["cw"]["deployments"]:
        if not deployment.get("units"):
            continue
        placement = deployment["placement"]
        if set(placement) == {"hexes"}:
            cw_cells.update(placement["hexes"])
        elif set(placement) == {"place"}:
            place_ids = placement["place"]
            for place_id in place_ids if isinstance(place_ids, list) else [place_ids]:
                place = all_places[place_id]
                cw_cells.update(place.get("hexes", [place.get("hex")]))
        elif "sheets" in placement:
            cw_cells.update(
                cell_id
                for cell_id, cell in map_cells.items()
                if cell["sheet"] in placement["sheets"]
            )
        else:
            raise AssertionError(f"unhandled source-backed CW placement {placement}")
    for block in ("replaces", "adds"):
        for supply_row in (
            source["abstractions"]["air_and_logistics"]
            .get(block, {})
            .get("cw", {})
            .get("supply", [])
        ):
            placement = supply_row.get("placement", {})
            if set(placement) == {"hexes"}:
                cw_cells.update(placement["hexes"])
            elif set(placement) == {"place"}:
                place_ids = placement["place"]
                for place_id in (
                    place_ids if isinstance(place_ids, list) else [place_ids]
                ):
                    place = all_places[place_id]
                    cw_cells.update(place.get("hexes", [place.get("hex")]))
            elif "sheets" in placement:
                cw_cells.update(
                    cell_id
                    for cell_id, cell in map_cells.items()
                    if cell["sheet"] in placement["sheets"]
                )
    assert (
        min(
            setup_contract.map_geom.distance("C0101", cell, sheets) for cell in cw_cells
        )
        > 4
    )
    assert (
        min(
            setup_contract.map_geom.distance("C0102", cell, sheets) for cell in cw_cells
        )
        > 4
    )
    for candidate in ("C0103", "C0104"):
        assert setup_contract.map_geom.country(candidate, regions) == "libya"
        assert map_cells[candidate]["sheet"] == "C"
        assert map_cells[candidate]["terrain"] == "desert"
        assert map_cells[candidate].get("settlement") is None
        assert (
            min(
                setup_contract.map_geom.distance(candidate, cell, sheets)
                for cell in cw_cells
            )
            > 4
        )
    assert "C0101" != axis_dump2["location_options"][0]
    fixed_source_locations = set()
    for block in ("replaces", "adds"):
        for side_rows in (
            source["abstractions"]["air_and_logistics"].get(block, {}).values()
        ):
            for supply_row in side_rows.get("supply", []):
                placement = supply_row.get("placement", {})
                if set(placement) == {"hexes"}:
                    fixed_source_locations.update(placement["hexes"])
                elif set(placement) == {"place"}:
                    place_ids = placement["place"]
                    for place_id in (
                        place_ids if isinstance(place_ids, list) else [place_ids]
                    ):
                        place = all_places[place_id]
                        fixed_source_locations.update(
                            place.get("hexes", [place.get("hex")])
                        )
    assert "C0101" not in fixed_source_locations
    assert "C0102" not in fixed_source_locations
    assert "C0103" not in fixed_source_locations
    assert "C0104" not in fixed_source_locations

    prior_commonwealth_dummy = (
        setup_contract._legacy_hotseat_v10_without_axis_dummy_groups(contract)
    )
    assert prior_commonwealth_dummy["opening_dummy_supply_groups"]["groups"] == [
        dummy_groups[0]
    ]
    prior_commonwealth_dummy_path = tmp_path / "prior-commonwealth-dummy-hotseat.json"
    prior_commonwealth_dummy_path.write_text(
        json.dumps(prior_commonwealth_dummy), encoding="utf-8"
    )
    assert (
        setup_contract.main(
            [
                "verify-hotseat",
                "--scenario",
                selection.scenario_id,
                "--mode",
                selection.mode,
                "--contract",
                str(prior_commonwealth_dummy_path),
            ]
        )
        == 0
    )
    assert "Verified schema v10" in capsys.readouterr().out
    prior_dump1 = setup_contract._legacy_hotseat_v10_without_axis_dump2_group(contract)
    assert len(prior_dump1["player_supply_groups"]["groups"]) == 4
    prior_dump1_path = tmp_path / "prior-axis-dump1-hotseat-contract.json"
    prior_dump1_path.write_text(json.dumps(prior_dump1), encoding="utf-8")
    assert (
        setup_contract.main(
            [
                "verify-hotseat",
                "--scenario",
                selection.scenario_id,
                "--mode",
                selection.mode,
                "--contract",
                str(prior_dump1_path),
            ]
        )
        == 0
    )

    prior_axis = setup_contract._legacy_hotseat_v10_without_axis_dump_groups(contract)
    assert len(prior_axis["player_supply_groups"]["groups"]) == 3
    prior_axis_path = tmp_path / "prior-axis-dump1-hotseat-contract.json"
    prior_axis_path.write_text(json.dumps(prior_axis), encoding="utf-8")
    assert (
        setup_contract.main(
            [
                "verify-hotseat",
                "--scenario",
                selection.scenario_id,
                "--mode",
                selection.mode,
                "--contract",
                str(prior_axis_path),
            ]
        )
        == 0
    )

    prior_current = (
        setup_contract._legacy_hotseat_v10_before_alexandria_supply_group_contract(
            contract
        )
    )
    assert prior_current["player_supply_groups"]["schema_version"] == 2
    assert len(prior_current["player_supply_groups"]["groups"]) == 2
    prior_path = tmp_path / "prior-cairo-hotseat-player-supply-contract.json"
    prior_path.write_text(json.dumps(prior_current), encoding="utf-8")
    assert (
        setup_contract.main(
            [
                "verify-hotseat",
                "--scenario",
                selection.scenario_id,
                "--mode",
                selection.mode,
                "--contract",
                str(prior_path),
            ]
        )
        == 0
    )

    legacy = setup_contract._legacy_hotseat_v10_player_supply_groups_contract(contract)
    assert legacy["player_supply_groups"]["schema_version"] == 1
    assert len(legacy["player_supply_groups"]["groups"]) == 1
    legacy_path = tmp_path / "legacy-hotseat-player-supply-contract.json"
    legacy_path.write_text(json.dumps(legacy), encoding="utf-8")
    assert (
        setup_contract.main(
            [
                "verify-hotseat",
                "--scenario",
                selection.scenario_id,
                "--mode",
                selection.mode,
                "--contract",
                str(legacy_path),
            ]
        )
        == 0
    )

    edited = copy.deepcopy(contract)
    edited["player_supply_groups"]["groups"][0]["location_options"].append("D3714")
    _reseal(edited)
    path = tmp_path / "test-hotseat-player-supply-tamper.json"
    path.write_text(json.dumps(edited), encoding="utf-8")
    assert (
        setup_contract.main(
            [
                "verify-hotseat",
                "--scenario",
                selection.scenario_id,
                "--mode",
                selection.mode,
                "--contract",
                str(path),
            ]
        )
        == 1
    )
    edited = copy.deepcopy(contract)
    edited["player_supply_groups"]["groups"][3]["location_options"] = ["C0102"]
    _reseal(edited)
    path = tmp_path / "test-hotseat-axis-dump1-location-tamper.json"
    path.write_text(json.dumps(edited), encoding="utf-8")
    assert (
        setup_contract.main(
            [
                "verify-hotseat",
                "--scenario",
                selection.scenario_id,
                "--mode",
                selection.mode,
                "--contract",
                str(path),
            ]
        )
        == 1
    )
    edited = copy.deepcopy(contract)
    edited["player_supply_groups"]["groups"][4]["location_options"] = ["C0101"]
    _reseal(edited)
    path = tmp_path / "test-hotseat-axis-dump2-location-tamper.json"
    path.write_text(json.dumps(edited), encoding="utf-8")
    assert (
        setup_contract.main(
            [
                "verify-hotseat",
                "--scenario",
                selection.scenario_id,
                "--mode",
                selection.mode,
                "--contract",
                str(path),
            ]
        )
        == 1
    )
    edited = copy.deepcopy(contract)
    edited["player_supply_groups"]["groups"][1]["distribution_options"].append(
        "E3613x4"
    )
    _reseal(edited)
    path = tmp_path / "test-hotseat-alexandria-distribution-tamper.json"
    path.write_text(json.dumps(edited), encoding="utf-8")
    assert (
        setup_contract.main(
            [
                "verify-hotseat",
                "--scenario",
                selection.scenario_id,
                "--mode",
                selection.mode,
                "--contract",
                str(path),
            ]
        )
        == 1
    )


def test_hotseat_initial_supply_v5_resolves_fixed_axis_cities_tripoli_box_and_c0716_hex(
    tmp_path: Path,
) -> None:
    selection = setup_contract.HotseatSelection(
        "scenario:grazianis-offensive", "land-only"
    )
    contract, bundle = setup_contract._produce_hotseat_from_project(selection)
    resolution = setup_contract._resolve_hotseat_initial_supplies(
        contract, bundle, setup_contract.ROOT
    )
    assert resolution["schema_version"] == 5
    assert resolution["complete"] is False

    scenario = json.loads(
        (
            setup_contract.ROOT / "vendor/cna/data/scenarios/grazianis-offensive.json"
        ).read_text(encoding="utf-8")
    )
    axis_rows = scenario["abstractions"]["air_and_logistics"]["replaces"]["axis"][
        "supply"
    ]
    places_document = json.loads(
        (setup_contract.ROOT / "vendor/cna/data/map/places.json").read_text(
            encoding="utf-8"
        )
    )
    places = {place["id"]: place for place in places_document["places"]}
    map_document = json.loads(
        (setup_contract.ROOT / "vendor/cna/data/map/hexes.json").read_text(
            encoding="utf-8"
        )
    )
    map_cells = {cell["id"]: cell for cell in map_document["hexes"]}
    fixed_place_ids = {"tobruk", "bardia", "benghazi"}
    expected_rows = [
        (index, row)
        for index, row in enumerate(axis_rows)
        if isinstance(row.get("placement"), dict)
        and set(row["placement"]) == {"place"}
        and row["placement"].get("place") in fixed_place_ids
    ]
    assert {
        row["placement"]["place"] for _index, row in expected_rows
    } == fixed_place_ids
    assert all(
        len([row for _i, row in expected_rows if row["placement"]["place"] == place_id])
        == 1
        for place_id in fixed_place_ids
    )

    axis_units = [unit for unit in resolution["units"] if unit["owner"] == "axis"]
    expected_ids: set[str] = set()
    expected_by_place: dict[str, tuple[int, dict[str, Any], str]] = {}
    for source_index, row in expected_rows:
        place_id = row["placement"]["place"]
        assert set(row) == {"placement", "kind", "count", "ammo", "fuel"}
        assert row["kind"] == "supply-unit"
        place = places[place_id]
        assert place["kind"] == "major-city"
        location = place["hex"]
        cell = map_cells[location]
        assert cell["id"] == location
        assert cell["sheet"] == location[0]
        assert cell["terrain"] == "major-city"
        assert cell["settlement"] == "major-city"
        assert row["count"] <= 5
        expected_by_place[place_id] = (source_index, row, location)
        for group_index in range(1, row["count"] + 1):
            expected_ids.add(
                f"starting-supply-axis-replaces-{source_index}-{group_index}"
            )

    fixed_hex_rows = [
        (index, row)
        for index, row in enumerate(axis_rows)
        if isinstance(row.get("placement"), dict)
        and row["placement"] == {"hexes": ["C0716"]}
    ]
    assert len(fixed_hex_rows) == 1
    fixed_hex_index, fixed_hex_row = fixed_hex_rows[0]
    assert fixed_hex_row == {
        "placement": {"hexes": ["C0716"]},
        "kind": "supply-unit",
        "count": 1,
        "ammo": 20,
        "fuel": 6,
    }
    el_qaqa = places["el-qaqa"]
    c0716 = map_cells["C0716"]
    assert el_qaqa["hex"] == "C0716"
    assert el_qaqa["kind"] == "oasis"
    assert c0716["sheet"] == "C"
    assert c0716["terrain"] == "clear"
    assert c0716["settlement"] == "oasis"
    assert fixed_hex_row["count"] <= 3
    expected_ids.add(f"starting-supply-axis-replaces-{fixed_hex_index}-1")

    fixed_hex_pointer = (
        f"/abstractions/air_and_logistics/replaces/axis/supply/{fixed_hex_index}"
    )
    fixed_hex_units = [
        unit for unit in axis_units if unit["source_pointer"] == fixed_hex_pointer
    ]
    assert len(fixed_hex_units) == 1
    fixed_hex_unit = fixed_hex_units[0]
    assert {key: value for key, value in fixed_hex_unit.items() if key != "source"} == {
        "inventory_id": f"starting-supply-axis-replaces-{fixed_hex_index}-1",
        "owner": "axis",
        "kind": "regular-supply-unit",
        "location_kind": "hex",
        "location_id": "C0716",
        "place_id": "el-qaqa",
        "place_kind": "oasis",
        "terrain": "clear",
        "ammo_points": 20,
        "fuel_points": 6,
        "supply_limit": 3,
        "source_pointer": fixed_hex_pointer,
    }
    source_file_pins = {entry["path"]: entry["sha256"] for entry in bundle["files"]}
    assert fixed_hex_unit["source"] == {
        "scenario_path": contract["source"]["path"],
        "scenario_sha256": contract["source"]["sha256"],
        "places_path": setup_contract.MAP_PLACES_PATH,
        "places_sha256": source_file_pins[setup_contract.MAP_PLACES_PATH],
        "map_path": setup_contract.MAP_HEXES_PATH,
        "map_sha256": source_file_pins[setup_contract.MAP_HEXES_PATH],
    }

    tripoli_rows = [
        (index, row)
        for index, row in enumerate(axis_rows)
        if isinstance(row.get("placement"), dict)
        and row["placement"] == {"box": "tripoli"}
    ]
    assert len(tripoli_rows) == 1
    tripoli_index, tripoli_row = tripoli_rows[0]
    assert tripoli_row == {
        "placement": {"box": "tripoli"},
        "kind": "supply-unit",
        "count": 8,
        "ammo": 5,
        "fuel": 60,
    }
    tripoli_pointer = (
        f"/abstractions/air_and_logistics/replaces/axis/supply/{tripoli_index}"
    )
    tripoli_units = [
        unit for unit in axis_units if unit["source_pointer"] == tripoli_pointer
    ]
    assert len(tripoli_units) == 8
    assert {unit["location_kind"] for unit in tripoli_units} == {"holding-box"}
    assert {unit["location_id"] for unit in tripoli_units} == {"tripoli"}
    assert {unit["place_id"] for unit in tripoli_units} == {"tripoli"}
    assert {unit["place_kind"] for unit in tripoli_units} == {"holding-box"}
    assert {unit["terrain"] for unit in tripoli_units} == {"off-map"}
    assert {unit["ammo_points"] for unit in tripoli_units} == {5}
    assert {unit["fuel_points"] for unit in tripoli_units} == {60}
    assert {unit["supply_limit"] for unit in tripoli_units} == {0}
    assert {unit["source_group_count"] for unit in tripoli_units} == {8}
    assert {unit["source_group_index"] for unit in tripoli_units} == set(range(1, 9))
    assert {unit["inventory_id"] for unit in tripoli_units} == {
        f"starting-supply-axis-replaces-{tripoli_index}-{group_index}"
        for group_index in range(1, 9)
    }
    assert len(axis_units) == len(expected_ids) + 8
    assert {unit["inventory_id"] for unit in axis_units} == expected_ids | {
        unit["inventory_id"] for unit in tripoli_units
    }
    for place_id, (source_index, row, location) in expected_by_place.items():
        pointer = f"/abstractions/air_and_logistics/replaces/axis/supply/{source_index}"
        supplies = [unit for unit in axis_units if unit["source_pointer"] == pointer]
        assert len(supplies) == row["count"]
        for group_index, supply in enumerate(supplies, start=1):
            assert supply["inventory_id"] == (
                f"starting-supply-axis-replaces-{source_index}-{group_index}"
            )
            assert supply["location_kind"] == "hex"
            assert supply["owner"] == "axis"
            assert supply["kind"] == "regular-supply-unit"
            assert supply["location_id"] == location
            assert supply["place_id"] == place_id
            assert supply["place_kind"] == "major-city"
            assert supply["terrain"] == map_cells[location]["terrain"]
            assert supply["ammo_points"] == row["ammo"]
            assert supply["fuel_points"] == row["fuel"]
            assert supply["supply_limit"] == 5
            assert supply["source_pointer"] == pointer
            assert "forced_setup_rule" not in supply
            if row["count"] > 1:
                assert supply["source_group_count"] == row["count"]
                assert supply["source_group_index"] == group_index

    legacy_v4 = setup_contract._legacy_hotseat_before_fixed_garrisons(contract)
    legacy_v4["fixed_groups"]["by_side"]["axis"] = [
        group
        for group in legacy_v4["fixed_groups"]["by_side"]["axis"]
        if group["source_pointer"] != "/sides/axis/deployments/24"
    ]
    legacy_v4.pop("opening_dummy_supply_groups")
    legacy_v4.pop("opening_rail_terminal")
    legacy_v4["initial_supply_state_schema_version"] = (
        setup_contract.LEGACY_HOTSEAT_V10_TRIPOLI_SUPPLY_STATE_SCHEMA_VERSION
    )
    _reseal(legacy_v4)
    assert setup_contract._legacy_hotseat_v10_tripoli_supply_contract(contract) == (
        legacy_v4
    )
    legacy_v4_resolution = setup_contract._resolve_hotseat_initial_supplies(
        legacy_v4, bundle, setup_contract.ROOT
    )
    assert legacy_v4_resolution["schema_version"] == 4
    assert len(legacy_v4_resolution["units"]) == 20
    assert any(
        unit["location_kind"] == "holding-box" and unit["location_id"] == "tripoli"
        for unit in legacy_v4_resolution["units"]
    )
    assert not any(
        unit["location_id"] == "C0716" for unit in legacy_v4_resolution["units"]
    ), "previous v4 contracts do not silently acquire the new C0716 stock"

    legacy_v10 = copy.deepcopy(contract)
    legacy_v10["initial_supply_state_schema_version"] = (
        setup_contract.LEGACY_HOTSEAT_V10_INITIAL_SUPPLY_STATE_SCHEMA_VERSION
    )
    _reseal(legacy_v10)
    legacy_resolution = setup_contract._resolve_hotseat_initial_supplies(
        legacy_v10, bundle, setup_contract.ROOT
    )
    assert legacy_resolution["schema_version"] == 2
    assert not any(unit["owner"] == "axis" for unit in legacy_resolution["units"])
    assert sum(unit["owner"] == "cw" for unit in legacy_resolution["units"]) == 6

    legacy_v3 = copy.deepcopy(contract)
    legacy_v3["initial_supply_state_schema_version"] = 3
    _reseal(legacy_v3)
    legacy_v3_resolution = setup_contract._resolve_hotseat_initial_supplies(
        legacy_v3, bundle, setup_contract.ROOT
    )
    assert legacy_v3_resolution["schema_version"] == 3
    assert not any(
        unit.get("location_kind") == "holding-box"
        for unit in legacy_v3_resolution["units"]
    ), "older v3 contracts do not silently acquire the new Tripoli group"
    assert not any(
        unit["location_id"] == "C0716" for unit in legacy_v3_resolution["units"]
    ), "older v3 contracts do not silently acquire the new C0716 stock"


def test_hotseat_player_supply_group_options_exclude_fixed_capacity_conflicts(
    tmp_path: Path,
) -> None:
    root = tmp_path / "project"
    data_root = root / "vendor/cna/data"
    scenario_path = "data/scenarios/grazianis-offensive.json"
    map_path = setup_contract.MAP_HEXES_PATH
    places_path = setup_contract.MAP_PLACES_PATH
    target_placement = {"sheets": ["D"], "west_of": "D3714", "together": True}
    scenario = {
        "abstractions": {
            "air_and_logistics": {
                "sources": ["CNA1979:60.92"],
                "replaces": {
                    "cw": {
                        "supply": [
                            {},
                            {},
                            {
                                "kind": "supply-unit",
                                "count": 3,
                                "ammo": 40,
                                "fuel": 30,
                                "notes": ["Dump I."],
                                "placement": target_placement,
                            },
                            {
                                "kind": "dummy-supply-unit",
                                "count": 3,
                                "placement": target_placement,
                            },
                            {
                                "kind": "supply-unit",
                                "count": 1,
                                "placement": {"hexes": ["D0010"]},
                            },
                        ]
                    }
                },
                "adds": {
                    "cw": {
                        "supply": [
                            {
                                "placement": {"hexes": ["E3613", "E3714"]},
                                "kind": "supply-unit",
                                "count": 3,
                                "ammo": 40,
                                "fuel": 60,
                                "notes": ["Alexandria."],
                            },
                            {
                                "placement": {"place": "cairo"},
                                "kind": "supply-unit",
                                "count": 3,
                                "ammo": 40,
                                "fuel": 60,
                                "notes": ["Cairo."],
                            },
                            {
                                "kind": "supply-unit",
                                "count": 1,
                                "placement": {"hexes": ["C0001"]},
                            },
                        ]
                    }
                },
            }
        }
    }
    map_document = {
        "hexes": [
            {
                "id": location,
                "sheet": "D",
                "terrain": "clear",
                "settlement": None,
            }
            for location in ("D0010", "D0011", "D0012")
        ]
        + [
            {
                "id": location,
                "sheet": "C",
                "terrain": "clear",
                "settlement": None,
            }
            for location in ("C0001",)
        ]
        + [
            {
                "id": location,
                "sheet": "E",
                "terrain": "major-city",
                "settlement": "major-city",
            }
            for location in (
                "E1730",
                "E1829",
                "E1830",
                "E1930",
                "E1931",
                "E3613",
                "E3714",
            )
        ]
    }
    places_document = {
        "places": [
            {
                "id": "cairo",
                "name": "Cairo",
                "kind": "major-city",
                "hex": "E1730",
                "hexes": ["E1730", "E1829", "E1830", "E1930", "E1931"],
            },
            {
                "id": "alexandria-west",
                "name": "Alexandria (west hex)",
                "kind": "major-city",
                "hex": "E3613",
            },
            {
                "id": "alexandria-east",
                "name": "Alexandria (east hex)",
                "kind": "major-city",
                "hex": "E3714",
            },
        ]
    }
    inputs = {
        scenario_path: json.dumps(scenario, sort_keys=True).encode(),
        map_path: json.dumps(map_document, sort_keys=True).encode(),
        places_path: json.dumps(places_document, sort_keys=True).encode(),
    }
    for path, data in inputs.items():
        destination = data_root / path.removeprefix("data/")
        destination.parent.mkdir(parents=True, exist_ok=True)
        destination.write_bytes(data)
    bundle = _manifest([_file_record(path, data) for path, data in inputs.items()])
    scenario_sha = content_bundle._sha256(inputs[scenario_path])
    group_projection = setup_contract._derive_player_supply_group_placements(
        setup_contract.HotseatSelection("scenario:grazianis-offensive", "land-only"),
        scenario,
        {"path": scenario_path, "sha256": scenario_sha},
        bundle,
        root=root,
    )
    options = group_projection["groups"][0]["location_options"]
    assert "D0010" not in options, "one fixed counter would make this a 4/3 hex"
    assert options == ["D0011", "D0012"]
    assert group_projection["groups"][0]["source_pointer"].endswith("/supply/2")


def test_hotseat_conditional_recipient_identity_projection_is_source_bound(
    tmp_path: Path,
) -> None:
    selection = setup_contract.HotseatSelection(
        "scenario:grazianis-offensive", "land-only"
    )
    contract, _bundle = setup_contract._produce_hotseat_from_project(selection)
    candidate = contract["conditional_opening_reserve_candidates"][0]
    recipients = candidate["recipient_identities"]
    assert candidate["schema_version"] == 2
    scenario = json.loads(
        (
            setup_contract.ROOT / "vendor/cna/data/scenarios/grazianis-offensive.json"
        ).read_text(encoding="utf-8")
    )
    reserve_source = next(
        line for line in scenario["sides"]["axis"]["special"] if "60.31" in line
    )
    reserve_match = setup_contract.MAP_RESERVE_RULE.fullmatch(reserve_source)
    assert reserve_match is not None
    expected_place_id = re.sub(
        r"[^a-z0-9]+", "-", reserve_match.group("place").lower()
    ).strip("-")
    expected_hex = setup_contract._verified_single_cell_named_places(
        _bundle, setup_contract.ROOT
    )[expected_place_id][1]
    assert candidate["location"]["kind"] == "named-place"
    assert candidate["location"]["place_id"] == expected_place_id
    assert candidate["location"]["hex_id"] == expected_hex
    assert len(recipients) >= 2
    assert len({item["unit_id"] for item in recipients}) == len(recipients)
    assert all(
        item["side"] == "axis"
        and item["owner"] == "it"
        and item["identity_status"] == "verified-opening-recipient-identity-only"
        and item["opening_status"] == "deployed"
        and item["assigned_parent"] is None
        and item["current_strength_status"] == "not-derived"
        and "current_toe_points" not in item
        and "maximum_toe_points" not in item
        for item in recipients
    )
    for recipient in recipients:
        pointer = recipient["source_pointer"].split("/")
        deployment_index = int(pointer[4])
        deployment = scenario["sides"]["axis"]["deployments"][deployment_index]
        assert deployment["units"] == [{"unit": recipient["unit_id"]}]
        if "hexes" in deployment["placement"]:
            assert deployment["placement"] == {"hexes": [recipient["location_id"]]}
        else:
            place_id = re.sub(
                r"[^a-z0-9]+", "-", deployment["placement"]["place"].lower()
            ).strip("-")
            assert (
                setup_contract._verified_single_cell_named_places(
                    _bundle, setup_contract.ROOT
                )[place_id][1]
                == recipient["location_id"]
            )
        assert recipient["oa_formation_id"]
    assert candidate["source"]["rule_path"] == "rules/scenarios/10-the-italians.md"
    assert candidate["source"]["oa_path"] == "data/oa/it.json"
    assert all(
        re.fullmatch(r"[0-9a-f]{64}", candidate["source"][field])
        for field in ("rule_sha256", "oa_sha256")
    )

    legacy_v1 = setup_contract._legacy_hotseat_v7_reserve_candidate_contract(contract)
    assert legacy_v1 is not None
    assert legacy_v1["conditional_opening_reserve_candidates"][0]["schema_version"] == 1
    assert (
        "recipient_identities"
        not in legacy_v1["conditional_opening_reserve_candidates"][0]
    )
    legacy_path = tmp_path / "legacy-v7-reserve.json"
    legacy_path.write_text(json.dumps(legacy_v1), encoding="utf-8")
    assert (
        setup_contract.main(
            [
                "verify-hotseat",
                "--scenario",
                selection.scenario_id,
                "--mode",
                selection.mode,
                "--contract",
                str(legacy_path),
            ]
        )
        == 0
    )

    tampered = copy.deepcopy(contract)
    tampered["conditional_opening_reserve_candidates"][0]["recipient_identities"][1][
        "unit_id"
    ] = tampered["conditional_opening_reserve_candidates"][0]["recipient_identities"][
        0
    ]["unit_id"]
    _reseal(tampered)
    tampered_path = tmp_path / "tampered-hotseat-recipient.json"
    tampered_path.write_text(json.dumps(tampered), encoding="utf-8")
    assert (
        setup_contract.main(
            [
                "verify-hotseat",
                "--scenario",
                selection.scenario_id,
                "--mode",
                selection.mode,
                "--contract",
                str(tampered_path),
            ]
        )
        == 1
    )


def test_hotseat_map_lookup_is_bound_to_ledger_and_resolves_authored_cell(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = tmp_path / "project"
    map_path = root / "vendor/cna/data/map/hexes.json"
    map_path.parent.mkdir(parents=True)
    document = {
        "sources": ["synthetic-map-source"],
        "hexes": [
            {
                "id": "A0001",
                "sheet": "A",
                "terrain": "clear",
                "settlement": None,
                "coastal": False,
            }
        ],
    }
    map_bytes = json.dumps(document, sort_keys=True).encode()
    map_path.write_bytes(map_bytes)
    monkeypatch.setattr(setup_contract.map_build, "check", lambda _data_dir: [])
    contract = {
        "side_inputs": {
            "axis": {
                "requirements": [{"location": {"kind": "fixed-hex", "id": "A0001"}}]
            },
            "cw": {"requirements": []},
        }
    }
    bundle = {"files": [_file_record("data/map/hexes.json", map_bytes)]}

    cells, ledger_record = setup_contract._resolve_hotseat_map_cells(
        contract, bundle, root
    )
    assert cells == [{"id": "A0001", "terrain": "clear", "settlement": None}]
    assert ledger_record["sha256"] == content_bundle._sha256(map_bytes)

    absent_contract = copy.deepcopy(contract)
    absent_contract["side_inputs"]["axis"]["requirements"][0]["location"]["id"] = (
        "E9999"
    )
    with pytest.raises(
        setup_contract.SetupContractError, match="absent from the verified map"
    ):
        setup_contract._resolve_hotseat_map_cells(absent_contract, bundle, root)

    wrong_bundle = {"files": [_file_record("data/map/hexes.json", b"different map")]}
    with pytest.raises(
        setup_contract.SetupContractError,
        match="differs from the verified bundle ledger",
    ):
        setup_contract._resolve_hotseat_map_cells(contract, wrong_bundle, root)

    duplicate_document = copy.deepcopy(document)
    duplicate_document["hexes"].append(copy.deepcopy(duplicate_document["hexes"][0]))
    duplicate_bytes = json.dumps(duplicate_document, sort_keys=True).encode()
    map_path.write_bytes(duplicate_bytes)
    duplicate_bundle = {"files": [_file_record("data/map/hexes.json", duplicate_bytes)]}
    with pytest.raises(
        setup_contract.SetupContractError, match="invalid or duplicate cell"
    ):
        setup_contract._resolve_hotseat_map_cells(contract, duplicate_bundle, root)


def test_hotseat_verifier_can_return_ephemeral_map_resolution(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    fixture = _fixture(
        cw_deployments=[
            {
                "placement": {"hexes": ["D0004"]},
                "units": [{"unit": "unit:cw:fixture-cw-one"}],
            },
            {
                "placement": {"hexes": ["D0005"]},
                "units": [{"unit": "unit:cw:fixture-cw-two"}],
            },
        ]
    )
    project_root = tmp_path / "project"
    monkeypatch.setattr(setup_contract, "ROOT", project_root)
    expected = _derive_hotseat(fixture, project_root)
    scenario_path = project_root / "vendor" / "cna" / expected["source"]["path"]
    scenario_path.parent.mkdir(parents=True)
    scenario_path.write_bytes(fixture[3])
    bundle = {
        "bundle_id": expected["content_bundle"]["bundle_id"],
        "source_pin": expected["content_bundle"]["source_pin"],
        "files": fixture[4]["files"],
    }
    fixed_hexes = {
        requirement["location"]["id"]
        for side in ["axis", "cw"]
        for requirement in expected["side_inputs"][side]["requirements"]
    }
    fixed_hexes.update(
        group["location"]["id"]
        for side in ["axis", "cw"]
        for group in expected["fixed_groups"]["by_side"][side]
    )
    cells = [
        {
            "id": hex_id,
            "sheet": hex_id[0],
            "terrain": "clear",
            "settlement": None,
            "coastal": False,
        }
        for hex_id in sorted(fixed_hexes)
    ]
    map_record = {"sha256": "a" * 64}
    monkeypatch.setattr(
        setup_contract,
        "_produce_hotseat_from_project",
        lambda _selection, **_kwargs: (expected, bundle),
    )
    monkeypatch.setattr(
        setup_contract,
        "_resolve_hotseat_map_cells",
        lambda _contract, _bundle, _root: (cells, map_record),
    )
    monkeypatch.setattr(
        setup_contract,
        "_resolve_hotseat_initial_units",
        lambda _contract, _bundle, _root: {
            "schema_version": 1,
            "scenario_id": expected["selection"]["scenario_id"],
            "mode": expected["selection"]["mode"],
            "contract_sha256": expected["contract_sha256"],
            "bundle_id": bundle["bundle_id"],
            "units": [],
        },
    )
    monkeypatch.setattr(
        setup_contract,
        "_resolve_hotseat_initial_supplies",
        lambda _contract, _bundle, _root: {
            "schema_version": 3,
            "scenario_id": expected["selection"]["scenario_id"],
            "mode": expected["selection"]["mode"],
            "contract_sha256": expected["contract_sha256"],
            "bundle_id": bundle["bundle_id"],
            "complete": False,
            "units": [],
        },
    )
    monkeypatch.setattr(
        setup_contract,
        "_resolve_hotseat_scheduled_opening_arrivals",
        lambda contract, source_bundle, _root: {
            "schema_version": 1,
            "scenario_id": contract["selection"]["scenario_id"],
            "mode": contract["selection"]["mode"],
            "contract_sha256": contract["contract_sha256"],
            "bundle_id": source_bundle["bundle_id"],
            "source_pin": source_bundle["source_pin"],
            "supported": True,
            "scenario_start": {"game_turn": 1, "opstage": 1},
            "events": [],
        },
    )
    contract_path = tmp_path / "hotseat.json"
    contract_path.write_text(json.dumps(expected), encoding="utf-8")
    result = setup_contract.main(
        [
            "verify-hotseat",
            "--scenario",
            "scenario:fixture-a",
            "--mode",
            "land-only",
            "--contract",
            str(contract_path),
            "--json",
            "--resolve-map-cells",
        ]
    )
    assert result == 0
    output = json.loads(capsys.readouterr().out)
    assert output["contract"] == expected
    assert output["map"]["bundle_id"] == bundle["bundle_id"]
    assert output["map"]["cells"] == cells
    assert output["initial_units"]["schema_version"] == 1
    assert output["initial_units"]["units"] == []
    assert output["initial_supplies"]["schema_version"] == 3
    assert output["initial_supplies"]["complete"] is False
    assert output["initial_supplies"]["units"] == []
    assert output["scheduled_opening_arrivals"]["supported"] is True
    assert output["scheduled_opening_arrivals"]["events"] == []
    assert output["opening_initiative"] == {
        "schema_version": 1,
        "scenario_id": "scenario:fixture-a",
        "mode": "land-only",
        "contract_sha256": expected["contract_sha256"],
        "bundle_id": bundle["bundle_id"],
        "supported": False,
        "holder_side": None,
        "opening_stage": None,
        "fixed_through": None,
        "source": None,
    }


def test_initial_unit_projection_uses_explicit_understrength_and_never_maximum() -> (
    None
):
    payload = {
        "id": "unit:it:fixture-u-mark",
        "id_code": "synthetic-code",
        "name": "Synthetic source fixture",
        "arrives": "deployed",
        "toe_mark": "U@73",
        "parent": None,
        "toe": [],
        "fills": ["infantry-battalion"],
        "infantry_type": "heavy-weapons",
    }
    record = setup_contract.oa_manifest.OARecord(
        unit_id=payload["id"],
        name=payload["name"],
        nation="it",
        formation_id="formation:it:fixture",
        formation_name="Synthetic source fixture",
        source_file="data/oa/it.json",
        source_references=(),
        payload=payload,
        characteristics_ref="unit-characteristics:it:synthetic-code",
        weapon_refs=(),
        special_kind=None,
    )
    requirement = {
        "unit_id": payload["id"],
        "side": "axis",
        "location": {"kind": "fixed-hex", "id": "E9999"},
        "source_pointer": "/sides/axis/deployments/0",
    }
    characteristic = {
        "unit_type": "Synthetic type",
        "equivalent": "battalion",
        "max_toe": 88,
    }
    projection = setup_contract._derive_initial_unit_projection(
        requirement,
        record,
        characteristic,
        child_count=0,
        source_digest="a" * 64,
        characteristics_digest="b" * 64,
    )
    assert projection is not None
    assert projection["strength"] == {
        "basis": "oa-understrength-mark",
        "current_toe_points": 73,
    }
    assert projection["characteristics"]["maximum_toe_points"] == 88
    assert projection["weapon_system_points_status"] == "not-derived"
    assert projection["weapon_system_points"] == []

    unsupported = setup_contract.oa_manifest.OARecord(
        **{
            **record.__dict__,
            "payload": {**payload, "parent": "unit:it:fixture-parent"},
        }
    )
    assert (
        setup_contract._derive_initial_unit_projection(
            requirement,
            unsupported,
            characteristic,
            child_count=0,
            source_digest="a" * 64,
            characteristics_digest="b" * 64,
        )
        is None
    )

    with pytest.raises(setup_contract.SetupContractError, match="conflict"):
        setup_contract._derive_initial_unit_projection(
            requirement,
            record,
            {**characteristic, "max_toe": 1},
            child_count=0,
            source_digest="a" * 64,
            characteristics_digest="b" * 64,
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


def test_tripoli_group_is_exact_source_bound_roster(tmp_path: Path) -> None:
    selection = setup_contract.HotseatSelection(
        "scenario:grazianis-offensive", "land-only"
    )
    contract, _ = setup_contract._produce_hotseat_from_project(selection)
    group = next(
        g
        for g in contract["fixed_groups"]["by_side"]["axis"]
        if g["source_pointer"] == "/sides/axis/deployments/24"
    )
    assert group["location"] == {"kind": "holding-box", "id": "tripoli"}
    assert len(set(group["unit_ids"])) == 22
    assert (
        len([m for m in group["oa_members"] if m["assigned_parent"] is not None]) == 15
    )
    assert group["unit_ids"] == [m["unit_id"] for m in group["oa_members"]]
    assert "tripoli" not in setup_contract._hotseat_fixed_hex_ids(contract)
    prior = setup_contract._legacy_hotseat_before_tripoli_group(contract)
    assert len(prior["fixed_groups"]["by_side"]["axis"]) == 5
    assert (
        prior["side_inputs"]
        == setup_contract._legacy_hotseat_before_fixed_garrisons(contract)[
            "side_inputs"
        ]
    )
    assert not contract["coverage"]["start_eligible"]
    path = tmp_path / "prior-tripolitania-contract.json"
    path.write_text(json.dumps(prior), encoding="utf-8")
    args = [
        "verify-hotseat",
        "--scenario",
        selection.scenario_id,
        "--mode",
        selection.mode,
        "--contract",
        str(path),
        "--resolve-map-cells",
        "--json",
    ]
    assert setup_contract.main(args) == 0
    altered = copy.deepcopy(contract)
    altered_group = next(
        g
        for g in altered["fixed_groups"]["by_side"]["axis"]
        if g["source_pointer"] == "/sides/axis/deployments/24"
    )
    altered_group["oa_members"][1]["assigned_parent"] = None
    altered.pop("contract_sha256")
    altered["contract_sha256"] = content_bundle._sha256(
        content_bundle._canonical_json(altered)
    )
    path.write_text(json.dumps(altered), encoding="utf-8")
    assert setup_contract.main(args) == 1


def test_fixed_garrisons_complete_roster(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    selection = setup_contract.HotseatSelection(
        "scenario:grazianis-offensive", "land-only"
    )
    contract, _ = setup_contract._produce_hotseat_from_project(selection)
    groups = {
        g["source_pointer"]: g for g in contract["fixed_groups"]["by_side"]["axis"]
    }
    for index, cell, count in [(11, "A4827", 4), (13, "B5925", 4), (15, "C1014", 6)]:
        group = groups[f"/sides/axis/deployments/{index}"]
        assert group["location"] == {"kind": "fixed-hex", "id": cell}
        assert len(set(group["unit_ids"])) == count
    fort = next(
        r
        for r in contract["side_inputs"]["axis"]["requirements"]
        if r["source_pointer"] == "/sides/axis/deployments/17"
    )
    assert fort["unit_id"] == "unit:it:fort-maddalenna-garrison-bn"
    assert fort["location"] == {"kind": "fixed-hex", "id": "C3019"}
    eg = next(
        r
        for r in contract["side_inputs"]["axis"]["requirements"]
        if r["source_pointer"] == "/sides/axis/deployments/18"
    )
    assert eg["unit_id"] == "unit:it:egug-garrison-bn"
    assert eg["location"] == {"kind": "fixed-hex", "id": "C1715"}
    assert contract["opening_harbor"]["port_efficiency_level"] == 2
    assert contract["opening_harbor"]["blockship"] == {
        "id": "unit:it:the-san-giorgio",
        "present": True,
    }
    previous = setup_contract._legacy_hotseat_before_el_grein(contract)
    assert "opening_harbor" not in previous
    produced = _produce_hotseat_contract_from_commit(
        tmp_path, PRE_EL_GREIN_PRODUCER_COMMIT
    )
    assert previous == produced, (
        "the compatibility projection must equal the actual pre-el-Grein producer "
        f"(producer sha={produced['contract_sha256']}, "
        f"projection sha={previous['contract_sha256']})"
    )
    contract_path = tmp_path / "actual-pre-el-grein.json"
    contract_path.write_text(json.dumps(produced), encoding="utf-8")
    assert (
        setup_contract.main(
            [
                "verify-hotseat",
                "--scenario",
                selection.scenario_id,
                "--mode",
                selection.mode,
                "--contract",
                str(contract_path),
                "--resolve-map-cells",
                "--json",
            ]
        )
        == 0
    )
    assert json.loads(capsys.readouterr().out)["contract"] == produced

    assert not contract["coverage"]["start_eligible"]
    prior = setup_contract._legacy_hotseat_before_fixed_garrisons(contract)
    assert all(
        g["source_pointer"]
        not in {
            "/sides/axis/deployments/11",
            "/sides/axis/deployments/13",
            "/sides/axis/deployments/15",
        }
        for g in prior["fixed_groups"]["by_side"]["axis"]
    )


def test_retained_hq_rosters_and_legacy():
    selection = setup_contract.HotseatSelection(
        "scenario:grazianis-offensive", "land-only"
    )
    contract, _ = setup_contract._produce_hotseat_from_project(selection)
    for side, row, count, cell in (
        ("axis", 4, 2, "C3919"),
        ("axis", 9, 15, "C4321"),
        ("axis", 10, 23, "C4807"),
        ("axis", 20, 3, "A4130"),
        ("cw", 8, 7, "D3612"),
        ("cw", 9, 11, "D3615"),
    ):
        group = next(
            g
            for g in contract["fixed_groups"]["by_side"][side]
            if g["source_pointer"] == f"/sides/{side}/deployments/{row}"
        )
        assert group["location"] == {"kind": "fixed-hex", "id": cell}
        assert group["ignored_fields"] == (
            [] if side == "axis" and row == 20 else ["trucks"]
        )
        assert len(set(group["unit_ids"])) == count
        assert [m["unit_id"] for m in group["oa_members"]] == group["unit_ids"]
    prior_named = setup_contract._legacy_hotseat_before_named_hq(contract)
    assert sum(len(g) for g in prior_named["fixed_groups"]["by_side"].values()) == 16
    prior = setup_contract._legacy_hotseat_before_retained_hq(contract)
    assert (
        len(prior["fixed_groups"]["by_side"]["axis"])
        + len(prior["fixed_groups"]["by_side"]["cw"])
        == 13
    )
    assert not contract["coverage"]["start_eligible"]


def test_axis_free_placement_pool_and_actual_predecessor(tmp_path):
    selection = setup_contract.HotseatSelection(
        "scenario:grazianis-offensive", "land-only"
    )
    current, _ = setup_contract._produce_hotseat_from_project(selection)
    pool = current["axis_free_placements"]
    assert len(pool["requirements"]) == 17
    assert len({r["unit_id"] for r in pool["requirements"]}) == 17
    assert len(pool["cell_limits"]) == 2751
    assert pool["cell_limits"]["A0721"] == 3
    assert pool["cell_limits"]["A0101"] == 6
    assert all(c[0] in "AB" and cap in {3, 6} for c, cap in pool["cell_limits"].items())
    for blocked in ["A4827", "A4829", "A4130", "B4921", "B5504", "B5925", "C0716"]:
        assert blocked not in pool["cell_limits"]
    prior = _produce_hotseat_contract_from_commit(
        tmp_path, "9213e59da90c4d371cfe3b534c27e0085381143e"
    )
    assert setup_contract._legacy_hotseat_before_free(current) == prior
    path = tmp_path / "pre-free.json"
    path.write_text(json.dumps(prior), encoding="utf-8")
    assert (
        setup_contract.main(
            [
                "verify-hotseat",
                "--scenario",
                selection.scenario_id,
                "--mode",
                selection.mode,
                "--contract",
                str(path),
                "--resolve-map-cells",
            ]
        )
        == 0
    )


def test_cw_free_placement_pool_and_actual_predecessor(tmp_path):
    selection = setup_contract.HotseatSelection(
        "scenario:grazianis-offensive", "land-only"
    )
    current, _ = setup_contract._produce_hotseat_from_project(selection)
    pool = current["cw_free_placements"]
    assert len(pool["requirements"]) == 6
    assert len(pool["cell_limits"]) == 2339
    assert pool["cell_limits"]["D1713"] == 3
    assert all(c[0] in "DE" and cap in {3, 6} for c, cap in pool["cell_limits"].items())
    for blocked in [
        "D3714",
        "D3612",
        "D3615",
        "E1829",
        "E1730",
        "E1830",
        "E1930",
        "E1931",
        "E1430",
        "E3613",
        "E3714",
    ]:
        assert blocked not in pool["cell_limits"]
    prior = _produce_hotseat_contract_from_commit(
        tmp_path, "1036a05902ec83f70cd271af1e22d141c72d9989"
    )
    assert setup_contract._legacy_hotseat_before_cw_free(current) == prior
    path = tmp_path / "pre-cw-free.json"
    path.write_text(json.dumps(prior), encoding="utf-8")
    assert (
        setup_contract.main(
            [
                "verify-hotseat",
                "--scenario",
                selection.scenario_id,
                "--mode",
                selection.mode,
                "--contract",
                str(path),
                "--resolve-map-cells",
            ]
        )
        == 0
    )


def test_saharan_opening_whole_group_and_actual_predecessor(tmp_path):
    selection = setup_contract.HotseatSelection(
        "scenario:grazianis-offensive", "land-only"
    )
    current, _ = setup_contract._produce_hotseat_from_project(selection)
    group = current["saharan_opening_placement"]
    assert len(group["members"]) == 7
    assert len(group["locations"]) == 32
    assert group["conservative_sp_ceiling"] == 5
    assert all(
        m["nominal_parent"] == group["members"][0]["unit_id"]
        for m in group["members"][1:]
    )
    assert group["members"][0]["nominal_parent"] is None
    assert not set(group["locations"]) & {
        "C0716",
        "C0817",
        "C0918",
        "C1014",
        "C0719",
        "C0101",
    }
    prior = _produce_hotseat_contract_from_commit(
        tmp_path, "1405b7551aea60097a15619c02a9492779a88250"
    )
    assert setup_contract._legacy_hotseat_before_saharan(current) == prior
    path = tmp_path / "pre-saharan.json"
    path.write_text(json.dumps(prior), encoding="utf-8")
    assert (
        setup_contract.main(
            [
                "verify-hotseat",
                "--scenario",
                selection.scenario_id,
                "--mode",
                selection.mode,
                "--contract",
                str(path),
                "--resolve-map-cells",
            ]
        )
        == 0
    )


def test_cairo_whole_rosters_and_actual_predecessor(tmp_path):
    selection = setup_contract.HotseatSelection(
        "scenario:grazianis-offensive", "land-only"
    )
    current, _ = setup_contract._produce_hotseat_from_project(selection)
    pool = current["cairo_opening_placements"]
    a, b = pool["groups"]
    assert len(a["members"]) == 10 and len(b["members"]) == 4
    assert a["source_status"] == "in-training" and b["source_status"] is None
    assert a["conservative_sp_ceiling"] == 7 and b["conservative_sp_ceiling"] == 4
    assert set(a["locations"]) == {"E1430", "E1730", "E1830", "E1930", "E1931"}
    assert set(b["locations"]) == set(a["locations"]) - {"E1430"}
    assert pool["cell_limits"] == dict.fromkeys(a["locations"], 8)
    prior = _produce_hotseat_contract_from_commit(
        tmp_path, "e63967cc1cd6b3d3a85c9cef3284ba147421cc85"
    )
    assert setup_contract._legacy_hotseat_before_cairo(current) == prior
    path = tmp_path / "pre-cairo.json"
    path.write_text(json.dumps(prior), encoding="utf-8")
    assert (
        setup_contract.main(
            [
                "verify-hotseat",
                "--scenario",
                selection.scenario_id,
                "--mode",
                selection.mode,
                "--contract",
                str(path),
                "--resolve-map-cells",
            ]
        )
        == 0
    )


def test_alexandria_whole_roster_loose_marker_and_actual_predecessor(tmp_path):
    selection = setup_contract.HotseatSelection(
        "scenario:grazianis-offensive", "land-only"
    )
    current, _ = setup_contract._produce_hotseat_from_project(selection)
    pool = current["alexandria_opening_placements"]
    a, b = pool["group"], pool["marker"]
    assert len(a["members"]) == 8
    assert a["conservative_sp_ceiling"] == 6 and b["conservative_sp_ceiling"] == 0
    assert set(a["locations"]) == set(b["locations"]) == {"E3613", "E3714"}
    assert b["contents"] == [
        {"weapon_id": "weapon:cw:a9-cruiser", "toe_points": 2},
        {"weapon_id": "weapon:cw:a10-cruiser", "toe_points": 1},
    ]
    assert pool["cell_limits"] == dict.fromkeys(a["locations"], 8)
    prior = _produce_hotseat_contract_from_commit(
        tmp_path, "463709e239930aafc25deac6c102a921d8140049"
    )
    assert setup_contract._legacy_hotseat_before_alexandria(current) == prior
    path = tmp_path / "pre-alexandria.json"
    path.write_text(json.dumps(prior), encoding="utf-8")
    assert (
        setup_contract.main(
            [
                "verify-hotseat",
                "--scenario",
                selection.scenario_id,
                "--mode",
                selection.mode,
                "--contract",
                str(path),
                "--resolve-map-cells",
            ]
        )
        == 0
    )


def test_supplemental_fixed_rosters_and_actual_predecessor(tmp_path):
    selection = setup_contract.HotseatSelection(
        "scenario:grazianis-offensive", "land-only"
    )
    current, _ = setup_contract._produce_hotseat_from_project(selection)
    pool = current["supplemental_fixed_rosters"]["by_side"]
    assert [len(g["members"]) for g in pool["axis"]] == [
        12,
        13,
        10,
        9,
        12,
        13,
        12,
        11,
        2,
    ]
    assert len(pool["cw"][0]["members"]) == 3
    members = [
        m["unit_id"] for side in pool.values() for g in side for m in g["members"]
    ]
    assert len(set(members)) == len(members) == 97
    assert "unit:cw:16th-bde-anti-tank-coy" not in members
    prior = _produce_hotseat_contract_from_commit(
        tmp_path, "bb84ba3ff930e6b44370f7d2ca0f6fc29142e9c0"
    )
    assert setup_contract._legacy_hotseat_before_supplemental_rosters(current) == prior
    path = tmp_path / "pre-rosters.json"
    path.write_text(json.dumps(prior), encoding="utf-8")
    assert (
        setup_contract.main(
            [
                "verify-hotseat",
                "--scenario",
                selection.scenario_id,
                "--mode",
                selection.mode,
                "--contract",
                str(path),
                "--resolve-map-cells",
            ]
        )
        == 0
    )


def test_opening_toe_and_actual_predecessor(tmp_path):
    selection = setup_contract.HotseatSelection(
        "scenario:grazianis-offensive", "land-only"
    )
    current, _ = setup_contract._produce_hotseat_from_project(selection)
    pool = current["opening_toe"]["by_side"]
    for side, count, verified, total in [("axis", 217, 148, 715), ("cw", 68, 48, 280)]:
        rows = pool[side]
        assert len(rows) == count
        assert sum(r["current_toe_points"] is not None for r in rows) == verified
        assert sum(r["current_toe_points"] or 0 for r in rows) == total
        assert all(
            (r["current_toe_points"] is None) == (r["basis"] == "unresolved")
            for r in rows
        )
    by_id = {r["unit_id"]: r for rows in pool.values() for r in rows}
    assert by_id["unit:it:129th-infantry-bn"]["current_toe_points"] == 5
    assert by_id["unit:cw:27-nz"]["current_toe_points"] == 2
    assert by_id["unit:cw:8-med"]["current_toe_points"] == 4
    assert (
        by_id["unit:it:saharan-artillery-battery"]["unresolved_reason"]
        == "weapon-total-exceeds-maximum"
    )
    assert (
        by_id["unit:cw:1-fr-mtr-marine"]["unresolved_reason"]
        == "oa-arrival-not-deployed"
    )
    prior = _produce_hotseat_contract_from_commit(
        tmp_path, "e15a3d99f64d0016f693a25e6576952dc1552bfe"
    )
    assert setup_contract._legacy_hotseat_before_opening_toe(current) == prior
    path = tmp_path / "pre-toe.json"
    path.write_text(json.dumps(prior), encoding="utf-8")
    assert (
        setup_contract.main(
            [
                "verify-hotseat",
                "--scenario",
                selection.scenario_id,
                "--mode",
                selection.mode,
                "--contract",
                str(path),
                "--resolve-map-cells",
            ]
        )
        == 0
    )


def test_toe_refinements_and_actual_predecessor(tmp_path):
    selection = setup_contract.HotseatSelection(
        "scenario:grazianis-offensive", "land-only"
    )
    current, _ = setup_contract._produce_hotseat_from_project(selection)
    pool = current["opening_toe_refinements"]["by_side"]
    for side, count, total in [("axis", 43, 211), ("cw", 10, 42)]:
        assert len(pool[side]) == count
        assert sum(r["current_toe_points"] for r in pool[side]) == total
    by_id = {r["unit_id"]: r for rows in pool.values() for r in rows}
    assert by_id["unit:it:201st-artillery-regt"]["component_limits"] == [
        {"role": "artillery-toe", "current": 9, "maximum": 9},
        {"role": "aa-toe", "current": 2, "maximum": 3},
    ]
    assert by_id["unit:it:2nd-tobruk-cd-arty-group"]["component_limits"] == [
        {"role": "artillery-toe", "current": 6, "maximum": None},
        {"role": "aa-toe", "current": 6, "maximum": 8},
    ]
    for uid in [
        "unit:it:2nd-tobruk-cd-arty-group",
        "unit:it:4th-tobruk-cd-arty-group",
        "unit:it:5th-tobruk-cd-arty-group",
    ]:
        record = by_id[uid]
        assert record["basis"] == "italian-coastal-artillery-aa"
        assert record["component_limits"][0] == {
            "role": "artillery-toe",
            "current": 6,
            "maximum": None,
        }
    assert by_id["unit:it:saharan-artillery-battery"]["current_toe_points"] == 5
    assert (
        by_id["unit:it:libyan-tank-command-hq"]["scope"] == "headquarters-own-component"
    )
    assert by_id["unit:cw:1-rtr"]["component_limits"] == [
        {"role": "tank-toe", "current": 7, "maximum": 10}
    ]
    assert by_id["unit:cw:1-fr-mtr-marine"]["current_toe_points"] == 1
    assert "unit:it:1st-libyan-infantry-hq" not in by_id
    prior = _produce_hotseat_contract_from_commit(
        tmp_path, "f8530fed0ba5575ec78ff17df61011397c98d982"
    )
    assert setup_contract._legacy_hotseat_before_toe_refinements(current) == prior
    path = tmp_path / "pre-refinements.json"
    path.write_text(json.dumps(prior), encoding="utf-8")
    assert (
        setup_contract.main(
            [
                "verify-hotseat",
                "--scenario",
                selection.scenario_id,
                "--mode",
                selection.mode,
                "--contract",
                str(path),
                "--resolve-map-cells",
            ]
        )
        == 0
    )


def test_opening_motorisation_actual_predecessor(tmp_path):
    selection = setup_contract.HotseatSelection(
        "scenario:grazianis-offensive", "land-only"
    )
    current, _ = setup_contract._produce_hotseat_from_project(selection)
    rows = current["opening_motorisation"]["by_side"]["cw"]
    assert [
        (
            r["pool_points"],
            r["attached_points"],
            r["transport_points"],
            r["pending_points"],
        )
        for r in rows
    ] == [(2, 2, 1, 0), (20, 6, 6, 14), (5, 5, 0, 0), (10, 10, 6, 0), (3, 3, 0, 0)]
    prior = _produce_hotseat_contract_from_commit(
        tmp_path, "09db4004314858494ecbbd226037f7eb9690765d"
    )
    assert setup_contract._legacy_hotseat_before_motorisation(current) == prior


def test_motorisation_distributions_actual_predecessor(tmp_path):
    selection = setup_contract.HotseatSelection(
        "scenario:grazianis-offensive", "land-only"
    )
    current, _ = setup_contract._produce_hotseat_from_project(selection)
    rows = current["opening_motorisation_distributions"]["by_side"]
    assert [r["distribution_points"] for r in rows["axis"]] == [35, 50, 45, 35, 35, 35]
    assert rows["cw"][0]["distribution_points"] == 14
    assert [r["minimum_points"] for r in rows["axis"][3]["recipients"]] == [
        5,
        5,
        5,
        0,
        0,
    ]
    prior = _produce_hotseat_contract_from_commit(
        tmp_path, "87e59af2bb69481d6335fd71c06e29e874c8e6bd"
    )
    assert (
        setup_contract._legacy_hotseat_before_motorisation_distributions(current)
        == prior
    )


def test_remaining_motorisation_actual_predecessor(tmp_path):
    selection = setup_contract.HotseatSelection(
        "scenario:grazianis-offensive", "land-only"
    )
    current, _ = setup_contract._produce_hotseat_from_project(selection)
    rows = current["remaining_motorisation_distributions"]["by_side"]
    assert [r["distribution_points"] for r in rows["axis"]] == [15, 15, 10, 20, 5, 5]
    assert [r["distribution_points"] for r in rows["cw"]] == [20, 10, 22, 20, 20]
    assert rows["cw"][-1]["locations"] == ["E3613", "E3714"]
    prior = _produce_hotseat_contract_from_commit(
        tmp_path, "8b6b0a67dabd9f7298784ee20055679691ee86b8"
    )
    assert (
        setup_contract._legacy_hotseat_before_remaining_distributions(current) == prior
    )


def test_unattached_motorisation_actual_predecessor(tmp_path):
    selection = setup_contract.HotseatSelection(
        "scenario:grazianis-offensive", "land-only"
    )
    current, _ = setup_contract._produce_hotseat_from_project(selection)
    pool = current["unattached_motorisation_pools"]
    assert [r["points"] for r in pool["by_side"]["axis"]] == [180, 125]
    assert [r["points"] for r in pool["by_side"]["cw"]] == [50, 20, 45]
    assert all(v["points"] == 50 for v in pool["air_facility_exclusions"].values())
    assert pool["by_side"]["axis"][1]["locations"] == ["A4827", "B0513"]
    assert pool["by_side"]["cw"][1]["locations"] == ["E3613", "E3714"]
    prior = _produce_hotseat_contract_from_commit(
        tmp_path, "e07d84845ae3d68991789d408ac0ad0df4b07f3d"
    )
    assert (
        setup_contract._legacy_hotseat_before_unattached_motorisation(current) == prior
    )


def test_opening_completion_actual_predecessor(tmp_path):
    selection = setup_contract.HotseatSelection(
        "scenario:grazianis-offensive", "land-only"
    )
    current, _ = setup_contract._produce_hotseat_from_project(selection)
    by_side = current["opening_completion"]["by_side"]
    assert [len(by_side[s]["deployment_rows"]) for s in ("axis", "cw")] == [26, 16]
    assert [len(by_side[s]["unresolved_toe"]) for s in ("axis", "cw")] == [26, 10]
    assert [len(by_side[s]["repair"]["facilities"]) for s in ("axis", "cw")] == [3, 8]
    prior = _produce_hotseat_contract_from_commit(
        tmp_path, "5f7363786353354687c4f4c649c43a45e054484d"
    )
    assert setup_contract._legacy_hotseat_before_opening_completion(current) == prior


def test_opening_unit_registry_actual_predecessor(tmp_path):
    selection = setup_contract.HotseatSelection(
        "scenario:grazianis-offensive", "land-only"
    )
    current, _ = setup_contract._produce_hotseat_from_project(selection)
    rows = current["opening_unit_registry"]["by_side"]
    assert [len(rows[s]) for s in ("axis", "cw")] == [217, 68]
    assert [
        sum(r["explicit_active_relation"] is not None for r in rows[s])
        for s in ("axis", "cw")
    ] == [5, 5]
    assert sum(r["location_kind"] == "holding-box" for r in rows["axis"]) == 23
    prior = _produce_hotseat_contract_from_commit(
        tmp_path, "d524f94843cf9cc61554e3202b4f8c98acba213d"
    )
    assert setup_contract._legacy_hotseat_before_opening_unit_registry(current) == prior


def test_opening_organisation_actual_predecessor(tmp_path):
    selection = setup_contract.HotseatSelection(
        "scenario:grazianis-offensive", "land-only"
    )
    current, _ = setup_contract._produce_hotseat_from_project(selection)
    rows = current["opening_organisation"]["by_side"]
    assert [len(rows[s]["rows"]) for s in ("axis", "cw")] == [217, 68]
    assert sum(r["paper_unresolved"] for r in rows["cw"]["rows"]) == 1
    assert sum(r["formation_in_training"] for r in rows["cw"]["rows"]) == 10
    prior = _produce_hotseat_contract_from_commit(
        tmp_path, "df00551e1f6b7a246d64018ad48ec5c419309fc8"
    )
    assert setup_contract._legacy_hotseat_before_opening_organisation(current) == prior


def test_opening_logistics_actual_predecessor(tmp_path):
    selection = setup_contract.HotseatSelection(
        "scenario:grazianis-offensive", "land-only"
    )
    current, _ = setup_contract._produce_hotseat_from_project(selection)
    sides = current["opening_logistics"]["by_side"]
    assert [sides[s]["first_line_points"] for s in ("axis", "cw")] == [305, 147]
    assert [sides[s]["unattached_points"] for s in ("axis", "cw")] == [305, 115]
    assert sides["axis"]["partial_supply"][0]["ammo_points"] is None
    prior = _produce_hotseat_contract_from_commit(
        tmp_path, "22eb6991afa9530079916b07f6a55385743deb89"
    )
    assert setup_contract._legacy_hotseat_before_opening_logistics(current) == prior


def test_opening_capabilities_actual_predecessor(tmp_path):
    selection = setup_contract.HotseatSelection(
        "scenario:grazianis-offensive", "land-only"
    )
    current, _ = setup_contract._produce_hotseat_from_project(selection)
    rows = current["opening_capabilities"]["by_side"]
    assert [len(rows[s]) for s in ("axis", "cw")] == [217, 68]
    assert sum(r["base_cpa"] == 0 for r in rows["axis"]) == 8
    assert any(
        r["weapon_cpa_disagrees"] and r["base_cpa"] is None for r in rows["axis"]
    )
    prior = _produce_hotseat_contract_from_commit(
        tmp_path, "81f85d45d814c1296470b6a2b410a16afb32334d"
    )
    assert setup_contract._legacy_hotseat_before_opening_capabilities(current) == prior


def test_opening_fleet_actual_predecessor(tmp_path):
    selection = setup_contract.HotseatSelection(
        "scenario:grazianis-offensive", "land-only"
    )
    current, _ = setup_contract._produce_hotseat_from_project(selection)
    fleet = current["opening_fleet"]
    assert len(fleet["roster"]) == 11
    assert len(fleet["choices"]) == 88
    assert "valletta-dido-jervis-nubian" in fleet["choices"]
    assert "valletta-valiant" not in fleet["choices"]
    assert all(
        "gun_rating" not in row and "aa_rating" not in row for row in fleet["roster"]
    )
    prior = _produce_hotseat_contract_from_commit(
        tmp_path, "6406e6429e71124618bd864a7ef96ddb647c87c9"
    )
    assert setup_contract._legacy_hotseat_before_opening_fleet(current) == prior


def test_opening_unit_materialization_actual_predecessor(tmp_path):
    selection = setup_contract.HotseatSelection(
        "scenario:grazianis-offensive", "land-only"
    )
    current, _ = setup_contract._produce_hotseat_from_project(selection)
    gate = current["opening_unit_materialization"]
    assert gate["schema_version"] == 2
    for field, digest in gate["source_pool_sha256"].items():
        assert digest == content_bundle._sha256(
            content_bundle._canonical_json(current[field])
        )
    prior = _produce_hotseat_contract_from_commit(
        tmp_path, "e9f8c5cd5b804833144aa527521bb713597d5b5c"
    )
    assert (
        setup_contract._legacy_hotseat_before_opening_unit_materialization(current)
        == prior
    )


def test_opening_hq_na_actual_predecessor(tmp_path):
    selection = setup_contract.HotseatSelection(
        "scenario:grazianis-offensive", "land-only"
    )
    current, _ = setup_contract._produce_hotseat_from_project(selection)
    assert current["opening_unit_materialization"][
        "headquarters_own_component_not_applicable"
    ] == [
        "unit:cw:11-in-hq",
        "unit:cw:2-nz-hq",
        "unit:cw:4-in-hq",
        "unit:cw:4-nz-hq",
        "unit:cw:5-in-hq",
        "unit:cw:6-aus-hq",
        "unit:cw:7-spt-hq",
        "unit:cw:selby-force-the-matruh-garrison",
    ]
    prior = _produce_hotseat_contract_from_commit(
        tmp_path, "7d8d95ca9f0543369e258bdf6a2a7e68973898e2"
    )
    assert setup_contract._legacy_hotseat_before_opening_hq_na(current) == prior


def test_effective_land_only_opening_matches_prior_and_conserves_eligible(tmp_path):
    selection = setup_contract.HotseatSelection(
        "scenario:grazianis-offensive", "land-only"
    )
    legacy, bundle = setup_contract._produce_hotseat_from_project(selection)
    prior = _produce_hotseat_contract_from_commit(
        tmp_path, "29722620da27e7ce790fa9acf60794df9cb0bc20"
    )
    assert legacy == prior
    new = setup_contract._effective_land_only_opening(legacy, bundle, ROOT)
    gate = new["opening_unit_materialization"]
    assert gate["schema_version"] == 3
    assert len(gate["land_only_aa"]["excluded_counters"]) == 9
    assert sum(gate["land_only_aa"]["excluded_counters"].values()) == 47
    assert len(gate["land_only_aa"]["removed_mixed_toe"]) == 7
    assert sum(gate["land_only_aa"]["removed_mixed_toe"].values()) == 26
    assert [
        len(new["opening_unit_registry"]["by_side"][s]) for s in ("axis", "cw")
    ] == [211, 65]
    for side in ("axis", "cw"):
        assert all(
            r["unit_id"] not in gate["land_only_aa"]["excluded_counters"]
            for r in new["opening_toe"]["by_side"][side]
        )
        assert sum(
            p["distribution_points"]
            for p in new["remaining_motorisation_distributions"]["by_side"][side]
        ) == sum(
            p["distribution_points"]
            for p in legacy["remaining_motorisation_distributions"]["by_side"][side]
        )


def test_reviewed_opening_strength_actual_v38_predecessor(tmp_path):
    selection = setup_contract.HotseatSelection(
        "scenario:grazianis-offensive", "land-only"
    )
    legacy, bundle = setup_contract._produce_hotseat_from_project(selection)
    effective = setup_contract._effective_land_only_opening(legacy, bundle, ROOT)
    prior = _produce_hotseat_contract_from_commit(
        tmp_path, "7d5a6ed922ec2301de5b53f676fafeba6b82abad"
    )
    assert effective == prior
    current = setup_contract._refine_reviewed_opening_strength(effective, bundle, ROOT)
    gate = current["opening_unit_materialization"]
    assert gate["schema_version"] == 4
    assert len(gate["reviewed_numeric_toe"]) == 5
    points = {
        r["unit_id"]: (r["scope"], r["current_toe_points"])
        for side in ("axis", "cw")
        for r in current["opening_toe_refinements"]["by_side"][side]
        if r["unit_id"] in gate["reviewed_numeric_toe"]
    }
    assert points == {
        "unit:cw:1-a-s": ("counter-strength", 6),
        "unit:cw:17-aus-hq": ("headquarters-own-component", 1),
        "unit:it:8th-gaf-s-di-c-arty-regt": ("counter-strength", 4),
        "unit:it:9th-gaf-s-di-c-arty-regt": ("counter-strength", 6),
        "unit:it:10th-gaf-s-di-c-arty-regt": ("counter-strength", 7),
    }
    assert current["opening_toe"] == prior["opening_toe"]
    assert current["opening_capabilities"] == prior["opening_capabilities"]
    for side, pool_id, new_ids in (
        (
            "axis",
            "setup.axis.deployment.9.motorisation-distribution",
            {
                "unit:it:8th-gaf-s-di-c-arty-regt",
                "unit:it:9th-gaf-s-di-c-arty-regt",
                "unit:it:10th-gaf-s-di-c-arty-regt",
            },
        ),
        ("cw", "setup.cw.deployment.10.motorisation-distribution", {"unit:cw:1-a-s"}),
    ):
        old_pool = next(
            r
            for r in prior["remaining_motorisation_distributions"]["by_side"][side]
            if r["id"] == pool_id
        )
        new_pool = next(
            r
            for r in current["remaining_motorisation_distributions"]["by_side"][side]
            if r["id"] == pool_id
        )
        assert new_pool["distribution_points"] == old_pool["distribution_points"] == 20
        additions = {
            r["unit_id"]: r for r in new_pool["recipients"] if r["unit_id"] in new_ids
        }
        assert set(additions) == new_ids
        assert all(
            r["minimum_points"] == 0
            and r["transport_toe_points"] == (6 if side == "cw" else 0)
            for r in additions.values()
        )

    assert [
        len(current["opening_completion"]["by_side"][side]["unresolved_toe"])
        for side in ("axis", "cw")
    ] == [23, 8]


def test_conditional_normal_one_actual_v39_predecessor(tmp_path):
    selection = setup_contract.HotseatSelection(
        "scenario:grazianis-offensive", "land-only"
    )
    legacy, bundle = setup_contract._produce_hotseat_from_project(selection)
    effective = setup_contract._effective_land_only_opening(legacy, bundle, ROOT)
    reviewed = setup_contract._refine_reviewed_opening_strength(effective, bundle, ROOT)
    prior = _produce_hotseat_contract_from_commit(
        tmp_path, "a6f91435dda574faf2178f9b06e0ddbd4122a77f"
    )
    assert reviewed == prior
    current = setup_contract._classify_conditional_opening_one(reviewed, bundle, ROOT)
    gate = current["opening_unit_materialization"]
    assert gate["schema_version"] == 5
    classes = gate["conditional_normal_one"]
    assert (len(classes["headquarters"]), len(classes["engineers"])) == (16, 7)
    assert set(classes["headquarters"] + classes["engineers"]) == {
        r["unit_id"]
        for r in prior["opening_completion"]["by_side"]["axis"]["unresolved_toe"]
    }
    assert current["opening_completion"]["by_side"]["axis"]["unresolved_toe"] == []
    assert current["opening_toe"] == prior["opening_toe"]
    assert current["opening_toe_refinements"] == prior["opening_toe_refinements"]
    assert current["opening_capabilities"] == prior["opening_capabilities"]
