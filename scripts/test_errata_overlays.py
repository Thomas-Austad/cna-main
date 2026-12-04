"""Independent effective-value and failure tests for the pinned errata set."""

from __future__ import annotations

import copy
import hashlib
import json
import pathlib
import re
import sys
from dataclasses import replace
from typing import Any

import pytest

ROOT = pathlib.Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))
import errata_overlays as overlays
import table_manifest

DATA = ROOT / "vendor" / "cna" / "data"
GOLDEN = json.loads(overlays.GOLDEN_PATH.read_text(encoding="utf-8"))


def _oracle_pointer(path: str) -> tuple[str, ...]:
    if not path.startswith("/") or re.search(r"~(?![01])", path):
        raise AssertionError(f"invalid test pointer {path!r}")
    return tuple(
        part.replace("~1", "/").replace("~0", "~") for part in path[1:].split("/")
    )


def _oracle_parent(document: Any, segments: tuple[str, ...]) -> tuple[Any, str]:
    parent = document
    for segment in segments[:-1]:
        parent = parent[int(segment)] if isinstance(parent, list) else parent[segment]
    return parent, segments[-1]


def _oracle_apply(document: Any, operation: dict[str, Any]) -> None:
    parent, key = _oracle_parent(document, _oracle_pointer(operation["path"]))
    op = operation["op"]
    if isinstance(parent, list):
        if op == "add":
            parent.insert(
                len(parent) if key == "-" else int(key),
                copy.deepcopy(operation["value"]),
            )
        elif op == "remove":
            parent.pop(int(key))
        elif op == "replace":
            parent[int(key)] = copy.deepcopy(operation["value"])
        else:
            raise AssertionError(f"unexpected pinned operation {op}")
    elif op == "add":
        parent[key] = copy.deepcopy(operation["value"])
    elif op == "remove":
        del parent[key]
    elif op == "replace":
        parent[key] = copy.deepcopy(operation["value"])
    else:
        raise AssertionError(f"unexpected pinned operation {op}")


def _oracle_effective_tables() -> dict[str, Any]:
    groups: dict[str, list[dict[str, Any]]] = {}
    for path in sorted((DATA / "errata").glob("E-*.json")):
        erratum = json.loads(path.read_text(encoding="utf-8"))
        groups.setdefault(erratum["table"], []).append(erratum)
    result = {}
    for table_id, errata in sorted(groups.items()):
        base = json.loads(
            (DATA / "tables" / f"{table_id}.json").read_text(encoding="utf-8")
        )
        effective = copy.deepcopy(base)
        for erratum in errata:
            for operation in erratum["patches"]:
                _oracle_apply(effective, operation)
        result[table_id] = effective
    return result


def _canonical_sha(value: Any) -> str:
    raw = json.dumps(
        value, ensure_ascii=False, sort_keys=True, separators=(",", ":")
    ).encode()
    return hashlib.sha256(raw).hexdigest()


def test_all_errata_match_independent_effective_value_goldens() -> None:
    artifact = overlays.build_effective_catalog()
    actual_tables = {item["id"]: item for item in artifact["tables"]}
    independent = _oracle_effective_tables()

    assert artifact["source_pin"] == GOLDEN["source_pin"]
    assert len(actual_tables) == GOLDEN["table_count"] == 7
    assert sum(len(item["errata_ids"]) for item in actual_tables.values()) == 7
    assert (
        sum(len(erratum.patches) for erratum in overlays.load_errata())
        == GOLDEN["operation_count"]
        == 16
    )
    assert (
        set(actual_tables)
        == set(independent)
        == set(GOLDEN["effective_sha256_by_table"])
    )
    for table_id, expected_document in independent.items():
        base_path = DATA / "tables" / f"{table_id}.json"
        item = actual_tables[table_id]
        assert (
            hashlib.sha256(base_path.read_bytes()).hexdigest()
            == GOLDEN["base_sha256_by_table"][table_id]
        )
        assert item["document"] == expected_document
        assert (
            _canonical_sha(expected_document)
            == GOLDEN["effective_sha256_by_table"][table_id]
        )
        assert item["effective_sha256"] == GOLDEN["effective_sha256_by_table"][table_id]
        assert item["errata_ids"] == GOLDEN["errata_ids_by_table"][table_id]


def test_generated_viewer_artifact_matches_overlay_output() -> None:
    overlays._check_golden(overlays.build_effective_catalog())
    assert overlays.OUTPUT_PATH.read_text(encoding="utf-8") == overlays.artifact_text(
        overlays.build_effective_catalog()
    )


def test_missing_or_tampered_viewer_artifact_fails_without_replacement(
    tmp_path: pathlib.Path,
) -> None:
    missing = tmp_path / "missing-effective-tables.json"
    with pytest.raises(table_manifest.TableLoadError, match="artifact is missing"):
        overlays.check_output(missing)

    tampered = tmp_path / "tampered-effective-tables.json"
    tampered.write_text('{"tables": []}\n', encoding="utf-8")
    before = tampered.read_bytes()
    with pytest.raises(
        table_manifest.TableLoadError, match="stale generated effective-table artifact"
    ):
        overlays.check_output(tampered)
    assert tampered.read_bytes() == before


def test_application_preserves_pristine_table_bytes_and_rejects_reapplication() -> None:
    erratum = overlays.load_errata()[0]
    base_path = DATA / "tables" / f"{erratum.table_id}.json"
    before = base_path.read_bytes()
    pristine = table_manifest.load_table(erratum.table_id)

    effective = overlays.apply_errata(pristine, [erratum])

    assert base_path.read_bytes() == before
    assert pristine.document["table"] == erratum.table_id
    with pytest.raises(table_manifest.TableLoadError, match="applied more than once"):
        overlays.apply_errata(pristine, [erratum, erratum])
    with pytest.raises(table_manifest.TableLoadError, match="pristine ValidatedTable"):
        overlays.apply_errata(effective, [erratum])  # type: ignore[arg-type]


def test_missing_patch_path_fails_with_erratum_and_pointer() -> None:
    erratum = overlays.load_errata()[0]
    base = table_manifest.load_table(erratum.table_id)
    before = (DATA / "tables" / f"{erratum.table_id}.json").read_bytes()
    missing = replace(
        erratum,
        errata_id="E-999",
        patches=({"op": "replace", "path": "/missing/child", "value": 1},),
    )

    with pytest.raises(table_manifest.TableLoadError, match=r"E-999.*missing.*child"):
        overlays.apply_errata(base, [missing])
    assert base.document["table"] == erratum.table_id
    assert (DATA / "tables" / f"{erratum.table_id}.json").read_bytes() == before


def test_tampered_errata_operation_fails_schema_validation(
    tmp_path: pathlib.Path,
) -> None:
    errata_dir = tmp_path / "errata"
    errata_dir.mkdir()
    source = DATA / "errata" / "E-008.json"
    erratum = json.loads(source.read_text(encoding="utf-8"))
    erratum["patches"][0]["op"] = "copy"
    (errata_dir / source.name).write_text(json.dumps(erratum), encoding="utf-8")

    with pytest.raises(
        table_manifest.TableLoadError, match=r"E-008\.json /patches/0/op"
    ):
        overlays.load_errata(tmp_path)


def test_contradictory_overlays_to_same_target_are_rejected_before_mutation() -> None:
    erratum = overlays.load_errata()[0]
    base = table_manifest.load_table(erratum.table_id)
    first = replace(
        erratum,
        errata_id="E-901",
        patches=({"op": "replace", "path": "/table", "value": erratum.table_id},),
    )
    second = replace(
        erratum,
        errata_id="E-902",
        patches=({"op": "replace", "path": "/table", "value": "contradictory"},),
    )

    with pytest.raises(table_manifest.TableLoadError, match="contradicts E-901"):
        overlays.apply_errata(base, [first, second])
    assert base.document["table"] == erratum.table_id
