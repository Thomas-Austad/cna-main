"""Verify and import the pinned upstream CNA source snapshot."""

from __future__ import annotations

import csv
import ctypes
import errno
import hashlib
import json
import os
import re
import stat
import sys
import tempfile
import unicodedata
import zipfile
from dataclasses import dataclass
from pathlib import Path, PurePosixPath
from typing import Any

SOURCE_ARCHIVE = "cna-main.zip"
PRINT_ARCHIVE = "Campaign_for_North_Africa_Print_and_Play.zip"
LEDGER_PATH = Path("docs/evidence/P00-02-source-file-hashes.csv")
VENDOR_PATH = Path("vendor/cna")
LEDGER_FIELDS = ["path", "size_bytes", "sha256", "git_blob_sha1", "git_mode"]
SHA256_RE = re.compile(r"^[0-9a-f]{64}$")
SHA1_RE = re.compile(r"^[0-9a-f]{40}$")
WINDOWS_RESERVED = {"con", "prn", "aux", "nul"} | {
    f"{prefix}{number}" for prefix in ("com", "lpt") for number in range(1, 10)
}
TRANSIENT_CACHE_DIRS = {"__pycache__", ".pytest_cache", ".ruff_cache"}
TRANSIENT_CACHE_SUFFIXES = {".pyc", ".pyo"}


class SourceImportError(ValueError):
    """A pinned input or source-tree integrity check failed."""


@dataclass(frozen=True)
class SourceFile:
    path: str
    size_bytes: int
    sha256: str
    git_blob_sha1: str
    git_mode: str


def _sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def _sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as source:
        for block in iter(lambda: source.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def _git_blob_sha1(data: bytes) -> str:
    header = f"blob {len(data)}\0".encode("ascii")
    return hashlib.sha1(header + data, usedforsecurity=False).hexdigest()


def _safe_path(value: str, *, label: str) -> str:
    if not value or "\\" in value or "\0" in value or value.startswith("/"):
        raise SourceImportError(f"Unsafe {label} path: {value!r}")
    if unicodedata.normalize("NFC", value) != value:
        raise SourceImportError(f"Non-normalized {label} path: {value!r}")
    parts = value.split("/")
    if any(part in {"", ".", ".."} for part in parts):
        raise SourceImportError(f"Unsafe {label} path: {value!r}")
    for part in parts:
        if part.endswith((" ", ".")) or any(
            ord(char) < 32 or char in '<>:"|?*' for char in part
        ):
            raise SourceImportError(f"Unsafe {label} path segment: {part!r}")
        if part.split(".", 1)[0].casefold() in WINDOWS_RESERVED:
            raise SourceImportError(f"Reserved {label} path segment: {part!r}")
    path = PurePosixPath(value)
    if path.as_posix() != value:
        raise SourceImportError(f"Non-normalized {label} path: {value!r}")
    return value


def _load_manifest(project_root: Path) -> dict[str, Any]:
    manifest_path = project_root / "docs/planning/Audit_Manifest.json"
    try:
        manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as error:
        raise SourceImportError(f"Cannot read source manifest: {error}") from error
    if not isinstance(manifest, dict):
        raise SourceImportError("Source manifest must be a JSON object")
    inputs = manifest.get("inputs")
    if not isinstance(inputs, dict):
        raise SourceImportError("Source manifest is missing archive pins")
    for name in (SOURCE_ARCHIVE, PRINT_ARCHIVE):
        digest = inputs.get(name)
        if not isinstance(digest, str) or SHA256_RE.fullmatch(digest) is None:
            raise SourceImportError(
                f"Source manifest has an invalid SHA-256 pin for {name}"
            )
    for key in ("source_commit", "source_tree_sha1"):
        value = manifest.get(key)
        if not isinstance(value, str) or SHA1_RE.fullmatch(value) is None:
            raise SourceImportError(f"Source manifest has an invalid {key}")
    root = manifest.get("source_archive_root")
    if (
        not isinstance(root, str)
        or _safe_path(root, label="source archive root") != root
    ):
        raise SourceImportError("Source manifest has an invalid archive root")
    ledger_hash = manifest.get("source_file_hashes_sha256")
    if not isinstance(ledger_hash, str) or SHA256_RE.fullmatch(ledger_hash) is None:
        raise SourceImportError(
            "Source manifest has an invalid source-file ledger hash"
        )
    if (
        not isinstance(manifest.get("source_file_count"), int)
        or manifest["source_file_count"] < 1
    ):
        raise SourceImportError("Source manifest has an invalid source-file count")
    if (
        not isinstance(manifest.get("source_total_bytes"), int)
        or manifest["source_total_bytes"] < 0
    ):
        raise SourceImportError("Source manifest has an invalid source byte count")
    notices = manifest.get("source_required_notices")
    if not isinstance(notices, list) or not all(
        isinstance(item, str) for item in notices
    ):
        raise SourceImportError("Source manifest has an invalid required-notices list")
    return manifest


def _git_tree_sha1(files: dict[str, SourceFile]) -> str:
    root: dict[str, Any] = {}
    folded_nodes: dict[str, tuple[str, str]] = {}
    for item in files.values():
        node = root
        parts = item.path.split("/")
        prefix_parts: list[str] = []
        for index, part in enumerate(parts):
            prefix_parts.append(part)
            prefix = "/".join(prefix_parts)
            kind = "file" if index == len(parts) - 1 else "directory"
            folded = prefix.casefold()
            previous = folded_nodes.get(folded)
            if previous is not None and previous != (prefix, kind):
                raise SourceImportError(
                    f"Case-colliding or conflicting source path: {prefix}"
                )
            folded_nodes[folded] = (prefix, kind)
            if kind == "file":
                continue
            child = node.setdefault(part, {})
            if not isinstance(child, dict):
                raise SourceImportError(
                    f"Source path conflicts with a file: {item.path}"
                )
            node = child
        leaf = parts[-1]
        if leaf in node:
            raise SourceImportError(
                f"Duplicate or conflicting source path: {item.path}"
            )
        node[leaf] = item

    def object_sha1(kind: str, body: bytes) -> bytes:
        header = f"{kind} {len(body)}\0".encode("ascii")
        return hashlib.sha1(header + body, usedforsecurity=False).digest()

    def tree_sha1(tree: dict[str, Any]) -> bytes:
        entries: list[tuple[bytes, bytes]] = []
        for name, value in tree.items():
            if isinstance(value, dict):
                mode = b"40000"
                sort_name = f"{name}/".encode()
                child_sha = tree_sha1(value)
            else:
                mode = value.git_mode.encode("ascii")
                sort_name = name.encode("utf-8")
                child_sha = bytes.fromhex(value.git_blob_sha1)
            entries.append(
                (sort_name, mode + b" " + name.encode("utf-8") + b"\0" + child_sha)
            )
        body = b"".join(entry for _, entry in sorted(entries, key=lambda item: item[0]))
        return object_sha1("tree", body)

    return tree_sha1(root).hex()


def _load_ledger(project_root: Path, manifest: dict[str, Any]) -> dict[str, SourceFile]:
    ledger = project_root / LEDGER_PATH
    try:
        data = ledger.read_bytes()
    except OSError as error:
        raise SourceImportError(f"Cannot read source-file ledger: {error}") from error
    if _sha256_bytes(data) != manifest["source_file_hashes_sha256"]:
        raise SourceImportError(
            "Source-file ledger SHA-256 does not match the manifest"
        )
    try:
        rows = list(csv.DictReader(data.decode("utf-8-sig").splitlines()))
    except (UnicodeDecodeError, csv.Error) as error:
        raise SourceImportError(f"Cannot parse source-file ledger: {error}") from error
    if not rows:
        raise SourceImportError("Source-file ledger is empty")
    files: dict[str, SourceFile] = {}
    folded_paths: set[str] = set()
    total_bytes = 0
    for row_number, row in enumerate(rows, start=2):
        if set(row) != set(LEDGER_FIELDS):
            raise SourceImportError(
                f"Unexpected source-file ledger columns on row {row_number}"
            )
        path = _safe_path(row["path"], label="ledger")
        folded = path.casefold()
        if path in files or folded in folded_paths:
            raise SourceImportError(f"Duplicate or case-colliding ledger path: {path}")
        try:
            size_bytes = int(row["size_bytes"])
        except ValueError as error:
            raise SourceImportError(
                f"Invalid source size on row {row_number}"
            ) from error
        if size_bytes < 0:
            raise SourceImportError(f"Invalid source size on row {row_number}")
        if SHA256_RE.fullmatch(row["sha256"]) is None:
            raise SourceImportError(f"Invalid source SHA-256 on row {row_number}")
        if SHA1_RE.fullmatch(row["git_blob_sha1"]) is None:
            raise SourceImportError(f"Invalid Git blob SHA-1 on row {row_number}")
        if row["git_mode"] not in {"100644", "100755"}:
            raise SourceImportError(f"Unsupported Git file mode on row {row_number}")
        files[path] = SourceFile(
            path=path,
            size_bytes=size_bytes,
            sha256=row["sha256"],
            git_blob_sha1=row["git_blob_sha1"],
            git_mode=row["git_mode"],
        )
        folded_paths.add(folded)
        total_bytes += size_bytes
    if list(files) != sorted(files):
        raise SourceImportError("Source-file ledger paths are not sorted")
    if len(files) != manifest["source_file_count"]:
        raise SourceImportError("Source-file count does not match the manifest")
    if total_bytes != manifest["source_total_bytes"]:
        raise SourceImportError("Source byte count does not match the manifest")
    if _git_tree_sha1(files) != manifest["source_tree_sha1"]:
        raise SourceImportError(
            "Source-file ledger does not produce the pinned Git tree"
        )
    for notice in manifest["source_required_notices"]:
        if _safe_path(notice, label="required notice") not in files:
            raise SourceImportError(
                f"Required source notice is missing from the ledger: {notice}"
            )
    return files


def _archive_members(
    archive: zipfile.ZipFile, *, label: str
) -> tuple[list[zipfile.ZipInfo], set[str]]:
    seen: set[str] = set()
    folded: set[str] = set()
    files: list[zipfile.ZipInfo] = []
    directories: set[str] = set()
    for info in archive.infolist():
        raw_name = info.filename
        is_directory = info.is_dir()
        normalized = (
            raw_name[:-1] if is_directory and raw_name.endswith("/") else raw_name
        )
        if not normalized:
            raise SourceImportError(f"Empty member path in {label}")
        _safe_path(normalized, label=label)
        if normalized in seen or normalized.casefold() in folded:
            raise SourceImportError(
                f"Duplicate or case-colliding member in {label}: {raw_name}"
            )
        seen.add(normalized)
        folded.add(normalized.casefold())
        mode = (info.external_attr >> 16) & 0o177777
        file_type = stat.S_IFMT(mode)
        if is_directory:
            if file_type not in {0, stat.S_IFDIR}:
                raise SourceImportError(
                    f"Non-directory member type in {label}: {raw_name}"
                )
            directories.add(normalized)
        else:
            if file_type not in {0, stat.S_IFREG} or info.flag_bits & 0x1:
                raise SourceImportError(
                    f"Unsafe or encrypted member in {label}: {raw_name}"
                )
            files.append(info)
    return files, directories


def _verify_print_archive(path: Path, manifest: dict[str, Any]) -> None:
    try:
        with zipfile.ZipFile(path) as archive:
            members, _ = _archive_members(archive, label=PRINT_ARCHIVE)
            corrupt = archive.testzip()
    except (OSError, zipfile.BadZipFile, RuntimeError) as error:
        raise SourceImportError(f"Invalid print-reference ZIP: {error}") from error
    if corrupt is not None:
        raise SourceImportError(f"Corrupt print-reference ZIP member: {corrupt}")
    expected_count = manifest.get("pdf_count")
    if not isinstance(expected_count, int) or len(members) != expected_count:
        raise SourceImportError(
            "Print-reference ZIP member count does not match the manifest"
        )
    if any(
        not PurePosixPath(member.filename).suffix.casefold() == ".pdf"
        for member in members
    ):
        raise SourceImportError("Print-reference ZIP must contain PDFs only")


def _verify_source_archive(
    path: Path, manifest: dict[str, Any], files: dict[str, SourceFile]
) -> dict[str, bytes]:
    root_prefix = f"{manifest['source_archive_root']}/"
    try:
        with zipfile.ZipFile(path) as archive:
            members, directories = _archive_members(archive, label=SOURCE_ARCHIVE)
            payloads: dict[str, bytes] = {}
            for info in members:
                if not info.filename.startswith(root_prefix):
                    raise SourceImportError(
                        f"Unexpected source archive root: {info.filename}"
                    )
                relative = info.filename[len(root_prefix) :]
                relative = _safe_path(relative, label=SOURCE_ARCHIVE)
                if relative in payloads:
                    raise SourceImportError(
                        f"Duplicate source archive file: {relative}"
                    )
                expected = files.get(relative)
                if expected is None:
                    raise SourceImportError(
                        f"Unpinned file in source archive: {relative}"
                    )
                if info.file_size != expected.size_bytes:
                    raise SourceImportError(
                        f"Size mismatch in source archive: {relative}"
                    )
                try:
                    data = archive.read(info)
                except (OSError, RuntimeError, zipfile.BadZipFile) as error:
                    raise SourceImportError(
                        f"Cannot read source archive member {relative}: {error}"
                    ) from error
                if (
                    len(data) != expected.size_bytes
                    or _sha256_bytes(data) != expected.sha256
                ):
                    raise SourceImportError(
                        f"SHA-256 mismatch in source archive: {relative}"
                    )
                if _git_blob_sha1(data) != expected.git_blob_sha1:
                    raise SourceImportError(
                        f"Git blob mismatch in source archive: {relative}"
                    )
                payloads[relative] = data
    except (OSError, zipfile.BadZipFile, RuntimeError) as error:
        raise SourceImportError(f"Invalid source ZIP: {error}") from error
    if set(payloads) != set(files):
        missing = sorted(set(files) - set(payloads))
        raise SourceImportError(
            f"Source archive is missing pinned files: {', '.join(missing[:5])}"
        )
    expected_directories = _expected_directories(files)
    for directory in directories:
        if directory == manifest["source_archive_root"]:
            continue
        if not directory.startswith(root_prefix):
            raise SourceImportError(
                f"Unexpected directory in source archive: {directory}"
            )
        relative = directory[len(root_prefix) :]
        if relative not in expected_directories:
            raise SourceImportError(
                f"Unpinned directory in source archive: {directory}"
            )
    return payloads


def _expected_directories(files: dict[str, SourceFile]) -> set[str]:
    return {
        "/".join(parts[:index])
        for path in files
        for parts in [path.split("/")]
        for index in range(1, len(parts))
    }


def _verify_tree(directory: Path, files: dict[str, SourceFile]) -> None:
    if directory.is_symlink() or not directory.is_dir():
        raise SourceImportError(
            f"Pinned source directory is missing or unsafe: {directory}"
        )
    actual_files: dict[str, Path] = {}
    actual_directories: set[str] = set()
    for current, dirnames, filenames in os.walk(directory, followlinks=False):
        current_path = Path(current)
        for name in list(dirnames):
            if name in TRANSIENT_CACHE_DIRS:
                dirnames.remove(name)
                continue
            path = current_path / name
            relative = path.relative_to(directory).as_posix()
            if path.is_symlink() or not path.is_dir():
                raise SourceImportError(f"Unsafe source directory: {relative}")
            actual_directories.add(relative)
        for name in filenames:
            if Path(name).suffix in TRANSIENT_CACHE_SUFFIXES:
                continue
            path = current_path / name
            relative = path.relative_to(directory).as_posix()
            if path.is_symlink() or not stat.S_ISREG(path.lstat().st_mode):
                raise SourceImportError(f"Unsafe source file: {relative}")
            actual_files[relative] = path
    if set(actual_files) != set(files):
        missing = sorted(set(files) - set(actual_files))
        extra = sorted(set(actual_files) - set(files))
        details = []
        if missing:
            details.append(f"missing {', '.join(missing[:5])}")
        if extra:
            details.append(f"unexpected {', '.join(extra[:5])}")
        raise SourceImportError(
            "Pinned source path set mismatch: " + "; ".join(details)
        )
    if actual_directories != _expected_directories(files):
        raise SourceImportError("Pinned source directory set does not match the ledger")
    for relative, expected in files.items():
        path = actual_files[relative]
        data = path.read_bytes()
        if len(data) != expected.size_bytes or _sha256_bytes(data) != expected.sha256:
            raise SourceImportError(
                f"SHA-256 mismatch in pinned source tree: {relative}"
            )
        if _git_blob_sha1(data) != expected.git_blob_sha1:
            raise SourceImportError(
                f"Git blob mismatch in pinned source tree: {relative}"
            )
        executable = bool(path.stat().st_mode & 0o111)
        if executable != (expected.git_mode == "100755"):
            raise SourceImportError(
                f"Git executable mode mismatch in pinned source tree: {relative}"
            )


def verify_source_tree(project_root: Path | str) -> str:
    root = Path(project_root).resolve()
    manifest = _load_manifest(root)
    files = _load_ledger(root, manifest)
    _verify_tree(root / VENDOR_PATH, files)
    return (
        f"Verified {len(files)} source files / {manifest['source_total_bytes']} bytes; "
        f"commit {manifest['source_commit']} tree {manifest['source_tree_sha1']}"
    )


def _rename_no_replace(source: Path, destination: Path) -> None:
    if sys.platform.startswith("linux"):
        libc = ctypes.CDLL(None, use_errno=True)
        renameat2 = getattr(libc, "renameat2", None)
        if renameat2 is None:
            raise SourceImportError(
                "Atomic no-overwrite directory rename is unavailable on Linux"
            )
        renameat2.argtypes = [
            ctypes.c_int,
            ctypes.c_char_p,
            ctypes.c_int,
            ctypes.c_char_p,
            ctypes.c_uint,
        ]
        renameat2.restype = ctypes.c_int
        result = renameat2(
            -100,
            os.fsencode(source),
            -100,
            os.fsencode(destination),
            1,
        )
        if result != 0:
            error_number = ctypes.get_errno()
            if error_number == errno.EEXIST:
                raise FileExistsError(
                    error_number, "destination already exists", destination
                )
            raise OSError(error_number, os.strerror(error_number), destination)
        return
    # Windows os.rename refuses an existing destination; the project targets Windows and Linux.
    os.rename(source, destination)


def import_source(input_directory: Path | str, project_root: Path | str) -> str:
    root = Path(project_root).resolve()
    manifest = _load_manifest(root)
    files = _load_ledger(root, manifest)
    inputs = Path(input_directory).resolve()
    source_archive = inputs / SOURCE_ARCHIVE
    print_archive = inputs / PRINT_ARCHIVE
    for path, name in (
        (source_archive, SOURCE_ARCHIVE),
        (print_archive, PRINT_ARCHIVE),
    ):
        if not path.is_file() or path.is_symlink():
            raise SourceImportError(f"Missing or unsafe input archive: {name}")
        if _sha256_file(path) != manifest["inputs"][name]:
            raise SourceImportError(f"SHA-256 mismatch for input archive: {name}")
    _verify_print_archive(print_archive, manifest)
    payloads = _verify_source_archive(source_archive, manifest, files)
    destination = root / VENDOR_PATH
    vendor_parent = destination.parent
    if vendor_parent.is_symlink():
        raise SourceImportError(f"Unsafe vendor directory: {vendor_parent}")
    if destination.exists():
        _verify_tree(destination, files)
        return (
            f"Source already present and verified: {len(files)} files / "
            f"{manifest['source_total_bytes']} bytes; commit {manifest['source_commit']} "
            f"tree {manifest['source_tree_sha1']}"
        )
    created_vendor_parent = not vendor_parent.exists()
    try:
        vendor_parent.mkdir(parents=True, exist_ok=True)
        if vendor_parent.is_symlink() or not vendor_parent.is_dir():
            raise SourceImportError(f"Unsafe vendor directory: {vendor_parent}")
        with tempfile.TemporaryDirectory(
            prefix=".cna-source-import-", dir=vendor_parent
        ) as temp:
            staging = Path(temp) / "cna"
            staging.mkdir()
            for relative, expected in files.items():
                target = staging.joinpath(*relative.split("/"))
                target.parent.mkdir(parents=True, exist_ok=True)
                target.write_bytes(payloads[relative])
                os.chmod(target, 0o755 if expected.git_mode == "100755" else 0o644)
            _verify_tree(staging, files)
            _rename_no_replace(staging, destination)
        _verify_tree(destination, files)
    except (OSError, SourceImportError):
        if created_vendor_parent:
            try:
                vendor_parent.rmdir()
            except OSError:
                pass
        raise
    return (
        f"Imported {len(files)} source files / {manifest['source_total_bytes']} bytes to "
        f"{destination}; commit {manifest['source_commit']} tree {manifest['source_tree_sha1']}"
    )
