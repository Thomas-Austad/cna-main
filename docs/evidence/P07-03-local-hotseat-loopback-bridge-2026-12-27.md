# P07-03 / #88 — local compiled hotseat bridge — 2026-12-27

- Scope: replace the manual command-file re-import step for already supported
  local hotseat choices. This adds no setup rule, requirement, or Start
  eligibility.
- Baseline: public `main` at `7fddcadba223f22fae85a55730709a48d5e74b2a`.
- Runtime authority: the bridge invokes only the existing compiled
  `source-hotseat-view` and `source-hotseat-apply-command` actions. The Rust
  runtime still verifies source pins, session identity, generation, actor,
  offer, replay and persistence. Browser input cannot select a save path,
  executable, scenario, mode, shell command, or file to read.

## Local boundary

`scripts/local_hotseat_bridge.mjs` binds an ephemeral IPv4 loopback port only.
Its startup arguments fix one existing save directory, verified contract,
scenario, mode, compiled binary and built client directory. Static files are
resolved inside the built directory, including a real-path check against
symlink escape. It serves only the compiled client and two same-origin POST
actions. Requests must match the exact Host, Origin, `Sec-Fetch-Site`, and
per-launch nonce; bodies are bounded JSON with exact outer keys. There is no
CORS allowance or client-controlled filesystem/command argument.

Each apply is serialized, written as a mode-0600 temporary command file outside
the static root, passed as a fixed argument to the compiled validator, removed,
and followed by a fresh compiled view. Runtime failures return a generic
message so local paths or stderr do not appear in the UI. The UI clears the
previous side and pending choices at handoff, shows a submission-pending state,
and shows a recorded state only after the compiled apply and reopened view
succeed. Existing read-only JSON-file mode remains available as a fallback.
Side selection is a local hotseat display handoff, not authentication.

## Acceptance evidence

Using Chromium through Playwright and a disposable save from the pinned public
Graziani's Offensive Land-only contract, the browser loaded the live Axis view,
selected an offered opening-supply location, and applied its existing typed
`player-supply-group-location` command without downloading or re-importing a
file. The UI showed the refreshed recorded state. A separate compiled process
reopened the save, and its full view matched the bridge's refreshed view.
Start remained unavailable.

This browser round trip exercised that one command type. The other existing
command builders use the same direct-apply handler, but their browser flows
were not independently exercised in this checkpoint; their runtime
validators and game-rule behavior were not changed.

Negative requests returned: stale duplicate 409; wrong actor 409; unknown
command field 409; cross-origin, wrong Host, and wrong nonce 403; oversized
body 409; path traversal 400. The saved tree hash was unchanged after all
rejections. Switching to the other side cleared the prior view; the
Commonwealth view omitted Axis unit IDs and showed only coarse Axis readiness.

Checks run locally: `node --check scripts/local_hotseat_bridge.mjs`,
`npm --prefix client run build`, `npm --prefix client run test:views` (17/17),
and the compiled-browser acceptance above. The bridge has no public or LAN
listener. It does not authenticate hotseat users, open Start, validate all
scenario setup, advance a turn, or provide a released game client. Exact-SHA
Windows/Ubuntu CI remains the final cross-platform check.

The repository's private-development scope guard now permits exactly these two
relative same-origin API routes while continuing to reject remote fetches,
`XMLHttpRequest`, and `WebSocket` use in the client.

#86 and #88 remain open; the original full setup and playability acceptance is
not satisfied by this local bridge increment.
