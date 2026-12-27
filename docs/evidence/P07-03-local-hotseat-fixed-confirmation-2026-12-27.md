# P07-03 / #88 and #86 — compiled fixed opening confirmations

Baseline: public `main` `e3e89b1c2433b7f83d21d808badee4de9b182d10`.

The browser now offers explicit confirmation of source-verified fixed units
and whole fixed groups. A strict v4 command carries actor, exact session
binding, requirement, fixed location and complete ordered unit identities.
The compiled validator checks these against the verified side's pending
requirement and commits through the existing setup transaction; no arbitrary
record or command interface is exposed. The v14 owner view is limited to the
current contract extension, preserving earlier projection versions and saves.
No new setup rule, strength, terrain capacity, or Start eligibility is added.

The loopback-only bridge still fixes the executable, save, contract, scenario,
mode and static content at launch. It distinguishes an authoritative rejection,
a confirmed saved record, a commit whose view could not refresh, and an unknown
outcome requiring a fresh view. It never asks the player to blindly retry an
uncertain command. Focused regressions cover successful read-only view response,
previous truck-batch acknowledgement, duplicate rejection and failed refresh.
The browser clears previous-side details at explicit handoff. This is local
hotseat display isolation, not user authentication.

## Actual browser-to-save acceptance

A pinned real Graziani's Offensive Land-only source contract and disposable
compiled save were initialized in cloud development, with Rust 1.100.1, Python
3.12, Node 26.14.0/npm 11.21.3 and Chrome for Testing headless shell 151.0.7922.34
via Playwright. After launch, the following were performed through browser UI
buttons only, not a console, command download or file import:

- Axis opening attachment group `/sides/axis/deployments/0`: explicitly confirmed
  both members at C4218; separate compiled reopen matched the refreshed view.
- Axis fixed single-unit row `/sides/axis/deployments/2`: confirmed C4020; separate
  compiled reopen matched, and the UI showed the saved unit.
- Explicit handoff to Commonwealth cleared the Axis projection. Confirmed the
  six-member Matruh group `/sides/cw/deployments/7` at D3714, including its five
  opening relationships. Separate compiled reopen matched; the Axis view omitted
  the Commonwealth group and its members. The save advanced from version 0 to 3.

The actual browser submitted a stale duplicate, a partial group and a wrong-side
command; all failed to record and the save tree was byte-identical immediately
before and after each. There were no command downloads or browser script errors.
Start stayed unavailable. This is a verified development interaction, not a
released or fully playable game.

## Checks

The exact recovered source patch passed the full 21-test source-bound compiled
runtime target, the focused two-side confirmation case, 18 client view tests and
production build, Rust format/Clippy/self-test, Python guards and source checks,
traceability, rights, source quarantine and bundle checks before browser QA.
The source patch was recovered independently after executor interruption; all
runtime/client changes remained byte-identical. Browser QA corrected three
bridge-only result-classification regressions, then passed the real round trip
above and the seven bridge state tests. The pinned client was rebuilt and its
18 tests passed; 26 focused CI configuration and project gate tests passed;
`git diff --check` passed. Exact-push Windows/Ubuntu CI is still required.

#86 and #88 remain open. Full scenario setup, cumulative combat occupancy,
all mandatory browser actions, Start and the first legal turn remain unverified.
