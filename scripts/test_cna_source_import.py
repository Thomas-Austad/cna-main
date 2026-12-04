"""P00-02 tests for the clean-checkout source import entry point."""

from __future__ import annotations

import csv
import hashlib
import json
import shutil
import subprocess
import sys
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
BACKLOG_SCRIPT = ROOT / "scripts/cna_backlog.py"
IMPORT_SCRIPT = ROOT / "scripts/cna_source_import.py"
SOURCE_NAME = "cna-main.zip"
PRINT_NAME = "Campaign_for_North_Africa_Print_and_Play.zip"
SOURCE_FILES = {
    "LICENSE": b"source license\n",
    "LICENSE-CODE": b"code license\n",
    "LICENSE-DATA": b"data license\n",
    "LICENSE-TEXT": b"text license\n",
    "ATTRIBUTION.md": b"source attribution\n",
    "data/README.md": b"data provenance\n",
    "src/main.py": b"print('test fixture')\n",
    "tools/check.py": b"print('check fixture')\n",
}
REQUIRED_NOTICES = [
    "LICENSE",
    "LICENSE-CODE",
    "LICENSE-DATA",
    "LICENSE-TEXT",
    "ATTRIBUTION.md",
    "data/README.md",
]


def _object_sha1(kind: str, body: bytes) -> bytes:
    return hashlib.sha1(f"{kind} {len(body)}\0".encode() + body).digest()


def _git_tree_sha1(files: dict[str, bytes]) -> str:
    tree: dict[str, object] = {}
    for path, data in files.items():
        parts = path.split("/")
        node = tree
        for part in parts[:-1]:
            child = node.setdefault(part, {})
            assert isinstance(child, dict)
            node = child
        node[parts[-1]] = hashlib.sha1(f"blob {len(data)}\0".encode() + data).digest()

    def digest(node: dict[str, object]) -> bytes:
        entries: list[tuple[bytes, bytes]] = []
        for name, value in node.items():
            if isinstance(value, dict):
                mode = b"40000"
                sort_name = f"{name}/".encode()
                object_id = digest(value)
            else:
                mode = b"100644"
                sort_name = name.encode()
                object_id = value
            entries.append((sort_name, mode + b" " + name.encode() + b"\0" + object_id))
        body = b"".join(entry for _, entry in sorted(entries, key=lambda item: item[0]))
        return _object_sha1("tree", body)

    return digest(tree).hex()


def _create_project(tmp_path: Path) -> tuple[Path, Path, dict[str, bytes]]:
    project = tmp_path / "project"
    scripts = project / "scripts"
    scripts.mkdir(parents=True)
    shutil.copyfile(BACKLOG_SCRIPT, scripts / "cna_backlog.py")
    shutil.copyfile(IMPORT_SCRIPT, scripts / "cna_source_import.py")
    evidence = project / "docs/evidence"
    evidence.mkdir(parents=True)
    planning = project / "docs/planning"
    planning.mkdir(parents=True)
    source_zip = tmp_path / "inputs" / SOURCE_NAME
    print_zip = tmp_path / "inputs" / PRINT_NAME
    source_zip.parent.mkdir(parents=True)

    ledger_path = evidence / "P00-02-source-file-hashes.csv"
    with ledger_path.open("w", encoding="utf-8", newline="") as ledger:
        writer = csv.DictWriter(
            ledger,
            fieldnames=["path", "size_bytes", "sha256", "git_blob_sha1", "git_mode"],
            lineterminator="\n",
        )
        writer.writeheader()
        for path, data in sorted(SOURCE_FILES.items()):
            writer.writerow(
                {
                    "path": path,
                    "size_bytes": len(data),
                    "sha256": hashlib.sha256(data).hexdigest(),
                    "git_blob_sha1": hashlib.sha1(
                        f"blob {len(data)}\0".encode() + data
                    ).hexdigest(),
                    "git_mode": "100644",
                }
            )

    with zipfile.ZipFile(source_zip, "w", compression=zipfile.ZIP_DEFLATED) as archive:
        archive.writestr("cna-main/", b"")
        directories = sorted(
            {
                "/".join(parts[:index])
                for path in SOURCE_FILES
                for parts in [path.split("/")]
                for index in range(1, len(parts))
            }
        )
        for directory in directories:
            archive.writestr(f"cna-main/{directory}/", b"")
        for path, data in sorted(SOURCE_FILES.items()):
            archive.writestr(f"cna-main/{path}", data)

    with zipfile.ZipFile(print_zip, "w", compression=zipfile.ZIP_DEFLATED) as archive:
        for page in range(1, 24):
            archive.writestr(f"reference/page-{page:02}.pdf", b"%PDF-1.4\n%%EOF\n")

    ledger_bytes = ledger_path.read_bytes()
    manifest = {
        "inputs": {
            SOURCE_NAME: hashlib.sha256(source_zip.read_bytes()).hexdigest(),
            PRINT_NAME: hashlib.sha256(print_zip.read_bytes()).hexdigest(),
        },
        "source_commit": "c" * 40,
        "source_tree_sha1": _git_tree_sha1(SOURCE_FILES),
        "source_archive_root": "cna-main",
        "source_file_hashes_sha256": hashlib.sha256(ledger_bytes).hexdigest(),
        "source_file_count": len(SOURCE_FILES),
        "source_total_bytes": sum(map(len, SOURCE_FILES.values())),
        "source_required_notices": REQUIRED_NOTICES,
        "pdf_count": 23,
    }
    (planning / "Audit_Manifest.json").write_text(
        json.dumps(manifest, indent=2) + "\n", encoding="utf-8"
    )
    return project, source_zip.parent, dict(SOURCE_FILES)


def _run(
    project: Path, command: str, input_dir: Path | None = None
) -> subprocess.CompletedProcess[str]:
    args = [sys.executable, str(project / "scripts/cna_backlog.py"), command]
    if input_dir is not None:
        args.append(str(input_dir))
    return subprocess.run(
        args, cwd=project, capture_output=True, text=True, check=False
    )


def _update_source_pin(project: Path, source_zip: Path) -> None:
    manifest_path = project / "docs/planning/Audit_Manifest.json"
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    manifest["inputs"][SOURCE_NAME] = hashlib.sha256(
        source_zip.read_bytes()
    ).hexdigest()
    manifest_path.write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")


def test_import_command_populates_exact_notice_preserving_source(
    tmp_path: Path,
) -> None:
    project, inputs, files = _create_project(tmp_path)
    print_before = hashlib.sha256((inputs / PRINT_NAME).read_bytes()).hexdigest()

    result = _run(project, "import-source", inputs)

    assert result.returncode == 0, result.stderr
    destination = project / "vendor/cna"
    assert {
        path.relative_to(destination).as_posix()
        for path in destination.rglob("*")
        if path.is_file()
    } == set(files)
    for relative, expected in files.items():
        assert (destination / relative).read_bytes() == expected
    assert not list(destination.rglob("*.pdf"))
    assert (
        hashlib.sha256((inputs / PRINT_NAME).read_bytes()).hexdigest() == print_before
    )
    verified = _run(project, "verify-source")
    assert verified.returncode == 0, verified.stderr
    assert "Verified 8 source files" in verified.stdout


def test_import_command_is_idempotent_without_overwriting_source(
    tmp_path: Path,
) -> None:
    project, inputs, files = _create_project(tmp_path)
    first = _run(project, "import-source", inputs)
    assert first.returncode == 0, first.stderr
    before = {path: (project / "vendor/cna" / path).read_bytes() for path in files}

    second = _run(project, "import-source", inputs)

    assert second.returncode == 0, second.stderr
    assert "already present and verified" in second.stdout
    assert {
        path: (project / "vendor/cna" / path).read_bytes() for path in files
    } == before


def test_verify_source_ignores_but_does_not_remove_python_caches(
    tmp_path: Path,
) -> None:
    project, inputs, _ = _create_project(tmp_path)
    imported = _run(project, "import-source", inputs)
    assert imported.returncode == 0, imported.stderr
    cache_file = project / "vendor/cna/src/__pycache__/main.cpython-312.pyc"
    cache_file.parent.mkdir()
    cache_file.write_bytes(b"generated cache")
    pytest_cache = project / "vendor/cna/.pytest_cache/CACHEDIR.TAG"
    pytest_cache.parent.mkdir()
    pytest_cache.write_text("generated pytest cache", encoding="utf-8")

    result = _run(project, "verify-source")

    assert result.returncode == 0, result.stderr
    assert cache_file.read_bytes() == b"generated cache"
    assert pytest_cache.read_text(encoding="utf-8") == "generated pytest cache"


def test_missing_source_archive_fails_before_creating_vendor(tmp_path: Path) -> None:
    project, inputs, _ = _create_project(tmp_path)
    (inputs / SOURCE_NAME).unlink()

    result = _run(project, "import-source", inputs)

    assert result.returncode == 1
    assert f"Missing or unsafe input archive: {SOURCE_NAME}" in result.stderr
    assert not (project / "vendor").exists()


def test_missing_print_archive_fails_before_creating_vendor(tmp_path: Path) -> None:
    project, inputs, _ = _create_project(tmp_path)
    (inputs / PRINT_NAME).unlink()

    result = _run(project, "import-source", inputs)

    assert result.returncode == 1
    assert f"Missing or unsafe input archive: {PRINT_NAME}" in result.stderr
    assert not (project / "vendor").exists()


def test_tampered_archives_fail_before_creating_vendor(tmp_path: Path) -> None:
    project, inputs, _ = _create_project(tmp_path)
    source = inputs / SOURCE_NAME
    source.write_bytes(source.read_bytes()[:-1] + b"x")

    source_result = _run(project, "import-source", inputs)

    assert source_result.returncode == 1
    assert f"SHA-256 mismatch for input archive: {SOURCE_NAME}" in source_result.stderr
    assert not (project / "vendor").exists()

    project, inputs, _ = _create_project(tmp_path / "print-case")
    print_archive = inputs / PRINT_NAME
    print_archive.write_bytes(print_archive.read_bytes()[:-1] + b"x")
    print_result = _run(project, "import-source", inputs)
    assert print_result.returncode == 1
    assert f"SHA-256 mismatch for input archive: {PRINT_NAME}" in print_result.stderr
    assert not (project / "vendor").exists()


def test_existing_destination_is_never_overwritten(tmp_path: Path) -> None:
    project, inputs, _ = _create_project(tmp_path)
    destination = project / "vendor/cna"
    destination.mkdir(parents=True)
    sentinel = destination / "keep.txt"
    sentinel.write_text("user data", encoding="utf-8")

    result = _run(project, "import-source", inputs)

    assert result.returncode == 1
    assert sentinel.read_text(encoding="utf-8") == "user data"
    assert {path.name for path in destination.iterdir()} == {"keep.txt"}


def test_tampered_existing_source_is_reported_and_preserved(tmp_path: Path) -> None:
    project, inputs, _ = _create_project(tmp_path)
    imported = _run(project, "import-source", inputs)
    assert imported.returncode == 0, imported.stderr
    source_file = project / "vendor/cna/LICENSE"
    source_file.write_text("local change", encoding="utf-8")

    result = _run(project, "import-source", inputs)
    verification = _run(project, "verify-source")

    assert result.returncode == 1
    assert verification.returncode == 1
    assert "SHA-256 mismatch in pinned source tree: LICENSE" in result.stderr
    assert source_file.read_text(encoding="utf-8") == "local change"


def test_member_tampering_fails_even_if_archive_hash_is_re_pinned(
    tmp_path: Path,
) -> None:
    project, inputs, _ = _create_project(tmp_path)
    source_zip = inputs / SOURCE_NAME
    replacement = inputs / "replacement.zip"
    with (
        zipfile.ZipFile(source_zip) as source,
        zipfile.ZipFile(replacement, "w", compression=zipfile.ZIP_DEFLATED) as changed,
    ):
        for info in source.infolist():
            data = b"" if info.is_dir() else source.read(info)
            if info.filename == "cna-main/LICENSE":
                data = b"tamper license\n"
            changed.writestr(info, data)
    replacement.replace(source_zip)
    _update_source_pin(project, source_zip)

    result = _run(project, "import-source", inputs)

    assert result.returncode == 1
    assert "SHA-256 mismatch in source archive: LICENSE" in result.stderr
    assert not (project / "vendor").exists()


def test_traversal_member_is_rejected_without_writing_outside_vendor(
    tmp_path: Path,
) -> None:
    project, inputs, _ = _create_project(tmp_path)
    source_zip = inputs / SOURCE_NAME
    with zipfile.ZipFile(source_zip, "a", compression=zipfile.ZIP_DEFLATED) as archive:
        archive.writestr("cna-main/../../escape.txt", b"outside")
    _update_source_pin(project, source_zip)

    result = _run(project, "import-source", inputs)

    assert result.returncode == 1
    assert "Unsafe cna-main.zip path" in result.stderr
    assert not (project / "vendor").exists()
    assert not (tmp_path / "escape.txt").exists()
