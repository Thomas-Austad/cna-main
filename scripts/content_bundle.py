"""Version and compare the rules/data bundle consumed by the game.

The bundle identifier is content-addressed and includes the verified upstream
source pin. Historical manifests are append-only so future saves can bind to
the exact rules/data revision they use. This module does not claim runtime save
compatibility; it validates explicit migrations when the manifest schema
itself changes.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import sys
import tempfile
from collections.abc import Iterable, Mapping, Sequence
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[1]
VENDOR = ROOT / "vendor" / "cna"
AUDIT_MANIFEST = ROOT / "docs" / "planning" / "Audit_Manifest.json"
DATA_DIR = ROOT / "docs" / "data"
BUNDLE_DIR = DATA_DIR / "content-bundles"
CURRENT_PATH = DATA_DIR / "content-bundle-current.json"
HISTORY_PATH = DATA_DIR / "content-bundle-history.json"
COMPATIBILITY_PATH = DATA_DIR / "content-bundle-compatibility.json"
MIGRATIONS_PATH = DATA_DIR / "content-bundle-schema-migrations.json"
REPORT_PATH = ROOT / "docs" / "evidence" / "P01-10-content-update-report.json"

BUNDLE_SCHEMA_VERSION = 1
HEX_40 = re.compile(r"^[0-9a-f]{40}$")
HEX_64 = re.compile(r"^[0-9a-f]{64}$")
REQUIRED_NOTICES = (
    "LICENSE",
    "LICENSE-CODE",
    "LICENSE-DATA",
    "LICENSE-TEXT",
    "ATTRIBUTION.md",
    "EXTRACTION.md",
)
CONTENT_DIRECTORIES = ("data", "rules", "rulings")


class ContentBundleError(ValueError):
    """Raised when content inputs or a stored bundle record is invalid."""


def _canonical_json(value: Any) -> bytes:
    return json.dumps(
        value,
        ensure_ascii=False,
        sort_keys=True,
        separators=(",", ":"),
    ).encode("utf-8")


def _sha256(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def _read_json(path: Path, label: str) -> dict[str, Any]:
    try:
        value = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, UnicodeDecodeError, json.JSONDecodeError) as exc:
        raise ContentBundleError(
            f"{label}: cannot read valid UTF-8 JSON: {exc}"
        ) from exc
    if not isinstance(value, dict):
        raise ContentBundleError(f"{label}: expected a JSON object")
    return value


def _source_pin(audit_manifest: Mapping[str, Any]) -> dict[str, str]:
    commit = audit_manifest.get("source_commit")
    tree = audit_manifest.get("source_tree_sha1")
    if not isinstance(commit, str) or HEX_40.fullmatch(commit) is None:
        raise ContentBundleError("Audit_Manifest.json: invalid source_commit")
    if not isinstance(tree, str) or HEX_40.fullmatch(tree) is None:
        raise ContentBundleError("Audit_Manifest.json: invalid source_tree_sha1")
    return {"commit": commit, "tree": tree}


def _content_files(vendor_root: Path) -> list[dict[str, Any]]:
    """Hash exactly the engine-facing source plus its required notices."""
    records: list[dict[str, Any]] = []
    for directory in CONTENT_DIRECTORIES:
        base = vendor_root / directory
        if not base.is_dir() or base.is_symlink():
            raise ContentBundleError(
                f"vendor/cna/{directory}: required directory is missing"
            )
        for path in sorted(base.rglob("*")):
            if path.is_symlink():
                raise ContentBundleError(
                    f"vendor/cna/{path.relative_to(vendor_root).as_posix()}: symlink is not allowed"
                )
            if not path.is_file():
                continue
            relative = path.relative_to(vendor_root).as_posix()
            try:
                data = path.read_bytes()
            except OSError as exc:
                raise ContentBundleError(
                    f"vendor/cna/{relative}: cannot read: {exc}"
                ) from exc
            records.append(
                {"path": relative, "sha256": _sha256(data), "size_bytes": len(data)}
            )

    for notice in REQUIRED_NOTICES:
        path = vendor_root / notice
        if not path.is_file() or path.is_symlink():
            raise ContentBundleError(
                f"vendor/cna/{notice}: required notice is missing or unsafe"
            )
        try:
            data = path.read_bytes()
        except OSError as exc:
            raise ContentBundleError(
                f"vendor/cna/{notice}: cannot read: {exc}"
            ) from exc
        records.append(
            {"path": notice, "sha256": _sha256(data), "size_bytes": len(data)}
        )

    records.sort(key=lambda record: record["path"])
    if not records:
        raise ContentBundleError("vendor/cna content set is empty")
    paths = [record["path"] for record in records]
    if len(paths) != len(set(paths)):
        raise ContentBundleError("vendor/cna content set contains duplicate paths")
    return records


def build_manifest(
    vendor_root: Path,
    audit_manifest: Mapping[str, Any],
    *,
    schema_version: int = BUNDLE_SCHEMA_VERSION,
) -> dict[str, Any]:
    if (
        not isinstance(schema_version, int)
        or isinstance(schema_version, bool)
        or schema_version < 1
    ):
        raise ContentBundleError("bundle schema version must be a positive integer")
    files = _content_files(vendor_root)
    source_pin = _source_pin(audit_manifest)
    content_sha256 = _sha256(_canonical_json(files))
    identity = {
        "bundle_schema_version": schema_version,
        "content_sha256": content_sha256,
        "source_pin": source_pin,
    }
    bundle_id = _sha256(_canonical_json(identity))
    return {
        **identity,
        "bundle_id": f"sha256:{bundle_id}",
        "files": files,
        "summary": {
            "file_count": len(files),
            "total_bytes": sum(record["size_bytes"] for record in files),
        },
    }


def manifest_bytes(manifest: Mapping[str, Any]) -> bytes:
    return (json.dumps(manifest, indent=2, ensure_ascii=False) + "\n").encode("utf-8")


def _manifest_id(manifest: Mapping[str, Any]) -> str:
    bundle_id = manifest.get("bundle_id")
    if not isinstance(bundle_id, str) or not bundle_id.startswith("sha256:"):
        raise ContentBundleError("content bundle manifest has an invalid bundle_id")
    digest = bundle_id.removeprefix("sha256:")
    if HEX_64.fullmatch(digest) is None:
        raise ContentBundleError("content bundle manifest has an invalid bundle_id")
    return digest


def validate_manifest(manifest: Mapping[str, Any]) -> None:
    version = manifest.get("bundle_schema_version")
    if not isinstance(version, int) or isinstance(version, bool) or version < 1:
        raise ContentBundleError(
            "content bundle manifest has an invalid schema version"
        )
    source_pin = manifest.get("source_pin")
    if not isinstance(source_pin, dict):
        raise ContentBundleError("content bundle manifest is missing source_pin")
    commit = source_pin.get("commit")
    tree = source_pin.get("tree")
    if not isinstance(commit, str) or HEX_40.fullmatch(commit) is None:
        raise ContentBundleError("content bundle manifest has an invalid source commit")
    if not isinstance(tree, str) or HEX_40.fullmatch(tree) is None:
        raise ContentBundleError("content bundle manifest has an invalid source tree")
    source_pin = {"commit": commit, "tree": tree}
    files = manifest.get("files")
    if not isinstance(files, list) or not files:
        raise ContentBundleError("content bundle manifest has no file records")
    prior_path = ""
    seen: set[str] = set()
    total_bytes = 0
    for index, record in enumerate(files):
        if not isinstance(record, dict) or set(record) != {
            "path",
            "sha256",
            "size_bytes",
        }:
            raise ContentBundleError(f"files[{index}]: malformed file record")
        path = record.get("path")
        digest = record.get("sha256")
        size = record.get("size_bytes")
        if (
            not isinstance(path, str)
            or not path
            or path.startswith("/")
            or "\\" in path
            or ".." in Path(path).parts
        ):
            raise ContentBundleError(f"files[{index}].path: invalid relative path")
        if path <= prior_path:
            raise ContentBundleError("content bundle paths must be unique and sorted")
        prior_path = path
        seen.add(path)
        if not isinstance(digest, str) or HEX_64.fullmatch(digest) is None:
            raise ContentBundleError(f"files[{index}].sha256: invalid SHA-256")
        if not isinstance(size, int) or isinstance(size, bool) or size < 0:
            raise ContentBundleError(f"files[{index}].size_bytes: invalid size")
        total_bytes += size
    if not set(REQUIRED_NOTICES).issubset(seen):
        missing = sorted(set(REQUIRED_NOTICES) - seen)
        raise ContentBundleError(
            f"content bundle manifest omits required notices: {missing}"
        )
    expected_content_hash = _sha256(_canonical_json(files))
    if manifest.get("content_sha256") != expected_content_hash:
        raise ContentBundleError(
            "content bundle manifest content_sha256 does not match its files"
        )
    expected_id = _sha256(
        _canonical_json(
            {
                "bundle_schema_version": version,
                "content_sha256": expected_content_hash,
                "source_pin": source_pin,
            }
        )
    )
    if _manifest_id(manifest) != expected_id:
        raise ContentBundleError(
            "content bundle manifest bundle_id does not match its identity"
        )
    summary = manifest.get("summary")
    if summary != {"file_count": len(files), "total_bytes": total_bytes}:
        raise ContentBundleError(
            "content bundle manifest summary does not match its file records"
        )


def compare_manifests(
    baseline: Mapping[str, Any] | None,
    candidate: Mapping[str, Any],
    *,
    retained_bundle_ids: Iterable[str] = (),
) -> dict[str, Any]:
    validate_manifest(candidate)
    if baseline is not None:
        validate_manifest(baseline)
    retained = set(retained_bundle_ids)
    candidate_id = candidate["bundle_id"]
    baseline_id = baseline.get("bundle_id") if baseline is not None else None
    old_files = (
        {record["path"]: record for record in baseline["files"]}
        if baseline is not None
        else {}
    )
    new_files = {record["path"]: record for record in candidate["files"]}
    paths = sorted(set(old_files) | set(new_files)) if baseline is not None else []
    changes: list[dict[str, Any]] = []
    for path in paths:
        old = old_files.get(path)
        new = new_files.get(path)
        if old == new:
            continue
        kind = "added" if old is None else "removed" if new is None else "modified"
        changes.append({"path": path, "change": kind, "before": old, "after": new})

    same_schema = (
        baseline is None
        or baseline["bundle_schema_version"] == candidate["bundle_schema_version"]
    )
    same_content = (
        baseline is not None
        and baseline["content_sha256"] == candidate["content_sha256"]
    )
    return {
        "schema_version": 1,
        "baseline_bundle_id": baseline_id,
        "candidate_bundle_id": candidate_id,
        "baseline_content_sha256": baseline.get("content_sha256") if baseline else None,
        "candidate_content_sha256": candidate["content_sha256"],
        "baseline_source_pin": baseline.get("source_pin") if baseline else None,
        "candidate_source_pin": candidate["source_pin"],
        "baseline_file_count": len(old_files),
        "candidate_file_count": len(new_files),
        "bundle_schema_unchanged": same_schema,
        "schema_migration_required": not same_schema,
        "source_revision_changed": baseline is not None
        and baseline["source_pin"] != candidate["source_pin"],
        "content_unchanged": same_content,
        "status": "initial_snapshot"
        if baseline is None
        else "unchanged"
        if baseline_id == candidate_id
        else "versioned_update",
        "old_bundle_manifest_retained": (
            None if baseline_id is None else baseline_id in retained
        ),
        "changed_file_count": len(changes),
        "changes": changes,
        "save_compatibility": "not_claimed_runtime_save_format_not_yet_implemented",
    }


def _history_entry(manifest: Mapping[str, Any]) -> dict[str, str]:
    digest = _manifest_id(manifest)
    return {
        "bundle_id": manifest["bundle_id"],
        "manifest_path": f"content-bundles/{digest}.json",
        "content_sha256": manifest["content_sha256"],
    }


def _project_file(relative: Any, label: str, root: Path) -> Path:
    if not isinstance(relative, str) or not relative or "\\" in relative:
        raise ContentBundleError(f"{label}: expected a safe relative project path")
    candidate = Path(relative)
    if candidate.is_absolute() or ".." in candidate.parts:
        raise ContentBundleError(f"{label}: unsafe project path {relative}")
    current = root
    for part in candidate.parts:
        current = current / part
        if current.is_symlink():
            raise ContentBundleError(
                f"{label}: symlink path is not allowed: {relative}"
            )
    full_path = current.resolve()
    root_path = root.resolve()
    if root_path not in full_path.parents or not full_path.is_file():
        raise ContentBundleError(f"{label}: project file does not exist: {relative}")
    return full_path


def _load_compatibility(path: Path, root: Path) -> list[dict[str, Any]]:
    document = _read_json(path, "content-bundle-compatibility.json")
    if document.get("schema_version") != 1 or not isinstance(
        document.get("decisions"), list
    ):
        raise ContentBundleError("content-bundle-compatibility.json: invalid schema")
    decisions = document["decisions"]
    seen: set[tuple[str, str]] = set()
    for index, decision in enumerate(decisions):
        label = f"content-bundle-compatibility.json: decisions[{index}]"
        if not isinstance(decision, dict) or set(decision) != {
            "from_bundle_id",
            "to_bundle_id",
            "status",
            "reason",
            "evidence",
            "tests",
        }:
            raise ContentBundleError(f"{label}: malformed decision")
        source = decision["from_bundle_id"]
        target = decision["to_bundle_id"]
        for name, bundle_id in (("from_bundle_id", source), ("to_bundle_id", target)):
            if (
                not isinstance(bundle_id, str)
                or not bundle_id.startswith("sha256:")
                or HEX_64.fullmatch(bundle_id.removeprefix("sha256:")) is None
            ):
                raise ContentBundleError(f"{label}.{name}: invalid bundle ID")
        if source == target:
            raise ContentBundleError(
                f"{label}: source and target bundle IDs must differ"
            )
        pair = (source, target)
        if pair in seen:
            raise ContentBundleError(f"{label}: duplicate bundle pair")
        seen.add(pair)
        if not isinstance(decision["status"], str) or decision["status"] not in {
            "compatible",
            "incompatible",
        }:
            raise ContentBundleError(
                f"{label}.status: expected compatible or incompatible"
            )
        if not isinstance(decision["reason"], str) or not decision["reason"].strip():
            raise ContentBundleError(f"{label}.reason: must be a non-empty explanation")
        evidence = decision["evidence"]
        if not isinstance(evidence, str) or not evidence.startswith("docs/evidence/"):
            raise ContentBundleError(f"{label}.evidence: expected a docs/evidence path")
        _project_file(evidence, f"{label}.evidence", root)
        tests = decision["tests"]
        if (
            not isinstance(tests, list)
            or not tests
            or any(
                not isinstance(test, str)
                or not test.startswith("scripts/test_")
                or not test.endswith(".py")
                for test in tests
            )
            or len(tests) != len(set(tests))
        ):
            raise ContentBundleError(
                f"{label}.tests: expected unique scripts/test_*.py paths"
            )
        for test in tests:
            _project_file(test, f"{label}.tests", root)
    return decisions


def _content_compatibility_report(
    manifests: Sequence[Mapping[str, Any]],
    candidate: Mapping[str, Any],
    decisions: Sequence[Mapping[str, Any]],
) -> dict[str, Any] | None:
    candidate_id = candidate["bundle_id"]
    prior = sorted(
        (manifest for manifest in manifests if manifest["bundle_id"] != candidate_id),
        key=lambda manifest: manifest["bundle_id"],
    )
    if not prior:
        return None

    known_ids = {manifest["bundle_id"] for manifest in manifests}
    known_ids.add(candidate_id)
    decision_by_pair = {
        (decision["from_bundle_id"], decision["to_bundle_id"]): decision
        for decision in decisions
    }
    stale = [
        pair
        for pair in decision_by_pair
        if pair[0] not in known_ids or pair[1] not in known_ids
    ]
    if stale:
        raise ContentBundleError(
            "content-bundle-compatibility.json references an unretained bundle pair: "
            f"{stale[0][0]} -> {stale[0][1]}"
        )

    pairs: list[dict[str, Any]] = []
    for baseline in prior:
        source = baseline["bundle_id"]
        if baseline["content_sha256"] == candidate["content_sha256"]:
            pairs.append(
                {
                    "from_bundle_id": source,
                    "to_bundle_id": candidate_id,
                    "status": "same_content",
                    "reason": "content hashes are identical",
                    "evidence": None,
                    "tests": [],
                }
            )
            continue
        decision = decision_by_pair.get((source, candidate_id))
        if decision is None:
            pairs.append(
                {
                    "from_bundle_id": source,
                    "to_bundle_id": candidate_id,
                    "status": "unreviewed",
                    "reason": "no exact compatibility decision is registered",
                    "evidence": None,
                    "tests": [],
                }
            )
        else:
            pairs.append(
                {
                    "from_bundle_id": source,
                    "to_bundle_id": candidate_id,
                    "status": decision["status"],
                    "reason": decision["reason"],
                    "evidence": decision["evidence"],
                    "tests": decision["tests"],
                }
            )
    blocked = any(pair["status"] in {"unreviewed", "incompatible"} for pair in pairs)
    return {
        "status": "blocked" if blocked else "compatible",
        "checked_pair_count": len(pairs),
        "blocked_pair_count": sum(
            pair["status"] in {"unreviewed", "incompatible"} for pair in pairs
        ),
        "pairs": pairs,
    }


def _load_migrations(path: Path) -> list[dict[str, Any]]:
    document = _read_json(path, "content-bundle-schema-migrations.json")
    if document.get("schema_version") != 1 or not isinstance(
        document.get("migrations"), list
    ):
        raise ContentBundleError(
            "content-bundle-schema-migrations.json: invalid schema"
        )
    migrations = document["migrations"]
    seen: set[tuple[int, int]] = set()
    for index, migration in enumerate(migrations):
        if not isinstance(migration, dict) or set(migration) != {
            "from_version",
            "to_version",
            "path",
            "tests",
        }:
            raise ContentBundleError(f"migrations[{index}]: malformed migration record")
        source = migration["from_version"]
        target = migration["to_version"]
        if (
            not isinstance(source, int)
            or isinstance(source, bool)
            or not isinstance(target, int)
            or isinstance(target, bool)
            or source < 1
            or target <= source
        ):
            raise ContentBundleError(f"migrations[{index}]: invalid version range")
        edge = (source, target)
        if edge in seen:
            raise ContentBundleError(f"migrations[{index}]: duplicate version range")
        seen.add(edge)
        path_value = migration["path"]
        tests = migration["tests"]
        if not isinstance(path_value, str) or not path_value or "\\" in path_value:
            raise ContentBundleError(
                f"migrations[{index}].path: expected a relative repository path"
            )
        if (
            not isinstance(tests, list)
            or not tests
            or any(not isinstance(item, str) or not item for item in tests)
        ):
            raise ContentBundleError(
                f"migrations[{index}].tests: at least one test path is required"
            )
    return migrations


def _migration_path_exists(migration: Mapping[str, Any], root: Path) -> None:
    for label, paths in (("path", [migration["path"]]), ("tests", migration["tests"])):
        for relative in paths:
            candidate = Path(relative)
            if candidate.is_absolute() or ".." in candidate.parts or "\\" in relative:
                raise ContentBundleError(
                    f"migration {label} contains an unsafe path: {relative}"
                )
            full_path = (root / candidate).resolve()
            if root.resolve() not in full_path.parents or not full_path.is_file():
                raise ContentBundleError(
                    f"migration {label} does not exist: {relative}"
                )


def validate_schema_migrations(
    manifests: Sequence[Mapping[str, Any]],
    migrations: Sequence[Mapping[str, Any]],
    root: Path,
    *,
    current_schema_version: int = BUNDLE_SCHEMA_VERSION,
) -> None:
    graph: dict[int, list[tuple[int, Mapping[str, Any]]]] = {}
    for migration in migrations:
        _migration_path_exists(migration, root)
        graph.setdefault(migration["from_version"], []).append(
            (migration["to_version"], migration)
        )

    for manifest in manifests:
        validate_manifest(manifest)
        start = manifest["bundle_schema_version"]
        if start == current_schema_version:
            continue
        pending = [start]
        visited = {start}
        while pending and current_schema_version not in visited:
            version = pending.pop(0)
            for next_version, _migration in graph.get(version, []):
                if next_version not in visited:
                    visited.add(next_version)
                    pending.append(next_version)
        if current_schema_version not in visited:
            raise ContentBundleError(
                f"no tested schema migration path from bundle schema {start} "
                f"to {current_schema_version}"
            )


def _write_atomic(path: Path, payload: bytes, *, immutable: bool = False) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    if path.is_symlink():
        raise ContentBundleError(f"{path}: refusing to write through a symlink")
    if immutable and path.exists():
        try:
            current = path.read_bytes()
        except OSError as exc:
            raise ContentBundleError(
                f"{path}: cannot read existing immutable file: {exc}"
            ) from exc
        if current != payload:
            raise ContentBundleError(
                f"{path}: refusing to replace an immutable bundle manifest"
            )
        return
    fd, temporary = tempfile.mkstemp(prefix=f".{path.name}.", dir=path.parent)
    try:
        with os.fdopen(fd, "wb") as stream:
            stream.write(payload)
            stream.flush()
            os.fsync(stream.fileno())
        os.replace(temporary, path)
    except OSError:
        try:
            os.unlink(temporary)
        except OSError:
            pass
        raise


def _project_inputs(
    root: Path,
) -> tuple[Path, Path, Path, Path, Path, Path, Path]:
    data_dir = root / "docs" / "data"
    return (
        root / "vendor" / "cna",
        root / "docs" / "planning" / "Audit_Manifest.json",
        data_dir / "content-bundles",
        data_dir / "content-bundle-current.json",
        data_dir / "content-bundle-history.json",
        data_dir / "content-bundle-compatibility.json",
        data_dir / "content-bundle-schema-migrations.json",
    )


def _expected_bundle(root: Path) -> dict[str, Any]:
    vendor_root, audit_path, *_ = _project_inputs(root)
    audit = _read_json(audit_path, "Audit_Manifest.json")
    return build_manifest(vendor_root, audit, schema_version=BUNDLE_SCHEMA_VERSION)


def write_bundle(root: Path = ROOT) -> dict[str, Any]:
    (
        _,
        _,
        bundle_dir,
        current_path,
        history_path,
        compatibility_path,
        migrations_path,
    ) = _project_inputs(root)
    candidate = _expected_bundle(root)
    validate_manifest(candidate)
    digest = _manifest_id(candidate)
    manifest_path = bundle_dir / f"{digest}.json"
    baseline: dict[str, Any] | None = None
    current_pointer: dict[str, Any] | None = None
    prior_history: list[dict[str, str]] = []
    if current_path.exists():
        current_pointer = _read_json(current_path, "content-bundle-current.json")
        relative = current_pointer.get("manifest_path")
        if (
            not isinstance(relative, str)
            or Path(relative).is_absolute()
            or ".." in Path(relative).parts
            or "\\" in relative
        ):
            raise ContentBundleError(
                "content-bundle-current.json: invalid manifest_path"
            )
        baseline_path = root / "docs" / "data" / relative
        baseline = _read_json(baseline_path, "current content bundle manifest")
        validate_manifest(baseline)
        if (
            current_pointer.get("bundle_id") != baseline.get("bundle_id")
            or relative != _history_entry(baseline)["manifest_path"]
        ):
            raise ContentBundleError(
                "content-bundle-current.json disagrees with its manifest"
            )
    if history_path.exists():
        history = _read_json(history_path, "content-bundle-history.json")
        if history.get("schema_version") != 1 or not isinstance(
            history.get("bundles"), list
        ):
            raise ContentBundleError("content-bundle-history.json: invalid schema")
        prior_history = history["bundles"]
    compatibility_decisions = _load_compatibility(compatibility_path, root)
    migrations = _load_migrations(migrations_path)
    history_manifests: list[dict[str, Any]] = []
    for entry in prior_history:
        if not isinstance(entry, dict) or set(entry) != {
            "bundle_id",
            "manifest_path",
            "content_sha256",
        }:
            raise ContentBundleError(
                "content-bundle-history.json: malformed bundle entry"
            )
        relative = entry["manifest_path"]
        if (
            not isinstance(relative, str)
            or Path(relative).is_absolute()
            or ".." in Path(relative).parts
            or "\\" in relative
        ):
            raise ContentBundleError(
                "content-bundle-history.json: unsafe manifest path"
            )
        stored = _read_json(
            root / "docs" / "data" / relative, "historical bundle manifest"
        )
        validate_manifest(stored)
        if _history_entry(stored) != entry:
            raise ContentBundleError(
                f"historical manifest disagrees with history entry: {relative}"
            )
        history_manifests.append(stored)
    if baseline is not None and all(
        item["bundle_id"] != baseline["bundle_id"] for item in history_manifests
    ):
        raise ContentBundleError("current bundle is missing from append-only history")
    if all(item["bundle_id"] != candidate["bundle_id"] for item in history_manifests):
        history_manifests.append(candidate)
    validate_schema_migrations(
        history_manifests,
        migrations,
        root,
        current_schema_version=BUNDLE_SCHEMA_VERSION,
    )

    if baseline is None or baseline["bundle_id"] != candidate["bundle_id"]:
        report_baseline = baseline
        previous_bundle_id = baseline.get("bundle_id") if baseline else None
    else:
        previous_bundle_id = current_pointer.get("previous_bundle_id")
        if previous_bundle_id is None:
            report_baseline = None
        else:
            prior_manifest = next(
                (
                    item
                    for item in history_manifests
                    if item["bundle_id"] == previous_bundle_id
                ),
                None,
            )
            if prior_manifest is None:
                raise ContentBundleError(
                    "previous content bundle is missing from append-only history"
                )
            report_baseline = prior_manifest
    report = compare_manifests(
        report_baseline,
        candidate,
        retained_bundle_ids=[manifest["bundle_id"] for manifest in history_manifests],
    )
    compatibility = _content_compatibility_report(
        history_manifests, candidate, compatibility_decisions
    )
    if compatibility is not None:
        report["content_compatibility"] = compatibility
    _write_atomic(manifest_path, manifest_bytes(candidate), immutable=True)
    current = {
        "schema_version": 1,
        "bundle_id": candidate["bundle_id"],
        "manifest_path": f"content-bundles/{digest}.json",
        "previous_bundle_id": previous_bundle_id,
    }
    updated_entries = [*prior_history]
    candidate_entry = _history_entry(candidate)
    if candidate_entry not in updated_entries:
        updated_entries.append(candidate_entry)
    updated_entries.sort(key=lambda entry: entry["bundle_id"])
    history_doc = {"schema_version": 1, "bundles": updated_entries}
    _write_atomic(history_path, manifest_bytes(history_doc))
    _write_atomic(current_path, manifest_bytes(current))
    _write_atomic(root / REPORT_PATH.relative_to(ROOT), manifest_bytes(report))
    return report


def check_bundle(root: Path = ROOT) -> dict[str, Any]:
    (
        _,
        _,
        bundle_dir,
        current_path,
        history_path,
        compatibility_path,
        migrations_path,
    ) = _project_inputs(root)
    candidate = _expected_bundle(root)
    validate_manifest(candidate)
    if not current_path.is_file() or not history_path.is_file():
        raise ContentBundleError(
            "content bundle records are missing; run scripts/content_bundle.py --write"
        )
    current = _read_json(current_path, "content-bundle-current.json")
    expected_current = {
        "schema_version": 1,
        "bundle_id": candidate["bundle_id"],
        "manifest_path": f"content-bundles/{_manifest_id(candidate)}.json",
        "previous_bundle_id": current.get("previous_bundle_id"),
    }
    if current != expected_current:
        raise ContentBundleError(
            "current content bundle is stale; regenerate and review the bundle update"
        )

    history = _read_json(history_path, "content-bundle-history.json")
    if history.get("schema_version") != 1 or not isinstance(
        history.get("bundles"), list
    ):
        raise ContentBundleError("content-bundle-history.json: invalid schema")
    entries = history["bundles"]
    for entry in entries:
        if not isinstance(entry, dict) or set(entry) != {
            "bundle_id",
            "manifest_path",
            "content_sha256",
        }:
            raise ContentBundleError(
                "content-bundle-history.json: malformed bundle entry"
            )
        if (
            not isinstance(entry["bundle_id"], str)
            or not entry["bundle_id"].startswith("sha256:")
            or not isinstance(entry["content_sha256"], str)
            or HEX_64.fullmatch(entry["content_sha256"]) is None
        ):
            raise ContentBundleError(
                "content-bundle-history.json: invalid bundle hashes"
            )
        if (
            not isinstance(entry["manifest_path"], str)
            or Path(entry["manifest_path"]).is_absolute()
            or ".." in Path(entry["manifest_path"]).parts
            or "\\" in entry["manifest_path"]
        ):
            raise ContentBundleError(
                "content-bundle-history.json: unsafe manifest path"
            )
    if entries != sorted(entries, key=lambda entry: entry.get("bundle_id", "")):
        raise ContentBundleError(
            "content-bundle-history.json: entries must be sorted by bundle_id"
        )
    manifests: list[dict[str, Any]] = []
    seen_ids: set[str] = set()
    for entry in entries:
        if not isinstance(entry, dict) or set(entry) != {
            "bundle_id",
            "manifest_path",
            "content_sha256",
        }:
            raise ContentBundleError(
                "content-bundle-history.json: malformed bundle entry"
            )
        relative = entry["manifest_path"]
        if (
            not isinstance(relative, str)
            or Path(relative).is_absolute()
            or ".." in Path(relative).parts
            or "\\" in relative
        ):
            raise ContentBundleError(
                "content-bundle-history.json: unsafe manifest path"
            )
        stored_path = root / "docs" / "data" / relative
        stored = _read_json(stored_path, "historical bundle manifest")
        validate_manifest(stored)
        if _history_entry(stored) != entry:
            raise ContentBundleError(
                f"historical manifest disagrees with history entry: {relative}"
            )
        if stored["bundle_id"] in seen_ids:
            raise ContentBundleError("content-bundle-history.json: duplicate bundle ID")
        seen_ids.add(stored["bundle_id"])
        manifests.append(stored)
    if candidate["bundle_id"] not in seen_ids:
        raise ContentBundleError("current bundle is missing from append-only history")
    previous_id = current.get("previous_bundle_id")
    baseline = None
    if previous_id is not None:
        if previous_id not in seen_ids:
            raise ContentBundleError(
                "previous content bundle is missing from append-only history"
            )
        baseline_entry = next(
            entry for entry in entries if entry["bundle_id"] == previous_id
        )
        baseline = _read_json(
            root / "docs" / "data" / baseline_entry["manifest_path"],
            "previous bundle manifest",
        )
    actual_paths = {path.name for path in bundle_dir.glob("*.json")}
    expected_paths = {Path(entry["manifest_path"]).name for entry in entries}
    if actual_paths != expected_paths:
        raise ContentBundleError(
            "content-bundles directory and append-only history disagree"
        )
    compatibility_decisions = _load_compatibility(compatibility_path, root)
    migrations = _load_migrations(migrations_path)
    validate_schema_migrations(
        manifests,
        migrations,
        root,
        current_schema_version=BUNDLE_SCHEMA_VERSION,
    )
    report = compare_manifests(
        baseline,
        candidate,
        retained_bundle_ids=seen_ids,
    )
    compatibility = _content_compatibility_report(
        manifests, candidate, compatibility_decisions
    )
    if compatibility is not None:
        report["content_compatibility"] = compatibility
    report_path = root / REPORT_PATH.relative_to(ROOT)
    stored_report = _read_json(report_path, "P01-10 content update report")
    if stored_report != report:
        raise ContentBundleError("P01-10 content update report is stale")
    if compatibility is not None and compatibility["status"] == "blocked":
        blockers = [
            pair
            for pair in compatibility["pairs"]
            if pair["status"] in {"unreviewed", "incompatible"}
        ]
        raise ContentBundleError(
            "content compatibility blocks this bundle update: "
            + json.dumps(blockers, sort_keys=True)
        )
    return report


def run_migration_tests(root: Path = ROOT) -> int:
    """Run every test file declared by the content migration registry."""
    *_, migrations_path = _project_inputs(root)
    migrations = _load_migrations(migrations_path)
    validate_schema_migrations([], migrations, root)
    test_paths = sorted(
        {path for migration in migrations for path in migration["tests"]}
    )
    if not test_paths:
        print("No content schema migrations are registered; no migration tests to run.")
        return 0

    try:
        import pytest
    except ImportError as exc:
        raise ContentBundleError(
            "pytest is required to run registered content migration tests"
        ) from exc
    return int(pytest.main(test_paths))


def run_compatibility_tests(root: Path = ROOT) -> int:
    """Run test files attached to exact retained-bundle compatibility decisions."""
    _, _, _, _, _, compatibility_path, _ = _project_inputs(root)
    decisions = _load_compatibility(compatibility_path, root)
    test_paths = sorted({path for decision in decisions for path in decision["tests"]})
    if not test_paths:
        print("No content compatibility decisions are registered; no tests to run.")
        return 0

    try:
        import pytest
    except ImportError as exc:
        raise ContentBundleError(
            "pytest is required to run registered content compatibility tests"
        ) from exc
    return int(pytest.main(test_paths))


def main(argv: Sequence[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    action = parser.add_mutually_exclusive_group()
    action.add_argument(
        "--write",
        action="store_true",
        help="append a content bundle and update the current pointer",
    )
    action.add_argument(
        "--check", action="store_true", help="verify the generated bundle records"
    )
    action.add_argument(
        "--test-migrations",
        action="store_true",
        help="run test files declared by the schema migration registry",
    )
    action.add_argument(
        "--test-compatibility",
        action="store_true",
        help="run test files declared by content compatibility decisions",
    )
    parser.add_argument(
        "--root",
        type=Path,
        default=ROOT,
        help="project root (defaults to this checkout)",
    )
    args = parser.parse_args(argv)
    if args.test_compatibility:
        try:
            return run_compatibility_tests(args.root)
        except (ContentBundleError, OSError) as exc:
            print(f"content_bundle: {exc}", file=sys.stderr)
            return 1
    if args.test_migrations:
        try:
            return run_migration_tests(args.root)
        except (ContentBundleError, OSError) as exc:
            print(f"content_bundle: {exc}", file=sys.stderr)
            return 1
    try:
        report = write_bundle(args.root) if args.write else check_bundle(args.root)
    except (ContentBundleError, OSError) as exc:
        print(f"content_bundle: {exc}", file=sys.stderr)
        return 1
    action_name = "write" if args.write else "check"
    compatibility = report.get("content_compatibility")
    if args.write and compatibility and compatibility["status"] == "blocked":
        print(
            "content-bundle --write: report generated; content compatibility blocks CI",
            file=sys.stderr,
        )
        return 1
    print(
        f"content-bundle --{action_name}: OK; {report['status']}; "
        f"{report['candidate_bundle_id']}"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
