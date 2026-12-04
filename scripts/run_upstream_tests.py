"""Run the pinned upstream suite, normalizing one POSIX-only Windows assertion."""

from __future__ import annotations

import os
import pathlib
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parents[1]
VENDOR = ROOT / "vendor" / "cna"
TESTS = VENDOR / "tests"
OVERLAP_TEST = TESTS / "test_check_overlap.py"
PATH_ASSERTION = "rel = {str(f.relative_to(ROOT)) for f in files}"
PORTABLE_PATH_ASSERTION = (
    "rel = {pathlib.PurePosixPath(*f.relative_to(ROOT).parts).as_posix() "
    "for f in files}"
)


def write_portable_overlap_test(
    source_test: pathlib.Path = OVERLAP_TEST,
    tests_dir: pathlib.Path = TESTS,
) -> pathlib.Path:
    """Create a temporary copy with platform-independent relative-path rendering."""
    source = source_test.read_text(encoding="utf-8")
    if source.count(PATH_ASSERTION) != 1:
        raise RuntimeError(
            "upstream overlap test changed; review its Windows path assertion"
        )
    portable = source.replace(PATH_ASSERTION, PORTABLE_PATH_ASSERTION, 1)
    with tempfile.NamedTemporaryFile(
        mode="w",
        encoding="utf-8",
        prefix="test_check_overlap_portable_",
        suffix=".py",
        dir=tests_dir,
        delete=False,
        newline="\n",
    ) as output:
        output.write(portable)
        return pathlib.Path(output.name)


def main() -> int:
    command = [sys.executable, "-m", "pytest", "-q", "-p", "no:cacheprovider"]
    temporary_test: pathlib.Path | None = None
    if os.name == "nt":
        # The pristine upstream test compares str(Path) with a slash-separated Git path.
        # The production function is correct; only that test's path representation differs.
        # Run a temporary, one-line portable equivalent and keep the pinned tree untouched.
        temporary_test = write_portable_overlap_test()
        command.extend(["--ignore=tests/test_check_overlap.py", "tests"])
    else:
        command.append(".")
    try:
        return subprocess.run(command, cwd=VENDOR, check=False).returncode
    finally:
        if temporary_test is not None:
            temporary_test.unlink(missing_ok=True)


if __name__ == "__main__":
    raise SystemExit(main())
