from __future__ import annotations

import argparse
import csv
import json
import re
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PLANNING = ROOT / "docs/planning"
BACKLOG_PATH = PLANNING / "Development_Backlog.csv"
REGISTER_PATH = PLANNING / "Rule_Traceability_Register.csv"
MANIFEST_PATH = PLANNING / "Audit_Manifest.json"
DRAFT_DIR = ROOT / "docs/agent/issue-drafts"
ISSUE_URL = re.compile(r"https://github\.com/Thomas-Austad/cna-main/issues/(\d+)\Z")
TASK_MARKER = re.compile(r"<!-- cna-task:(P\d{2}-\d{2}) -->")
TASK_TITLE = re.compile(r"^# \[(P\d{2}-\d{2})\] .+$", re.MULTILINE)
SOURCE_HEADING = "## Source paths, rule cases, data and errata/rulings"
NEXT_HEADING = "## Prerequisites and gate"
SOURCE_PATH = re.compile(r"`[^`]+/[^`]+`")


def read_rows(path: Path) -> list[dict[str, str]]:
    with path.open(encoding="utf-8-sig", newline="") as stream:
        reader = csv.DictReader(stream)
        if not reader.fieldnames:
            raise ValueError(f"{path.relative_to(ROOT)} has no CSV header")
        rows = list(reader)
    for index, row in enumerate(rows, start=2):
        if None in row:
            raise ValueError(f"{path.relative_to(ROOT)} row {index} has extra fields")
        if any(value is None for value in row.values()):
            raise ValueError(f"{path.relative_to(ROOT)} row {index} has missing fields")
    return rows


def validate_task_mapping(
    tasks: list[dict[str, str]], draft_dir: Path, expected_count: int
) -> int:
    if len(tasks) != expected_count:
        raise ValueError(f"expected {expected_count} backlog tasks, found {len(tasks)}")
    ids = [row["task_id"].strip() for row in tasks]
    if any(not task_id for task_id in ids) or len(set(ids)) != len(ids):
        raise ValueError("backlog task IDs must be nonempty and unique")

    issue_numbers: set[str] = set()
    for task_id, row in zip(ids, tasks, strict=True):
        match = ISSUE_URL.fullmatch(row["issue_url"].strip())
        if match is None:
            raise ValueError(f"{task_id} has no canonical issue URL")
        if match[1] in issue_numbers:
            raise ValueError(f"duplicate GitHub issue number #{match[1]}")
        issue_numbers.add(match[1])

        draft_path = draft_dir / f"{task_id}.md"
        if not draft_path.is_file():
            raise ValueError(f"{task_id} has no local issue draft")
        draft = draft_path.read_text(encoding="utf-8")
        title = TASK_TITLE.search(draft)
        markers = TASK_MARKER.findall(draft)
        if title is None or title[1] != task_id or markers != [task_id]:
            raise ValueError(f"{task_id} has inconsistent issue ID markers")
        if row["action_and_acceptance"].strip() not in draft:
            raise ValueError(f"{task_id} draft lost the canonical product requirement")
        if SOURCE_HEADING not in draft or NEXT_HEADING not in draft:
            raise ValueError(f"{task_id} draft has no source-reference section")
        references = draft.split(SOURCE_HEADING, 1)[1].split(NEXT_HEADING, 1)[0]
        if not SOURCE_PATH.search(references):
            raise ValueError(f"{task_id} has no rule or product source reference")
    return len(tasks)


def validate_rule_register(
    cases: list[dict[str, str]], manifest: dict[str, object]
) -> tuple[int, Counter[str]]:
    expected_count = int(manifest["rule_case_count"])
    if len(cases) != expected_count:
        raise ValueError(f"expected {expected_count} source cases, found {len(cases)}")
    case_ids = [row["case"].strip() for row in cases]
    if any(not case_id for case_id in case_ids) or len(set(case_ids)) != len(case_ids):
        raise ValueError("source case IDs must be nonempty and unique")
    for index, row in enumerate(cases, start=2):
        if not row["source_path"].strip() or not row["source_line"].strip():
            raise ValueError(f"traceability case row {index} lacks source provenance")

    dispositions = Counter(row["source_disposition"].strip() for row in cases)
    expected = {
        "restated": int(manifest["restated_count"]),
        "omitted": int(manifest["omitted_count"]),
    }
    if dispositions != Counter(expected):
        raise ValueError(
            f"source disposition totals differ from manifest: {dict(dispositions)}"
        )
    return len(cases), dispositions


def validate() -> tuple[int, int, Counter[str]]:
    manifest = json.loads(MANIFEST_PATH.read_text(encoding="utf-8"))
    task_count = validate_task_mapping(
        read_rows(BACKLOG_PATH), DRAFT_DIR, int(manifest["work_items"])
    )
    case_count, dispositions = validate_rule_register(
        read_rows(REGISTER_PATH), manifest
    )
    return task_count, case_count, dispositions


def main() -> int:
    parser = argparse.ArgumentParser(
        description="Validate the task-to-issue and rule-source traceability baseline."
    )
    parser.add_argument("command", choices=["validate"])
    parser.parse_args()
    tasks, cases, dispositions = validate()
    print(
        f"Traceability valid: {tasks} task/issue links; {cases} source cases "
        f"({dispositions['restated']} restated, {dispositions['omitted']} omitted)."
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
