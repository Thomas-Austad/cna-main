"""P00-06 checks the imported case register and task-to-issue requirement chain."""

from __future__ import annotations

import json

import pytest
from traceability import (
    BACKLOG_PATH,
    DRAFT_DIR,
    MANIFEST_PATH,
    read_rows,
    validate,
    validate_task_mapping,
)


def test_P00_06_register_and_task_issue_links_are_complete() -> None:
    tasks, cases, dispositions = validate()
    assert (tasks, cases) == (145, 1736)
    assert dispositions == {"restated": 1572, "omitted": 164}


def test_P00_06_duplicate_issue_link_is_rejected() -> None:
    rows = read_rows(BACKLOG_PATH)
    rows[1]["issue_url"] = rows[0]["issue_url"]
    manifest = json.loads(MANIFEST_PATH.read_text(encoding="utf-8"))

    with pytest.raises(ValueError, match="duplicate GitHub issue number"):
        validate_task_mapping(rows, DRAFT_DIR, int(manifest["work_items"]))
