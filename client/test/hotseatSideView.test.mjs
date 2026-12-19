import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { test } from "node:test";
import { createHotseatReadGate, parseHotseatSideView } from "../src/hotseat-side-view-parser.js";

const fixturePath = new URL("./fixtures/hotseat-side-view-synthetic.json", import.meta.url);
const fixture = JSON.parse(await readFile(fixturePath, "utf8"));

test("accepts and copies a versioned side-scoped local snapshot", () => {
  const parsed = parseHotseatSideView(fixture, "axis");
  assert.deepEqual(parsed, fixture);
  assert.notEqual(parsed, fixture);
  assert.notEqual(parsed.own, fixture.own);
  assert.equal(parsed.own.initial_units[0].location, "synthetic-hex-one");
  assert.equal(parsed.opponent_readiness.complete, false);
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
