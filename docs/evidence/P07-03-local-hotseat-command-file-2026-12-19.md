# P07-03 local hotseat command-file handoff

- Issues: [#88](https://github.com/Thomas-Austad/cna-main/issues/88), cross-referenced with [#86](https://github.com/Thomas-Austad/cna-main/issues/86).
- Public starting point: `6070d8fe47607b222c9f8e9b8539540c5fc81bc2`; Actions run `50494059209` passed on Windows and Ubuntu.
- Scope: connect the existing side-scoped hotseat setup view to one explicitly selected first-line truck split. The client prepares a downloadable JSON command file and labels it unapplied. It does not save, run a command, access a save path, or communicate with a service.

## Runtime binding and validation

The compiled `source-hotseat-view` continues to reopen the durable setup save and reverify the source contract. Its v5 projection adds a `session_binding` composed from that verified scenario and mode, contract digest, content-bundle identity, immutable policy fingerprint, current committed-save digest, and generation number. The client parser accepts only the exact v5 binding shape for command preparation, and the command builder only emits a value from an offered, unrecorded split.

The compiled `source-hotseat-apply-command` accepts a single file capped at 8 KiB. Serde rejects unknown fields in the command and binding. The runtime re-verifies the contract and reopens the save, recomputes the binding, and requires an exact current-generation match. It checks the requirement is a verified first-line truck split, then passes the actor, requirement, value and current version through the existing `apply_setup_record` path. That policy enforces ownership, legal value, sequencing, idempotency and durable publication. The imported file conveys no identity or authorization; the UI is a local handoff filter and the runtime is authoritative.

Example command shape (all values are supplied by the compiled projection and explicit UI choice):

```text
cna-headless session source-hotseat-view --save-dir <save> --contract <verified-contract> --scenario <scenario-id> --mode <mode> --viewer-side <axis|cw>
cna-headless session source-hotseat-apply-command --save-dir <save> --contract <verified-contract> --scenario <scenario-id> --mode <mode> --command-file <downloaded-command.json>
```

The browser prepares the file only. A user runs the compiled command separately; the save changes only after the runtime accepts the current command.

## Evidence and limits

The compiled integration produces the verified view from the source-backed test catalog, passes it through the actual client parser/command builder, writes the resulting command to a disposable file, and invokes the compiled apply path. It proves separate-process reopen of the accepted record and byte-identical rejection for a wrong-side actor, stale snapshot digest, mixed mode, unknown command field, duplicate request ID, and existing invalid/duplicate/stale record cases. Client tests exercise the command builder's explicit-side, exact-offer and binding checks. All fixture values are synthetic; no scenario data was copied into tests or documentation.

Local checks passed: 13 client tests; the focused compiled first-line-truck session integration (1 test); Rust formatting and `git diff --check`. The full client build was not run locally because `client/node_modules` is absent and available disk headroom was insufficient for a safe `npm ci`. Exact-SHA Windows/Ubuntu CI is required for the TypeScript production build and complete repository checks.

The UI clears its snapshot, current radio choice and prepared indicator on side change or file reload. It continues to show the other side only as file-reported coarse readiness and does not treat a local snapshot as authentication. The command path changes one setup record only. It does not enable Start, validate the complete scenario, or represent an active game turn. #86 and #88 remain open; their original acceptance criteria are not met by this increment.
