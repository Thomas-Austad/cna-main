"""Independent source, relationship, and malformed-input tests for OA records."""

from __future__ import annotations

import csv
import json
import shutil
from pathlib import Path
from typing import Any

import oa_manifest
import pytest

ROOT = Path(__file__).resolve().parents[1]
DATA = ROOT / "vendor" / "cna" / "data"
GOLDEN = json.loads(
    (ROOT / "docs/evidence/P01-05-oa-golden.json").read_text(encoding="utf-8")
)
MANIFEST_PATH = ROOT / "docs/data/oa-manifest.json"


def _source_documents(data_dir: Path = DATA) -> list[tuple[str, dict[str, Any]]]:
    return [
        (path.stem, json.loads(path.read_text(encoding="utf-8")))
        for path in sorted((data_dir / "oa").glob("*.json"))
    ]


def _source_units(
    data_dir: Path = DATA,
) -> list[tuple[str, dict[str, Any], dict[str, Any], dict[str, Any]]]:
    records = []
    for nation, document in _source_documents(data_dir):
        for formation in document["formations"]:
            for unit in formation["units"]:
                records.append((nation, document, formation, unit))
    return records


def _ledger_hashes() -> dict[str, str]:
    path = ROOT / "docs/evidence/P00-02-source-file-hashes.csv"
    with path.open(encoding="utf-8-sig", newline="") as source:
        return {
            row["path"]: row["sha256"]
            for row in csv.DictReader(source)
            if row["path"].startswith("data/oa/")
            or row["path"]
            in {
                "data/tables/unit-characteristics.json",
                "data/tables/weapon-systems.json",
                "data/tables/formation-organisation.json",
                "data/tables/max-attachments.json",
                "data/tables/breakdown-adjustments.json",
            }
        }


def test_catalog_matches_frozen_source_ids_hashes_and_relationships() -> None:
    manifest = oa_manifest.load_catalog().manifest()
    source_rows = _source_units()
    ids = sorted(unit["id"] for _, _, _, unit in source_rows)

    assert ids == GOLDEN["unit_ids"]
    assert len(ids) == len(set(ids)) == 1024
    assert manifest["summary"]["record_count"] == len(ids)
    assert manifest["summary"]["formation_count"] == GOLDEN["counts"]["formations"]
    assert manifest["source_pin"] == GOLDEN["source_pin"]
    assert (
        manifest["summary"]["record_count_by_nation"] == GOLDEN["counts"]["by_nation"]
    )
    assert (
        manifest["summary"]["arrival_counts_by_nation"]
        == GOLDEN["counts"]["arrivals_by_nation"]
    )
    assert manifest["summary"]["special_record_ids"] == GOLDEN["special_record_ids"]
    source_null_ids = sorted(
        unit["id"] for _, _, _, unit in source_rows if unit["id_code"] is None
    )
    assert source_null_ids == GOLDEN["null_id_code_ids"]
    assert manifest["summary"]["null_id_code_count"] == len(source_null_ids)
    assert manifest["summary"]["null_id_code_ids"] == source_null_ids
    for kind in ("commander", "raider", "blockship"):
        assert (
            sorted(unit["id"] for _, _, _, unit in source_rows if kind in unit)
            == GOLDEN["special_record_ids"][kind]
        )
    assert manifest["summary"]["relationship_counts"] == {
        "parent_references": GOLDEN["counts"]["parent_references"],
        "replacement_references": GOLDEN["counts"]["replacement_references"],
        "assignment_references": GOLDEN["counts"]["assignment_references"],
        "shift_records": GOLDEN["counts"]["shift_records"],
    }

    ledger = _ledger_hashes()
    observed_files = {
        source["path"]: source["sha256"] for source in manifest["source_files"]
    }
    assert observed_files == GOLDEN["source_file_sha256"]
    assert observed_files == {path: ledger[path] for path in observed_files}
    observed_tables = {
        source["path"]: source["sha256"] for source in manifest["validation_tables"]
    }
    assert observed_tables == GOLDEN["source_tables_sha256"]
    assert observed_tables == {path: ledger[path] for path in observed_tables}

    by_id = {record["id"]: record for record in manifest["records"]}
    source_by_id = {
        unit["id"]: (nation, document, formation, unit)
        for nation, document, formation, unit in source_rows
    }
    assert set(by_id) == set(ids)
    characteristics = {
        (row["nation"], row["id_code"]): row
        for row in json.loads(
            (DATA / "tables/unit-characteristics.json").read_text(encoding="utf-8")
        )["rows"]
    }
    weapon_table = json.loads(
        (DATA / "tables/weapon-systems.json").read_text(encoding="utf-8")
    )
    weapon_ids = {row["id"] for row in weapon_table["rows"]}
    weapon_aliases = weapon_table["oa_names"]
    for unit_id in ids:
        nation, document, formation, unit = source_by_id[unit_id]
        imported = by_id[unit_id]
        assert imported["unit"] == unit
        assert imported["nation"] == nation
        assert imported["formation_id"] == formation["id"]
        assert imported["source_file"] == f"data/oa/{nation}.json"
        assert imported["source_references"] == sorted(
            set(document["sources"]) | set(formation["sources"])
        )
        code = unit["id_code"]
        expected_ref = (
            f"unit-characteristics:{nation}:{code}"
            if code is not None and (nation, code) in characteristics
            else None
        )
        assert imported["characteristics_ref"] == expected_ref

        expected_weapons = []
        for toe in unit["toe"]:
            value = toe["weapon"]
            weapon_id = weapon_aliases.get(nation, {}).get(value)
            if (nation, unit_id, value) == (
                GOLDEN["documented_unresolved_weapon_name"]["nation"],
                GOLDEN["documented_unresolved_weapon_name"]["unit_id"],
                GOLDEN["documented_unresolved_weapon_name"]["value"],
            ):
                assert weapon_id is None
                expected_weapons.append(
                    {
                        "source_name": value,
                        "weapon_id": None,
                        "points": toe["points"],
                        "disposition": "documented-non-weapon",
                    }
                )
            else:
                assert weapon_id in weapon_ids, (unit_id, value)
                expected_weapons.append(
                    {
                        "source_name": value,
                        "weapon_id": weapon_id,
                        "points": toe["points"],
                        "disposition": "resolved",
                    }
                )
        assert imported["weapon_refs"] == expected_weapons

    known = set(ids)
    for nation, document, formation, unit in source_rows:
        for reference in [
            unit["parent"],
            unit.get("replaces"),
            *unit.get("assigns", []),
        ]:
            assert reference is None or reference in known
        for shift in unit.get("shifts", []):
            assert shift["from"] is None or shift["from"] in known
            assert shift["to"] is None or shift["to"] in known
    assert len(manifest["unresolved_weapon_names"]) == 1
    unresolved = manifest["unresolved_weapon_names"][0]
    source_note = next(
        note
        for note in weapon_table["notes"]
        if GOLDEN["documented_unresolved_weapon_name"]["note"] in note
    )
    assert unresolved == {
        "kind": "toe-value",
        "unit_id": GOLDEN["documented_unresolved_weapon_name"]["unit_id"],
        "value": GOLDEN["documented_unresolved_weapon_name"]["value"],
        "source_file": "data/oa/it.json",
        "status": "explicitly documented as an ID code, not a weapon name",
        "source_note": source_note,
    }
    assert manifest["runtime_consumer"] is None


def test_generated_catalog_is_current_and_writer_is_atomic(tmp_path: Path) -> None:
    expected = oa_manifest.manifest_text()
    assert MANIFEST_PATH.read_text(encoding="utf-8") == expected
    assert oa_manifest.manifest_text() == expected

    destination = tmp_path / "oa-manifest.json"
    oa_manifest.write_manifest(destination)
    assert destination.read_text(encoding="utf-8") == expected
    oa_manifest.check_output(destination)

    sentinel = b"preserve this output\n"
    destination.write_bytes(sentinel)
    with pytest.raises(
        oa_manifest.OAManifestError, match="stale generated OA manifest"
    ):
        oa_manifest.check_output(destination)
    assert destination.read_bytes() == sentinel


def _copy_data(tmp_path: Path) -> Path:
    destination = tmp_path / "data"
    destination.mkdir()
    for name in ("oa", "schema", "tables"):
        shutil.copytree(DATA / name, destination / name)
    return destination


def _find_unit(document: dict[str, Any], unit_id: str) -> dict[str, Any]:
    for formation in document["formations"]:
        for unit in formation["units"]:
            if unit["id"] == unit_id:
                return unit
    raise AssertionError(f"test fixture has no {unit_id}")


def _mutate(data_dir: Path, case: str) -> None:
    cw_path = data_dir / "oa/cw.json"
    cw = json.loads(cw_path.read_text(encoding="utf-8"))
    cw_units = [unit for form in cw["formations"] for unit in form["units"]]
    it_path = data_dir / "oa/it.json"
    it = json.loads(it_path.read_text(encoding="utf-8"))

    if case == "duplicate-id":
        cw_units[1]["id"] = cw_units[0]["id"]
    elif case == "wrong-nation":
        cw_units[0]["id"] = "unit:it:wrong-nation"
    elif case == "unknown-characteristics":
        cw_units[0]["id_code"] = "zz"
    elif case == "invalid-arrival":
        cw_units[0]["arrives"] = {"game_turn": 0, "opstage": 4}
    elif case == "dangling-parent":
        cw_units[0]["parent"] = "unit:cw:missing-parent"
    elif case == "unknown-fill-slot":
        cw_units[0]["fills"] = ["unknown-slot"]
    elif case == "unknown-weapon":
        unit = next(unit for unit in cw_units if unit["toe"])
        unit["toe"][0]["weapon"] = "unknown-weapon"
    elif case == "assigns-without-replaces":
        cw_units[0]["assigns"] = ["unit:cw:missing-assignment"]
    elif case == "conflicting-replacement":
        existing_target = next(
            unit["replaces"] for unit in cw_units if "replaces" in unit
        )
        replacement = next(unit for unit in cw_units if "replaces" not in unit)
        replacement["replaces"] = existing_target
    elif case == "invalid-shift-parent":
        cw_units[0]["shifts"] = [
            {
                "from": "unit:cw:missing-parent",
                "to": None,
                "month": "1940-09",
                "notes": ["test fixture"],
            }
        ]
    elif case == "unknown-weapon-exception":
        _find_unit(it, "unit:it:recam-hq")["toe"][0]["weapon"] = "not-vv"
    elif case == "unknown-field":
        cw["unreviewed"] = True
    else:
        raise AssertionError(case)

    cw_path.write_text(
        json.dumps(cw, indent=1, ensure_ascii=False) + "\n", encoding="utf-8"
    )
    it_path.write_text(
        json.dumps(it, indent=1, ensure_ascii=False) + "\n", encoding="utf-8"
    )


@pytest.mark.parametrize(
    ("case", "message"),
    [
        ("duplicate-id", "duplicate unit ID"),
        ("wrong-nation", "ID does not match nation cw"),
        ("unknown-characteristics", "unknown cw unit-characteristics ID code"),
        ("invalid-arrival", "game_turn"),
        ("dangling-parent", "unknown parent unit:cw:missing-parent"),
        ("unknown-fill-slot", "unknown formation slot"),
        ("unknown-weapon", "unknown TOE weapon name"),
        ("assigns-without-replaces", "assigns without replaces"),
        ("conflicting-replacement", "replacement target .* is named 2 times"),
        ("invalid-shift-parent", "shift from .* is neither the sheet parent"),
        ("unknown-weapon-exception", "unknown TOE weapon name"),
        ("unknown-field", "Additional properties"),
    ],
)
def test_malformed_or_dangling_oa_input_fails_without_replacing_output(
    tmp_path: Path, case: str, message: str
) -> None:
    data_dir = _copy_data(tmp_path)
    _mutate(data_dir, case)
    output = tmp_path / "oa-manifest.json"
    sentinel = b"keep previous catalog\n"
    output.write_bytes(sentinel)

    with pytest.raises(oa_manifest.OAManifestError, match=message):
        oa_manifest.write_manifest(output, data_dir)
    assert output.read_bytes() == sentinel


def test_missing_nation_file_fails_without_creating_catalog(tmp_path: Path) -> None:
    data_dir = _copy_data(tmp_path)
    (data_dir / "oa/it.json").unlink()
    output = tmp_path / "oa-manifest.json"

    with pytest.raises(oa_manifest.OAManifestError, match="expected nation files"):
        oa_manifest.write_manifest(output, data_dir)
    assert not output.exists()
