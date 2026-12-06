import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { test } from "node:test";
import { parseSetupProgressProjection } from "../src/setupProgressProjection.js";

const fixturePath = new URL("./fixtures/setup-progress-synthetic.json", import.meta.url);
const fixture = JSON.parse(await readFile(fixturePath, "utf8"));

test("accepts and copies the synthetic versioned projection", () => {
  const parsed = parseSetupProgressProjection(fixture);
  assert.deepEqual(parsed, fixture);
  assert.notEqual(parsed, fixture);
  assert.notEqual(parsed.blockers, fixture.blockers);
});

test("rejects unsupported versions, extra fields, and unknown blocker labels", () => {
  assert.throws(() => parseSetupProgressProjection({ ...fixture, schema: "cna-setup-progress/v99" }));
  assert.throws(() => parseSetupProgressProjection({ ...fixture, private_state: "must not be accepted" }));
  assert.throws(() => parseSetupProgressProjection({ ...fixture, blockers: [...fixture.blockers, "unknown"] }));
});

test("rejects inconsistent counts and pending status without the start guard", () => {
  assert.throws(() => parseSetupProgressProjection({
    ...fixture,
    fixed_groups: { verified: 9, total: 8 },
  }));
  assert.throws(() => parseSetupProgressProjection({
    ...fixture,
    blockers: ["fixed_groups_pending"],
  }));
});

test("rejects duplicate labels and non-object input", () => {
  assert.throws(() => parseSetupProgressProjection({
    ...fixture,
    blockers: ["start_blocked", "start_blocked"],
  }));
  assert.throws(() => parseSetupProgressProjection(null));
});
