"""Tests for the isolated Windows portability adaptation of upstream pytest."""

from __future__ import annotations

from pathlib import Path

import pytest
from run_upstream_tests import (
    PATH_ASSERTION,
    PORTABLE_PATH_ASSERTION,
    write_portable_overlap_test,
)


def test_temporary_copy_normalizes_only_the_path_assertion(tmp_path: Path) -> None:
    source = tmp_path / "test_check_overlap.py"
    source.write_text(
        "import pathlib\n" + PATH_ASSERTION + "\n" + "assert 'unchanged'\n",
        encoding="utf-8",
    )

    adapted = write_portable_overlap_test(source, tmp_path)

    assert adapted.parent == tmp_path
    text = adapted.read_text(encoding="utf-8")
    assert text.count(PORTABLE_PATH_ASSERTION) == 1
    assert "assert 'unchanged'" in text
    adapted.unlink()


def test_temporary_copy_fails_closed_if_upstream_assertion_changes(
    tmp_path: Path,
) -> None:
    source = tmp_path / "test_check_overlap.py"
    source.write_text("assert True\n", encoding="utf-8")

    with pytest.raises(RuntimeError, match="upstream overlap test changed"):
        write_portable_overlap_test(source, tmp_path)
