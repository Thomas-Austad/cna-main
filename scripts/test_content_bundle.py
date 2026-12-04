"""Deterministic content identity and migration checks for P01-10."""

from __future__ import annotations

import json
import shutil
import subprocess
import sys
from pathlib import Path
from types import SimpleNamespace
from typing import Any

import pytest

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))
import content_bundle as bundle

SOURCE_PIN = {
    "source_commit": "0123456789abcdef0123456789abcdef01234567",
    "source_tree_sha1": "89abcdef0123456789abcdef0123456789abcdef",
}
NOTICES = {
    "LICENSE": "license\n",
    "LICENSE-CODE": "code license\n",
    "LICENSE-DATA": "data license\n",
    "LICENSE-TEXT": "text license\n",
    "ATTRIBUTION.md": "attribution\n",
    "EXTRACTION.md": "provenance\n",
}


def _fixture_vendor(root: Path, *, reverse: bool = False) -> Path:
    vendor = root / "vendor" / "cna"
    files = {
        **NOTICES,
        "data/tables/sample.json": '{"value":1}\n',
        "rules/10-sample.md": "# Rule\n",
        "rulings/R-001.md": "Decision: Option 1.\n",
    }
    items = list(files.items())
    if reverse:
        items.reverse()
    for relative, text in items:
        path = vendor / relative
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8", newline="")
    return vendor


def _project(root: Path) -> None:
    _fixture_vendor(root)
    docs = root / "docs"
    (docs / "planning").mkdir(parents=True)
    (docs / "evidence").mkdir(parents=True)
    (docs / "data").mkdir(parents=True)
    (docs / "planning" / "Audit_Manifest.json").write_text(
        json.dumps(SOURCE_PIN), encoding="utf-8"
    )
    (docs / "data" / "content-bundle-schema-migrations.json").write_text(
        '{"schema_version":1,"migrations":[]}\n', encoding="utf-8"
    )
    (docs / "data" / "content-bundle-compatibility.json").write_text(
        '{"schema_version":1,"decisions":[]}\n', encoding="utf-8"
    )
    (docs / "evidence" / "synthetic-compatibility.md").write_text(
        "Synthetic compatibility test evidence.\n", encoding="utf-8"
    )
    scripts = root / "scripts"
    scripts.mkdir()
    shutil.copyfile(Path(bundle.__file__), scripts / "content_bundle.py")
    (scripts / "test_content_bundle.py").write_text(
        "# Synthetic project compatibility test path.\n", encoding="utf-8"
    )


def _set_compatibility_decision(
    root: Path, source_id: str, target_id: str, status: str
) -> None:
    path = root / "docs/data/content-bundle-compatibility.json"
    document = json.loads(path.read_text(encoding="utf-8"))
    document["decisions"] = [
        decision
        for decision in document["decisions"]
        if (
            decision["from_bundle_id"],
            decision["to_bundle_id"],
        )
        != (source_id, target_id)
    ]
    document["decisions"].append(
        {
            "from_bundle_id": source_id,
            "to_bundle_id": target_id,
            "status": status,
            "reason": f"Synthetic pair disposition: {status}.",
            "evidence": "docs/evidence/synthetic-compatibility.md",
            "tests": ["scripts/test_content_bundle.py"],
        }
    )
    path.write_text(json.dumps(document, indent=2) + "\n", encoding="utf-8")


def _run_ci_bundle_check(root: Path) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        [sys.executable, "scripts/content_bundle.py", "--check"],
        cwd=root,
        capture_output=True,
        check=False,
        text=True,
    )


def test_identical_content_has_fixed_canonical_hash_and_order_independence(
    tmp_path: Path,
) -> None:
    left_root = tmp_path / "left"
    right_root = tmp_path / "right"
    left = _fixture_vendor(left_root)
    right = _fixture_vendor(right_root, reverse=True)

    first = bundle.build_manifest(left, SOURCE_PIN)
    second = bundle.build_manifest(right, SOURCE_PIN)

    assert first == second
    assert first["bundle_schema_version"] == 1
    assert first["summary"] == {"file_count": 9, "total_bytes": 109}
    assert (
        first["content_sha256"]
        == "c2d249bcb0d485fc1cdd96cf22513f3c036ab4b693cf7de8eb3bba02928b9e06"
    )
    assert (
        first["bundle_id"]
        == "sha256:e9ac7755ab0cbdcd7b5701d12188afc5f06d0ee35d19525ce41f6df5a14fad39"
    )


def test_bundle_manifest_detects_tampered_record_and_requires_notices(
    tmp_path: Path,
) -> None:
    manifest = bundle.build_manifest(_fixture_vendor(tmp_path), SOURCE_PIN)
    bundle.validate_manifest(manifest)
    tampered: dict[str, Any] = json.loads(json.dumps(manifest))
    tampered["files"][0]["size_bytes"] += 1
    with pytest.raises(bundle.ContentBundleError, match="content_sha256"):
        bundle.validate_manifest(tampered)

    vendor = tmp_path / "vendor" / "cna"
    (vendor / "LICENSE-TEXT").unlink()
    with pytest.raises(bundle.ContentBundleError, match="LICENSE-TEXT"):
        bundle.build_manifest(vendor, SOURCE_PIN)


def test_manifest_comparison_lists_exact_changes_and_old_bundle_retention(
    tmp_path: Path,
) -> None:
    vendor = _fixture_vendor(tmp_path)
    before = bundle.build_manifest(vendor, SOURCE_PIN)
    changed = vendor / "data" / "tables" / "sample.json"
    changed.write_text('{"value":2}\n', encoding="utf-8", newline="")
    after = bundle.build_manifest(vendor, SOURCE_PIN)

    report = bundle.compare_manifests(
        before, after, retained_bundle_ids={before["bundle_id"]}
    )

    assert report["status"] == "versioned_update"
    assert report["changed_file_count"] == 1
    assert report["changes"][0]["path"] == "data/tables/sample.json"
    assert report["changes"][0]["change"] == "modified"
    assert report["old_bundle_manifest_retained"] is True
    assert (
        report["save_compatibility"]
        == "not_claimed_runtime_save_format_not_yet_implemented"
    )


def test_schema_change_fails_without_a_tested_migration(tmp_path: Path) -> None:
    vendor = _fixture_vendor(tmp_path)
    version_one = bundle.build_manifest(vendor, SOURCE_PIN, schema_version=1)
    version_two = bundle.build_manifest(vendor, SOURCE_PIN, schema_version=2)

    with pytest.raises(bundle.ContentBundleError, match="no tested schema migration"):
        bundle.validate_schema_migrations([version_one, version_two], [], tmp_path)

    migration = tmp_path / "scripts" / "migrate_content_1_2.py"
    test_path = tmp_path / "scripts" / "test_migrate_content_1_2.py"
    migration.parent.mkdir(parents=True)
    migration.write_text("# migration\n", encoding="utf-8")
    test_path.write_text("# migration test\n", encoding="utf-8")
    migrations = [
        {
            "from_version": 1,
            "to_version": 2,
            "path": "scripts/migrate_content_1_2.py",
            "tests": ["scripts/test_migrate_content_1_2.py"],
        }
    ]
    bundle.validate_schema_migrations(
        [version_one, version_two],
        migrations,
        tmp_path,
        current_schema_version=2,
    )


def test_schema_migration_paths_must_exist_and_stay_inside_project(
    tmp_path: Path,
) -> None:
    vendor = _fixture_vendor(tmp_path)
    old = bundle.build_manifest(vendor, SOURCE_PIN, schema_version=1)
    bad = [
        {
            "from_version": 1,
            "to_version": 2,
            "path": "../outside.py",
            "tests": ["scripts/test_migration.py"],
        }
    ]
    with pytest.raises(bundle.ContentBundleError, match="unsafe path"):
        bundle.validate_schema_migrations([old], bad, tmp_path)


def test_registered_migration_tests_are_run_by_the_migration_entry_point(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    _project(tmp_path)
    migration = tmp_path / "scripts" / "migrate_content_1_2.py"
    test_path = tmp_path / "scripts" / "test_migrate_content_1_2.py"
    migration.parent.mkdir(parents=True, exist_ok=True)
    migration.write_text("# migration\n", encoding="utf-8")
    test_path.write_text("# migration test\n", encoding="utf-8")
    registry = tmp_path / "docs/data/content-bundle-schema-migrations.json"
    registry.write_text(
        json.dumps(
            {
                "schema_version": 1,
                "migrations": [
                    {
                        "from_version": 1,
                        "to_version": 2,
                        "path": "scripts/migrate_content_1_2.py",
                        "tests": ["scripts/test_migrate_content_1_2.py"],
                    }
                ],
            }
        ),
        encoding="utf-8",
    )
    calls: list[list[str]] = []

    def fake_pytest_main(paths: list[str]) -> int:
        calls.append(paths)
        return 0

    monkeypatch.setitem(sys.modules, "pytest", SimpleNamespace(main=fake_pytest_main))

    assert bundle.run_migration_tests(tmp_path) == 0
    assert calls == [["scripts/test_migrate_content_1_2.py"]]


def test_registered_compatibility_tests_are_run_by_the_compatibility_entry_point(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    _project(tmp_path)
    _set_compatibility_decision(
        tmp_path,
        f"sha256:{'a' * 64}",
        f"sha256:{'b' * 64}",
        "compatible",
    )
    calls: list[list[str]] = []

    def fake_pytest_main(paths: list[str]) -> int:
        calls.append(paths)
        return 0

    monkeypatch.setitem(sys.modules, "pytest", SimpleNamespace(main=fake_pytest_main))

    assert bundle.run_compatibility_tests(tmp_path) == 0
    assert calls == [["scripts/test_content_bundle.py"]]


def test_write_is_append_only_and_check_detects_source_tamper(tmp_path: Path) -> None:
    _project(tmp_path)
    first_report = bundle.write_bundle(tmp_path)
    assert first_report["status"] == "initial_snapshot"
    assert first_report["old_bundle_manifest_retained"] is None
    bundle.check_bundle(tmp_path)
    current_path = tmp_path / "docs/data/content-bundle-current.json"
    report_path = tmp_path / "docs/evidence/P01-10-content-update-report.json"
    first_current_bytes = current_path.read_bytes()
    first_report_bytes = report_path.read_bytes()
    assert bundle.write_bundle(tmp_path) == first_report
    assert current_path.read_bytes() == first_current_bytes
    assert report_path.read_bytes() == first_report_bytes

    first_history = json.loads(
        (tmp_path / "docs/data/content-bundle-history.json").read_text(encoding="utf-8")
    )
    first_id = first_history["bundles"][0]["bundle_id"]
    old_manifest_path = (
        tmp_path / "docs/data" / first_history["bundles"][0]["manifest_path"]
    )
    old_bytes = old_manifest_path.read_bytes()

    changed = tmp_path / "vendor/cna/data/tables/sample.json"
    changed.write_text('{"value":2}\n', encoding="utf-8", newline="")
    with pytest.raises(bundle.ContentBundleError, match="stale"):
        bundle.check_bundle(tmp_path)
    update = bundle.write_bundle(tmp_path)
    assert update["status"] == "versioned_update"
    assert update["old_bundle_manifest_retained"] is True
    assert update["content_compatibility"]["status"] == "blocked"
    assert update["content_compatibility"]["pairs"][0]["status"] == "unreviewed"
    assert old_manifest_path.read_bytes() == old_bytes

    history = json.loads(
        (tmp_path / "docs/data/content-bundle-history.json").read_text(encoding="utf-8")
    )
    assert len(history["bundles"]) == 2
    assert first_id in {item["bundle_id"] for item in history["bundles"]}
    _set_compatibility_decision(
        tmp_path,
        first_id,
        update["candidate_bundle_id"],
        "compatible",
    )
    resolved_update = bundle.write_bundle(tmp_path)
    assert resolved_update["content_compatibility"]["status"] == "compatible"
    bundle.check_bundle(tmp_path)

    old_manifest_path.write_text("{}\n", encoding="utf-8")
    with pytest.raises(bundle.ContentBundleError, match="schema version"):
        bundle.check_bundle(tmp_path)


def test_incompatible_content_update_fails_ci_until_compatible_control(
    tmp_path: Path,
) -> None:
    _project(tmp_path)
    bundle.write_bundle(tmp_path)
    history_path = tmp_path / "docs/data/content-bundle-history.json"
    history = json.loads(history_path.read_text(encoding="utf-8"))
    old_id = history["bundles"][0]["bundle_id"]

    changed = tmp_path / "vendor/cna/data/tables/sample.json"
    changed.write_text('{"value":2}\n', encoding="utf-8", newline="")
    unreviewed = bundle.write_bundle(tmp_path)
    candidate_id = unreviewed["candidate_bundle_id"]
    assert unreviewed["content_compatibility"]["status"] == "blocked"

    _set_compatibility_decision(tmp_path, old_id, candidate_id, "incompatible")
    incompatible = bundle.write_bundle(tmp_path)
    assert incompatible["content_compatibility"]["status"] == "blocked"
    assert incompatible["content_compatibility"]["pairs"][0]["status"] == "incompatible"

    report_path = tmp_path / "docs/evidence/P01-10-content-update-report.json"
    machine_report = json.loads(report_path.read_text(encoding="utf-8"))
    pair = machine_report["content_compatibility"]["pairs"][0]
    assert machine_report["content_compatibility"]["status"] == "blocked"
    assert pair["from_bundle_id"] == old_id
    assert pair["to_bundle_id"] == candidate_id
    assert pair["status"] == "incompatible"
    blocked_check = _run_ci_bundle_check(tmp_path)
    assert blocked_check.returncode == 1
    assert "content compatibility blocks this bundle update" in blocked_check.stderr

    _set_compatibility_decision(tmp_path, old_id, candidate_id, "compatible")
    addressed = bundle.write_bundle(tmp_path)
    assert addressed["content_compatibility"]["status"] == "compatible"
    compatible_check = _run_ci_bundle_check(tmp_path)
    assert compatible_check.returncode == 0
    assert "content-bundle --check: OK" in compatible_check.stdout


def test_incompatible_schema_update_fails_before_mutating_history(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    _project(tmp_path)
    bundle.write_bundle(tmp_path)
    current_path = tmp_path / "docs/data/content-bundle-current.json"
    history_path = tmp_path / "docs/data/content-bundle-history.json"
    current_before = current_path.read_bytes()
    history_before = history_path.read_bytes()

    monkeypatch.setattr(bundle, "BUNDLE_SCHEMA_VERSION", 2)
    with pytest.raises(bundle.ContentBundleError, match="no tested schema migration"):
        bundle.write_bundle(tmp_path)

    assert current_path.read_bytes() == current_before
    assert history_path.read_bytes() == history_before


def test_untracked_source_symlink_is_rejected(tmp_path: Path) -> None:
    vendor = _fixture_vendor(tmp_path)
    target = vendor / "data/tables/sample.json"
    link = vendor / "data/tables/linked.json"
    try:
        link.symlink_to(target)
    except (NotImplementedError, OSError):
        pytest.skip("symlinks unavailable in this environment")
    with pytest.raises(bundle.ContentBundleError, match="symlink"):
        bundle.build_manifest(vendor, SOURCE_PIN)
