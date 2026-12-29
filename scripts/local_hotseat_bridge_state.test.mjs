import assert from "node:assert/strict";
import { test } from "node:test";
import { applyAndRefresh, commandIsRecorded, sameHotseatBinding, bridgeResponseStatus } from "./local_hotseat_bridge_state.mjs";

const binding = {
  scenario_id: "scenario:synthetic", mode: "land-only", contract_sha256: "a".repeat(64),
  bundle_id: `sha256:${"b".repeat(64)}`, content_sha256: "c".repeat(64), source_commit: "d".repeat(40),
  source_tree: "e".repeat(40), policy_fingerprint: `sha256:${"f".repeat(64)}`,
  snapshot_digest: `sha256:${"1".repeat(64)}`, store_version: 4,
};
const command = {
  schema: "cna-local-hotseat-command/v4", operation: "fixed-opening-group-confirmation", session: binding,
  actor: "axis", requirement_id: "synthetic-group", request_id: "synthetic-request",
  location: "synthetic-hex", unit_ids: ["unit:axis:parent", "unit:axis:child"],
};
const view = (recordedValue = null, nextBinding = binding) => ({
  schema: "cna-local-hotseat-view/v14", viewer_side: "axis", session_binding: nextBinding,
  own: {
    requirements: [{ id: command.requirement_id, allowed_values: [command.location], recorded_value: recordedValue }],
    fixed_groups: [{ id: command.requirement_id, location: command.location, unit_ids: command.unit_ids }],
    fixed_units: [],
  },
});

test("records a fixed group only when the refreshed compiled view contains the exact members", async () => {
  assert.equal(commandIsRecorded(view(command.location), command), true);
  assert.equal(commandIsRecorded(view(command.location, { ...binding, store_version: 5 }), command), true);
  const wrongMembers = structuredClone(view(command.location));
  wrongMembers.own.fixed_groups[0].unit_ids.reverse();
  assert.equal(commandIsRecorded(wrongMembers, command), false);
  const result = await applyAndRefresh({ apply: async () => {}, refresh: async () => view(command.location, { ...binding, store_version: 5, snapshot_digest: `sha256:${"2".repeat(64)}` }), beforeView: view(), command });
  assert.equal(result.outcome, "recorded");
});

test("a commit followed by refresh failure is reported as committed-needs-refresh, never unsaved", async () => {
  let applyCount = 0;
  const result = await applyAndRefresh({
    apply: async () => { applyCount += 1; },
    refresh: async () => { throw new Error("injected view failure"); },
    beforeView: view(), command,
  });
  assert.equal(applyCount, 1);
  assert.equal(result.outcome, "committed-needs-refresh");
  assert.match(result.error, /do not repeat/);
});

test("a known runtime rejection is rejected only when refreshed binding is unchanged", async () => {
  const error = Object.assign(new Error("invalid input"), { authoritativeRejection: true });
  const rejected = await applyAndRefresh({
    apply: async () => { throw error; }, refresh: async () => view(), beforeView: view(), command,
  });
  assert.equal(rejected.outcome, "rejected");
  const changed = await applyAndRefresh({
    apply: async () => { throw error; },
    refresh: async () => view(null, { ...binding, snapshot_digest: `sha256:${"2".repeat(64)}`, store_version: 5 }),
    beforeView: view(), command,
  });
  assert.equal(changed.outcome, "unknown");
});

test("ambiguous apply failures never claim a rejection or a commit", async () => {
  const result = await applyAndRefresh({
    apply: async () => { throw new Error("process disappeared"); },
    refresh: async () => view(), beforeView: view(), command,
  });
  assert.equal(result.outcome, "unknown");
  assert.equal(sameHotseatBinding(binding, { ...binding, store_version: 5 }), false);
});


test("a recorded truck batch is recognized without a top-level requirement ID", async () => {
  const batch = { schema: "cna-local-hotseat-command/v2", operation: "first-line-truck-splits", actor: "axis", session: binding,
    request_id: "batch", splits: [{ requirement_id: "split-a", value: "a" }, { requirement_id: "split-b", value: "b" }] };
  const batchView = (recorded, session_binding = binding) => ({ viewer_side: "axis", session_binding, own: { requirements:
    batch.splits.map((split) => ({ id: split.requirement_id, recorded_value: recorded ? split.value : null })) } });
  const recorded = batchView(true, { ...binding, store_version: 5, snapshot_digest: `sha256:${"2".repeat(64)}` });
  assert.equal(commandIsRecorded(recorded, batch), true);
  assert.equal(commandIsRecorded(batchView(false), batch), false);
  const result = await applyAndRefresh({ apply: async () => {}, refresh: async () => recorded, beforeView: batchView(false), command: batch });
  assert.equal(result.outcome, "recorded");
});

test("an authoritative duplicate rejection cannot be mistaken for a new commit", async () => {
  const beforeView = view(command.location);
  const error = Object.assign(new Error("duplicate command"), { authoritativeRejection: true });
  const result = await applyAndRefresh({ apply: async () => { throw error; }, refresh: async () => beforeView, beforeView, command });
  assert.equal(result.outcome, "rejected");
  const ambiguous = await applyAndRefresh({ apply: async () => {}, refresh: async () => beforeView, beforeView, command });
  assert.equal(ambiguous.outcome, "unknown");
});


test("a successful read-only side view returns HTTP 200, not an apply uncertainty", () => {
  assert.equal(bridgeResponseStatus("/api/view", { view: view() }), 200);
  assert.equal(bridgeResponseStatus("/api/view", {}), 503);
  assert.equal(bridgeResponseStatus("/api/apply", { outcome: "recorded", view: view(command.location) }), 200);
  assert.equal(bridgeResponseStatus("/api/apply", { outcome: "rejected" }), 409);
  assert.equal(bridgeResponseStatus("/api/apply", { outcome: "committed-needs-refresh" }), 202);
  assert.equal(bridgeResponseStatus("/api/apply", { outcome: "unknown" }), 503);
});

test("v5 records a typed box only when the exact authoritative view confirms it", async () => {
  const typed = { ...command, schema: "cna-local-hotseat-command/v5",
    operation: "fixed-opening-unit-confirmation", unit_ids: ["unit:axis:synthetic"],
    location: "synthetic-box", location_kind: "holding-box" };
  const typedView = (recorded, session_binding = binding) => ({
    schema: "cna-local-hotseat-view/v15", viewer_side: "axis", session_binding,
    own: { requirements: [{ id: typed.requirement_id, recorded_value: recorded }],
      fixed_units: [{ requirement_id: typed.requirement_id, unit_id: typed.unit_ids[0],
        location: typed.location, location_kind: typed.location_kind, recorded_value: recorded }] },
  });
  const recorded = typedView(typed.location, { ...binding, store_version: 5 });
  assert.equal(commandIsRecorded(recorded, typed), true);
  assert.equal(commandIsRecorded(recorded, { ...typed, location_kind: "fixed-hex" }), false);
  assert.equal(commandIsRecorded(recorded, { ...typed, schema: "cna-local-hotseat-command/v4" }), false);
  assert.equal(commandIsRecorded(recorded, { ...typed, actor: "cw" }), false);
  const result = await applyAndRefresh({ apply: async () => {}, refresh: async () => recorded,
    beforeView: typedView(null), command: typed });
  assert.equal(result.outcome, "recorded");
  assert.equal(bridgeResponseStatus("/api/apply", result), 200);
});

test("typed box group acknowledgment requires exact authoritative membership and kind", () => {
  const command = { schema: "cna-local-hotseat-command/v6", operation: "fixed-opening-group-confirmation",
    actor: "axis", requirement_id: "synthetic-typed-group", location: "tripoli", location_kind: "holding-box", unit_ids: ["unit:it:a", "unit:it:b"] };
  const view = { schema: "cna-local-hotseat-view/v16", viewer_side: "axis", own: {
    requirements: [{ id: command.requirement_id, recorded_value: "tripoli" }],
    fixed_groups: [{ id: command.requirement_id, location: "tripoli", location_kind: "holding-box", unit_ids: [...command.unit_ids] }],
  } };
  assert.equal(commandIsRecorded(view, command), true);
  assert.equal(commandIsRecorded(view, { ...command, schema: "cna-local-hotseat-command/v4" }), false);
  assert.equal(commandIsRecorded(view, { ...command, unit_ids: ["unit:it:a"] }), false);
  assert.equal(commandIsRecorded(view, { ...command, location_kind: "fixed-hex" }), false);
});

test("v18 classifies exact typed fixed unit and group records without losing earlier choices", async () => {
  const nextBinding = { ...binding, store_version: 5, snapshot_digest: `sha256:${"2".repeat(64)}` };
  for (const c of [
    { ...command, schema: "cna-local-hotseat-command/v5", operation: "fixed-opening-unit-confirmation", unit_ids: ["unit:axis:synthetic"], location_kind: "fixed-hex" },
    { ...command, schema: "cna-local-hotseat-command/v5", operation: "fixed-opening-unit-confirmation", unit_ids: ["unit:axis:synthetic"], location_kind: "holding-box" },
    { ...command, schema: "cna-local-hotseat-command/v6", location_kind: "holding-box" },
    command,
  ]) {
    const makeView = (recorded, session_binding) => ({
      schema: "cna-local-hotseat-view/v18", viewer_side: "axis", session_binding,
      own: {
        requirements: [{ id:c.requirement_id, allowed_values:[c.location], recorded_value:recorded ? c.location : null }],
        fixed_units: [{ requirement_id:c.requirement_id, unit_id:c.unit_ids[0], location:c.location, location_kind:c.location_kind, recorded_value:recorded ? c.location : null }],
        fixed_groups: [{ id:c.requirement_id, unit_ids:c.unit_ids, location:c.location, location_kind:c.location_kind ?? "fixed-hex" }],
      }
    });
    assert.equal(commandIsRecorded(makeView(true,nextBinding),c),true);
    assert.equal(commandIsRecorded(makeView(false,binding),c),false);
    if (c.schema.endsWith("/v5") || c.schema.endsWith("/v6")) {
      const wrongKind=makeView(true,nextBinding);
      wrongKind.own.fixed_units[0].location_kind=c.location_kind==="holding-box"?"fixed-hex":"holding-box";
      wrongKind.own.fixed_groups[0].location_kind=wrongKind.own.fixed_units[0].location_kind;
      assert.equal(commandIsRecorded(wrongKind,c),false);
      const wrongSchema=makeView(true,nextBinding);wrongSchema.schema="cna-local-hotseat-view/v14";
      assert.equal(commandIsRecorded(wrongSchema,c),false);
    }

    const result=await applyAndRefresh({ apply:async()=>{}, refresh:async()=>makeView(true,nextBinding), beforeView:makeView(false,binding), command:c });
    assert.equal(bridgeResponseStatus("/api/apply",result),200);
    const stale=await applyAndRefresh({ apply:async()=>{}, refresh:async()=>makeView(true,binding), beforeView:makeView(false,binding), command:c });
    assert.equal(bridgeResponseStatus("/api/apply",stale),503);
  }
});

test("verified free placement rejection is definite only with unchanged binding", async () => {
  const free={...command,schema:"cna-local-hotseat-command/v1",operation:"axis-free-opening-placement",value:"A0721"};
  const before=view(null,binding);
  const error=Object.assign(new Error("command rejected: free placement exceeds conservative cell ceiling"),{authoritativeRejection:true});
  const rejection=await applyAndRefresh({beforeView:before,command:free,apply:async()=>{throw error},refresh:async()=>before});
  assert.equal(bridgeResponseStatus("/api/apply",rejection),409);
  const changed=view(null,{...binding,store_version:5});
  const uncertain=await applyAndRefresh({beforeView:before,command:free,apply:async()=>{throw error},refresh:async()=>changed});
  assert.equal(bridgeResponseStatus("/api/apply",uncertain),503);
});

test("read-only nearby response is not classified as a recorded command",()=>{
  assert.equal(bridgeResponseStatus("/api/nearby",{preview:{execution_permitted:false}}),200);
  assert.equal(bridgeResponseStatus("/api/nearby",{outcome:"recorded"}),503);
});
test("read-only sheet query never classified as a recorded command",()=>{
  assert.equal(bridgeResponseStatus("/api/map-sheet",{map:{execution_permitted:false}}),200);
  assert.equal(bridgeResponseStatus("/api/map-sheet",{outcome:"recorded"}),503);
});
