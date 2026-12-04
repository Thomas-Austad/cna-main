"""Validate and catalog every pinned source table with its JSON Schema contract."""

from __future__ import annotations

import argparse
import hashlib
import json
import pathlib
import re
import sys
from collections import Counter, defaultdict
from collections.abc import Mapping
from dataclasses import dataclass
from functools import lru_cache
from typing import TypeAlias

from jsonschema import Draft202012Validator
from referencing import Registry, Resource

ROOT = pathlib.Path(__file__).resolve().parents[1]
DATA = ROOT / "vendor" / "cna" / "data"
SCHEMA_DIR = DATA / "schema"
MANIFEST_PATH = ROOT / "docs" / "data" / "table-manifest.json"
AUDIT_MANIFEST_PATH = ROOT / "docs" / "planning" / "Audit_Manifest.json"
TABLE_ID = re.compile(r"^[a-z0-9]+(?:-[a-z0-9]+)*$")

JSONScalar: TypeAlias = None | bool | int | float | str
JSONValue: TypeAlias = JSONScalar | list["JSONValue"] | dict[str, "JSONValue"]


class TableLoadError(ValueError):
    """An actionable table path plus JSON/schema validation reason."""


@dataclass(frozen=True)
class ValidatedTable:
    table_id: str
    source_path: str
    schema_path: str
    sha256: str
    document: Mapping[str, JSONValue]


def _sha256(path: pathlib.Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


@lru_cache(maxsize=8)
def _registry(schema_dir: pathlib.Path) -> Registry:
    registry = Registry()
    for schema_path in sorted(schema_dir.glob("*.schema.json")):
        try:
            schema = json.loads(schema_path.read_text(encoding="utf-8"))
        except (OSError, json.JSONDecodeError) as exc:
            raise TableLoadError(
                f"schema/{schema_path.name}: invalid JSON: {exc}"
            ) from exc
        try:
            Draft202012Validator.check_schema(schema)
        except Exception as exc:  # jsonschema raises several schema-specific exceptions
            raise TableLoadError(
                f"schema/{schema_path.name}: invalid schema: {exc}"
            ) from exc
        registry = registry.with_resource(
            schema_path.name, Resource.from_contents(schema)
        )
    return registry


def _pointer(parts: tuple[object, ...]) -> str:
    return "/" + "/".join(
        str(part).replace("~", "~0").replace("/", "~1") for part in parts
    )


def validate_table_document(
    table_id: str,
    document: JSONValue,
    schema_dir: pathlib.Path = SCHEMA_DIR,
) -> None:
    """Check a parsed document against its pinned table schema."""
    schema_dir = pathlib.Path(schema_dir)
    schema_path = schema_dir / f"{table_id}.schema.json"
    if not schema_path.is_file():
        raise TableLoadError(f"schema/{schema_path.name}: table schema is missing")
    try:
        schema = json.loads(schema_path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as exc:
        raise TableLoadError(f"schema/{schema_path.name}: invalid JSON: {exc}") from exc
    validator = Draft202012Validator(schema, registry=_registry(schema_dir))
    errors = sorted(
        validator.iter_errors(document),
        key=lambda error: (tuple(map(str, error.absolute_path)), error.message),
    )
    if errors:
        detail = "; ".join(
            f"{_pointer(tuple(error.absolute_path))}: {error.message}"
            for error in errors[:20]
        )
        more = f"; and {len(errors) - 20} more" if len(errors) > 20 else ""
        raise TableLoadError(f"tables/{table_id}.json: {detail}{more}")


def load_table(
    table_id: str,
    data_dir: pathlib.Path = DATA,
    schema_dir: pathlib.Path | None = None,
) -> ValidatedTable:
    """Load one schema-typed table; unknown fields/enums fail without coercion."""
    if not TABLE_ID.fullmatch(table_id):
        raise TableLoadError(f"table id {table_id!r}: invalid table identifier")
    data_dir = pathlib.Path(data_dir)
    schema_dir = pathlib.Path(schema_dir) if schema_dir else data_dir / "schema"
    table_path = data_dir / "tables" / f"{table_id}.json"
    schema_path = schema_dir / f"{table_id}.schema.json"
    if not table_path.is_file():
        raise TableLoadError(f"tables/{table_path.name}: table file is missing")
    if not schema_path.is_file():
        raise TableLoadError(
            f"tables/{table_path.name}: expected schema/{schema_path.name}, but it is missing"
        )
    try:
        document = json.loads(table_path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as exc:
        raise TableLoadError(f"tables/{table_path.name}: invalid JSON: {exc}") from exc
    if not isinstance(document, dict):
        raise TableLoadError(f"tables/{table_path.name} /: expected an object")

    validate_table_document(table_id, document, schema_dir)

    return ValidatedTable(
        table_id=table_id,
        source_path=f"data/tables/{table_path.name}",
        schema_path=f"data/schema/{schema_path.name}",
        sha256=_sha256(table_path),
        document=document,
    )


def load_all_tables(
    data_dir: pathlib.Path = DATA,
    schema_dir: pathlib.Path | None = None,
) -> list[ValidatedTable]:
    """Validate all source tables in deterministic filename order."""
    table_dir = pathlib.Path(data_dir) / "tables"
    if not table_dir.is_dir():
        raise TableLoadError(f"{table_dir}: table directory is missing")
    table_ids = [path.stem for path in sorted(table_dir.glob("*.json"))]
    if not table_ids:
        raise TableLoadError(f"{table_dir}: no JSON tables found")
    return [load_table(name, data_dir, schema_dir) for name in table_ids]


def _json_type(value: JSONValue) -> str:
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


def _data_shape(document: JSONValue) -> tuple[dict[str, list[str]], dict[str, int]]:
    observed: defaultdict[str, set[str]] = defaultdict(set)
    array_counts: Counter[str] = Counter()

    def walk(value: JSONValue, path: str) -> None:
        observed[path].add(_json_type(value))
        if isinstance(value, dict):
            for key, child in sorted(value.items()):
                escaped = str(key).replace("~", "~0").replace("/", "~1")
                walk(child, f"{path}/{escaped}")
        elif isinstance(value, list):
            array_counts[path] += len(value)
            for child in value:
                walk(child, f"{path}/*")

    walk(document, "")
    return (
        {path: sorted(types) for path, types in sorted(observed.items())},
        dict(sorted(array_counts.items())),
    )


def _schema_contracts(
    schema_path: pathlib.Path, schema_dir: pathlib.Path
) -> list[dict[str, object]]:
    """Flatten schema properties, array items, and local refs into a readable contract."""
    root_schema = json.loads(schema_path.read_text(encoding="utf-8"))
    cache: dict[pathlib.Path, dict[str, object]] = {schema_path: root_schema}
    contracts: list[dict[str, object]] = []
    seen: set[tuple[pathlib.Path, str, str, str]] = set()

    def resolve_ref(ref: str, current: pathlib.Path) -> tuple[pathlib.Path, object]:
        filename, _, pointer = ref.partition("#")
        target_path = (
            (schema_dir / filename).resolve() if filename else current.resolve()
        )
        if target_path not in cache:
            cache[target_path] = json.loads(target_path.read_text(encoding="utf-8"))
        node: object = cache[target_path]
        if pointer:
            for token in pointer.lstrip("/").split("/"):
                token = token.replace("~1", "/").replace("~0", "~")
                if isinstance(node, dict):
                    node = node[token]
                elif isinstance(node, list):
                    node = node[int(token)]
                else:
                    raise KeyError(f"invalid JSON Schema pointer {ref}")
        return target_path, node

    def visit(
        node: object,
        path: str,
        current: pathlib.Path,
        required: bool,
        branch: str = "",
    ) -> None:
        if not isinstance(node, dict):
            return
        ref = node.get("$ref")
        key = (current.resolve(), str(ref or ""), path, branch)
        if key in seen:
            return
        seen.add(key)
        descriptor: dict[str, object] = {"pointer": path or "/", "required": required}
        for field in (
            "type",
            "enum",
            "const",
            "format",
            "pattern",
            "minimum",
            "maximum",
        ):
            if field in node:
                descriptor[field] = node[field]
        if branch:
            descriptor["branch"] = branch
        if ref:
            descriptor["ref"] = ref
        if len(descriptor) > 2:
            contracts.append(descriptor)
        if ref:
            target_path, target_node = resolve_ref(str(ref), current)
            visit(target_node, path, target_path, required, branch)
        props = node.get("properties")
        if isinstance(props, dict):
            required_names = set(node.get("required", []))
            for name, child in sorted(props.items()):
                escaped = str(name).replace("~", "~0").replace("/", "~1")
                visit(child, f"{path}/{escaped}", current, name in required_names)
        if "items" in node:
            visit(node["items"], f"{path}/*", current, False)
        for keyword in ("anyOf", "oneOf", "allOf"):
            variants = node.get(keyword)
            if isinstance(variants, list):
                for index, child in enumerate(variants):
                    visit(child, path, current, required, f"{keyword}[{index}]")

    visit(root_schema, "", schema_path, True)
    return sorted(
        contracts,
        key=lambda item: (
            str(item["pointer"]),
            str(item.get("branch", "")),
            str(item.get("ref", "")),
        ),
    )


def _source_references(document: JSONValue) -> list[str]:
    references: set[str] = set()

    def visit(value: JSONValue) -> None:
        if isinstance(value, dict):
            for key, child in value.items():
                if key == "sources" and isinstance(child, list):
                    references.update(str(source) for source in child)
                visit(child)
        elif isinstance(value, list):
            for child in value:
                visit(child)

    visit(document)
    return sorted(references)


def _overlays(data_dir: pathlib.Path) -> dict[str, list[dict[str, object]]]:
    results: defaultdict[str, list[dict[str, object]]] = defaultdict(list)
    for errata_path in sorted((data_dir / "errata").glob("*.json")):
        document = json.loads(errata_path.read_text(encoding="utf-8"))
        table = document.get("table")
        if not isinstance(table, str):
            continue
        for patch in document.get("patches", []):
            results[table].append(
                {
                    "errata_id": document.get("id", errata_path.stem),
                    "operation": patch.get("op"),
                    "pointer": patch.get("path"),
                    "affects": sorted(document.get("affects", [])),
                    "source_references": sorted(document.get("sources", [])),
                }
            )
    return {
        table: sorted(
            patches, key=lambda patch: (str(patch["errata_id"]), str(patch["pointer"]))
        )
        for table, patches in sorted(results.items())
    }


def build_manifest(
    data_dir: pathlib.Path = DATA,
    schema_dir: pathlib.Path | None = None,
) -> dict[str, object]:
    data_dir = pathlib.Path(data_dir)
    schema_dir = pathlib.Path(schema_dir) if schema_dir else data_dir / "schema"
    tables = load_all_tables(data_dir, schema_dir)
    overlays = _overlays(data_dir)
    audit = json.loads(AUDIT_MANIFEST_PATH.read_text(encoding="utf-8"))
    if len(tables) != audit["table_count"]:
        raise TableLoadError(
            f"expected {audit['table_count']} tables from the audit manifest; found {len(tables)}"
        )

    entries: list[dict[str, object]] = []
    for table in tables:
        schema_path = schema_dir / f"{table.table_id}.schema.json"
        document = table.document
        types, row_counts = _data_shape(document)
        entries.append(
            {
                "id": table.table_id,
                "source_path": table.source_path,
                "source_sha256": table.sha256,
                "schema_path": table.schema_path,
                "schema_sha256": _sha256(schema_path),
                "schema_id": json.loads(schema_path.read_text(encoding="utf-8")).get(
                    "$id"
                ),
                "title": json.loads(schema_path.read_text(encoding="utf-8")).get(
                    "title"
                ),
                "top_level_keys": sorted(document),
                "required_top_level_keys": sorted(
                    json.loads(schema_path.read_text(encoding="utf-8")).get(
                        "required", []
                    )
                ),
                "schema_contracts": _schema_contracts(schema_path, schema_dir),
                "observed_json_types": types,
                "array_counts": row_counts,
                "source_references": _source_references(document),
                "overlay_targets": overlays.get(table.table_id, []),
                "consumer": {
                    "strict_catalog_loader": "scripts/table_manifest.py::load_table",
                    "source_validator": "vendor/cna/tools/check_data.py",
                    "runtime_modules": [],
                    "runtime_disposition": (
                        "No game runtime module consumes this table yet; it is validated and "
                        "cataloged as an authoritative source input for future implementation."
                    ),
                },
            }
        )

    return {
        "manifest_version": 1,
        "source_pin": {
            "commit": audit["source_commit"],
            "git_tree": audit["source_tree_sha1"],
        },
        "table_count": len(entries),
        "loader_contract": (
            "load_table validates every document against its paired Draft 2020-12 JSON Schema; "
            "unknown enums and additional properties are rejected with a JSON pointer."
        ),
        "entries": entries,
    }


def manifest_text(manifest: Mapping[str, object]) -> str:
    return json.dumps(manifest, ensure_ascii=False, indent=2, sort_keys=True) + "\n"


def check_manifest(path: pathlib.Path = MANIFEST_PATH) -> None:
    expected = manifest_text(build_manifest())
    try:
        current = path.read_text(encoding="utf-8")
    except OSError as exc:
        raise TableLoadError(f"{path}: manifest is unavailable; run --write") from exc
    if current != expected:
        raise TableLoadError(f"{path}: stale or non-deterministic; run --write")


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument(
        "--check", action="store_true", help="validate inputs and generated manifest"
    )
    group.add_argument(
        "--write", action="store_true", help="validate inputs and write manifest"
    )
    args = parser.parse_args(argv)
    try:
        manifest = build_manifest()
        if args.write:
            MANIFEST_PATH.parent.mkdir(parents=True, exist_ok=True)
            MANIFEST_PATH.write_text(
                manifest_text(manifest), encoding="utf-8", newline="\n"
            )
            print(
                f"table_manifest: wrote {len(manifest['entries'])} validated tables to {MANIFEST_PATH.relative_to(ROOT)}"
            )
        else:
            check_manifest()
            print(f"table_manifest: OK ({manifest['table_count']} validated tables)")
    except (OSError, KeyError, TypeError, ValueError) as exc:
        print(f"table_manifest: FAIL: {exc}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
