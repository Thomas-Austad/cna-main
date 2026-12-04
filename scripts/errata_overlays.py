"""Apply the pinned RFC 6902 add/remove/replace errata to pristine source tables."""

from __future__ import annotations

import argparse
import copy
import hashlib
import json
import pathlib
import re
import sys
from collections.abc import Mapping, Sequence
from dataclasses import dataclass

from jsonschema import Draft202012Validator
from table_manifest import (
    DATA,
    ROOT,
    SCHEMA_DIR,
    JSONValue,
    TableLoadError,
    ValidatedTable,
    _registry,
    load_all_tables,
    validate_table_document,
)

OUTPUT_PATH = ROOT / "client" / "src" / "data" / "effective-tables.json"
GOLDEN_PATH = ROOT / "docs" / "evidence" / "P01-03-overlay-golden.json"
_BAD_ESCAPE = re.compile(r"~(?![01])")
_ARRAY_INDEX = re.compile(r"^(0|[1-9][0-9]*)$")


@dataclass(frozen=True)
class ValidatedErratum:
    errata_id: str
    table_id: str
    summary: str
    sources: tuple[str, ...]
    affects: tuple[str, ...]
    patches: tuple[Mapping[str, JSONValue], ...]


@dataclass(frozen=True)
class EffectiveTable:
    table_id: str
    base_sha256: str
    effective_sha256: str
    errata_ids: tuple[str, ...]
    sources: tuple[str, ...]
    summaries: tuple[str, ...]
    document: Mapping[str, JSONValue]


def _canonical_bytes(value: JSONValue) -> bytes:
    return json.dumps(
        value, ensure_ascii=False, sort_keys=True, separators=(",", ":")
    ).encode("utf-8")


def _sha256(value: JSONValue) -> str:
    return hashlib.sha256(_canonical_bytes(value)).hexdigest()


def load_errata(
    data_dir: pathlib.Path = DATA,
    schema_dir: pathlib.Path = SCHEMA_DIR,
) -> list[ValidatedErratum]:
    """Read and schema-validate each E-item before it can reach the patcher."""
    data_dir, schema_dir = pathlib.Path(data_dir), pathlib.Path(schema_dir)
    schema_path = schema_dir / "errata-patch.schema.json"
    try:
        schema = json.loads(schema_path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as exc:
        raise TableLoadError(f"schema/{schema_path.name}: invalid JSON: {exc}") from exc
    validator = Draft202012Validator(schema, registry=_registry(schema_dir))
    loaded: list[ValidatedErratum] = []
    ids: set[str] = set()
    for path in sorted((data_dir / "errata").glob("E-*.json")):
        label = f"errata/{path.name}"
        try:
            document = json.loads(path.read_text(encoding="utf-8"))
        except (OSError, json.JSONDecodeError) as exc:
            raise TableLoadError(f"{label}: invalid JSON: {exc}") from exc
        errors = sorted(
            validator.iter_errors(document),
            key=lambda error: (tuple(map(str, error.absolute_path)), error.message),
        )
        if errors:
            first = errors[0]
            pointer = "/" + "/".join(str(part) for part in first.absolute_path)
            raise TableLoadError(f"{label} {pointer}: {first.message}")
        errata_id = document["id"]
        if errata_id != path.stem:
            raise TableLoadError(f"{label}: id {errata_id!r} does not match filename")
        if errata_id in ids:
            raise TableLoadError(f"{label}: duplicate errata id {errata_id}")
        ids.add(errata_id)
        loaded.append(
            ValidatedErratum(
                errata_id=errata_id,
                table_id=document["table"],
                summary=document["summary"],
                sources=tuple(document["sources"]),
                affects=tuple(document["affects"]),
                patches=tuple(document["patches"]),
            )
        )
    if not loaded:
        raise TableLoadError(f"{data_dir / 'errata'}: no errata overlays found")
    return loaded


def _decode_pointer(pointer: str, label: str) -> tuple[str, ...]:
    if not isinstance(pointer, str) or not pointer.startswith("/"):
        raise TableLoadError(f"{label}: expected a non-root JSON Pointer")
    if _BAD_ESCAPE.search(pointer):
        raise TableLoadError(f"{label}: malformed JSON Pointer escape in {pointer!r}")
    return tuple(
        segment.replace("~1", "/").replace("~0", "~")
        for segment in pointer[1:].split("/")
    )


def _array_position(segment: str, length: int, *, add: bool, label: str) -> int:
    if add and segment == "-":
        return length
    if not _ARRAY_INDEX.fullmatch(segment):
        raise TableLoadError(f"{label}: invalid array index {segment!r}")
    index = int(segment)
    maximum = length if add else length - 1
    if index > maximum:
        raise TableLoadError(f"{label}: array index {index} outside length {length}")
    return index


def _parent_at(
    document: JSONValue, segments: tuple[str, ...], label: str
) -> tuple[object, str]:
    current: object = document
    for segment in segments[:-1]:
        if isinstance(current, dict) and segment in current:
            current = current[segment]
        elif isinstance(current, list):
            index = _array_position(segment, len(current), add=False, label=label)
            current = current[index]
        else:
            raise TableLoadError(f"{label}: missing parent path segment {segment!r}")
    return current, segments[-1]


def _apply_operation(
    document: JSONValue,
    operation: Mapping[str, JSONValue],
    label: str,
) -> None:
    if set(operation) - {"op", "path", "value"}:
        unknown = sorted(set(operation) - {"op", "path", "value"})
        raise TableLoadError(f"{label}: unknown patch field(s): {', '.join(unknown)}")
    op = operation.get("op")
    pointer = operation.get("path")
    if op not in {"add", "remove", "replace"}:
        raise TableLoadError(f"{label}: unsupported RFC 6902 operation {op!r}")
    if (op in {"add", "replace"}) != ("value" in operation):
        raise TableLoadError(f"{label}: {op} requires a value; remove forbids one")

    segments = _decode_pointer(pointer, label)  # type: ignore[arg-type]
    parent, key = _parent_at(document, segments, f"{label} {pointer}")
    if isinstance(parent, dict):
        exists = key in parent
        if op in {"remove", "replace"} and not exists:
            raise TableLoadError(
                f"{label} {pointer}: target object key {key!r} is missing"
            )
        if op == "remove":
            del parent[key]
        else:
            parent[key] = copy.deepcopy(operation["value"])
        return
    if isinstance(parent, list):
        index = _array_position(key, len(parent), add=op == "add", label=label)
        if op == "add":
            parent.insert(index, copy.deepcopy(operation["value"]))
        elif op == "remove":
            parent.pop(index)
        else:
            parent[index] = copy.deepcopy(operation["value"])
        return
    raise TableLoadError(f"{label} {pointer}: parent is not an object or array")


def _conflicts(path_a: tuple[str, ...], path_b: tuple[str, ...]) -> bool:
    shortest = min(len(path_a), len(path_b))
    return path_a[:shortest] == path_b[:shortest]


def apply_errata(
    base: ValidatedTable,
    overlays: Sequence[ValidatedErratum],
    schema_dir: pathlib.Path = SCHEMA_DIR,
) -> EffectiveTable:
    """Return one effective copy; only pristine, schema-validated input is accepted."""
    if not isinstance(base, ValidatedTable):
        raise TableLoadError(
            "errata must start from a pristine ValidatedTable, not an effective result"
        )
    if not overlays:
        raise TableLoadError(
            f"tables/{base.table_id}.json: no errata overlays supplied"
        )
    overlay_ids = [overlay.errata_id for overlay in overlays]
    duplicates = sorted({item for item in overlay_ids if overlay_ids.count(item) > 1})
    if duplicates:
        raise TableLoadError(
            f"tables/{base.table_id}.json: errata applied more than once: {', '.join(duplicates)}"
        )
    for overlay in overlays:
        if overlay.table_id != base.table_id:
            raise TableLoadError(
                f"errata/{overlay.errata_id}.json targets {overlay.table_id}, "
                f"not tables/{base.table_id}.json"
            )

    document = copy.deepcopy(dict(base.document))
    seen_paths: list[tuple[tuple[str, ...], str, str]] = []
    for overlay in overlays:
        for index, operation in enumerate(overlay.patches):
            label = f"errata/{overlay.errata_id}.json patches[{index}]"
            path = _decode_pointer(operation.get("path"), label)  # type: ignore[arg-type]
            for prior_path, prior_id, prior_pointer in seen_paths:
                if _conflicts(path, prior_path):
                    raise TableLoadError(
                        f"errata/{overlay.errata_id}.json {operation.get('path')}: "
                        f"contradicts {prior_id} target {prior_pointer}"
                    )
            seen_paths.append((path, overlay.errata_id, str(operation.get("path"))))
            _apply_operation(document, operation, label)

    validate_table_document(base.table_id, document, schema_dir)
    return EffectiveTable(
        table_id=base.table_id,
        base_sha256=base.sha256,
        effective_sha256=_sha256(document),
        errata_ids=tuple(overlay.errata_id for overlay in overlays),
        sources=tuple(
            sorted({source for overlay in overlays for source in overlay.sources})
        ),
        summaries=tuple(overlay.summary for overlay in overlays),
        document=document,
    )


def build_effective_catalog(
    data_dir: pathlib.Path = DATA,
    schema_dir: pathlib.Path = SCHEMA_DIR,
) -> dict[str, object]:
    data_dir, schema_dir = pathlib.Path(data_dir), pathlib.Path(schema_dir)
    bases = {table.table_id: table for table in load_all_tables(data_dir, schema_dir)}
    overlays = load_errata(data_dir, schema_dir)
    groups: dict[str, list[ValidatedErratum]] = {}
    for overlay in overlays:
        if overlay.table_id not in bases:
            raise TableLoadError(
                f"errata/{overlay.errata_id}.json: unknown table {overlay.table_id!r}"
            )
        groups.setdefault(overlay.table_id, []).append(overlay)
    results = []
    for table_id, table_overlays in sorted(groups.items()):
        effective = apply_errata(bases[table_id], table_overlays, schema_dir)
        results.append(
            {
                "id": effective.table_id,
                "base_sha256": effective.base_sha256,
                "effective_sha256": effective.effective_sha256,
                "errata_ids": list(effective.errata_ids),
                "sources": list(effective.sources),
                "summaries": list(effective.summaries),
                "document": effective.document,
            }
        )
    audit = json.loads(
        (ROOT / "docs" / "planning" / "Audit_Manifest.json").read_text(encoding="utf-8")
    )
    return {
        "artifact_version": 1,
        "source_pin": {
            "commit": audit["source_commit"],
            "git_tree": audit["source_tree_sha1"],
        },
        "tables": results,
    }


def artifact_text(artifact: Mapping[str, object]) -> str:
    return json.dumps(artifact, ensure_ascii=False, indent=2, sort_keys=True) + "\n"


def _check_golden(artifact: Mapping[str, object]) -> None:
    try:
        golden = json.loads(GOLDEN_PATH.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as exc:
        raise TableLoadError(
            f"{GOLDEN_PATH}: missing/invalid independent overlay golden: {exc}"
        ) from exc
    actual = {
        item["id"]: item["effective_sha256"]
        for item in artifact["tables"]  # type: ignore[index]
    }
    expected = golden["effective_sha256_by_table"]
    if actual != expected:
        raise TableLoadError(
            "overlay output differs from the frozen independent table hashes"
        )


def check_output(path: pathlib.Path = OUTPUT_PATH) -> None:
    artifact = build_effective_catalog()
    _check_golden(artifact)
    expected = artifact_text(artifact)
    try:
        actual = path.read_text(encoding="utf-8")
    except OSError as exc:
        raise TableLoadError(
            f"{path}: generated effective-table artifact is missing; run --write"
        ) from exc
    if actual != expected:
        raise TableLoadError(
            f"{path}: stale generated effective-table artifact; run --write"
        )


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument(
        "--check", action="store_true", help="validate overlays and artifact"
    )
    group.add_argument(
        "--write", action="store_true", help="write effective table viewer data"
    )
    args = parser.parse_args(argv)
    try:
        artifact = build_effective_catalog()
        _check_golden(artifact)
        if args.write:
            OUTPUT_PATH.parent.mkdir(parents=True, exist_ok=True)
            OUTPUT_PATH.write_text(
                artifact_text(artifact), encoding="utf-8", newline="\n"
            )
            print(
                f"errata_overlays: wrote {len(artifact['tables'])} effective tables to {OUTPUT_PATH.relative_to(ROOT)}"
            )
        else:
            check_output()
            print(
                f"errata_overlays: OK ({len(artifact['tables'])} tables, {sum(len(item['errata_ids']) for item in artifact['tables'])} errata)"
            )
    except (OSError, KeyError, TypeError, ValueError) as exc:
        print(f"errata_overlays: FAIL: {exc}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
