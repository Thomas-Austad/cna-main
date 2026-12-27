import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { test } from "node:test";
import {
  createHotseatReadGate,
  parseHotseatSideView,
  prepareConditionalOpeningReserveCommand,
  prepareFirstLineTruckBatchCommand,
  prepareFirstLineTruckCommand,
  prepareFixedOpeningGroupCommand,
  prepareFixedOpeningUnitCommand,
  prepareOpeningDummySupplyGroupCommand,
  preparePlayerSupplyGroupCommand,
  recordedFixedGroupExcerpts,
} from "../src/hotseat-side-view-parser.js";

const fixturePath = new URL("./fixtures/hotseat-side-view-synthetic.json", import.meta.url);
const fixture = JSON.parse(await readFile(fixturePath, "utf8"));

test("v14 offers only exact fixed unit/group confirmations and binds commands to the live session", () => {
  const binding = {
    scenario_id: "scenario:synthetic", mode: "land-only", contract_sha256: "a".repeat(64),
    bundle_id: `sha256:${"b".repeat(64)}`, content_sha256: "c".repeat(64), source_commit: "d".repeat(40),
    source_tree: "e".repeat(40), policy_fingerprint: `sha256:${"f".repeat(64)}`,
    snapshot_digest: `sha256:${"1".repeat(64)}`, store_version: 7,
  };
  const groupId = "setup.axis.deployment.3.group.location";
  const unitRequirementId = "setup.axis.deployment.4.unit.location";
  const groupMembers = ["unit:axis:synthetic-parent", "unit:axis:synthetic-child"];
  const snapshot = {
    schema: "cna-local-hotseat-view/v14",
    session_binding: binding,
    viewer_side: "axis",
    phase: "session.setup",
    started: false,
    start_eligible: false,
    opponent_readiness: { required: 2, recorded: 0, complete: false },
    own: {
      required: 2,
      recorded: 0,
      requirements: [
        { id: groupId, allowed_values: ["C0101"], recorded_value: null },
        { id: unitRequirementId, allowed_values: ["C0102"], recorded_value: null },
      ],
      fixed_groups: [{
        id: groupId, location: "C0101", unit_ids: groupMembers,
        attachments: [], opening_relationships: [], starting_attachment_rule: null,
      }],
      fixed_units: [{
        requirement_id: unitRequirementId, unit_id: "unit:axis:synthetic-single",
        location: "C0102", source_pointer: "/sides/axis/deployments/4", recorded_value: null,
      }],
      initial_units: [],
      initial_supplies: [],
      conditional_opening_reserve_candidates: [],
      first_line_truck_splits: [],
      setup_coverage: {
        single_unit_deployment_rows: 1, single_unit_supported_rows: 1,
        single_unit_uninterpreted_rows: 0, verified_fixed_groups: 1, complete: false, start_eligible: false,
      },
      readiness_reasons: [{ code: "setup_coverage_unverified", reference_id: null }],
      opening_headquarters: [],
      scheduled_opening_arrivals: [],
      player_supply_groups: [],
      opening_dummy_supply_groups: [],
      opening_rail_terminal: null,
    },
  };
  const parsed = parseHotseatSideView(snapshot, "axis");
  assert.deepEqual(prepareFixedOpeningGroupCommand(parsed, "axis", groupId, "C0101", "group-request"), {
    schema: "cna-local-hotseat-command/v4", operation: "fixed-opening-group-confirmation", session: binding,
    actor: "axis", requirement_id: groupId, request_id: "group-request", location: "C0101", unit_ids: groupMembers,
  });
  assert.deepEqual(prepareFixedOpeningUnitCommand(parsed, "axis", unitRequirementId, "unit-request"), {
    schema: "cna-local-hotseat-command/v4", operation: "fixed-opening-unit-confirmation", session: binding,
    actor: "axis", requirement_id: unitRequirementId, request_id: "unit-request", location: "C0102",
    unit_ids: ["unit:axis:synthetic-single"],
  });
  assert.throws(() => prepareFixedOpeningGroupCommand(parsed, "axis", groupId, "C0102", "wrong-location"), /exact fixed group/);
  assert.throws(() => prepareFixedOpeningUnitCommand(parsed, "cw", unitRequirementId, "wrong-side"), /does not match/);
  const unknownField = structuredClone(snapshot);
  unknownField.own.fixed_units[0].strength = 1;
  assert.throws(() => parseHotseatSideView(unknownField, "axis"), /unsupported shape/);
  const changedSourceShape = structuredClone(snapshot);
  changedSourceShape.own.fixed_units[0].requirement_id = "setup.axis.deployment.5.unit.location";
  assert.throws(() => parseHotseatSideView(changedSourceShape, "axis"), /exact source-verified requirement/);
});

test("v15 keeps the directly sourced Tripolitania region box typed through confirmation", () => {
  const binding = {
    scenario_id: "scenario:grazianis-offensive", mode: "land-only", contract_sha256: "a".repeat(64),
    bundle_id: `sha256:${"b".repeat(64)}`, content_sha256: "c".repeat(64), source_commit: "d".repeat(40),
    source_tree: "e".repeat(40), policy_fingerprint: `sha256:${"f".repeat(64)}`,
    snapshot_digest: `sha256:${"1".repeat(64)}`, store_version: 7,
  };
  const requirementId = "setup.axis.deployment.25.unit.0.location";
  const unitId = "unit:it:4th-fanterie-mtr-regt";
  const snapshot = {
    schema: "cna-local-hotseat-view/v15",
    session_binding: binding,
    viewer_side: "axis",
    phase: "session.setup",
    started: false,
    start_eligible: false,
    opponent_readiness: { required: 2, recorded: 0, complete: false },
    own: {
      required: 2,
      recorded: 0,
      requirements: [
        { id: requirementId, allowed_values: ["tripolitania"], recorded_value: null },
        { id: "setup.axis.synthetic.second", allowed_values: ["A0001"], recorded_value: null },
      ],
      fixed_groups: [],
      fixed_units: [{
        requirement_id: requirementId, unit_id: unitId, location_kind: "holding-box",
        location: "tripolitania", source_pointer: "/sides/axis/deployments/25", recorded_value: null,
      }],
      initial_units: [], initial_supplies: [], conditional_opening_reserve_candidates: [],
      first_line_truck_splits: [],
      setup_coverage: {
        single_unit_deployment_rows: 2, single_unit_supported_rows: 2,
        single_unit_uninterpreted_rows: 0, verified_fixed_groups: 0, complete: false, start_eligible: false,
      },
      readiness_reasons: [{ code: "setup_coverage_unverified", reference_id: null }],
      opening_headquarters: [], scheduled_opening_arrivals: [], player_supply_groups: [],
      opening_dummy_supply_groups: [], opening_rail_terminal: null,
    },
  };
  const parsed = parseHotseatSideView(snapshot, "axis");
  assert.equal(parsed.own.fixed_units[0].location_kind, "holding-box");
  assert.deepEqual(prepareFixedOpeningUnitCommand(parsed, "axis", requirementId, "box-request"), {
    schema: "cna-local-hotseat-command/v5",
    operation: "fixed-opening-unit-confirmation",
    session: binding,
    actor: "axis",
    requirement_id: requirementId,
    request_id: "box-request",
    location: "tripolitania",
    location_kind: "holding-box",
    unit_ids: [unitId],
  });
  const wrongBox = structuredClone(snapshot);
  wrongBox.own.fixed_units[0].location = "tripoli";
  wrongBox.own.requirements[0].allowed_values = ["tripoli"];
  assert.throws(() => parseHotseatSideView(wrongBox, "axis"), /exact source-verified requirement/);
  const wrongKind = structuredClone(snapshot);
  wrongKind.own.fixed_units[0].location_kind = "fixed-hex";
  assert.throws(() => parseHotseatSideView(wrongKind, "axis"), /exact source-verified requirement/);
});

test("v16 accepts only the complete source-derived Tripoli roster and builds a typed whole-group command", async () => {
  const binding = {
    scenario_id: "scenario:grazianis-offensive", mode: "land-only", contract_sha256: "a".repeat(64),
    bundle_id: `sha256:${"b".repeat(64)}`, content_sha256: "c".repeat(64), source_commit: "d".repeat(40),
    source_tree: "e".repeat(40), policy_fingerprint: `sha256:${"f".repeat(64)}`,
    snapshot_digest: `sha256:${"1".repeat(64)}`, store_version: 7,
  };
  const oaBytes = await readFile(new URL("../../vendor/cna/data/oa/it.json", import.meta.url));
  const oa = JSON.parse(oaBytes.toString("utf8"));
  const digest = createHash("sha256").update(oaBytes).digest("hex");
  const roster = oa.formations.flatMap((formation, i) => formation.units.map((unit, j) => ({
    unit, formation: formation.id, pointer: `/formations/${i}/units/${j}`,
  })));
  const byId = new Map(roster.map((entry) => [entry.unit.id, entry]));
  const descend = (id) => [byId.get(id), ...roster.filter((entry) => entry.unit.parent === id).flatMap((entry) => descend(entry.unit.id))];
  const selected = [...descend("unit:it:2nd-ccnn-div-hq"), ...roster.filter((entry) => entry.formation === "3rd-ccnn-21st-april-div"),
    byId.get("unit:it:xxii-corps-artillery-regt"), byId.get("unit:it:xxiii-corps-artillery-regt")];
  const members = selected.map((entry) => entry.unit.id);
  const oa_members = selected.map((entry) => ({ unit_id: entry.unit.id, assigned_parent: entry.unit.parent,
    oa_source: { path: "data/oa/it.json", sha256: digest, pointer: entry.pointer } }));
  assert.equal(new Set(members).size, 22);
  assert.equal(oa_members.filter((member) => member.assigned_parent !== null).length, 15);
  const id = "setup.axis.deployment.24.group.location";
  const snapshot = {
    schema: "cna-local-hotseat-view/v16", session_binding: binding, viewer_side: "axis",
    phase: "session.setup", started: false, start_eligible: false,
    opponent_readiness: { required: 2, recorded: 0, complete: false },
    own: {
      required: 1, recorded: 0, requirements: [{ id, allowed_values: ["tripoli"], recorded_value: null }],
      fixed_groups: [{ id, location: "tripoli", location_kind: "holding-box", unit_ids: members, oa_members,
        attachments: [], opening_relationships: [], starting_attachment_rule: null }],
      fixed_units: [], initial_units: [], initial_supplies: [], conditional_opening_reserve_candidates: [],
      first_line_truck_splits: [], setup_coverage: { single_unit_deployment_rows: 1, single_unit_supported_rows: 0,
        single_unit_uninterpreted_rows: 1, verified_fixed_groups: 1, complete: false, start_eligible: false },
      readiness_reasons: [{ code: "setup_coverage_unverified", reference_id: null }],
      opening_headquarters: [], scheduled_opening_arrivals: [], player_supply_groups: [],
      opening_dummy_supply_groups: [], opening_rail_terminal: null,
    },
  };
  const parsed = parseHotseatSideView(snapshot, "axis");
  assert.deepEqual(parsed, snapshot);
  assert.deepEqual(prepareFixedOpeningGroupCommand(parsed, "axis", id, "tripoli", "typed-group"), {
    schema: "cna-local-hotseat-command/v6", operation: "fixed-opening-group-confirmation", session: binding,
    actor: "axis", requirement_id: id, request_id: "typed-group", location: "tripoli",
    location_kind: "holding-box", unit_ids: members,
  });
  for (const mutate of [
    (view) => { view.own.fixed_groups[0].unit_ids.pop(); },
    (view) => { view.own.fixed_groups[0].oa_members[1].assigned_parent = null; },
    (view) => { view.own.fixed_groups[0].oa_members[1].oa_source.pointer = "/formations/0/units/0"; },
    (view) => { view.own.fixed_groups[0].location_kind = "fixed-hex"; },
    (view) => { view.session_binding.mode = "land-air"; },
  ]) {
    const forged = structuredClone(snapshot);
    mutate(forged);
    assert.throws(() => parseHotseatSideView(forged, "axis"));
  }
  assert.throws(() => prepareFixedOpeningGroupCommand(parsed, "axis", id, "tripolitania", "wrong-box"));
});

test("accepts and copies a versioned side-scoped local snapshot", () => {
  const parsed = parseHotseatSideView(fixture, "axis");
  assert.deepEqual(parsed, fixture);
  assert.notEqual(parsed, fixture);
  assert.notEqual(parsed.own, fixture.own);
  assert.equal(parsed.own.initial_units[0].location, "synthetic-hex-one");
  assert.equal(parsed.opponent_readiness.complete, false);
});

test("v8 exposes only one typed active attachment distinct from assigned parent", () => {
  const relation = {
    unit_id: "unit:it:synthetic-child",
    attached_to: "unit:it:synthetic-active-parent",
    assigned_parent: "unit:it:synthetic-assigned-parent",
  };
  const v8 = {
    ...fixture,
    schema: "cna-local-hotseat-view/v8",
    session_binding: {
      scenario_id: "scenario:synthetic",
      mode: "land-only",
      contract_sha256: "a".repeat(64),
      bundle_id: `sha256:${"b".repeat(64)}`,
      content_sha256: "c".repeat(64),
      source_commit: "d".repeat(40),
      source_tree: "e".repeat(40),
      policy_fingerprint: `sha256:${"f".repeat(64)}`,
      snapshot_digest: `sha256:${"1".repeat(64)}`,
      store_version: 1,
    },
    own: {
      ...fixture.own,
      required: 0,
      recorded: 0,
      requirements: [],
      fixed_groups: [{
        id: "synthetic-attached-group",
        location: "synthetic-hex-one",
        unit_ids: [relation.attached_to, relation.unit_id],
        attachments: [relation],
      }],
      initial_supplies: [],
      conditional_opening_reserve_candidates: [],
      first_line_truck_splits: [],
      setup_coverage: {
        single_unit_deployment_rows: 0,
        single_unit_supported_rows: 0,
        single_unit_uninterpreted_rows: 0,
        verified_fixed_groups: 1,
        complete: false,
        start_eligible: false,
      },
      readiness_reasons: [{ code: "setup_coverage_unverified", reference_id: null }],
      opening_headquarters: [],
    },
  };
  const parsed = parseHotseatSideView(v8, "axis");
  assert.deepEqual(parsed.own.fixed_groups[0].attachments, [relation]);
  assert.throws(() => parseHotseatSideView(v8, "cw"), /does not match/);

  for (const invalid of [
    { ...relation, attached_to: relation.assigned_parent },
    { ...relation, assigned_parent: relation.unit_id },
    { ...relation, hidden: true },
  ]) {
    assert.throws(() => parseHotseatSideView({
      ...v8,
      own: {
        ...v8.own,
        fixed_groups: [{ ...v8.own.fixed_groups[0], attachments: [invalid] }],
      },
    }, "axis"));
  }
  assert.throws(() => parseHotseatSideView({
    ...v8,
    own: {
      ...v8.own,
      fixed_groups: [{ ...v8.own.fixed_groups[0], attachments: [relation, relation] }],
    },
  }, "axis"), /invalid/);
});

test("v9 shows only the selected side's verified scheduled opening cross-check", () => {
  const event = {
    event_id: "reinforcement-schedule:row-0001",
    unit_id: "unit:it:synthetic-opening-unit",
    game_turn: 65,
    opstage: 3,
    opening_location: "synthetic-hex-one",
    opening_status: "confirmed_on_map_no_repeat_arrival",
    schedule_status: "not_applied",
    ruling_reference: "R-096",
  };
  const v9 = {
    ...fixture,
    schema: "cna-local-hotseat-view/v9",
    session_binding: {
      scenario_id: "scenario:synthetic",
      mode: "land-only",
      contract_sha256: "a".repeat(64),
      bundle_id: `sha256:${"b".repeat(64)}`,
      content_sha256: "c".repeat(64),
      source_commit: "d".repeat(40),
      source_tree: "e".repeat(40),
      policy_fingerprint: `sha256:${"f".repeat(64)}`,
      snapshot_digest: `sha256:${"1".repeat(64)}`,
      store_version: 1,
    },
    own: {
      required: 0,
      recorded: 0,
      requirements: [],
      fixed_groups: [],
      initial_units: [],
      initial_supplies: [],
      conditional_opening_reserve_candidates: [],
      first_line_truck_splits: [],
      setup_coverage: {
        single_unit_deployment_rows: 0,
        single_unit_supported_rows: 0,
        single_unit_uninterpreted_rows: 0,
        verified_fixed_groups: 0,
        complete: false,
        start_eligible: false,
      },
      readiness_reasons: [{ code: "setup_coverage_unverified", reference_id: null }],
      opening_headquarters: [],
      scheduled_opening_arrivals: [event],
    },
  };
  const parsed = parseHotseatSideView(v9, "axis");
  assert.deepEqual(parsed.own.scheduled_opening_arrivals, [event]);
  assert.throws(() => parseHotseatSideView(v9, "cw"), /does not match/);
  assert.throws(() => parseHotseatSideView({
    ...v9,
    own: {
      ...v9.own,
      scheduled_opening_arrivals: [{ ...event, unit_id: "unit:cw:wrong-owner" }],
    },
  }, "axis"), /outside the selected side/);
  assert.throws(() => parseHotseatSideView({
    ...v9,
    own: {
      ...v9.own,
      scheduled_opening_arrivals: [{ ...event, schedule_status: "applied" }],
    },
  }, "axis"), /invalid/);
});

test("v10 offers only verified own-side together-supply locations and prepares an unapplied command", () => {
  const requirementId = "synthetic-player-supply-group";
  const locationOptions = ["synthetic-hex-one", "synthetic-hex-two"];
  const binding = {
    scenario_id: "scenario:synthetic",
    mode: "land-only",
    contract_sha256: "a".repeat(64),
    bundle_id: `sha256:${"b".repeat(64)}`,
    content_sha256: "c".repeat(64),
    source_commit: "d".repeat(40),
    source_tree: "e".repeat(40),
    policy_fingerprint: `sha256:${"f".repeat(64)}`,
    snapshot_digest: `sha256:${"1".repeat(64)}`,
    store_version: 3,
  };
  const v10 = {
    schema: "cna-local-hotseat-view/v10",
    session_binding: binding,
    viewer_side: "cw",
    phase: "session.setup",
    started: false,
    start_eligible: false,
    own: {
      required: 1,
      recorded: 0,
      requirements: [{ id: requirementId, allowed_values: locationOptions, recorded_value: null }],
      fixed_groups: [],
      initial_units: [],
      initial_supplies: [],
      conditional_opening_reserve_candidates: [],
      first_line_truck_splits: [],
      setup_coverage: {
        single_unit_deployment_rows: 0,
        single_unit_supported_rows: 0,
        single_unit_uninterpreted_rows: 0,
        verified_fixed_groups: 0,
        complete: false,
        start_eligible: false,
      },
      readiness_reasons: [
        { code: "modeled_opening_choice_pending", reference_id: requirementId },
        { code: "setup_coverage_unverified", reference_id: null },
      ],
      opening_headquarters: [],
      scheduled_opening_arrivals: [],
      player_supply_groups: [{
        requirement_id: requirementId,
        owner: "cw",
        count: 2,
        ammo_points: 7,
        fuel_points: 9,
        location_options: locationOptions,
        recorded_value: null,
      }],
    },
    opponent_readiness: { required: 1, recorded: 0, complete: false },
  };
  const parsed = parseHotseatSideView(v10, "cw");
  assert.deepEqual(parsed.own.player_supply_groups[0].location_options, locationOptions);
  const command = preparePlayerSupplyGroupCommand(parsed, "cw", requirementId, locationOptions[1], "synthetic-request");
  assert.deepEqual(command, {
    schema: "cna-local-hotseat-command/v3",
    operation: "player-supply-group-location",
    session: binding,
    actor: "cw",
    requirement_id: requirementId,
    request_id: "synthetic-request",
    location: locationOptions[1],
  });
  const axisRequirementId = "synthetic-axis-supply-group";
  const axisView = {
    ...v10,
    viewer_side: "axis",
    own: {
      ...v10.own,
      required: 1,
      requirements: [{ id: axisRequirementId, allowed_values: ["synthetic-hex-one"], recorded_value: null }],
      readiness_reasons: [
        { code: "modeled_opening_choice_pending", reference_id: axisRequirementId },
        { code: "setup_coverage_unverified", reference_id: null },
      ],
      player_supply_groups: [{
        requirement_id: axisRequirementId,
        owner: "axis",
        count: 3,
        ammo_points: 8,
        fuel_points: 10,
        location_options: ["synthetic-hex-one"],
        distribution_options: [],
        recorded_value: null,
      }],
    },
  };
  const parsedAxis = parseHotseatSideView(axisView, "axis");
  const axisCommand = preparePlayerSupplyGroupCommand(
    parsedAxis,
    "axis",
    axisRequirementId,
    "synthetic-hex-one",
    "synthetic-axis-request",
  );
  assert.equal(axisCommand.actor, "axis");
  assert.equal(axisCommand.requirement_id, axisRequirementId);
  assert.equal(axisCommand.location, "synthetic-hex-one");
  assert.throws(() => parseHotseatSideView(axisView, "cw"), /does not match/);
  const dummyId = "setup.cw.supply.replaces.3.dummy-location";
  const v11 = structuredClone(v10);
  v11.schema = "cna-local-hotseat-view/v11";
  v11.own.required = 2;
  v11.own.requirements.push({ id: dummyId, allowed_values: ["D3613"], recorded_value: null });
  v11.own.readiness_reasons.unshift({ code: "modeled_opening_choice_pending", reference_id: dummyId });
  v11.own.opening_dummy_supply_groups = [{
    requirement_id: dummyId,
    owner: "cw",
    count: 3,
    kind: "dummy-supply-unit",
    non_spendable: true,
    location_options: ["D3613"],
    recorded_value: null,
    marker_ids: [],
  }];
  const parsedDummy = parseHotseatSideView(v11, "cw");
  const dummyCommand = prepareOpeningDummySupplyGroupCommand(parsedDummy, "cw", dummyId, "D3613", "dummy-request");
  assert.deepEqual(dummyCommand, {
    schema: "cna-local-hotseat-command/v1",
    operation: "opening-dummy-supply-group-location",
    session: binding,
    actor: "cw",
    requirement_id: dummyId,
    request_id: "dummy-request",
    value: "D3613",
  });
  assert.throws(
    () => prepareOpeningDummySupplyGroupCommand(parsedDummy, "cw", dummyId, "D3614", "unoffered-dummy"),
    /offered by the current compiled snapshot/,
  );
  const v12 = structuredClone(v11);
  v12.schema = "cna-local-hotseat-view/v12";
  v12.session_binding.scenario_id = "scenario:grazianis-offensive";
  v12.own.opening_rail_terminal = {
    schema_version: 1,
    kind: "source-defined-operational-rail-terminal",
    status: "operational",
    place_id: "mersa-matruh",
    place_name: "Mersa Matruh",
    hex_id: "D3714",
    source_pointer: "/construction/railroad_ends",
    rule_reference: "CNA1979:60.7",
    source: {
      scenario_path: "data/scenarios/grazianis-offensive.json",
      scenario_sha256: "a".repeat(64),
      rule_path: "rules/scenarios/10-the-italians.md",
      rule_sha256: "b".repeat(64),
      map_path: "data/map/hexes.json",
      map_sha256: "c".repeat(64),
      places_path: "data/map/places.json",
      places_sha256: "d".repeat(64),
    },
  };
  const parsedRail = parseHotseatSideView(v12, "cw");
  assert.equal(parsedRail.own.opening_rail_terminal.hex_id, "D3714");
  assert.equal(parsedRail.own.opening_rail_terminal.rule_reference, "CNA1979:60.7");
  assert.equal(
    prepareOpeningDummySupplyGroupCommand(parsedRail, "cw", dummyId, "D3613", "v12-dummy").operation,
    "opening-dummy-supply-group-location",
  );
  const v13 = structuredClone(v12);
  v13.schema = "cna-local-hotseat-view/v13";
  const garrisonId = "setup.cw.deployment.7.group.location";
  const garrisonMembers = [
    "unit:cw:selby-force-the-matruh-garrison", "unit:cw:1-essex", "unit:cw:1-dur-lt",
    "unit:cw:1-sostff", "unit:cw:1-buffs", "unit:cw:1-hamp",
  ];
  const relationshipFacts = [
    ["unit:cw:1-essex", "attached", "/sides/cw/deployments/7/units/0/attached/0", "/formations/3/units/12", "unit:cw:23rd-infantry-bde-hq"],
    ["unit:cw:1-dur-lt", "attached", "/sides/cw/deployments/7/units/0/attached/1", "/formations/3/units/13", "unit:cw:23rd-infantry-bde-hq"],
    ["unit:cw:1-sostff", "attached", "/sides/cw/deployments/7/units/0/attached/2", "/formations/7/units/4", null],
    ["unit:cw:1-buffs", "assigned", "/sides/cw/deployments/7/units/0/assigned/0", "/formations/7/units/0", null],
    ["unit:cw:1-hamp", "assigned", "/sides/cw/deployments/7/units/0/assigned/1", "/formations/7/units/2", null],
  ];
  v13.own.fixed_groups.push({
    id: garrisonId,
    location: "D3714",
    unit_ids: garrisonMembers,
    attachments: [],
    opening_relationships: relationshipFacts.map(([unitId, relation, scenarioPointer, oaPointer, oaParent]) => ({
      unit_id: unitId,
      active_parent: garrisonMembers[0],
      scenario_relation: relation,
      scenario_source_pointer: scenarioPointer,
      oa_assigned_parent: oaParent,
      oa_source: { path: "data/oa/cw.json", sha256: "e".repeat(64), pointer: oaPointer },
    })),
    starting_attachment_rule: {
      reference: "CNA1979:4.25",
      path: "rules/70-organisation.md",
      sha256: "f".repeat(64),
    },
  });
  const parsedGarrison = parseHotseatSideView(v13, "cw");
  assert.equal(parsedGarrison.own.fixed_groups.at(-1).opening_relationships.length, 5);
  assert.equal(parsedGarrison.own.fixed_groups.at(-1).opening_relationships[3].scenario_relation, "assigned");
  const wrongRelation = structuredClone(v13);
  wrongRelation.own.fixed_groups.at(-1).opening_relationships[3].scenario_relation = "attached";
  assert.throws(() => parseHotseatSideView(wrongRelation, "cw"), /incomplete or inconsistent/);
  const unknownRelationshipField = structuredClone(v13);
  unknownRelationshipField.own.fixed_groups.at(-1).opening_relationships[0].current_toe = 1;
  assert.throws(() => parseHotseatSideView(unknownRelationshipField, "cw"), /unsupported shape/);
  assert.throws(() => parseHotseatSideView(v13, "axis"), /does not match/);
  const axisDummyIds = [
    "setup.axis.supply.replaces.8.dummy-location",
    "setup.axis.supply.replaces.9.dummy-location",
  ];
  const axisDummies = structuredClone(v12);
  axisDummies.viewer_side = "axis";
  axisDummies.own.required = 2;
  axisDummies.own.recorded = 0;
  axisDummies.own.requirements = axisDummyIds.map((id) => ({
    id,
    allowed_values: [],
    recorded_value: null,
  }));
  axisDummies.own.first_line_truck_splits = [];
  axisDummies.own.player_supply_groups = [];
  axisDummies.own.opening_dummy_supply_groups = axisDummyIds.map((requirementId) => ({
    requirement_id: requirementId,
    owner: "axis",
    count: 3,
    kind: "dummy-supply-unit",
    non_spendable: true,
    location_options: [],
    recorded_value: null,
    marker_ids: [],
  }));
  axisDummies.own.readiness_reasons = [
    ...axisDummyIds.map((reference_id) => ({ code: "modeled_opening_choice_pending", reference_id })),
    { code: "setup_coverage_unverified", reference_id: null },
  ];
  const parsedAxisDummies = parseHotseatSideView(axisDummies, "axis");
  assert.deepEqual(
    parsedAxisDummies.own.opening_dummy_supply_groups.map((group) => group.requirement_id),
    axisDummyIds,
  );
  assert.throws(
    () => prepareOpeningDummySupplyGroupCommand(
      parsedAxisDummies,
      "axis",
      axisDummyIds[0],
      "C0103",
      "axis-dummy-not-yet-offered",
    ),
    /offered by the current compiled snapshot/,
  );
  const recordedAxisDummies = structuredClone(axisDummies);
  recordedAxisDummies.own.recorded = 1;
  recordedAxisDummies.own.requirements[0].recorded_value = "C0103";
  recordedAxisDummies.own.opening_dummy_supply_groups[0] = {
    ...recordedAxisDummies.own.opening_dummy_supply_groups[0],
    recorded_value: "C0103",
    marker_ids: [1, 2, 3].map((index) => `${axisDummyIds[0]}:marker:${index}`),
  };
  recordedAxisDummies.own.readiness_reasons = recordedAxisDummies.own.readiness_reasons.filter(
    (reason) => reason.reference_id !== axisDummyIds[0],
  );
  assert.deepEqual(
    parseHotseatSideView(recordedAxisDummies, "axis").own.opening_dummy_supply_groups[0].marker_ids,
    [1, 2, 3].map((index) => `${axisDummyIds[0]}:marker:${index}`),
  );
  assert.throws(() => parseHotseatSideView(axisDummies, "cw"), /does not match/);
  const changedRail = structuredClone(v12);
  changedRail.own.opening_rail_terminal.hex_id = "D3715";
  assert.throws(() => parseHotseatSideView(changedRail, "cw"), /verified source fact/);
  const unknownRailField = structuredClone(v12);
  unknownRailField.own.opening_rail_terminal.route = ["D3714", "D3715"];
  assert.throws(() => parseHotseatSideView(unknownRailField, "cw"), /verified source fact/);
  const wrongRailMode = structuredClone(v12);
  wrongRailMode.session_binding.mode = "land-air";
  assert.throws(() => parseHotseatSideView(wrongRailMode, "cw"), /selected scenario and mode/);
  const reopenedDummy = structuredClone(v11);
  reopenedDummy.own.recorded = 1;
  reopenedDummy.own.requirements[1] = { id: dummyId, allowed_values: [], recorded_value: "D3613" };
  reopenedDummy.own.readiness_reasons = reopenedDummy.own.readiness_reasons.filter((reason) => reason.reference_id !== dummyId);
  reopenedDummy.own.opening_dummy_supply_groups[0] = {
    ...reopenedDummy.own.opening_dummy_supply_groups[0],
    location_options: [],
    recorded_value: "D3613",
    marker_ids: [1, 2, 3].map((index) => `${dummyId}:marker:${index}`),
  };
  assert.deepEqual(parseHotseatSideView(reopenedDummy, "cw").own.opening_dummy_supply_groups[0].marker_ids,
    [1, 2, 3].map((index) => `${dummyId}:marker:${index}`));
  const reserveView = structuredClone(v10);
  reserveView.own.conditional_opening_reserve_candidates = [{
    candidate_id: "synthetic-reserve-candidate",
    owner: "cw",
    state: "conditional",
    allocation_status: "unresolved",
    unresolved_reason: "the other branch remains unverified",
    selected_alternative: null,
    rule_reference: "synthetic-rule:60.31",
    source_pointer: "/sides/cw/special/0",
    replacement_class: "recce",
    equipment_model: "Synthetic armoured car",
    equipment_id_code: "SY",
    points: 2,
    location: { kind: "named-place", place_id: "synthetic-place", hex_id: "C0001", terrain: "city" },
    trained: true,
    fuelled: true,
    active: false,
    alternatives: [
      { kind: "attach-to-distinct-units", points: 2, points_per_recipient: 1, recipient_count: 2, composition_limits_ignored: true },
      { kind: "tobruk-replacement-reserve", points: 2, replacement_class: "recce", trained: true, fuelled: true },
    ],
    source: {
      scenario_path: "data/scenarios/synthetic.json",
      scenario_sha256: "a".repeat(64),
      places_path: "data/map/synthetic-places.json",
      places_sha256: "b".repeat(64),
      map_path: "data/map/synthetic-map.json",
      map_sha256: "c".repeat(64),
    },
  }];
  reserveView.own.readiness_reasons.splice(1, 0, {
    code: "known_source_choice_unresolved",
    reference_id: "synthetic-reserve-candidate",
  });
  const parsedReserveView = parseHotseatSideView(reserveView, "cw");
  assert.deepEqual(
    prepareConditionalOpeningReserveCommand(
      parsedReserveView,
      "cw",
      "synthetic-reserve-candidate",
      "synthetic-reserve-request",
    ),
    {
      schema: "cna-local-hotseat-command/v1",
      operation: "conditional-opening-reserve-choice",
      session: binding,
      actor: "cw",
      requirement_id: "synthetic-reserve-candidate",
      request_id: "synthetic-reserve-request",
      value: "tobruk-replacement-reserve",
    },
  );
  assert.throws(
    () => prepareConditionalOpeningReserveCommand(parsedReserveView, "axis", "synthetic-reserve-candidate", "wrong-side"),
    /does not match/,
  );
  assert.throws(
    () => prepareConditionalOpeningReserveCommand(parsedReserveView, "cw", "unoffered-reserve", "unknown"),
    /unresolved Tobruk reserve alternative offered/,
  );
  const recordedReserveView = structuredClone(reserveView);
  recordedReserveView.own.conditional_opening_reserve_candidates[0].allocation_status = "choice-recorded-unspent";
  recordedReserveView.own.conditional_opening_reserve_candidates[0].unresolved_reason =
    "Tobruk reserve alternative recorded; replacement points remain unspent and inactive";
  recordedReserveView.own.conditional_opening_reserve_candidates[0].selected_alternative =
    "tobruk-replacement-reserve";
  recordedReserveView.own.readiness_reasons.splice(1, 1);
  assert.equal(
    parseHotseatSideView(recordedReserveView, "cw").own.conditional_opening_reserve_candidates[0].selected_alternative,
    "tobruk-replacement-reserve",
  );
  assert.throws(
    () => prepareConditionalOpeningReserveCommand(recordedReserveView, "cw", "synthetic-reserve-candidate", "repeat"),
    /unresolved Tobruk reserve alternative offered/,
  );
  assert.throws(() => parseHotseatSideView(v10, "axis"), /does not match/);
  assert.throws(() => preparePlayerSupplyGroupCommand(parsed, "axis", requirementId, locationOptions[0], "wrong-side"), /does not match/);
  assert.throws(() => preparePlayerSupplyGroupCommand(parsed, "cw", requirementId, "synthetic-hex-three", "unoffered"), /offered by the current/);
  assert.throws(() => parseHotseatSideView({
    ...v10,
    own: {
      ...v10.own,
      player_supply_groups: [{ ...v10.own.player_supply_groups[0], owner: "axis" }],
    },
  }, "cw"), /invalid ownership/);
  assert.throws(() => parseHotseatSideView({
    ...v10,
    own: {
      ...v10.own,
      player_supply_groups: [{ ...v10.own.player_supply_groups[0], unexpected: true }],
    },
  }, "cw"), /unsupported shape/);

  const recorded = structuredClone(v10);
  recorded.own.recorded = 1;
  recorded.own.requirements[0].recorded_value = locationOptions[1];
  recorded.own.player_supply_groups[0].recorded_value = locationOptions[1];
  recorded.own.readiness_reasons = [{ code: "setup_coverage_unverified", reference_id: null }];
  recorded.own.initial_supplies = [1, 2].map((index) => ({
    inventory_id: `${requirementId}:counter:${index}`,
    kind: "regular-supply-unit",
    location: locationOptions[1],
    ammo_points: 7,
    fuel_points: 9,
  }));
  const reopened = parseHotseatSideView(recorded, "cw");
  assert.equal(reopened.own.player_supply_groups[0].recorded_value, locationOptions[1]);
  assert.throws(() => preparePlayerSupplyGroupCommand(reopened, "cw", requirementId, locationOptions[1], "repeat"), /unrecorded placement/);
  assert.throws(() => parseHotseatSideView({
    ...recorded,
    own: { ...recorded.own, initial_supplies: [] },
  }, "cw"), /inventory count is inconsistent/);
});

test("v10 accepts only an offered complete city distribution and prepares a typed command", () => {
  const requirementId = "synthetic-cairo-supply";
  const locationOptions = ["E1730", "E1829", "E1830", "E1930", "E1931"];
  const distributionOptions = ["E1730x3", "E1730x2.E1829x1"];
  const binding = {
    scenario_id: "scenario:synthetic",
    mode: "land-only",
    contract_sha256: "a".repeat(64),
    bundle_id: `sha256:${"b".repeat(64)}`,
    content_sha256: "c".repeat(64),
    source_commit: "d".repeat(40),
    source_tree: "e".repeat(40),
    policy_fingerprint: `sha256:${"f".repeat(64)}`,
    snapshot_digest: `sha256:${"1".repeat(64)}`,
    store_version: 3,
  };
  const v10 = {
    schema: "cna-local-hotseat-view/v10",
    session_binding: binding,
    viewer_side: "cw",
    phase: "session.setup",
    started: false,
    start_eligible: false,
    own: {
      required: 1,
      recorded: 0,
      requirements: [{ id: requirementId, allowed_values: distributionOptions, recorded_value: null }],
      fixed_groups: [],
      initial_units: [],
      initial_supplies: [],
      conditional_opening_reserve_candidates: [],
      first_line_truck_splits: [],
      setup_coverage: {
        single_unit_deployment_rows: 0,
        single_unit_supported_rows: 0,
        single_unit_uninterpreted_rows: 0,
        verified_fixed_groups: 0,
        complete: false,
        start_eligible: false,
      },
      readiness_reasons: [
        { code: "modeled_opening_choice_pending", reference_id: requirementId },
        { code: "setup_coverage_unverified", reference_id: null },
      ],
      opening_headquarters: [],
      scheduled_opening_arrivals: [],
      player_supply_groups: [{
        requirement_id: requirementId,
        owner: "cw",
        count: 3,
        ammo_points: 40,
        fuel_points: 60,
        location_options: locationOptions,
        distribution_options: distributionOptions,
        recorded_value: null,
      }],
    },
    opponent_readiness: { required: 1, recorded: 0, complete: false },
  };
  const parsed = parseHotseatSideView(v10, "cw");
  assert.deepEqual(parsed.own.player_supply_groups[0].distribution_options, distributionOptions);
  const command = preparePlayerSupplyGroupCommand(
    parsed,
    "cw",
    requirementId,
    distributionOptions[1],
    "synthetic-cairo-request",
  );
  assert.deepEqual(command, {
    schema: "cna-local-hotseat-command/v3",
    operation: "player-supply-group-distribution",
    session: binding,
    actor: "cw",
    requirement_id: requirementId,
    request_id: "synthetic-cairo-request",
    distribution: distributionOptions[1],
  });
  assert.throws(
    () => preparePlayerSupplyGroupCommand(parsed, "cw", requirementId, "E1730x4", "bad-count"),
    /offered by the current compiled snapshot/,
  );
  assert.throws(() => parseHotseatSideView({
    ...v10,
    own: {
      ...v10.own,
      player_supply_groups: [{ ...v10.own.player_supply_groups[0], distribution_options: ["E1730x4"] }],
    },
  }, "cw"), /full group/);

  const recorded = structuredClone(v10);
  recorded.own.recorded = 1;
  recorded.own.requirements[0].recorded_value = distributionOptions[1];
  recorded.own.player_supply_groups[0].recorded_value = distributionOptions[1];
  recorded.own.readiness_reasons = [{ code: "setup_coverage_unverified", reference_id: null }];
  recorded.own.initial_supplies = ["E1730", "E1730", "E1829"].map((location, index) => ({
    inventory_id: `${requirementId}:counter:${index + 1}`,
    kind: "regular-supply-unit",
    location,
    ammo_points: 40,
    fuel_points: 60,
  }));
  assert.equal(parseHotseatSideView(recorded, "cw").own.initial_supplies.length, 3);
  recorded.own.initial_supplies[2].location = "E1830";
  assert.throws(() => parseHotseatSideView(recorded, "cw"), /does not match its group choice/);
});

test("accepts typed opening supply stock only in the v2 local snapshot", () => {
  const v2 = {
    ...fixture,
    schema: "cna-local-hotseat-view/v2",
    own: {
      ...fixture.own,
      initial_supplies: [{
        inventory_id: "synthetic-supply-one",
        kind: "regular-supply-unit",
        location: "synthetic-hex-one",
        ammo_points: 40,
        fuel_points: 60,
      }],
    },
  };
  const parsed = parseHotseatSideView(v2, "axis");
  assert.deepEqual(parsed, v2);
  assert.notEqual(parsed.own.initial_supplies, v2.own.initial_supplies);
  const holdingBox = parseHotseatSideView({
    ...v2,
    own: {
      ...v2.own,
      initial_supplies: [{
        inventory_id: "synthetic-box-supply-one",
        kind: "regular-supply-unit",
        location: "tripoli",
        location_kind: "holding-box",
        ammo_points: 5,
        fuel_points: 60,
      }],
    },
  }, "axis");
  assert.equal(holdingBox.own.initial_supplies[0].location_kind, "holding-box");
  assert.throws(() => parseHotseatSideView({
    ...v2,
    own: {
      ...v2.own,
      initial_supplies: [{
        inventory_id: "synthetic-box-supply-one",
        kind: "regular-supply-unit",
        location: "tripolitania",
        location_kind: "holding-box",
        ammo_points: 5,
        fuel_points: 60,
      }],
    },
  }, "axis"), /invalid stock values|unsupported/);
  assert.throws(() => parseHotseatSideView({
    ...v2,
    own: { ...v2.own, initial_supplies: [{ ...v2.own.initial_supplies[0], hidden: true }] },
  }, "axis"), /unsupported shape/);
  assert.throws(() => parseHotseatSideView({
    ...v2,
    own: { ...v2.own, initial_supplies: [{ ...v2.own.initial_supplies[0], fuel_points: 61 }] },
  }, "axis"), /invalid stock values/);
  assert.throws(() => parseHotseatSideView({
    ...v2,
    own: { ...v2.own, initial_supplies: [v2.own.initial_supplies[0], v2.own.initial_supplies[0]] },
  }, "axis"), /repeat an identifier/);
});

test("shows an own conditional reserve without activating either branch", () => {
  const v3 = {
    ...fixture,
    schema: "cna-local-hotseat-view/v3",
    own: {
      ...fixture.own,
      initial_supplies: [],
      conditional_opening_reserve_candidates: [{
        candidate_id: "synthetic-reserve-candidate",
        owner: "axis",
        state: "conditional",
        allocation_status: "unresolved",
        unresolved_reason: "recipient branch requires verified recipients",
        selected_alternative: null,
        rule_reference: "synthetic-rule:1",
        source_pointer: "/sides/axis/special/0",
        replacement_class: "synthetic-class",
        equipment_model: "Synthetic equipment",
        equipment_id_code: "SY",
        points: 2,
        location: { kind: "named-place", place_id: "synthetic-place", hex_id: "C0001", terrain: "city" },
        trained: true,
        fuelled: true,
        active: false,
        alternatives: [
          { kind: "synthetic-recipient-branch", points: 2, points_per_recipient: 1, recipient_count: 2, composition_limits_ignored: true },
          { kind: "synthetic-reserve-branch", points: 2, replacement_class: "synthetic-class", trained: true, fuelled: true },
        ],
        recipient_identities: [
          {
            unit_id: "unit:it:synthetic-one", side: "axis", owner: "it", id_code: "r",
            identity_status: "verified-opening-recipient-identity-only", opening_status: "deployed",
            assigned_parent: null, current_strength_status: "not-derived", location_id: "B0001",
            source_pointer: "/sides/axis/deployments/0/units/0", oa_formation_id: "synthetic-garrison",
          },
          {
            unit_id: "unit:it:synthetic-two", side: "axis", owner: "it", id_code: "dd",
            identity_status: "verified-opening-recipient-identity-only", opening_status: "deployed",
            assigned_parent: null, current_strength_status: "not-derived", location_id: "C0002",
            source_pointer: "/sides/axis/deployments/1/units/0", oa_formation_id: "synthetic-garrison",
          },
        ],
        source: {
          scenario_path: "data/scenarios/synthetic.json",
          scenario_sha256: "a".repeat(64),
          rule_path: "rules/scenarios/synthetic.md",
          rule_sha256: "d".repeat(64),
          oa_path: "data/oa/it.json",
          oa_sha256: "e".repeat(64),
          places_path: "data/map/synthetic-places.json",
          places_sha256: "b".repeat(64),
          map_path: "data/map/synthetic-map.json",
          map_sha256: "c".repeat(64),
        },
      }],
    },
  };
  const parsed = parseHotseatSideView(v3, "axis");
  assert.deepEqual(parsed, v3);
  assert.equal(parsed.own.conditional_opening_reserve_candidates[0].active, false);
  assert.equal(parsed.own.conditional_opening_reserve_candidates[0].selected_alternative, null);
  assert.equal(parsed.own.conditional_opening_reserve_candidates[0].recipient_identities.length, 2);
  assert.equal(parsed.own.conditional_opening_reserve_candidates[0].recipient_identities[0].current_strength_status, "not-derived");
  const legacy = structuredClone(v3);
  delete legacy.own.conditional_opening_reserve_candidates[0].recipient_identities;
  for (const field of ["rule_path", "rule_sha256", "oa_path", "oa_sha256"]) {
    delete legacy.own.conditional_opening_reserve_candidates[0].source[field];
  }
  assert.deepEqual(parseHotseatSideView(legacy, "axis"), legacy);
  const duplicate = structuredClone(v3);
  duplicate.own.conditional_opening_reserve_candidates[0].recipient_identities[1].unit_id =
    duplicate.own.conditional_opening_reserve_candidates[0].recipient_identities[0].unit_id;
  assert.throws(() => parseHotseatSideView(duplicate, "axis"), /repeats a unit/);
  const wrongSide = structuredClone(v3);
  wrongSide.own.conditional_opening_reserve_candidates[0].recipient_identities[1].side = "cw";
  assert.throws(() => parseHotseatSideView(wrongSide, "axis"), /not a verified Land-only/);
  const forgedStrength = structuredClone(v3);
  forgedStrength.own.conditional_opening_reserve_candidates[0].recipient_identities[1].current_toe_points = 9;
  assert.throws(() => parseHotseatSideView(forgedStrength, "axis"), /unsupported shape/);
  assert.throws(() => parseHotseatSideView({
    ...v3,
    own: {
      ...v3.own,
      conditional_opening_reserve_candidates: [{ ...v3.own.conditional_opening_reserve_candidates[0], active: true }],
    },
  }, "axis"), /active, resolved/);
  assert.throws(() => parseHotseatSideView({
    ...v3,
    own: {
      ...v3.own,
      conditional_opening_reserve_candidates: [{ ...v3.own.conditional_opening_reserve_candidates[0], owner: "cw" }],
    },
  }, "axis"), /owned by another side/);
  assert.throws(() => parseHotseatSideView(v3, "cw"), /does not match/);
});

test("shows only source-verified first-line truck splits for the selected side", () => {
  const groupId = "setup.axis.deployment.0.group.location";
  const requirementId = `${groupId}.first-line-truck-motorisation`;
  const v4 = {
    ...fixture,
    schema: "cna-local-hotseat-view/v4",
    own: {
      ...fixture.own,
      initial_supplies: [],
      conditional_opening_reserve_candidates: [],
      fixed_groups: [{ id: groupId, location: "A0001", unit_ids: ["unit:it:synthetic-one", "unit:it:synthetic-two"] }],
      required: 2,
      recorded: 1,
      requirements: [
        { id: groupId, allowed_values: ["A0001"], recorded_value: "A0001" },
        { id: requirementId, allowed_values: ["split-1-1", "split-2-0"], recorded_value: null },
      ],
      first_line_truck_splits: [{
        requirement_id: requirementId,
        group_id: groupId,
        location: "A0001",
        truck_counts: { medium: 2 },
        motorisation_points: 2,
        recipients: [
          { unit_id: "unit:it:synthetic-one", current_toe_points: 2, current_toe_basis: "oa-n-mark-equals-maximum", transport_basis: "foot-infantry-not-meharisti" },
          { unit_id: "unit:it:synthetic-two", current_toe_points: 1, current_toe_basis: "oa-explicit-toe-lines", transport_basis: "gun-with-cpa-0-plus" },
        ],
        choices: [
          { value: "split-1-1", allocations: [{ unit_id: "unit:it:synthetic-one", motorisation_points: 1 }, { unit_id: "unit:it:synthetic-two", motorisation_points: 1 }] },
          { value: "split-2-0", allocations: [{ unit_id: "unit:it:synthetic-one", motorisation_points: 2 }, { unit_id: "unit:it:synthetic-two", motorisation_points: 0 }] },
        ],
        recorded_value: null,
      }],
    },
  };
  const parsed = parseHotseatSideView(v4, "axis");
  assert.deepEqual(parsed, v4);
  assert.deepEqual(recordedFixedGroupExcerpts(parsed), [{
    group_id: groupId,
    location: "A0001",
    unit_ids: ["unit:it:synthetic-one", "unit:it:synthetic-two"],
    truck_split: { recorded: false },
  }]);

  const unrecordedGroup = structuredClone(v4);
  unrecordedGroup.own.recorded = 0;
  unrecordedGroup.own.requirements[0].recorded_value = null;
  assert.deepEqual(
    recordedFixedGroupExcerpts(parseHotseatSideView(unrecordedGroup, "axis")),
    [],
    "an expected but unrecorded group does not appear in the setup excerpt",
  );

  const recordedSplit = structuredClone(v4);
  recordedSplit.own.recorded = 2;
  recordedSplit.own.requirements[1].recorded_value = "split-1-1";
  recordedSplit.own.first_line_truck_splits[0].recorded_value = "split-1-1";
  assert.deepEqual(recordedFixedGroupExcerpts(parseHotseatSideView(recordedSplit, "axis")), [{
    group_id: groupId,
    location: "A0001",
    unit_ids: ["unit:it:synthetic-one", "unit:it:synthetic-two"],
    truck_split: {
      recorded: true,
      value: "split-1-1",
      truck_counts: { medium: 2 },
      motorisation_points: 2,
      allocations: [
        { unit_id: "unit:it:synthetic-one", motorisation_points: 1 },
        { unit_id: "unit:it:synthetic-two", motorisation_points: 1 },
      ],
    },
  }]);

  const duplicate = structuredClone(v4);
  duplicate.own.first_line_truck_splits[0].choices[1].allocations[0].motorisation_points = 1;
  assert.throws(() => parseHotseatSideView(duplicate, "axis"), /whole-pool distribution/);
  const outsideGroup = structuredClone(v4);
  outsideGroup.own.first_line_truck_splits[0].recipients[1].unit_id = "unit:it:outside";
  assert.throws(() => parseHotseatSideView(outsideGroup, "axis"), /distinct members of the fixed group/);
  const hiddenField = structuredClone(v4);
  hiddenField.own.first_line_truck_splits[0].unverified = true;
  assert.throws(() => parseHotseatSideView(hiddenField, "axis"), /unsupported shape/);

  const twoGroups = structuredClone(v4);
  const secondGroupId = "synthetic-second-group";
  const secondRequirementId = `${secondGroupId}.first-line-truck-motorisation`;
  const secondUnitIds = ["unit:it:synthetic-three", "unit:it:synthetic-four"];
  const secondSplit = structuredClone(twoGroups.own.first_line_truck_splits[0]);
  secondSplit.requirement_id = secondRequirementId;
  secondSplit.group_id = secondGroupId;
  secondSplit.location = "A0002";
  secondSplit.recipients.forEach((recipient, index) => {
    recipient.unit_id = secondUnitIds[index];
  });
  secondSplit.choices.forEach((choice) => {
    choice.allocations.forEach((allocation, index) => {
      allocation.unit_id = secondUnitIds[index];
    });
  });
  twoGroups.own.fixed_groups.push({
    id: secondGroupId,
    location: "A0002",
    unit_ids: secondUnitIds,
  });
  twoGroups.own.requirements.push(
    { id: secondGroupId, allowed_values: ["A0002"], recorded_value: "A0002" },
    { id: secondRequirementId, allowed_values: ["split-1-1", "split-2-0"], recorded_value: null },
  );
  twoGroups.own.first_line_truck_splits.push(secondSplit);
  twoGroups.own.required = 4;
  twoGroups.own.recorded = 2;
  const parsedTwoGroups = parseHotseatSideView(twoGroups, "axis");
  assert.equal(parsedTwoGroups.own.first_line_truck_splits.length, 2);

  const duplicateGroup = structuredClone(twoGroups);
  duplicateGroup.own.first_line_truck_splits[1] = structuredClone(
    duplicateGroup.own.first_line_truck_splits[0],
  );
  assert.throws(() => parseHotseatSideView(duplicateGroup, "axis"), /more than one/);
  assert.throws(() => parseHotseatSideView(v4, "cw"), /does not match/);
});

test("prepares an unapplied truck command bound to the parsed session and explicit offer", () => {
  const sourceView = {
    ...fixture,
    schema: "cna-local-hotseat-view/v5",
    session_binding: {
      scenario_id: "scenario:synthetic",
      mode: "land-only",
      contract_sha256: "a".repeat(64),
      bundle_id: `sha256:${"b".repeat(64)}`,
      content_sha256: "c".repeat(64),
      source_commit: "d".repeat(40),
      source_tree: "e".repeat(40),
      policy_fingerprint: `sha256:${"f".repeat(64)}`,
      snapshot_digest: `sha256:${"1".repeat(64)}`,
      store_version: 1,
    },
    own: {
      ...fixture.own,
      initial_supplies: [],
      conditional_opening_reserve_candidates: [],
      fixed_groups: [{ id: "synthetic-group", location: "A0001", unit_ids: ["unit-one", "unit-two"] }],
      required: 1,
      recorded: 0,
      requirements: [{ id: "synthetic-split", allowed_values: ["split-1-1", "split-2-0"], recorded_value: null }],
      first_line_truck_splits: [{
        requirement_id: "synthetic-split",
        group_id: "synthetic-group",
        location: "A0001",
        truck_counts: { medium: 2 },
        motorisation_points: 2,
        recipients: [
          { unit_id: "unit-one", current_toe_points: 2, current_toe_basis: "oa-n-mark-equals-maximum", transport_basis: "foot-infantry-not-meharisti" },
          { unit_id: "unit-two", current_toe_points: 1, current_toe_basis: "oa-explicit-toe-lines", transport_basis: "gun-with-cpa-0-plus" },
        ],
        choices: [{
          value: "split-1-1",
          allocations: [{ unit_id: "unit-one", motorisation_points: 1 }, { unit_id: "unit-two", motorisation_points: 1 }],
        }, {
          value: "split-2-0",
          allocations: [{ unit_id: "unit-one", motorisation_points: 2 }, { unit_id: "unit-two", motorisation_points: 0 }],
        }],
        recorded_value: null,
      }],
    },
  };
  const parsed = parseHotseatSideView(sourceView, "axis");
  const command = prepareFirstLineTruckCommand(parsed, "axis", "synthetic-split", "split-1-1", "request-one");
  assert.deepEqual(command, {
    schema: "cna-local-hotseat-command/v1",
    operation: "first-line-truck-split",
    session: parsed.session_binding,
    actor: "axis",
    requirement_id: "synthetic-split",
    request_id: "request-one",
    value: "split-1-1",
  });
  assert.throws(() => prepareFirstLineTruckCommand(parsed, "cw", "synthetic-split", "split-1-1", "request-two"), /does not match/);
  assert.throws(() => prepareFirstLineTruckCommand(parsed, "axis", "synthetic-split", "unoffered", "request-two"), /unrecorded split offered/);
  const badBinding = structuredClone(sourceView);
  badBinding.session_binding.snapshot_digest = "forged";
  assert.throws(() => parseHotseatSideView(badBinding, "axis"), /snapshot_digest session pin/);

  const batchSourceView = structuredClone(sourceView);
  const secondGroupId = "synthetic-group-two";
  const secondRequirementId = "synthetic-split-two";
  const secondUnitIds = ["unit-three", "unit-four"];
  const secondSplit = structuredClone(batchSourceView.own.first_line_truck_splits[0]);
  secondSplit.requirement_id = secondRequirementId;
  secondSplit.group_id = secondGroupId;
  secondSplit.location = "A0002";
  secondSplit.recipients.forEach((recipient, index) => {
    recipient.unit_id = secondUnitIds[index];
  });
  secondSplit.choices.forEach((choice) => {
    choice.allocations.forEach((allocation, index) => {
      allocation.unit_id = secondUnitIds[index];
    });
  });
  batchSourceView.own.fixed_groups.push({
    id: secondGroupId,
    location: "A0002",
    unit_ids: secondUnitIds,
  });
  batchSourceView.own.requirements.push({
    id: secondRequirementId,
    allowed_values: ["split-1-1", "split-2-0"],
    recorded_value: null,
  });
  batchSourceView.own.first_line_truck_splits.push(secondSplit);
  batchSourceView.own.required = 2;
  const parsedBatch = parseHotseatSideView(batchSourceView, "axis");
  const batchCommand = prepareFirstLineTruckBatchCommand(
    parsedBatch,
    "axis",
    { [secondRequirementId]: "split-2-0", "synthetic-split": "split-1-1" },
    "batch-request",
  );
  assert.deepEqual(batchCommand, {
    schema: "cna-local-hotseat-command/v2",
    operation: "first-line-truck-splits",
    session: parsedBatch.session_binding,
    actor: "axis",
    request_id: "batch-request",
    splits: [
      { requirement_id: "synthetic-split", value: "split-1-1" },
      { requirement_id: secondRequirementId, value: "split-2-0" },
    ],
  });
  assert.throws(() => prepareFirstLineTruckBatchCommand(
    parsedBatch,
    "axis",
    { "synthetic-split": "split-1-1" },
    "batch-missing",
  ), /every pending group/);
  assert.throws(() => prepareFirstLineTruckBatchCommand(
    parsedBatch,
    "axis",
    { "synthetic-split": "split-1-1", [secondRequirementId]: "unoffered" },
    "batch-unoffered",
  ), /offered split/);
  assert.throws(() => prepareFirstLineTruckBatchCommand(
    parsedBatch,
    "cw",
    { "synthetic-split": "split-1-1", [secondRequirementId]: "split-2-0" },
    "batch-wrong-side",
  ), /does not match/);

  const readinessView = {
    ...sourceView,
    schema: "cna-local-hotseat-view/v6",
    own: {
      ...sourceView.own,
      setup_coverage: {
        single_unit_deployment_rows: 1,
        single_unit_supported_rows: 1,
        single_unit_uninterpreted_rows: 0,
        verified_fixed_groups: 1,
        complete: false,
        start_eligible: false,
      },
      readiness_reasons: [
        { code: "modeled_opening_choice_pending", reference_id: "synthetic-split" },
        { code: "modeled_opening_choice_pending", reference_id: "setup.cw.supply.replaces.2.together-location" },
        { code: "setup_coverage_unverified", reference_id: null },
      ],
      requirements: [
        ...sourceView.own.requirements,
        {
          id: "setup.cw.supply.replaces.2.together-location",
          allowed_values: Array.from({ length: 513 }, (_, index) => `D${String(index).padStart(4, "0")}`),
          recorded_value: null,
        },
      ],
      required: sourceView.own.requirements.length + 1,
    },
  };
  const parsedReadiness = parseHotseatSideView(readinessView, "axis");
  assert.deepEqual(parsedReadiness, readinessView);
  assert.equal(
    prepareFirstLineTruckCommand(parsedReadiness, "axis", "synthetic-split", "split-1-1", "request-three").value,
    "split-1-1",
  );
  const missingSupplyReason = structuredClone(readinessView);
  missingSupplyReason.own.readiness_reasons = missingSupplyReason.own.readiness_reasons.filter(
    ({ reference_id }) => reference_id !== "setup.cw.supply.replaces.2.together-location",
  );
  assert.throws(() => parseHotseatSideView(missingSupplyReason, "axis"), /do not match the verified source/);
  const hqView = {
    ...readinessView,
    schema: "cna-local-hotseat-view/v7",
    own: {
      ...readinessView.own,
      opening_headquarters: [{
        unit_id: "unit:it:fixture-hq",
        side: "axis",
        nation: "it",
        location: "C4807",
        source_pointer: "/sides/axis/deployments/10/units/0",
        scenario_scope: "headquarters-counter-only",
        characteristics: {
          id_code: "d",
          reference: "unit-characteristics:it:d",
          unit_type: "Headquarters",
          equivalent: "hq",
          echelon: "division",
          cpa: { kind: "printed", value: "30*" },
          combat_ratings: {
            anti_air: { kind: "blank" }, barrage: { kind: "blank" },
            anti_armour: { kind: "blank" }, vulnerability: { kind: "blank" },
            armour_protection: { kind: "blank" }, close_assault_offence: { kind: "blank" },
            close_assault_defence: { kind: "blank" },
          },
          maximum_toe: { kind: "printed", value: "(1)" },
          assignment_note: "Synthetic printed assignment note",
        },
        organization: {
          assigned_parent: null,
          formation_id: "formation:fixture",
          included_unit_ids: ["unit:it:fixture-hq"],
          included_subordinate_unit_ids: [],
        },
        strength: {
          status: "explicit-current",
          basis: "oa-explicit-toe-lines",
          current_toe_points: 1,
          weapon_system_points: [{ weapon_id: "weapon:it:fixture", points: 1 }],
        },
        source: {
          scenario_path: "data/scenarios/grazianis-offensive.json",
          scenario_sha256: "a".repeat(64),
          oa_path: "data/oa/it.json",
          oa_sha256: "b".repeat(64),
          characteristics_path: "data/tables/unit-characteristics.json",
          characteristics_sha256: "c".repeat(64),
          map_path: "data/map/hexes.json",
          map_sha256: "d".repeat(64),
          places_path: "data/map/places.json",
          places_sha256: "e".repeat(64),
          rules: [
            { reference: "CNA1979:59.2", path: "rules/scenarios/00-reading-scenarios.md", sha256: "1".repeat(64) },
            { reference: "CNA1979:3.3", path: "rules/10-units-and-state.md", sha256: "2".repeat(64) },
            { reference: "CNA1979:3.31", path: "rules/10-units-and-state.md", sha256: "3".repeat(64) },
            { reference: "CNA1979:3.34", path: "rules/10-units-and-state.md", sha256: "4".repeat(64) },
            { reference: "CNA1979:3.5", path: "rules/10-units-and-state.md", sha256: "5".repeat(64) },
          ],
        },
      }],
    },
  };
  const parsedHqView = parseHotseatSideView(hqView, "axis");
  assert.equal(parsedHqView.own.opening_headquarters[0].strength.current_toe_points, 1);
  assert.deepEqual(parsedHqView.own.opening_headquarters[0].characteristics.maximum_toe, { kind: "printed", value: "(1)" });
  assert.deepEqual(parsedHqView.own.opening_headquarters[0].organization.included_subordinate_unit_ids, []);
  assert.equal(
    prepareFirstLineTruckCommand(parsedHqView, "axis", "synthetic-split", "split-1-1", "request-hq").value,
    "split-1-1",
  );
  const leakedSubordinate = structuredClone(hqView);
  leakedSubordinate.own.opening_headquarters[0].organization.included_subordinate_unit_ids = ["unit:it:fixture-child"];
  assert.throws(() => parseHotseatSideView(leakedSubordinate, "axis"), /unsupported subordinate/);
  const falseClear = structuredClone(readinessView);
  falseClear.own.readiness_reasons = [{ code: "setup_coverage_unverified", reference_id: null }];
  assert.throws(() => parseHotseatSideView(falseClear, "axis"), /do not match the verified source and saved state/);
  const unsupportedCoverage = structuredClone(readinessView);
  unsupportedCoverage.own.setup_coverage.complete = true;
  assert.throws(() => parseHotseatSideView(unsupportedCoverage, "axis"), /unexpectedly complete/);
  const forgedReason = structuredClone(readinessView);
  forgedReason.own.readiness_reasons[0].reference_id = "opponent-requirement";
  assert.throws(() => parseHotseatSideView(forgedReason, "axis"), /do not match the verified source and saved state/);
});

test("requires an explicit matching side and rejects unknown schema fields", () => {
  assert.throws(() => parseHotseatSideView(fixture, "cw"), /does not match/);
  assert.throws(() => parseHotseatSideView({ ...fixture, hidden_opponent: ["secret"] }, "axis"), /not a supported hotseat-side snapshot/);
  assert.throws(() => parseHotseatSideView({ ...fixture, schema: "cna-local-hotseat-view/v99" }, "axis"), /unsupported version/);
  assert.throws(() => parseHotseatSideView(fixture, "both"), /Choose a side/);
});

test("rejects unknown nested fields, another side's unit, and forged readiness", () => {
  assert.throws(() => parseHotseatSideView({
    ...fixture,
    own: { ...fixture.own, requirements: [{ ...fixture.own.requirements[0], opponent_secret: "hidden" }] },
  }, "axis"), /unsupported shape/);
  assert.throws(() => parseHotseatSideView({
    ...fixture,
    own: { ...fixture.own, initial_units: [{ ...fixture.own.initial_units[0], side: "cw" }] },
  }, "axis"), /outside the selected side/);
  assert.throws(() => parseHotseatSideView({
    ...fixture,
    opponent_readiness: { ...fixture.opponent_readiness, complete: true },
  }, "axis"), /inconsistent/);
  assert.throws(() => parseHotseatSideView({
    ...fixture,
    opponent_readiness: { ...fixture.opponent_readiness, recorded: 3 },
  }, "axis"), /inconsistent/);
});

test("rejects inconsistent own counts, unlisted choices, and unknown fields on units", () => {
  assert.throws(() => parseHotseatSideView({
    ...fixture,
    own: { ...fixture.own, recorded: 0 },
  }, "axis"), /counts do not match/);
  assert.throws(() => parseHotseatSideView({
    ...fixture,
    own: {
      ...fixture.own,
      requirements: [{ ...fixture.own.requirements[0], recorded_value: "synthetic-hex-two" }],
    },
  }, "axis"), /not allowed/);
  assert.throws(() => parseHotseatSideView({
    ...fixture,
    own: {
      ...fixture.own,
      initial_units: [{ ...fixture.own.initial_units[0], guessed_rating: 9 }],
    },
  }, "axis"), /unsupported shape/);
});

test("invalidates a delayed file result when the side or next file changes", () => {
  const gate = createHotseatReadGate();
  gate.selectSide("axis");
  const axisRead = gate.beginRead("axis");
  gate.selectSide("cw");
  assert.equal(gate.isCurrent(axisRead), false);

  const cwRead = gate.beginRead("cw");
  const replacementRead = gate.beginRead("cw");
  assert.equal(gate.isCurrent(cwRead), false);
  assert.equal(gate.isCurrent(replacementRead), true);
});
