const HOTSEAT_VIEW_SCHEMAS = new Set([
  "cna-local-hotseat-view/v1",
  "cna-local-hotseat-view/v2",
  "cna-local-hotseat-view/v3",
  "cna-local-hotseat-view/v4",
  "cna-local-hotseat-view/v5",
  "cna-local-hotseat-view/v6",
  "cna-local-hotseat-view/v7",
  "cna-local-hotseat-view/v8",
  "cna-local-hotseat-view/v9",
  "cna-local-hotseat-view/v10",
  "cna-local-hotseat-view/v11",
  "cna-local-hotseat-view/v12",
  "cna-local-hotseat-view/v13",
  "cna-local-hotseat-view/v14",
  "cna-local-hotseat-view/v15",
  "cna-local-hotseat-view/v16",
  "cna-local-hotseat-view/v17",
  "cna-local-hotseat-view/v18",
]);
const SIDES = new Set(["axis", "cw"]);
const MAX_ITEMS = 10000;
const MAX_GROUPS = 1000;
const MAX_TEXT_LENGTH = 256;
const OPENING_DUMMY_GROUPS = new Map([
  ["setup.cw.supply.replaces.3.dummy-location", { owner: "cw", location: "D3613" }],
  ["setup.axis.supply.replaces.8.dummy-location", { owner: "axis", location: "C0103" }],
  ["setup.axis.supply.replaces.9.dummy-location", { owner: "axis", location: "C0104" }],
]);

function isRecord(value) {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function hasExactKeys(value, expected) {
  if (!isRecord(value)) return false;
  const actual = Object.keys(value).sort();
  const allowed = [...expected].sort();
  return actual.length === allowed.length && actual.every((key, index) => key === allowed[index]);
}

function boundedCount(value, maximum = MAX_ITEMS) {
  return Number.isSafeInteger(value) && value >= 0 && value <= maximum;
}

function boundedText(value, field, maximum = MAX_TEXT_LENGTH) {
  if (typeof value !== "string" || value.length === 0 || value.length > maximum || value.trim() !== value) {
    throw new Error(`The ${field} is invalid.`);
  }
  if ([...value].some((character) => character.codePointAt(0) < 32 || character.codePointAt(0) === 127)) {
    throw new Error(`The ${field} is invalid.`);
  }
  return value;
}

function boundedId(value, field) {
  return boundedText(value, field, 192);
}

function uniqueStrings(values, field, maximum) {
  if (!Array.isArray(values) || values.length === 0 || values.length > maximum) {
    throw new Error(`The ${field} list is invalid.`);
  }
  const copied = values.map((value) => boundedId(value, field));
  if (new Set(copied).size !== copied.length) throw new Error(`The ${field} list repeats an identifier.`);
  return copied;
}

function validateOwnState(own, viewerSide, schema, sessionBinding) {
  const v17 = (schema === "cna-local-hotseat-view/v17" || schema === "cna-local-hotseat-view/v18");
  const v16 = schema === "cna-local-hotseat-view/v16" || v17;
  const v15 = schema === "cna-local-hotseat-view/v15" || v16;
  const v14 = schema === "cna-local-hotseat-view/v14" || v15;
  const v13 = schema === "cna-local-hotseat-view/v13" || v14;
  const v10OrLater = schema === "cna-local-hotseat-view/v10" || schema === "cna-local-hotseat-view/v11" || schema === "cna-local-hotseat-view/v12" || v13;
  const v11 = schema === "cna-local-hotseat-view/v11" || schema === "cna-local-hotseat-view/v12" || v13;
  const v12 = schema === "cna-local-hotseat-view/v12" || v13;
  const v9OrLater = schema === "cna-local-hotseat-view/v9" || v10OrLater;
  const v8 = schema === "cna-local-hotseat-view/v8" || v9OrLater;
  const v7OrLater = schema === "cna-local-hotseat-view/v7" || v8;
  const v6OrLater = schema === "cna-local-hotseat-view/v6" || v7OrLater;
  const v5OrLater = schema === "cna-local-hotseat-view/v5" || v6OrLater;
  const v4OrLater = schema === "cna-local-hotseat-view/v4" || v5OrLater;
  const ownKeys = ["required", "recorded", "requirements", "fixed_groups", "initial_units"];
  if (schema === "cna-local-hotseat-view/v2" || schema === "cna-local-hotseat-view/v3" || v4OrLater) {
    ownKeys.push("initial_supplies");
  }
  if (schema === "cna-local-hotseat-view/v3" || v4OrLater) ownKeys.push("conditional_opening_reserve_candidates");
  if (v4OrLater) ownKeys.push("first_line_truck_splits");
  if (v6OrLater) ownKeys.push("setup_coverage", "readiness_reasons");
  if (v7OrLater) ownKeys.push("opening_headquarters");
  if (v9OrLater) ownKeys.push("scheduled_opening_arrivals");
  if (v10OrLater) ownKeys.push("player_supply_groups");
  if (v11) ownKeys.push("opening_dummy_supply_groups");
  if (v12) ownKeys.push("opening_rail_terminal");
  if (schema === "cna-local-hotseat-view/v18") ownKeys.push("opening_harbor");
  if (v14) ownKeys.push("fixed_units");
  if (!hasExactKeys(own, ownKeys)) {
    throw new Error("The selected side's setup details have an unsupported shape.");
  }
  if (!Array.isArray(own.requirements) || own.requirements.length > MAX_ITEMS ||
      !Array.isArray(own.fixed_groups) || own.fixed_groups.length > MAX_GROUPS ||
      !Array.isArray(own.initial_units) || own.initial_units.length > MAX_ITEMS ||
      ((schema === "cna-local-hotseat-view/v2" || schema === "cna-local-hotseat-view/v3" || v4OrLater) &&
        (!Array.isArray(own.initial_supplies) || own.initial_supplies.length > MAX_ITEMS))) {
    throw new Error("The selected side's setup lists are invalid or too large.");
  }

  const requirements = own.requirements.map((requirement) => {
    if (!hasExactKeys(requirement, ["id", "allowed_values", "recorded_value"])) {
      throw new Error("A setup requirement has an unsupported shape.");
    }
    const id = boundedId(requirement.id, "requirement ID");
    let recordedValue = null;
    if (requirement.recorded_value !== null) {
      recordedValue = boundedId(requirement.recorded_value, "recorded value");
    }
    const dummyRequirement = OPENING_DUMMY_GROUPS.has(id);
    const pendingDummy = dummyRequirement;
    if (!Array.isArray(requirement.allowed_values) || requirement.allowed_values.length > 2048 ||
        (requirement.allowed_values.length === 0 && !pendingDummy)) {
      throw new Error("A setup requirement has an invalid allowed-value list.");
    }
    const allowedValues = requirement.allowed_values.map((value) => boundedId(value, "allowed value"));
    if (new Set(allowedValues).size !== allowedValues.length ||
        recordedValue !== null && !dummyRequirement && !allowedValues.includes(recordedValue)) {
      throw new Error("A recorded value is not allowed by its setup requirement.");
    }
    return { id, allowed_values: allowedValues, recorded_value: recordedValue };
  });
  if (new Set(requirements.map(({ id }) => id)).size !== requirements.length) {
    throw new Error("The selected side's requirements repeat an identifier.");
  }

  const fixedGroups = own.fixed_groups.map((group) => {
    const groupKeys = v13
      ? ["id", "location", "unit_ids", "attachments", "opening_relationships", "starting_attachment_rule"]
      : v8
      ? ["id", "location", "unit_ids", "attachments"]
      : ["id", "location", "unit_ids"];
    if (v16) groupKeys.push("location_kind");
    if ((v16 && group.location_kind === "holding-box") || (v17 && Object.hasOwn(group, "oa_members"))) groupKeys.push("oa_members");
    if (!hasExactKeys(group, groupKeys)) {
      throw new Error("A fixed group has an unsupported shape.");
    }
    const id = boundedId(group.id, "fixed-group ID");
    const location = boundedId(group.location, "fixed-group location");
    const unitIds = uniqueStrings(group.unit_ids, "fixed-group unit ID", MAX_ITEMS);
    const result = {
      id,
      location,
      unit_ids: unitIds,
    };
    if (v16) {
      if (group.location_kind === "holding-box") {
        const expected = [{"unit_id":"unit:it:2nd-ccnn-div-hq","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/29/units/0"}},{"unit_id":"unit:it:238th-legion-hq","assigned_parent":"unit:it:2nd-ccnn-div-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/29/units/1"}},{"unit_id":"unit:it:138th-infantry-bn","assigned_parent":"unit:it:238th-legion-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/29/units/2"}},{"unit_id":"unit:it:140th-infantry-bn","assigned_parent":"unit:it:238th-legion-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/29/units/3"}},{"unit_id":"unit:it:145th-infantry-bn","assigned_parent":"unit:it:238th-legion-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/29/units/4"}},{"unit_id":"unit:it:231st-legion-hq","assigned_parent":"unit:it:2nd-ccnn-div-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/29/units/5"}},{"unit_id":"unit:it:131st-infantry-bn","assigned_parent":"unit:it:231st-legion-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/29/units/6"}},{"unit_id":"unit:it:132nd-infantry-bn","assigned_parent":"unit:it:231st-legion-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/29/units/7"}},{"unit_id":"unit:it:135th-infantry-bn","assigned_parent":"unit:it:231st-legion-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/29/units/8"}},{"unit_id":"unit:it:202nd-machinegun-bn","assigned_parent":"unit:it:2nd-ccnn-div-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/29/units/9"}},{"unit_id":"unit:it:202nd-artillery-regt","assigned_parent":"unit:it:2nd-ccnn-div-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/29/units/10"}},{"unit_id":"unit:it:202nd-engineer-bn","assigned_parent":"unit:it:2nd-ccnn-div-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/29/units/11"}},{"unit_id":"unit:it:202nd-bersaglieri-mitrg-coy","assigned_parent":"unit:it:2nd-ccnn-div-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/29/units/12"}},{"unit_id":"unit:it:250th-legion-hq","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/31/units/0"}},{"unit_id":"unit:it:81st-infantry-bn","assigned_parent":"unit:it:250th-legion-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/31/units/1"}},{"unit_id":"unit:it:156th-infantry-bn","assigned_parent":"unit:it:250th-legion-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/31/units/2"}},{"unit_id":"unit:it:158th-infantry-bn","assigned_parent":"unit:it:250th-legion-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/31/units/3"}},{"unit_id":"unit:it:203rd-machinegun-bn","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/31/units/4"}},{"unit_id":"unit:it:214th-artillery-regt","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/31/units/5"}},{"unit_id":"unit:it:203rd-engineer-bn","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/31/units/6"}},{"unit_id":"unit:it:xxii-corps-artillery-regt","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/28/units/23"}},{"unit_id":"unit:it:xxiii-corps-artillery-regt","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/28/units/24"}}];
        if (id !== "setup.axis.deployment.24.group.location" || location !== "tripoli" ||
            viewerSide !== "axis" || sessionBinding?.scenario_id !== "scenario:grazianis-offensive" ||
            sessionBinding?.mode !== "land-only" || !Array.isArray(group.oa_members) ||
            !Array.isArray(group.attachments) || group.attachments.length !== 0 ||
            unitIds.length !== expected.length || group.oa_members.length !== expected.length ||
            expected.some((entry, index) => {
              const supplied = group.oa_members[index];
              return unitIds[index] !== entry.unit_id ||
                !hasExactKeys(supplied, ["unit_id", "assigned_parent", "oa_source"]) ||
                !hasExactKeys(supplied.oa_source, ["path", "sha256", "pointer"]) ||
                supplied.unit_id !== entry.unit_id || supplied.assigned_parent !== entry.assigned_parent ||
                Object.keys(entry.oa_source).some((key) => supplied.oa_source[key] !== entry.oa_source[key]);
            })) throw new Error("Invalid Tripoli OA roster.");
        result.oa_members = expected;
      } else if (v17 && Object.hasOwn(group, "oa_members")) {
        const expected = {"setup.axis.deployment.4.group.location":{"location":"C3919","side":"axis","members":[{"unit_id":"unit:it:aresca-1st-regt-hq","assigned_parent":"unit:it:libyan-tank-command-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/4/units/1"}},{"unit_id":"unit:it:xxil-tank-bn","assigned_parent":"unit:it:aresca-1st-regt-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/4/units/2"}}]},"setup.cw.deployment.8.group.location":{"location":"D3612","side":"cw","members":[{"unit_id":"unit:cw:7th-armored-div-hq","assigned_parent":null,"oa_source":{"path":"data/oa/cw.json","sha256":"456fce8a1e2917cb3ad2488ba8cde5f5f418a8bd08190fdf0e25c70202fdebe2","pointer":"/formations/0/units/0"}},{"unit_id":"unit:cw:4th-armored-bde-hq","assigned_parent":"unit:cw:7th-armored-div-hq","oa_source":{"path":"data/oa/cw.json","sha256":"456fce8a1e2917cb3ad2488ba8cde5f5f418a8bd08190fdf0e25c70202fdebe2","pointer":"/formations/0/units/1"}},{"unit_id":"unit:cw:6-rtr","assigned_parent":"unit:cw:4th-armored-bde-hq","oa_source":{"path":"data/oa/cw.json","sha256":"456fce8a1e2917cb3ad2488ba8cde5f5f418a8bd08190fdf0e25c70202fdebe2","pointer":"/formations/0/units/2"}},{"unit_id":"unit:cw:7-hus","assigned_parent":"unit:cw:4th-armored-bde-hq","oa_source":{"path":"data/oa/cw.json","sha256":"456fce8a1e2917cb3ad2488ba8cde5f5f418a8bd08190fdf0e25c70202fdebe2","pointer":"/formations/0/units/3"}},{"unit_id":"unit:cw:7th-armored-bde-hq","assigned_parent":"unit:cw:7th-armored-div-hq","oa_source":{"path":"data/oa/cw.json","sha256":"456fce8a1e2917cb3ad2488ba8cde5f5f418a8bd08190fdf0e25c70202fdebe2","pointer":"/formations/0/units/4"}},{"unit_id":"unit:cw:8-hus","assigned_parent":"unit:cw:7th-armored-bde-hq","oa_source":{"path":"data/oa/cw.json","sha256":"456fce8a1e2917cb3ad2488ba8cde5f5f418a8bd08190fdf0e25c70202fdebe2","pointer":"/formations/0/units/6"}},{"unit_id":"unit:cw:7-spt-hq","assigned_parent":"unit:cw:7th-armored-div-hq","oa_source":{"path":"data/oa/cw.json","sha256":"456fce8a1e2917cb3ad2488ba8cde5f5f418a8bd08190fdf0e25c70202fdebe2","pointer":"/formations/0/units/7"}}]},"setup.cw.deployment.9.group.location":{"location":"D3615","side":"cw","members":[{"unit_id":"unit:cw:4-in-hq","assigned_parent":null,"oa_source":{"path":"data/oa/cw.json","sha256":"456fce8a1e2917cb3ad2488ba8cde5f5f418a8bd08190fdf0e25c70202fdebe2","pointer":"/formations/1/units/0"}},{"unit_id":"unit:cw:5-in-hq","assigned_parent":"unit:cw:4-in-hq","oa_source":{"path":"data/oa/cw.json","sha256":"456fce8a1e2917cb3ad2488ba8cde5f5f418a8bd08190fdf0e25c70202fdebe2","pointer":"/formations/1/units/1"}},{"unit_id":"unit:cw:1-rfslr","assigned_parent":"unit:cw:5-in-hq","oa_source":{"path":"data/oa/cw.json","sha256":"456fce8a1e2917cb3ad2488ba8cde5f5f418a8bd08190fdf0e25c70202fdebe2","pointer":"/formations/1/units/2"}},{"unit_id":"unit:cw:3-1-pjb","assigned_parent":"unit:cw:5-in-hq","oa_source":{"path":"data/oa/cw.json","sha256":"456fce8a1e2917cb3ad2488ba8cde5f5f418a8bd08190fdf0e25c70202fdebe2","pointer":"/formations/1/units/3"}},{"unit_id":"unit:cw:4-6-rajrf","assigned_parent":"unit:cw:5-in-hq","oa_source":{"path":"data/oa/cw.json","sha256":"456fce8a1e2917cb3ad2488ba8cde5f5f418a8bd08190fdf0e25c70202fdebe2","pointer":"/formations/1/units/4"}},{"unit_id":"unit:cw:11-in-hq","assigned_parent":"unit:cw:4-in-hq","oa_source":{"path":"data/oa/cw.json","sha256":"456fce8a1e2917cb3ad2488ba8cde5f5f418a8bd08190fdf0e25c70202fdebe2","pointer":"/formations/1/units/9"}},{"unit_id":"unit:cw:2-cmrn","assigned_parent":"unit:cw:11-in-hq","oa_source":{"path":"data/oa/cw.json","sha256":"456fce8a1e2917cb3ad2488ba8cde5f5f418a8bd08190fdf0e25c70202fdebe2","pointer":"/formations/1/units/10"}},{"unit_id":"unit:cw:1-6-rajrf","assigned_parent":"unit:cw:11-in-hq","oa_source":{"path":"data/oa/cw.json","sha256":"456fce8a1e2917cb3ad2488ba8cde5f5f418a8bd08190fdf0e25c70202fdebe2","pointer":"/formations/1/units/11"}},{"unit_id":"unit:cw:4-7-rajpt","assigned_parent":"unit:cw:11-in-hq","oa_source":{"path":"data/oa/cw.json","sha256":"456fce8a1e2917cb3ad2488ba8cde5f5f418a8bd08190fdf0e25c70202fdebe2","pointer":"/formations/1/units/12"}},{"unit_id":"unit:cw:1-cih","assigned_parent":"unit:cw:4-in-hq","oa_source":{"path":"data/oa/cw.json","sha256":"456fce8a1e2917cb3ad2488ba8cde5f5f418a8bd08190fdf0e25c70202fdebe2","pointer":"/formations/1/units/13"}},{"unit_id":"unit:cw:25-fld","assigned_parent":"unit:cw:4-in-hq","oa_source":{"path":"data/oa/cw.json","sha256":"456fce8a1e2917cb3ad2488ba8cde5f5f418a8bd08190fdf0e25c70202fdebe2","pointer":"/formations/1/units/15"}}]},"setup.axis.deployment.9.group.location":{"location":"C4321","side":"axis","members":[{"unit_id":"unit:it:trivioli-2nd-regt-hq","assigned_parent":"unit:it:libyan-tank-command-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/4/units/6"}},{"unit_id":"unit:it:xxl-tank-bn","assigned_parent":"unit:it:trivioli-2nd-regt-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/4/units/8"}},{"unit_id":"unit:it:lxl-tank-bn","assigned_parent":"unit:it:trivioli-2nd-regt-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/4/units/9"}},{"unit_id":"unit:it:lxil-tank-bn","assigned_parent":"unit:it:trivioli-2nd-regt-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/4/units/10"}},{"unit_id":"unit:it:30th-gaf-s-di-c-hq","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/21/units/0"}},{"unit_id":"unit:it:i-30-gaf-s-di-c-bn","assigned_parent":"unit:it:30th-gaf-s-di-c-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/21/units/1"}},{"unit_id":"unit:it:ii-30-gaf-s-di-c-bn","assigned_parent":"unit:it:30th-gaf-s-di-c-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/21/units/2"}},{"unit_id":"unit:it:iii-30-gaf-s-di-c-bn","assigned_parent":"unit:it:30th-gaf-s-di-c-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/21/units/3"}},{"unit_id":"unit:it:vec-machinegun-bn","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/21/units/4"}},{"unit_id":"unit:it:30-gaf-antitank-bn","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/21/units/5"}},{"unit_id":"unit:it:8th-gaf-s-di-c-arty-regt","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/21/units/6"}},{"unit_id":"unit:it:9th-gaf-s-di-c-arty-regt","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/21/units/7"}},{"unit_id":"unit:it:10th-gaf-s-di-c-arty-regt","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/21/units/8"}},{"unit_id":"unit:it:v-coastal-defense-arty-group","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/21/units/9"}},{"unit_id":"unit:it:xvii-anti-air-group","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/21/units/10"}}]},"setup.axis.deployment.10.group.location":{"location":"C4807","side":"axis","members":[{"unit_id":"unit:it:libyan-tank-command-hq","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/4/units/0"}},{"unit_id":"unit:it:31st-gaf-s-di-c-hq","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/20/units/0"}},{"unit_id":"unit:it:i-31-gaf-s-di-c-bn","assigned_parent":"unit:it:31st-gaf-s-di-c-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/20/units/1"}},{"unit_id":"unit:it:ii-31-gaf-s-di-c-bn","assigned_parent":"unit:it:31st-gaf-s-di-c-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/20/units/2"}},{"unit_id":"unit:it:iii-31-gaf-s-di-c-bn","assigned_parent":"unit:it:31st-gaf-s-di-c-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/20/units/3"}},{"unit_id":"unit:it:32nd-gaf-s-di-c-hq","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/20/units/4"}},{"unit_id":"unit:it:i-32-gaf-s-di-c-bn","assigned_parent":"unit:it:32nd-gaf-s-di-c-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/20/units/5"}},{"unit_id":"unit:it:ii-32-gaf-s-di-c-bn","assigned_parent":"unit:it:32nd-gaf-s-di-c-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/20/units/6"}},{"unit_id":"unit:it:iii-32-gaf-s-di-c-bn","assigned_parent":"unit:it:32nd-gaf-s-di-c-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/20/units/7"}},{"unit_id":"unit:it:marine-regimental-hq","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/20/units/8"}},{"unit_id":"unit:it:1st-marine-bn","assigned_parent":"unit:it:marine-regimental-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/20/units/9"}},{"unit_id":"unit:it:2nd-marine-bn","assigned_parent":"unit:it:marine-regimental-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/20/units/10"}},{"unit_id":"unit:it:3rd-marine-bn","assigned_parent":"unit:it:marine-regimental-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/20/units/11"}},{"unit_id":"unit:it:xxxi-libyan-coast-def-bn","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/20/units/12"}},{"unit_id":"unit:it:5th-artiglieri-regt","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/20/units/13"}},{"unit_id":"unit:it:6th-artiglieri-regt","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/20/units/14"}},{"unit_id":"unit:it:7th-artiglieri-regt","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/20/units/15"}},{"unit_id":"unit:it:1st-tobruk-cd-arty-group","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/20/units/16"}},{"unit_id":"unit:it:2nd-tobruk-cd-arty-group","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/20/units/17"}},{"unit_id":"unit:it:3rd-tobruk-cd-arty-group","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/20/units/18"}},{"unit_id":"unit:it:4th-tobruk-cd-arty-group","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/20/units/19"}},{"unit_id":"unit:it:5th-tobruk-cd-arty-group","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/20/units/20"}},{"unit_id":"unit:it:tobruk-light-aa-bn","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/20/units/21"}}]},"setup.axis.deployment.20.group.location":{"location":"A4130","side":"axis","members":[{"unit_id":"unit:it:soluch-garrison-at-coy","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/24/units/5"}},{"unit_id":"unit:it:soluch-garrison-arty-regt","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/24/units/6"}},{"unit_id":"unit:it:x-corps-artillery-regt","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/28/units/21"}}]}}[id];
        if (!expected || expected.side !== viewerSide || expected.location !== location ||
            group.location_kind !== "fixed-hex" || sessionBinding?.scenario_id !== "scenario:grazianis-offensive" ||
            sessionBinding?.mode !== "land-only" || group.attachments.length !== 0 ||
            !Array.isArray(group.oa_members) || unitIds.length !== expected.members.length ||
            group.oa_members.length !== expected.members.length ||
            expected.members.some((entry, index) => {
              const supplied = group.oa_members[index];
              return unitIds[index] !== entry.unit_id ||
                !hasExactKeys(supplied, ["unit_id", "assigned_parent", "oa_source"]) ||
                !hasExactKeys(supplied.oa_source, ["path", "sha256", "pointer"]) ||
                supplied.unit_id !== entry.unit_id || supplied.assigned_parent !== entry.assigned_parent ||
                Object.keys(entry.oa_source).some((key) => supplied.oa_source[key] !== entry.oa_source[key]);
            })) throw new Error("Invalid retained HQ OA roster.");
        result.oa_members = expected.members;
      } else if ((sessionBinding?.scenario_id === "scenario:grazianis-offensive" && sessionBinding?.mode === "land-only" && ["setup.axis.deployment.4.group.location", "setup.axis.deployment.9.group.location", "setup.axis.deployment.10.group.location", "setup.axis.deployment.20.group.location", "setup.cw.deployment.8.group.location", "setup.cw.deployment.9.group.location"].includes(id)) || group.location_kind !== "fixed-hex" || id === "setup.axis.deployment.24.group.location" ||
          !/^[A-EM][0-9]{4}$/.test(location)) {
        throw new Error("Unsupported fixed group location kind.");
      }
      result.location_kind = group.location_kind;
    }
    if (v8) {
      if (!Array.isArray(group.attachments) || group.attachments.length > 1) {
        throw new Error("A fixed group's opening attachments are invalid.");
      }
      result.attachments = group.attachments.map((attachment) => {
        if (!hasExactKeys(attachment, ["unit_id", "attached_to", "assigned_parent"])) {
          throw new Error("A fixed-group opening attachment has an unsupported shape.");
        }
        const unitId = boundedId(attachment.unit_id, "attached unit ID");
        const attachedTo = boundedId(attachment.attached_to, "active attachment parent");
        const assignedParent = boundedId(attachment.assigned_parent, "assigned parent");
        if (unitId === attachedTo || assignedParent === attachedTo || assignedParent === unitId ||
            unitIds.length !== 2 || unitIds[0] !== attachedTo || unitIds[1] !== unitId) {
          throw new Error("A fixed-group attachment conflicts with its direct unit pair.");
        }
        return { unit_id: unitId, attached_to: attachedTo, assigned_parent: assignedParent };
      });
    }
    if (v13) {
      if (!Array.isArray(group.opening_relationships) || group.opening_relationships.length > 5) {
        throw new Error("A fixed group's source relationships are invalid.");
      }
      const openingRelationships = group.opening_relationships.map((relationship) => {
        if (!hasExactKeys(relationship, [
          "unit_id", "active_parent", "scenario_relation", "scenario_source_pointer",
          "oa_assigned_parent", "oa_source",
        ]) || !hasExactKeys(relationship.oa_source, ["path", "sha256", "pointer"])) {
          throw new Error("A fixed-group source relationship has an unsupported shape.");
        }
        const unitId = boundedId(relationship.unit_id, "relationship unit ID");
        const activeParent = boundedId(relationship.active_parent, "active group parent");
        const scenarioRelation = boundedId(relationship.scenario_relation, "scenario relation");
        const scenarioPointer = boundedText(relationship.scenario_source_pointer, "scenario relationship pointer");
        const oaAssignedParent = relationship.oa_assigned_parent === null
          ? null
          : boundedId(relationship.oa_assigned_parent, "nominal OA parent");
        const oaSource = {
          path: boundedText(relationship.oa_source.path, "OA source path"),
          sha256: boundedText(relationship.oa_source.sha256, "OA source digest"),
          pointer: boundedText(relationship.oa_source.pointer, "OA source pointer"),
        };
        if (!/^[0-9a-f]{64}$/.test(oaSource.sha256) ||
            !["attached", "assigned"].includes(scenarioRelation) ||
            activeParent !== unitIds[0] || !unitIds.includes(unitId)) {
          throw new Error("A fixed-group source relationship is inconsistent.");
        }
        return {
          unit_id: unitId,
          active_parent: activeParent,
          scenario_relation: scenarioRelation,
          scenario_source_pointer: scenarioPointer,
          oa_assigned_parent: oaAssignedParent,
          oa_source: oaSource,
        };
      });
      let startingAttachmentRule = null;
      if (group.starting_attachment_rule !== null) {
        if (!hasExactKeys(group.starting_attachment_rule, ["reference", "path", "sha256"])) {
          throw new Error("A fixed-group attachment rule has an unsupported shape.");
        }
        startingAttachmentRule = {
          reference: boundedText(group.starting_attachment_rule.reference, "attachment rule reference"),
          path: boundedText(group.starting_attachment_rule.path, "attachment rule path"),
          sha256: boundedText(group.starting_attachment_rule.sha256, "attachment rule digest"),
        };
        if (!/^[0-9a-f]{64}$/.test(startingAttachmentRule.sha256)) {
          throw new Error("A fixed-group attachment rule digest is invalid.");
        }
      }
      const garrisonGroupId = "setup.cw.deployment.7.group.location";
      if (id === garrisonGroupId) {
        const expectedMembers = [
          "unit:cw:selby-force-the-matruh-garrison", "unit:cw:1-essex", "unit:cw:1-dur-lt",
          "unit:cw:1-sostff", "unit:cw:1-buffs", "unit:cw:1-hamp",
        ];
        const expectedRelations = [
          ["unit:cw:1-essex", "attached", "/sides/cw/deployments/7/units/0/attached/0", "/formations/3/units/12", "unit:cw:23rd-infantry-bde-hq"],
          ["unit:cw:1-dur-lt", "attached", "/sides/cw/deployments/7/units/0/attached/1", "/formations/3/units/13", "unit:cw:23rd-infantry-bde-hq"],
          ["unit:cw:1-sostff", "attached", "/sides/cw/deployments/7/units/0/attached/2", "/formations/7/units/4", null],
          ["unit:cw:1-buffs", "assigned", "/sides/cw/deployments/7/units/0/assigned/0", "/formations/7/units/0", null],
          ["unit:cw:1-hamp", "assigned", "/sides/cw/deployments/7/units/0/assigned/1", "/formations/7/units/2", null],
        ];
        if (location !== "D3714" || unitIds.join("\n") !== expectedMembers.join("\n") ||
            openingRelationships.length !== 5 ||
            startingAttachmentRule?.reference !== "CNA1979:4.25" ||
            startingAttachmentRule.path !== "rules/70-organisation.md" ||
            openingRelationships.some((relationship, index) => {
              const [unitId, scenarioRelation, scenarioPointer, oaPointer, oaParent] = expectedRelations[index];
              return relationship.unit_id !== unitId ||
                relationship.active_parent !== expectedMembers[0] ||
                relationship.scenario_relation !== scenarioRelation ||
                relationship.scenario_source_pointer !== scenarioPointer ||
                relationship.oa_assigned_parent !== oaParent ||
                relationship.oa_source.path !== "data/oa/cw.json" ||
                relationship.oa_source.pointer !== oaPointer;
            })) {
          throw new Error("The Matruh garrison group is incomplete or inconsistent.");
        }
      } else if (openingRelationships.length !== 0 || startingAttachmentRule !== null) {
        throw new Error("An unsupported fixed-group relationship was supplied.");
      }
      result.opening_relationships = openingRelationships;
      result.starting_attachment_rule = startingAttachmentRule;
    }
    return result;
  });
  if (new Set(fixedGroups.map(({ id }) => id)).size !== fixedGroups.length) {
    throw new Error("The selected side's fixed groups repeat an identifier.");
  }

  const initialUnits = own.initial_units.map((unit) => {
    if (!hasExactKeys(unit, [
      "unit_id", "side", "nation", "location", "unit_type", "current_toe_points", "maximum_toe_points",
    ])) {
      throw new Error("An initial unit has an unsupported shape.");
    }
    const side = boundedText(unit.side, "unit side", 16);
    if (side !== viewerSide) throw new Error("The file contains a unit outside the selected side.");
    if (!Number.isSafeInteger(unit.current_toe_points) || unit.current_toe_points <= 0 ||
        !Number.isSafeInteger(unit.maximum_toe_points) || unit.maximum_toe_points < unit.current_toe_points ||
        unit.maximum_toe_points > 1000000) {
      throw new Error("An initial unit's current and maximum strength are invalid.");
    }
    return {
      unit_id: boundedId(unit.unit_id, "unit ID"),
      side,
      nation: boundedText(unit.nation, "unit nation", 64),
      location: boundedId(unit.location, "unit location"),
      unit_type: boundedText(unit.unit_type, "unit type", 128),
      current_toe_points: unit.current_toe_points,
      maximum_toe_points: unit.maximum_toe_points,
    };
  });
  if (new Set(initialUnits.map(({ unit_id }) => unit_id)).size !== initialUnits.length) {
    throw new Error("The selected side's initial units repeat an identifier.");
  }

  const initialSupplies = schema === "cna-local-hotseat-view/v2" || schema === "cna-local-hotseat-view/v3" || v4OrLater
    ? own.initial_supplies.map((supply) => {
      const hasBoxTag = Object.hasOwn(supply, "location_kind");
      if (!hasExactKeys(supply, hasBoxTag
        ? ["inventory_id", "kind", "location", "location_kind", "ammo_points", "fuel_points"]
        : ["inventory_id", "kind", "location", "ammo_points", "fuel_points"])) {
        throw new Error("An initial supply record has an unsupported shape.");
      }
      const ammoPoints = supply.ammo_points;
      const fuelPoints = supply.fuel_points;
      if (supply.kind !== "regular-supply-unit" ||
          hasBoxTag && (supply.location_kind !== "holding-box" || supply.location !== "tripoli") ||
          !Number.isSafeInteger(ammoPoints) || ammoPoints < 0 || ammoPoints > 40 ||
          !Number.isSafeInteger(fuelPoints) || fuelPoints < 0 || fuelPoints > 60 ||
          (ammoPoints === 0 && fuelPoints === 0)) {
        throw new Error("An initial supply record has invalid stock values.");
      }
      const resolved = {
        inventory_id: boundedId(supply.inventory_id, "supply inventory ID"),
        kind: supply.kind,
        location: boundedId(supply.location, "supply location"),
        ammo_points: ammoPoints,
        fuel_points: fuelPoints,
      };
      if (hasBoxTag) resolved.location_kind = "holding-box";
      return resolved;
    })
    : [];
  if (new Set(initialSupplies.map(({ inventory_id }) => inventory_id)).size !== initialSupplies.length) {
    throw new Error("The selected side's initial supply records repeat an identifier.");
  }

  const conditionalReserves = schema === "cna-local-hotseat-view/v3" || v4OrLater
    ? own.conditional_opening_reserve_candidates.map((candidate) => {
      const legacyRecipientProjection = !Object.hasOwn(candidate, "recipient_identities");
      const candidateKeys = [
        "candidate_id", "owner", "state", "allocation_status", "unresolved_reason", "selected_alternative",
        "rule_reference", "source_pointer", "replacement_class", "equipment_model", "equipment_id_code", "points",
        "location", "trained", "fuelled", "active", "alternatives", "source",
        ...(legacyRecipientProjection ? [] : ["recipient_identities"]),
      ];
      if (!hasExactKeys(candidate, candidateKeys)) throw new Error("A conditional reserve candidate has an unsupported shape.");
      const reserveUnresolved = candidate.allocation_status === "unresolved" && candidate.selected_alternative === null;
      const reserveSelected = candidate.allocation_status === "choice-recorded-unspent" &&
        candidate.selected_alternative === "tobruk-replacement-reserve";
      if (boundedText(candidate.owner, "reserve owner", 16) !== viewerSide ||
          candidate.state !== "conditional" || (!reserveUnresolved && !reserveSelected) ||
          boundedText(candidate.unresolved_reason, "reserve blocker") === "" || candidate.active !== false ||
          candidate.trained !== true || candidate.fuelled !== true ||
          !Number.isSafeInteger(candidate.points) || candidate.points <= 0 || candidate.points > 1000000) {
        throw new Error("A conditional reserve is active, resolved, or owned by another side.");
      }
      const location = candidate.location;
      if (!hasExactKeys(location, ["kind", "place_id", "hex_id", "terrain"]) || location.kind !== "named-place") {
        throw new Error("A conditional reserve location is invalid.");
      }
      const normalizedLocation = {
        kind: location.kind,
        place_id: boundedId(location.place_id, "reserve place ID"),
        hex_id: boundedId(location.hex_id, "reserve map cell"),
        terrain: boundedText(location.terrain, "reserve terrain"),
      };
      if (!Array.isArray(candidate.alternatives) || candidate.alternatives.length !== 2) {
        throw new Error("A conditional reserve must preserve both source alternatives.");
      }
      const alternatives = candidate.alternatives.map((alternative) => {
        if (!isRecord(alternative) || !Number.isSafeInteger(alternative.points) ||
            alternative.points !== candidate.points ||
            Object.keys(alternative).some((key) => ![
              "kind", "points", "points_per_recipient", "recipient_count", "composition_limits_ignored",
              "replacement_class", "trained", "fuelled",
            ].includes(key))) {
          throw new Error("A conditional reserve alternative is invalid.");
        }
        const copied = { kind: boundedText(alternative.kind, "reserve alternative"), points: alternative.points };
        for (const field of ["points_per_recipient", "recipient_count"]) {
          if (Object.hasOwn(alternative, field)) {
            if (!Number.isSafeInteger(alternative[field]) || alternative[field] <= 0) {
              throw new Error("A reserve recipient count is invalid.");
            }
            copied[field] = alternative[field];
          }
        }
        if (Object.hasOwn(alternative, "composition_limits_ignored")) {
          if (typeof alternative.composition_limits_ignored !== "boolean") throw new Error("A reserve composition flag is invalid.");
          copied.composition_limits_ignored = alternative.composition_limits_ignored;
        }
        if (Object.hasOwn(alternative, "replacement_class")) copied.replacement_class = boundedText(alternative.replacement_class, "replacement class");
        for (const field of ["trained", "fuelled"]) {
          if (Object.hasOwn(alternative, field)) {
            if (typeof alternative[field] !== "boolean") throw new Error("A reserve readiness flag is invalid.");
            copied[field] = alternative[field];
          }
        }
        return copied;
      });
      if (alternatives[0].kind === alternatives[1].kind) throw new Error("A conditional reserve repeats an alternative.");
      const recipientIdentities = legacyRecipientProjection
        ? []
        : (() => {
          if (!Array.isArray(candidate.recipient_identities) || candidate.recipient_identities.length < 2) {
            throw new Error("A verified recipient projection needs two distinct opening units.");
          }
          const recipients = candidate.recipient_identities.map((recipient) => {
            if (!hasExactKeys(recipient, [
              "unit_id", "side", "owner", "id_code", "identity_status", "opening_status", "assigned_parent",
              "current_strength_status", "location_id", "source_pointer", "oa_formation_id",
            ])) throw new Error("A reserve recipient identity has an unsupported shape.");
            const sourcePointer = boundedText(recipient.source_pointer, "recipient source pointer");
            if (!/^\/sides\/axis\/deployments\/\d+\/units\/0$/.test(sourcePointer) ||
                recipient.side !== "axis" || recipient.owner !== "it" ||
                recipient.identity_status !== "verified-opening-recipient-identity-only" ||
                recipient.opening_status !== "deployed" || recipient.assigned_parent !== null ||
                recipient.current_strength_status !== "not-derived" ||
                ["ss", "tt", "uu"].includes(recipient.id_code)) {
              throw new Error("A reserve recipient identity is not a verified Land-only opening unit.");
            }
            return {
              unit_id: boundedId(recipient.unit_id, "recipient unit ID"),
              side: recipient.side,
              owner: recipient.owner,
              id_code: boundedId(recipient.id_code, "recipient unit code"),
              identity_status: recipient.identity_status,
              opening_status: recipient.opening_status,
              assigned_parent: null,
              current_strength_status: recipient.current_strength_status,
              location_id: boundedId(recipient.location_id, "recipient opening location"),
              source_pointer: sourcePointer,
              oa_formation_id: boundedId(recipient.oa_formation_id, "recipient OA formation ID"),
            };
          });
          if (new Set(recipients.map(({ unit_id }) => unit_id)).size !== recipients.length ||
              new Set(recipients.map(({ source_pointer }) => source_pointer)).size !== recipients.length) {
            throw new Error("The reserve recipient projection repeats a unit or source row.");
          }
          return recipients;
        })();
      const source = candidate.source;
      const sourceKeys = legacyRecipientProjection
        ? ["scenario_path", "scenario_sha256", "places_path", "places_sha256", "map_path", "map_sha256"]
        : ["scenario_path", "scenario_sha256", "rule_path", "rule_sha256", "oa_path", "oa_sha256", "places_path", "places_sha256", "map_path", "map_sha256"];
      if (!hasExactKeys(source, sourceKeys)) {
        throw new Error("A conditional reserve source binding is invalid.");
      }
      const normalizedSource = {};
      for (const key of ["scenario_path", "places_path", "map_path"]) normalizedSource[key] = boundedText(source[key], "reserve source path");
      if (!legacyRecipientProjection) {
        for (const key of ["rule_path", "oa_path"]) normalizedSource[key] = boundedText(source[key], "reserve source path");
      }
      for (const key of ["scenario_sha256", "places_sha256", "map_sha256"]) {
        if (typeof source[key] !== "string" || !/^[0-9a-f]{64}$/.test(source[key])) throw new Error("A reserve source digest is invalid.");
        normalizedSource[key] = source[key];
      }
      if (!legacyRecipientProjection) {
        for (const key of ["rule_sha256", "oa_sha256"]) {
          if (typeof source[key] !== "string" || !/^[0-9a-f]{64}$/.test(source[key])) throw new Error("A reserve source digest is invalid.");
          normalizedSource[key] = source[key];
        }
      }
      const sourcePointer = boundedText(candidate.source_pointer, "reserve source pointer");
      if (!/^\/sides\/[a-z]+\/special\/\d+$/.test(sourcePointer)) throw new Error("A reserve source pointer is invalid.");
      return {
        candidate_id: boundedId(candidate.candidate_id, "reserve candidate ID"),
        owner: viewerSide,
        state: candidate.state,
        allocation_status: candidate.allocation_status,
        unresolved_reason: boundedText(candidate.unresolved_reason, "reserve blocker"),
        selected_alternative: reserveSelected ? candidate.selected_alternative : null,
        rule_reference: boundedText(candidate.rule_reference, "reserve rule reference"),
        source_pointer: sourcePointer,
        replacement_class: boundedText(candidate.replacement_class, "replacement class"),
        equipment_model: boundedText(candidate.equipment_model, "reserve equipment"),
        equipment_id_code: boundedText(candidate.equipment_id_code, "reserve equipment code"),
        points: candidate.points,
        location: normalizedLocation,
        trained: true,
        fuelled: true,
        active: false,
        alternatives,
        ...(legacyRecipientProjection ? {} : { recipient_identities: recipientIdentities }),
        source: normalizedSource,
      };
    })
    : [];
  if (new Set(conditionalReserves.map(({ candidate_id }) => candidate_id)).size !== conditionalReserves.length) {
    throw new Error("The selected side's conditional reserve candidates repeat an identifier.");
  }

  const firstLineTruckSplits = v4OrLater
    ? validateFirstLineTruckSplits(own.first_line_truck_splits, viewerSide, requirements, fixedGroups)
    : [];
  const playerSupplyGroups = v10OrLater
    ? validatePlayerSupplyGroups(own.player_supply_groups, viewerSide, requirements, initialSupplies)
    : [];
  const openingDummySupplyGroups = v11
    ? validateOpeningDummySupplyGroups(own.opening_dummy_supply_groups, viewerSide, requirements)
    : [];
  const openingRailTerminal = v12
    ? v14 && own.opening_rail_terminal === null
      ? null
      : validateOpeningRailTerminal(own.opening_rail_terminal)
    : null;
  const fixedUnits = v14 ? validateFixedUnits(own.fixed_units, requirements, v15, sessionBinding) : [];
  const setupCoverage = v6OrLater ? validateSetupCoverage(own.setup_coverage) : null;
  const readinessReasons = v6OrLater
    ? validateReadinessReasons(own.readiness_reasons, setupCoverage, firstLineTruckSplits, conditionalReserves, requirements, playerSupplyGroups, openingDummySupplyGroups)
    : null;
  const openingHeadquarters = v7OrLater
    ? validateOpeningHeadquarters(own.opening_headquarters, viewerSide)
    : [];
  const scheduledOpeningArrivals = v9OrLater
    ? validateScheduledOpeningArrivals(own.scheduled_opening_arrivals, viewerSide)
    : [];
  const recorded = requirements.filter(({ recorded_value }) => recorded_value !== null).length;
  if (!boundedCount(own.required) || own.required !== requirements.length ||
      !boundedCount(own.recorded) || own.recorded !== recorded) {
    throw new Error("The selected side's setup counts do not match its listed requirements.");
  }
  const normalized = {
    required: own.required,
    recorded: own.recorded,
    requirements,
    fixed_groups: fixedGroups,
    initial_units: initialUnits,
  };
  if (schema === "cna-local-hotseat-view/v2" || schema === "cna-local-hotseat-view/v3" || v4OrLater) normalized.initial_supplies = initialSupplies;
  if (schema === "cna-local-hotseat-view/v3" || v4OrLater) normalized.conditional_opening_reserve_candidates = conditionalReserves;
  if (v4OrLater) normalized.first_line_truck_splits = firstLineTruckSplits;
  if (v6OrLater) {
    normalized.setup_coverage = setupCoverage;
    normalized.readiness_reasons = readinessReasons;
  }
  if (v7OrLater) normalized.opening_headquarters = openingHeadquarters;
  if (v9OrLater) normalized.scheduled_opening_arrivals = scheduledOpeningArrivals;
  if (v10OrLater) normalized.player_supply_groups = playerSupplyGroups;
  if (v11) normalized.opening_dummy_supply_groups = openingDummySupplyGroups;
  if (v12) normalized.opening_rail_terminal = openingRailTerminal;
  if (schema === "cna-local-hotseat-view/v18") {
    const expected = {"schema_version":1,"kind":"source-defined-opening-harbor","hex_id":"C4807","place_id":"tobruk","port_efficiency_level":2,"blockship":{"id":"unit:it:the-san-giorgio","present":true},"source_pointer":"/construction/ports/0","oa_source_pointer":"/formations/20/units/22/blockship","sources":[{"path":"data/scenarios/grazianis-offensive.json","sha256":"2058f8b5bb6aa007439648704dce54737519ccf6e2f1ece2613ef762835271b7"},{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c"},{"path":"data/map/places.json","sha256":"87b000f6c57d276698ce31ea8346c674333a330df50d9c7496ab8b73eff0ce95"},{"path":"data/map/hexes.json","sha256":"ea99a78ccbee220bf318c9fd6ccab631fa96c118df7d9d0b9e94904e0978a568"},{"path":"rulings/R-027.md","sha256":"1eb6eb2e3516ec3c9dc72394cc9438028f06ed2e3176553a3f3e37fe31a0010a"},{"path":"rulings/R-151.md","sha256":"9fbdc40dc5d82571d0208b4d7cf0aca99ed37b5492596ff35a769f6a08f9f9c5"}]};
    const canonical = (value) => Array.isArray(value) ? value.map(canonical) : isRecord(value) ? Object.fromEntries(Object.keys(value).sort().map(key => [key, canonical(value[key])])) : value;
    if (JSON.stringify(canonical(own.opening_harbor)) !== JSON.stringify(canonical(expected)) ||
        !sessionBinding || sessionBinding.scenario_id !== "scenario:grazianis-offensive" || sessionBinding.mode !== "land-only") throw new Error("Invalid source-bound opening harbor.");
    normalized.opening_harbor = expected;
  }
  if (v14) normalized.fixed_units = fixedUnits;
  return normalized;
}

function validateFixedUnits(value, requirements, typedLocations = false, sessionBinding = null) {
  if (!Array.isArray(value) || value.length > MAX_ITEMS) {
    throw new Error("The selected side's fixed units are invalid or too large.");
  }
  const requirementsById = new Map(requirements.map((requirement) => [requirement.id, requirement]));
  const units = value.map((unit) => {
    const hasLocationKind = isRecord(unit) && Object.hasOwn(unit, "location_kind");
    if (!hasExactKeys(unit, hasLocationKind
      ? ["requirement_id", "unit_id", "location_kind", "location", "source_pointer", "recorded_value"]
      : ["requirement_id", "unit_id", "location", "source_pointer", "recorded_value"]) ||
        hasLocationKind && !typedLocations) {
      throw new Error("A fixed unit has an unsupported shape.");
    }
    const requirementId = boundedId(unit.requirement_id, "fixed-unit requirement ID");
    const unitId = boundedId(unit.unit_id, "fixed unit ID");
    const location = boundedId(unit.location, "fixed-unit location");
    const locationKind = hasLocationKind ? boundedId(unit.location_kind, "fixed-unit location kind") : "fixed-hex";
    const sourcePointer = boundedText(unit.source_pointer, "fixed-unit source pointer");
    const requirement = requirementsById.get(requirementId);
    const recordedValue = unit.recorded_value === null
      ? null
      : boundedId(unit.recorded_value, "recorded fixed-unit location");
    const validHex = locationKind === "fixed-hex" && /^[A-EM][0-9]{4}$/.test(location);
    const validTripolitania = locationKind === "holding-box" &&
      unitId === "unit:it:4th-fanterie-mtr-regt" &&
      sourcePointer === "/sides/axis/deployments/25" && location === "tripolitania" &&
      sessionBinding?.scenario_id === "scenario:grazianis-offensive" && sessionBinding?.mode === "land-only";
    if (!requirement || !(validHex || validTripolitania) || requirement.allowed_values.length !== 1 ||
        requirement.allowed_values[0] !== location || requirement.recorded_value !== recordedValue ||
        recordedValue !== null && recordedValue !== location) {
      throw new Error("A fixed unit does not match its exact source-verified requirement.");
    }
    return typedLocations
      ? { requirement_id: requirementId, unit_id: unitId, location_kind: locationKind, location, source_pointer: sourcePointer, recorded_value: recordedValue }
      : { requirement_id: requirementId, unit_id: unitId, location, source_pointer: sourcePointer, recorded_value: recordedValue };
  });
  if (new Set(units.map((unit) => unit.requirement_id)).size !== units.length ||
      new Set(units.map((unit) => unit.unit_id)).size !== units.length) {
    throw new Error("The selected side's fixed-unit list repeats an identity.");
  }
  return units;
}

function validatePlayerSupplyGroups(value, viewerSide, requirements, initialSupplies) {
  if (!Array.isArray(value) || value.length > MAX_GROUPS) {
    throw new Error("The selected side's player-supply groups are invalid or too large.");
  }
  const requirementsById = new Map(requirements.map((requirement) => [requirement.id, requirement]));
  const groups = value.map((group) => {
    const baseKeys = [
      "requirement_id", "owner", "count", "ammo_points", "fuel_points", "location_options", "recorded_value",
    ];
    if (!hasExactKeys(group, baseKeys) && !hasExactKeys(group, [...baseKeys, "distribution_options"])) {
      throw new Error("A player-supply group has an unsupported shape.");
    }
    const requirementId = boundedId(group.requirement_id, "player-supply requirement ID");
    const requirement = requirementsById.get(requirementId);
    if (!requirement || group.owner !== viewerSide || !boundedCount(group.count, MAX_GROUPS) || group.count < 1 ||
        !boundedCount(group.ammo_points) || !boundedCount(group.fuel_points) ||
        (group.ammo_points === 0 && group.fuel_points === 0)) {
      throw new Error("A player-supply group has invalid ownership or stock values.");
    }
    const locationOptions = uniqueStrings(group.location_options, "player-supply location option", 2048);
    const distributionOptions = Object.hasOwn(group, "distribution_options")
      ? (() => {
        if (!Array.isArray(group.distribution_options) || group.distribution_options.length > 35) {
          throw new Error("The player-supply distribution option list is invalid or too large.");
        }
        const copied = group.distribution_options.map((option) => boundedId(option, "player-supply distribution option"));
        if (new Set(copied).size !== copied.length) throw new Error("The player-supply distribution option list repeats an option.");
        return copied;
      })()
      : [];
    for (const distribution of distributionOptions) {
      const counts = new Map();
      for (const entry of distribution.split(".")) {
        const match = /^([A-Z][0-9]{4})x([1-9][0-9]*)$/.exec(entry);
        if (!match || !locationOptions.includes(match[1]) || counts.has(match[1])) {
          throw new Error("A player-supply distribution option is invalid.");
        }
        counts.set(match[1], Number(match[2]));
      }
      if (counts.size === 0 || [...counts.values()].reduce((sum, count) => sum + count, 0) !== group.count) {
        throw new Error("A player-supply distribution does not place the full group.");
      }
    }
    const offeredChoices = distributionOptions.length > 0 ? distributionOptions : locationOptions;
    if (offeredChoices.length !== requirement.allowed_values.length ||
        offeredChoices.some((choice, index) => choice !== requirement.allowed_values[index]) ||
        group.recorded_value !== requirement.recorded_value ||
        (group.recorded_value !== null && !offeredChoices.includes(group.recorded_value))) {
      throw new Error("The player-supply group does not match its current verified requirement.");
    }
    const inventoryPrefix = `${requirementId}:counter:`;
    const inventory = initialSupplies.filter((supply) => supply.inventory_id.startsWith(inventoryPrefix));
    if (group.recorded_value === null) {
      if (inventory.length !== 0) throw new Error("A pending player-supply group has recorded inventory.");
    } else {
      if (inventory.length !== group.count) throw new Error("The recorded player-supply inventory count is inconsistent.");
      const recordedLocations = distributionOptions.length > 0
        ? group.recorded_value.split(".").flatMap((entry) => {
          const [location, countText] = entry.split("x");
          return Array(Number(countText)).fill(location);
        })
        : Array(group.count).fill(group.recorded_value);
      for (let index = 1; index <= group.count; index += 1) {
        const counterId = `${inventoryPrefix}${index}`;
        const supply = inventory.find((item) => item.inventory_id === counterId);
        if (!supply || supply.location !== recordedLocations[index - 1] ||
            supply.ammo_points !== group.ammo_points || supply.fuel_points !== group.fuel_points) {
          throw new Error("The recorded player-supply inventory does not match its group choice.");
        }
      }
    }
    return {
      requirement_id: requirementId,
      owner: viewerSide,
      count: group.count,
      ammo_points: group.ammo_points,
      fuel_points: group.fuel_points,
      location_options: locationOptions,
      distribution_options: distributionOptions,
      recorded_value: group.recorded_value,
    };
  });
  if (new Set(groups.map((group) => group.requirement_id)).size !== groups.length) {
    throw new Error("The selected side's player-supply groups repeat a requirement.");
  }
  return groups;
}

function validateOpeningDummySupplyGroups(value, viewerSide, requirements) {
  if (!Array.isArray(value) || value.length > MAX_GROUPS) {
    throw new Error("The selected side's opening dummy groups are invalid or too large.");
  }
  const requirementsById = new Map(requirements.map((requirement) => [requirement.id, requirement]));
  const groups = value.map((group) => {
    if (!hasExactKeys(group, [
      "requirement_id", "owner", "count", "kind", "non_spendable", "location_options", "recorded_value", "marker_ids",
    ])) throw new Error("An opening dummy group has an unsupported shape.");
    const requirementId = boundedId(group.requirement_id, "dummy requirement ID");
    const owner = boundedText(group.owner, "dummy owner", 16);
    const requirement = requirementsById.get(requirementId);
    const expected = OPENING_DUMMY_GROUPS.get(requirementId);
    if (owner !== viewerSide || !expected || owner !== expected.owner ||
        !requirement || group.count !== 3 || group.kind !== "dummy-supply-unit" || group.non_spendable !== true ||
        !Array.isArray(group.location_options) || group.location_options.length > 1) {
      throw new Error("An opening dummy group does not match its verified owner and source row.");
    }
    const locationOptions = group.location_options.map((location) => boundedId(location, "dummy location"));
    if (new Set(locationOptions).size !== locationOptions.length ||
        locationOptions.some((location) => location !== expected.location) ||
        requirement.allowed_values.length !== locationOptions.length ||
        requirement.allowed_values.some((location, index) => location !== locationOptions[index])) {
      throw new Error("An opening dummy group is not bound to the current offered location.");
    }
    let recordedValue = null;
    if (!Array.isArray(group.marker_ids)) {
      throw new Error("An opening dummy group's marker identities are malformed.");
    }
    if (group.recorded_value !== null) {
      recordedValue = boundedId(group.recorded_value, "recorded dummy location");
      if (recordedValue !== expected.location || locationOptions.length !== 0 || requirement.recorded_value !== recordedValue) {
        throw new Error("A recorded opening dummy group has inconsistent location state.");
      }
    } else if (requirement.recorded_value !== null || group.marker_ids.length !== 0) {
      throw new Error("An unrecorded opening dummy group contains applied state.");
    }
    if (!Array.isArray(group.marker_ids) || group.marker_ids.length !== (recordedValue === null ? 0 : 3)) {
      throw new Error("An opening dummy group's marker identities are inconsistent.");
    }
    const markerIds = group.marker_ids.map((marker) => boundedId(marker, "dummy marker ID"));
    if (new Set(markerIds).size !== markerIds.length ||
        recordedValue !== null && markerIds.some((marker, index) => marker !== `${requirementId}:marker:${index + 1}`)) {
      throw new Error("An opening dummy group repeats or forges marker identities.");
    }
    return {
      requirement_id: requirementId,
      owner,
      count: 3,
      kind: "dummy-supply-unit",
      non_spendable: true,
      location_options: locationOptions,
      recorded_value: recordedValue,
      marker_ids: markerIds,
    };
  });
  if (new Set(groups.map((group) => group.requirement_id)).size !== groups.length ||
      viewerSide === "cw" && groups.length !== 1 ||
      viewerSide === "axis" && groups.length !== 0 && groups.length !== 2) {
    throw new Error("The selected side's opening dummy projection is incomplete or exposes another side.");
  }
  const sourceDummyRequirements = requirements
    .filter((requirement) => OPENING_DUMMY_GROUPS.has(requirement.id));
  if (sourceDummyRequirements.some((requirement) => OPENING_DUMMY_GROUPS.get(requirement.id).owner !== viewerSide) ||
      sourceDummyRequirements.length !== groups.length ||
      sourceDummyRequirements.some((requirement) =>
        !groups.some((group) => group.requirement_id === requirement.id))) {
    throw new Error("The selected side's opening dummy requirements do not match its groups.");
  }
  return groups;
}

function validateOpeningRailTerminal(value) {
  if (!hasExactKeys(value, [
    "schema_version", "kind", "status", "place_id", "place_name", "hex_id",
    "source_pointer", "rule_reference", "source",
  ]) || value.schema_version !== 1 || value.kind !== "source-defined-operational-rail-terminal" ||
      value.status !== "operational" || value.place_id !== "mersa-matruh" ||
      value.place_name !== "Mersa Matruh" || value.hex_id !== "D3714" ||
      value.source_pointer !== "/construction/railroad_ends" || value.rule_reference !== "CNA1979:60.7") {
    throw new Error("The opening rail terminal does not match its verified source fact.");
  }
  if (!hasExactKeys(value.source, [
    "scenario_path", "scenario_sha256", "rule_path", "rule_sha256", "map_path", "map_sha256",
    "places_path", "places_sha256",
  ]) || value.source.scenario_path !== "data/scenarios/grazianis-offensive.json" ||
      value.source.rule_path !== "rules/scenarios/10-the-italians.md" ||
      value.source.map_path !== "data/map/hexes.json" || value.source.places_path !== "data/map/places.json") {
    throw new Error("The opening rail terminal source pins are invalid.");
  }
  for (const field of ["scenario_sha256", "rule_sha256", "map_sha256", "places_sha256"]) {
    if (typeof value.source[field] !== "string" || !/^[0-9a-f]{64}$/.test(value.source[field])) {
      throw new Error("The opening rail terminal source hash is invalid.");
    }
  }
  return {
    schema_version: 1,
    kind: value.kind,
    status: value.status,
    place_id: value.place_id,
    place_name: value.place_name,
    hex_id: value.hex_id,
    source_pointer: value.source_pointer,
    rule_reference: value.rule_reference,
    source: { ...value.source },
  };
}

function validateScheduledOpeningArrivals(arrivals, viewerSide) {
  if (!Array.isArray(arrivals) || arrivals.length > 128) {
    throw new Error("The selected side's scheduled-arrival list is invalid or too large.");
  }
  const normalized = arrivals.map((arrival) => {
    if (!hasExactKeys(arrival, [
      "event_id", "unit_id", "game_turn", "opstage", "opening_location",
      "opening_status", "schedule_status", "ruling_reference",
    ])) {
      throw new Error("A scheduled opening arrival has an unsupported shape.");
    }
    const eventId = boundedId(arrival.event_id, "scheduled event ID");
    const unitId = boundedId(arrival.unit_id, "scheduled unit ID");
    const expectedNation = viewerSide === "cw" ? /^unit:cw:/ : /^unit:(?:de|it):/;
    if (!/^reinforcement-schedule:row-\d{4}$/.test(eventId) || !expectedNation.test(unitId) ||
        !Number.isSafeInteger(arrival.game_turn) || arrival.game_turn < 1 || arrival.game_turn > 111 ||
        !Number.isSafeInteger(arrival.opstage) || arrival.opstage < 1 || arrival.opstage > 3 ||
        !["opening_not_confirmed", "confirmed_on_map_no_repeat_arrival"].includes(arrival.opening_status) ||
        arrival.schedule_status !== "not_applied" || arrival.ruling_reference !== "R-096") {
      throw new Error("A scheduled opening arrival is invalid or outside the selected side.");
    }
    return {
      event_id: eventId,
      unit_id: unitId,
      game_turn: arrival.game_turn,
      opstage: arrival.opstage,
      opening_location: boundedId(arrival.opening_location, "opening location"),
      opening_status: arrival.opening_status,
      schedule_status: arrival.schedule_status,
      ruling_reference: arrival.ruling_reference,
    };
  });
  if (new Set(normalized.map(({ event_id }) => event_id)).size !== normalized.length ||
      new Set(normalized.map(({ unit_id }) => unit_id)).size !== normalized.length) {
    throw new Error("The selected side's scheduled arrivals repeat an identifier.");
  }
  return normalized;
}

function validatePrintedCell(value, field) {
  if (hasExactKeys(value, ["kind"]) && value.kind === "blank") return { kind: "blank" };
  if (hasExactKeys(value, ["kind", "value"]) && value.kind === "numeric" && Number.isSafeInteger(value.value)) {
    return { kind: "numeric", value: value.value };
  }
  if (hasExactKeys(value, ["kind", "value"]) && value.kind === "printed") {
    return { kind: "printed", value: boundedText(value.value, `${field} printed value`) };
  }
  throw new Error(`The ${field} printed chart cell is invalid.`);
}

function validateOpeningHeadquarters(value, viewerSide) {
  if (!Array.isArray(value) || value.length > 128) {
    throw new Error("The opening headquarters list is invalid or too large.");
  }
  const seen = new Set();
  return value.map((unit) => {
    if (!hasExactKeys(unit, [
      "unit_id", "side", "nation", "location", "source_pointer", "scenario_scope",
      "characteristics", "organization", "strength", "source",
    ])) throw new Error("An opening headquarters record has an unsupported shape.");
    const unitId = boundedId(unit.unit_id, "opening HQ unit ID");
    if (unit.side !== viewerSide || unit.nation !== "it" || !unitId.startsWith("unit:it:") || seen.has(unitId)) {
      throw new Error("An opening headquarters record is outside the selected side or repeats an identity.");
    }
    seen.add(unitId);
    const location = boundedId(unit.location, "opening HQ location");
    if (!/^[A-E][0-9]{4}$/.test(location) || unit.scenario_scope !== "headquarters-counter-only") {
      throw new Error("An opening headquarters location or counter-only scope is invalid.");
    }
    const sourcePointer = boundedText(unit.source_pointer, "opening HQ source pointer");
    if (!/^\/sides\/axis\/deployments\/[0-9]+\/units\/[0-9]+$/.test(sourcePointer)) {
      throw new Error("An opening headquarters source pointer is invalid.");
    }
    if (!hasExactKeys(unit.characteristics, [
      "id_code", "reference", "unit_type", "equivalent", "echelon", "cpa", "combat_ratings",
      "maximum_toe", "assignment_note",
    ])) throw new Error("Opening headquarters characteristics have an unsupported shape.");
    const characteristics = unit.characteristics;
    if (boundedId(characteristics.unit_type, "HQ type") !== "Headquarters" ||
        boundedId(characteristics.equivalent, "HQ equivalent") !== "hq" ||
        boundedId(characteristics.reference, "HQ characteristic reference") !== `unit-characteristics:it:${characteristics.id_code}`) {
      throw new Error("The opening HQ characteristic identity is inconsistent.");
    }
    const ratingKeys = ["anti_air", "barrage", "anti_armour", "vulnerability", "armour_protection", "close_assault_offence", "close_assault_defence"];
    if (!hasExactKeys(characteristics.combat_ratings, ratingKeys)) {
      throw new Error("Opening HQ combat ratings have an unsupported shape.");
    }
    const combatRatings = Object.fromEntries(ratingKeys.map((key) => [
      key, validatePrintedCell(characteristics.combat_ratings[key], `HQ ${key}`),
    ]));
    const normalizedCharacteristics = {
      id_code: boundedId(characteristics.id_code, "HQ ID code"),
      reference: characteristics.reference,
      unit_type: characteristics.unit_type,
      equivalent: characteristics.equivalent,
      echelon: boundedId(characteristics.echelon, "HQ echelon"),
      cpa: validatePrintedCell(characteristics.cpa, "HQ CPA"),
      combat_ratings: combatRatings,
      maximum_toe: validatePrintedCell(characteristics.maximum_toe, "HQ maximum TOE"),
      assignment_note: boundedText(characteristics.assignment_note, "HQ assignment note"),
    };
    if (!hasExactKeys(unit.organization, [
      "assigned_parent", "formation_id", "included_unit_ids", "included_subordinate_unit_ids",
    ]) || unit.organization.assigned_parent !== null ||
        !Array.isArray(unit.organization.included_unit_ids) || unit.organization.included_unit_ids.length !== 1 ||
        unit.organization.included_unit_ids[0] !== unitId ||
        !Array.isArray(unit.organization.included_subordinate_unit_ids) || unit.organization.included_subordinate_unit_ids.length !== 0) {
      throw new Error("The opening HQ organization would include an unsupported subordinate.");
    }
    const organization = {
      assigned_parent: null,
      formation_id: boundedId(unit.organization.formation_id, "HQ formation ID"),
      included_unit_ids: [unitId],
      included_subordinate_unit_ids: [],
    };
    if (!hasExactKeys(unit.strength, ["status", "basis", "current_toe_points", "weapon_system_points"]) ||
        unit.strength.status !== "explicit-current" || unit.strength.basis !== "oa-explicit-toe-lines" ||
        !Number.isSafeInteger(unit.strength.current_toe_points) || unit.strength.current_toe_points <= 0 ||
        !Array.isArray(unit.strength.weapon_system_points) || unit.strength.weapon_system_points.length === 0) {
      throw new Error("The opening HQ current strength is not explicit and bounded.");
    }
    const weaponIds = new Set();
    const weapons = unit.strength.weapon_system_points.map((line) => {
      if (!hasExactKeys(line, ["weapon_id", "points"]) || typeof line.weapon_id !== "string" ||
          !line.weapon_id.startsWith("weapon:it:") || !Number.isSafeInteger(line.points) || line.points <= 0 || weaponIds.has(line.weapon_id)) {
        throw new Error("An opening HQ TOE line is invalid or duplicated.");
      }
      weaponIds.add(line.weapon_id);
      return { weapon_id: boundedId(line.weapon_id, "HQ weapon ID"), points: line.points };
    });
    if (weapons.reduce((sum, line) => sum + line.points, 0) !== unit.strength.current_toe_points) {
      throw new Error("The opening HQ TOE lines do not equal current strength.");
    }
    const normalizedSource = validateOpeningHeadquartersSource(unit.source);
    return {
      unit_id: unitId,
      side: viewerSide,
      nation: unit.nation,
      location,
      source_pointer: sourcePointer,
      scenario_scope: unit.scenario_scope,
      characteristics: normalizedCharacteristics,
      organization,
      strength: {
        status: unit.strength.status,
        basis: unit.strength.basis,
        current_toe_points: unit.strength.current_toe_points,
        weapon_system_points: weapons,
      },
      source: normalizedSource,
    };
  });
}

function validateOpeningHeadquartersSource(value) {
  if (!hasExactKeys(value, [
    "scenario_path", "scenario_sha256", "oa_path", "oa_sha256", "characteristics_path",
    "characteristics_sha256", "map_path", "map_sha256", "places_path", "places_sha256", "rules",
  ])) throw new Error("Opening headquarters source pins have an unsupported shape.");
  const expectedPaths = {
    scenario_path: "data/scenarios/grazianis-offensive.json",
    oa_path: "data/oa/it.json",
    characteristics_path: "data/tables/unit-characteristics.json",
    map_path: "data/map/hexes.json",
    places_path: "data/map/places.json",
  };
  for (const [field, expected] of Object.entries(expectedPaths)) {
    if (value[field] !== expected) throw new Error("Opening headquarters source path is unsupported.");
  }
  for (const field of ["scenario_sha256", "oa_sha256", "characteristics_sha256", "map_sha256", "places_sha256"]) {
    if (typeof value[field] !== "string" || !/^[0-9a-f]{64}$/.test(value[field])) {
      throw new Error("Opening headquarters source digest is invalid.");
    }
  }
  const refs = [
    ["CNA1979:59.2", "rules/scenarios/00-reading-scenarios.md"],
    ["CNA1979:3.3", "rules/10-units-and-state.md"],
    ["CNA1979:3.31", "rules/10-units-and-state.md"],
    ["CNA1979:3.34", "rules/10-units-and-state.md"],
    ["CNA1979:3.5", "rules/10-units-and-state.md"],
  ];
  if (!Array.isArray(value.rules) || value.rules.length !== refs.length) {
    throw new Error("Opening headquarters rule pins are incomplete.");
  }
  const rules = value.rules.map((rule, index) => {
    if (!hasExactKeys(rule, ["reference", "path", "sha256"]) || rule.reference !== refs[index][0] ||
        rule.path !== refs[index][1] || typeof rule.sha256 !== "string" || !/^[0-9a-f]{64}$/.test(rule.sha256)) {
      throw new Error("Opening headquarters rule pin is invalid.");
    }
    return { reference: rule.reference, path: rule.path, sha256: rule.sha256 };
  });
  return {
    scenario_path: value.scenario_path,
    scenario_sha256: value.scenario_sha256,
    oa_path: value.oa_path,
    oa_sha256: value.oa_sha256,
    characteristics_path: value.characteristics_path,
    characteristics_sha256: value.characteristics_sha256,
    map_path: value.map_path,
    map_sha256: value.map_sha256,
    places_path: value.places_path,
    places_sha256: value.places_sha256,
    rules,
  };
}

function validateSetupCoverage(value) {
  if (!hasExactKeys(value, [
    "single_unit_deployment_rows", "single_unit_supported_rows", "single_unit_uninterpreted_rows",
    "verified_fixed_groups", "complete", "start_eligible",
  ]) || !boundedCount(value.single_unit_deployment_rows) ||
      !boundedCount(value.single_unit_supported_rows) ||
      !boundedCount(value.single_unit_uninterpreted_rows) ||
      value.single_unit_supported_rows + value.single_unit_uninterpreted_rows !== value.single_unit_deployment_rows ||
      !boundedCount(value.verified_fixed_groups, MAX_GROUPS) ||
      value.complete !== false || value.start_eligible !== false) {
    throw new Error("The source-derived setup coverage is inconsistent or unexpectedly complete.");
  }
  return {
    single_unit_deployment_rows: value.single_unit_deployment_rows,
    single_unit_supported_rows: value.single_unit_supported_rows,
    single_unit_uninterpreted_rows: value.single_unit_uninterpreted_rows,
    verified_fixed_groups: value.verified_fixed_groups,
    complete: false,
    start_eligible: false,
  };
}

function validateReadinessReasons(value, coverage, truckSplits, reserves, requirements, playerSupplyGroups, openingDummySupplyGroups) {
  if (!Array.isArray(value) || value.length > MAX_ITEMS) {
    throw new Error("The setup readiness reasons are invalid or too large.");
  }
  const reasons = value.map((reason) => {
    if (!hasExactKeys(reason, ["code", "reference_id"]) ||
        !["modeled_opening_choice_pending", "known_source_choice_unresolved", "setup_coverage_unverified"].includes(reason.code)) {
      throw new Error("A setup readiness reason has an unsupported shape or code.");
    }
    const referenceId = reason.reference_id === null ? null : boundedId(reason.reference_id, "readiness reference ID");
    if ((reason.code === "setup_coverage_unverified") !== (referenceId === null)) {
      throw new Error("A setup readiness reference does not match its code.");
    }
    return { code: reason.code, reference_id: referenceId };
  });
  const actualKeys = reasons.map(({ code, reference_id }) => `${code}\0${reference_id ?? ""}`);
  if (new Set(actualKeys).size !== actualKeys.length) throw new Error("The setup readiness reasons repeat an entry.");
  const expected = [
    ...truckSplits.filter((split) => split.recorded_value === null).map((split) => ({
      code: "modeled_opening_choice_pending", reference_id: split.requirement_id,
    })),
    ...requirements.filter((requirement) =>
      requirement.id === "setup.cw.supply.replaces.2.together-location" && requirement.recorded_value === null &&
      !playerSupplyGroups.some((group) => group.requirement_id === requirement.id))
      .map((requirement) => ({
        code: "modeled_opening_choice_pending", reference_id: requirement.id,
      })),
    ...playerSupplyGroups.filter((group) => group.recorded_value === null).map((group) => ({
      code: "modeled_opening_choice_pending", reference_id: group.requirement_id,
    })),
    ...openingDummySupplyGroups.filter((group) => group.recorded_value === null).map((group) => ({
      code: "modeled_opening_choice_pending", reference_id: group.requirement_id,
    })),
    ...reserves.filter((candidate) => candidate.state === "conditional" && candidate.allocation_status === "unresolved")
      .map((candidate) => ({ code: "known_source_choice_unresolved", reference_id: candidate.candidate_id })),
  ];
  if (!coverage.complete || !coverage.start_eligible) {
    expected.push({ code: "setup_coverage_unverified", reference_id: null });
  }
  const expectedKeys = expected.map(({ code, reference_id }) => `${code}\0${reference_id ?? ""}`);
  if (actualKeys.length !== expectedKeys.length || expectedKeys.some((key) => !actualKeys.includes(key))) {
    throw new Error("The setup readiness reasons do not match the verified source and saved state.");
  }
  return reasons;
}

function validateFirstLineTruckSplits(value, viewerSide, requirements, fixedGroups) {
  if (!Array.isArray(value) || value.length > fixedGroups.length) {
    throw new Error("The first-line truck allocation list is invalid.");
  }
  const requirementById = new Map(requirements.map((item) => [item.id, item]));
  const seenRequirementIds = new Set();
  const seenGroupIds = new Set();
  return value.map((split) => {
    if (!hasExactKeys(split, [
      "requirement_id", "group_id", "location", "truck_counts", "motorisation_points",
      "recipients", "choices", "recorded_value",
    ])) throw new Error("A first-line truck allocation has an unsupported shape.");
    const requirementId = boundedId(split.requirement_id, "truck allocation requirement ID");
    const groupId = boundedId(split.group_id, "truck allocation fixed-group ID");
    const location = boundedId(split.location, "truck allocation location");
    const requirement = requirementById.get(requirementId);
    const group = fixedGroups.find((item) => item.id === groupId);
    if (!requirement || !group || group.location !== location ||
        requirement.recorded_value !== split.recorded_value ||
        (split.recorded_value !== null && !requirement.allowed_values.includes(split.recorded_value))) {
      throw new Error("The first-line truck allocation does not match its own fixed group and requirement.");
    }
    if (seenRequirementIds.has(requirementId) || seenGroupIds.has(groupId)) {
      throw new Error("A fixed group has more than one first-line truck allocation.");
    }
    seenRequirementIds.add(requirementId);
    seenGroupIds.add(groupId);
    if (!isRecord(split.truck_counts) || Object.keys(split.truck_counts).length === 0 ||
        Object.keys(split.truck_counts).some((key) => !["light", "medium", "heavy"].includes(key))) {
      throw new Error("The first-line truck pool is invalid.");
    }
    const truckCounts = {};
    for (const [kind, count] of Object.entries(split.truck_counts)) {
      if (!boundedCount(count)) throw new Error("The first-line truck count is invalid.");
      truckCounts[kind] = count;
    }
    const points = (truckCounts.medium ?? 0) + (truckCounts.heavy ?? 0);
    if (points < 1 || split.motorisation_points !== points ||
        !Number.isSafeInteger(split.motorisation_points) || split.motorisation_points > 1000000) {
      throw new Error("The Land-only truck conversion is invalid.");
    }
    if (!Array.isArray(split.recipients) || split.recipients.length !== 2 ||
        !Array.isArray(split.choices) || split.choices.length < 2 || split.choices.length > 512) {
      throw new Error("The first-line truck recipient or choice list is invalid.");
    }
    const recipients = split.recipients.map((recipient) => {
      if (!hasExactKeys(recipient, ["unit_id", "current_toe_points", "current_toe_basis", "transport_basis"])) {
        throw new Error("A first-line truck recipient has an unsupported shape.");
      }
      if (!Number.isSafeInteger(recipient.current_toe_points) || recipient.current_toe_points < 1 ||
          recipient.current_toe_points > 1000000 ||
          !["oa-n-mark-equals-maximum", "oa-explicit-toe-lines"].includes(recipient.current_toe_basis) ||
          !["foot-infantry-not-meharisti", "gun-with-cpa-0-plus"].includes(recipient.transport_basis)) {
        throw new Error("A first-line truck recipient has an unsupported current strength or transport basis.");
      }
      return {
        unit_id: boundedId(recipient.unit_id, "truck recipient unit ID"),
        current_toe_points: recipient.current_toe_points,
        current_toe_basis: recipient.current_toe_basis,
        transport_basis: recipient.transport_basis,
      };
    });
    const recipientIds = recipients.map(({ unit_id }) => unit_id);
    if (new Set(recipientIds).size !== 2 || recipientIds.some((id) => !group.unit_ids.includes(id))) {
      throw new Error("The first-line truck recipients are not distinct members of the fixed group.");
    }
    const choices = split.choices.map((choice) => {
      if (!hasExactKeys(choice, ["value", "allocations"]) || !Array.isArray(choice.allocations) ||
          choice.allocations.length !== 2) throw new Error("A first-line truck split choice is invalid.");
      const allocations = choice.allocations.map((entry) => {
        if (!hasExactKeys(entry, ["unit_id", "motorisation_points"]) ||
            !Number.isSafeInteger(entry.motorisation_points) || entry.motorisation_points < 0 ||
            entry.motorisation_points > 1000000) throw new Error("A truck split amount is invalid.");
        return { unit_id: boundedId(entry.unit_id, "truck split unit ID"), motorisation_points: entry.motorisation_points };
      });
      const total = allocations.reduce((sum, entry) => sum + entry.motorisation_points, 0);
      const expectedValue = `split-${allocations[0].motorisation_points}-${allocations[1].motorisation_points}`;
      if (choice.value !== expectedValue || !requirement.allowed_values.includes(choice.value) ||
          allocations.some((entry, index) => entry.unit_id !== recipients[index].unit_id ||
            entry.motorisation_points > recipients[index].current_toe_points) ||
          total !== points) throw new Error("A truck split is not a legal whole-pool distribution.");
      return { value: choice.value, allocations };
    });
    if (new Set(choices.map(({ value }) => value)).size !== choices.length ||
        requirement.allowed_values.length !== choices.length ||
        choices.some((choice) => !requirement.allowed_values.includes(choice.value)) ||
        fixedGroups.some((other) => other.id === groupId && other.location !== location)) {
      throw new Error("The first-line truck choices do not match the exact verified requirement.");
    }
    return {
      requirement_id: requirementId,
      group_id: groupId,
      location,
      truck_counts: truckCounts,
      motorisation_points: points,
      recipients,
      choices,
      recorded_value: split.recorded_value,
    };
  });
}

/** Validate and copy a deliberately small local hotseat handoff snapshot. */
export function parseHotseatSideView(value, requestedSide) {
  if (!SIDES.has(requestedSide)) throw new Error("Choose a side before loading a local snapshot.");
  const v15 = isRecord(value) && (value.schema === "cna-local-hotseat-view/v15" || (value.schema === "cna-local-hotseat-view/v16" || (value.schema === "cna-local-hotseat-view/v17" || value.schema === "cna-local-hotseat-view/v18")));
  const v14 = isRecord(value) && (value.schema === "cna-local-hotseat-view/v14" || v15);
  const v13 = isRecord(value) && (value.schema === "cna-local-hotseat-view/v13" || v14);
  const v10OrLater = isRecord(value) && (value.schema === "cna-local-hotseat-view/v10" || value.schema === "cna-local-hotseat-view/v11" || value.schema === "cna-local-hotseat-view/v12" || v13);
  const v11 = isRecord(value) && (value.schema === "cna-local-hotseat-view/v11" || value.schema === "cna-local-hotseat-view/v12" || v13);
  const v12 = isRecord(value) && (value.schema === "cna-local-hotseat-view/v12" || v13);
  const v9OrLater = isRecord(value) && (value.schema === "cna-local-hotseat-view/v9" || v10OrLater);
  const v8 = isRecord(value) && (value.schema === "cna-local-hotseat-view/v8" || v9OrLater);
  const v7OrLater = isRecord(value) && (value.schema === "cna-local-hotseat-view/v7" || v8);
  const v6OrLater = isRecord(value) && (value.schema === "cna-local-hotseat-view/v6" || v7OrLater);
  const v5OrLater = isRecord(value) && (value.schema === "cna-local-hotseat-view/v5" || v6OrLater);
  const rootKeys = [
    "schema", "viewer_side", "phase", "started", "start_eligible", "own", "opponent_readiness",
  ];
  if (v5OrLater) rootKeys.push("session_binding");
  if (!hasExactKeys(value, rootKeys)) {
    throw new Error("The selected file is not a supported hotseat-side snapshot.");
  }
  if (!HOTSEAT_VIEW_SCHEMAS.has(value.schema)) throw new Error("This hotseat snapshot uses an unsupported version.");
  if (!SIDES.has(value.viewer_side) || value.viewer_side !== requestedSide) {
    throw new Error("The snapshot side does not match the explicit local handoff selection.");
  }
  if (value.phase !== "session.setup" || value.started !== false || value.start_eligible !== false) {
    throw new Error("This snapshot is not an incomplete, Start-blocked setup view.");
  }
  const own = validateOwnState(value.own, requestedSide, value.schema, value.session_binding);
  const opponent = value.opponent_readiness;
  if (!hasExactKeys(opponent, ["required", "recorded", "complete"]) ||
      !boundedCount(opponent.required) || !boundedCount(opponent.recorded) ||
      opponent.recorded > opponent.required ||
      typeof opponent.complete !== "boolean" ||
      opponent.complete !== (opponent.recorded === opponent.required)) {
    throw new Error("The coarse opponent-readiness summary is inconsistent.");
  }

  let sessionBinding = null;
  if (v5OrLater) {
    const binding = value.session_binding;
    if (!hasExactKeys(binding, [
      "scenario_id", "mode", "contract_sha256", "bundle_id", "content_sha256", "source_commit",
      "source_tree", "policy_fingerprint", "snapshot_digest", "store_version",
    ])) throw new Error("The command session binding has an unsupported shape.");
    for (const field of ["scenario_id", "mode", "bundle_id"]) boundedId(binding[field], field);
    for (const field of ["contract_sha256", "content_sha256"]) {
      if (typeof binding[field] !== "string" || !/^[0-9a-f]{64}$/.test(binding[field])) {
        throw new Error(`The ${field} session pin is invalid.`);
      }
    }
    for (const field of ["policy_fingerprint", "snapshot_digest", "bundle_id"]) {
      if (typeof binding[field] !== "string" || !/^sha256:[0-9a-f]{64}$/.test(binding[field])) {
        throw new Error(`The ${field} session pin is invalid.`);
      }
    }
    for (const field of ["source_commit", "source_tree"]) {
      if (typeof binding[field] !== "string" || !/^[0-9a-f]{40}$/.test(binding[field])) {
        throw new Error(`The ${field} session pin is invalid.`);
      }
    }
    if (!Number.isSafeInteger(binding.store_version) || binding.store_version < 0) {
      throw new Error("The saved session generation is invalid.");
    }
    sessionBinding = {
      scenario_id: binding.scenario_id,
      mode: binding.mode,
      contract_sha256: binding.contract_sha256,
      bundle_id: binding.bundle_id,
      content_sha256: binding.content_sha256,
      source_commit: binding.source_commit,
      source_tree: binding.source_tree,
      policy_fingerprint: binding.policy_fingerprint,
      snapshot_digest: binding.snapshot_digest,
      store_version: binding.store_version,
    };
  }
  if (own.opening_rail_terminal &&
      (!sessionBinding || sessionBinding.scenario_id !== "scenario:grazianis-offensive" || sessionBinding.mode !== "land-only")) {
    throw new Error("The opening rail terminal does not match the selected scenario and mode.");
  }

  const parsed = {
    schema: value.schema,
    viewer_side: requestedSide,
    phase: "session.setup",
    started: false,
    start_eligible: false,
    own,
    opponent_readiness: {
      required: opponent.required,
      recorded: opponent.recorded,
      complete: opponent.complete,
    },
  };
  if (own.setup_coverage) parsed.own.setup_coverage = own.setup_coverage;
  if (own.readiness_reasons) parsed.own.readiness_reasons = own.readiness_reasons;
  if (sessionBinding) parsed.session_binding = sessionBinding;
  return parsed;
}

/** Project only fixed groups whose exact hex is recorded in the validated snapshot. */
export function recordedFixedGroupExcerpts(snapshot) {
  const view = parseHotseatSideView(snapshot, snapshot?.viewer_side);
  const truckSplits = "first_line_truck_splits" in view.own
    ? view.own.first_line_truck_splits ?? []
    : [];
  const requirementsById = new Map(view.own.requirements.map((requirement) => [requirement.id, requirement]));
  const truckSplitsByGroupId = new Map(truckSplits.map((split) => [split.group_id, split]));
  return view.own.fixed_groups.flatMap((group) => {
    const placement = requirementsById.get(group.id);
    if (placement?.recorded_value !== group.location) return [];
    const split = truckSplitsByGroupId.get(group.id);
    if (split && split.location !== group.location) {
      throw new Error("The recorded truck split is not bound to the fixed-group hex.");
    }
    let truckSplit = null;
    if (split) {
      if (split.recorded_value === null) {
        truckSplit = { recorded: false };
      } else {
        const choice = split.choices.find((candidate) => candidate.value === split.recorded_value);
        if (!choice) throw new Error("The recorded truck split is not among the verified choices.");
        truckSplit = {
          recorded: true,
          value: choice.value,
          truck_counts: { ...split.truck_counts },
          motorisation_points: split.motorisation_points,
          allocations: choice.allocations.map((allocation) => ({ ...allocation })),
        };
      }
    }
    return [{
      group_id: group.id,
      location: group.location,
      unit_ids: [...group.unit_ids],
      truck_split: truckSplit,
    }];
  });
}

/** Build an unapplied local command from an explicitly chosen offered split. */
export function prepareFirstLineTruckCommand(snapshot, selectedSide, requirementId, value, requestId) {
  if (!SIDES.has(selectedSide)) throw new Error("Choose a side before preparing a command.");
  const verifiedShape = parseHotseatSideView(snapshot, selectedSide);
  if ((verifiedShape.schema !== "cna-local-hotseat-view/v5" && verifiedShape.schema !== "cna-local-hotseat-view/v6" && verifiedShape.schema !== "cna-local-hotseat-view/v7" && verifiedShape.schema !== "cna-local-hotseat-view/v8" && verifiedShape.schema !== "cna-local-hotseat-view/v9" && verifiedShape.schema !== "cna-local-hotseat-view/v10" && verifiedShape.schema !== "cna-local-hotseat-view/v11" && verifiedShape.schema !== "cna-local-hotseat-view/v12" && verifiedShape.schema !== "cna-local-hotseat-view/v13" && verifiedShape.schema !== "cna-local-hotseat-view/v14" && verifiedShape.schema !== "cna-local-hotseat-view/v15" && (verifiedShape.schema !== "cna-local-hotseat-view/v16" && (verifiedShape.schema !== "cna-local-hotseat-view/v17" && verifiedShape.schema !== "cna-local-hotseat-view/v18"))) || !verifiedShape.session_binding) {
    throw new Error("Load a current compiled v5 through v15 snapshot for the selected side first.");
  }
  const split = verifiedShape.own.first_line_truck_splits.find((candidate) => candidate.requirement_id === requirementId);
  if (!split || split.recorded_value !== null || !split.choices.some((choice) => choice.value === value)) {
    throw new Error("Choose an unrecorded split offered by the current snapshot.");
  }
  const id = boundedText(requestId, "request ID", 128);
  return {
    schema: "cna-local-hotseat-command/v1",
    operation: "first-line-truck-split",
    session: { ...verifiedShape.session_binding },
    actor: selectedSide,
    requirement_id: requirementId,
    request_id: id,
    value,
  };
}

/** Build an unapplied local command from a currently offered whole supply-group location. */
export function preparePlayerSupplyGroupCommand(snapshot, selectedSide, requirementId, location, requestId) {
  if (!SIDES.has(selectedSide)) throw new Error("Choose a side before preparing a command.");
  const verifiedShape = parseHotseatSideView(snapshot, selectedSide);
  if ((verifiedShape.schema !== "cna-local-hotseat-view/v10" && verifiedShape.schema !== "cna-local-hotseat-view/v11" && verifiedShape.schema !== "cna-local-hotseat-view/v12" && verifiedShape.schema !== "cna-local-hotseat-view/v13" && verifiedShape.schema !== "cna-local-hotseat-view/v14" && verifiedShape.schema !== "cna-local-hotseat-view/v15" && (verifiedShape.schema !== "cna-local-hotseat-view/v16" && (verifiedShape.schema !== "cna-local-hotseat-view/v17" && verifiedShape.schema !== "cna-local-hotseat-view/v18"))) || !verifiedShape.session_binding) {
    throw new Error("Load a current compiled v10 through v15 snapshot for the selected side first.");
  }
  const group = verifiedShape.own.player_supply_groups.find((candidate) => candidate.requirement_id === requirementId);
  if (!group || group.recorded_value !== null ||
      (!group.location_options.includes(location) && !group.distribution_options.includes(location))) {
    throw new Error("Choose an unrecorded placement offered by the current compiled snapshot.");
  }
  const distribution = group.distribution_options.includes(location);
  const command = {
    schema: "cna-local-hotseat-command/v3",
    operation: distribution ? "player-supply-group-distribution" : "player-supply-group-location",
    session: { ...verifiedShape.session_binding },
    actor: selectedSide,
    requirement_id: requirementId,
    request_id: boundedText(requestId, "request ID", 128),
  };
  if (distribution) command.distribution = location;
  else command.location = location;
  return command;
}

/** Build an unapplied command for the currently verified three-counter dummy group. */
export function prepareOpeningDummySupplyGroupCommand(snapshot, selectedSide, requirementId, location, requestId) {
  if (!SIDES.has(selectedSide)) throw new Error("Choose a side before preparing a command.");
  const verifiedShape = parseHotseatSideView(snapshot, selectedSide);
  if ((verifiedShape.schema !== "cna-local-hotseat-view/v11" && verifiedShape.schema !== "cna-local-hotseat-view/v12" && verifiedShape.schema !== "cna-local-hotseat-view/v13" && verifiedShape.schema !== "cna-local-hotseat-view/v14" && verifiedShape.schema !== "cna-local-hotseat-view/v15" && (verifiedShape.schema !== "cna-local-hotseat-view/v16" && (verifiedShape.schema !== "cna-local-hotseat-view/v17" && verifiedShape.schema !== "cna-local-hotseat-view/v18"))) || !verifiedShape.session_binding) {
    throw new Error("Load a current compiled v11 through v15 snapshot for the selected side first.");
  }
  const group = verifiedShape.own.opening_dummy_supply_groups.find((candidate) => candidate.requirement_id === requirementId);
  if (!group || group.owner !== selectedSide || group.recorded_value !== null || group.count !== 3 ||
      group.non_spendable !== true || !group.location_options.includes(location)) {
    throw new Error("Choose an unrecorded opening dummy location offered by the current compiled snapshot.");
  }
  return {
    schema: "cna-local-hotseat-command/v1",
    operation: "opening-dummy-supply-group-location",
    session: { ...verifiedShape.session_binding },
    actor: selectedSide,
    requirement_id: requirementId,
    request_id: boundedText(requestId, "request ID", 128),
    value: location,
  };
}

/** Build an unapplied command that explicitly selects the verified Tobruk reserve branch. */
export function prepareConditionalOpeningReserveCommand(snapshot, selectedSide, candidateId, requestId) {
  if (!SIDES.has(selectedSide)) throw new Error("Choose a side before preparing a command.");
  const verifiedShape = parseHotseatSideView(snapshot, selectedSide);
  if ((verifiedShape.schema !== "cna-local-hotseat-view/v10" && verifiedShape.schema !== "cna-local-hotseat-view/v11" && verifiedShape.schema !== "cna-local-hotseat-view/v12" && verifiedShape.schema !== "cna-local-hotseat-view/v13" && verifiedShape.schema !== "cna-local-hotseat-view/v14" && verifiedShape.schema !== "cna-local-hotseat-view/v15" && (verifiedShape.schema !== "cna-local-hotseat-view/v16" && (verifiedShape.schema !== "cna-local-hotseat-view/v17" && verifiedShape.schema !== "cna-local-hotseat-view/v18"))) || !verifiedShape.session_binding) {
    throw new Error("Load a current compiled v10 through v15 snapshot for the selected side first.");
  }
  const candidate = verifiedShape.own.conditional_opening_reserve_candidates.find((item) => item.candidate_id === candidateId);
  if (!candidate || candidate.allocation_status !== "unresolved" || candidate.selected_alternative !== null ||
      !candidate.alternatives.some((alternative) => alternative.kind === "tobruk-replacement-reserve")) {
    throw new Error("Choose the unresolved Tobruk reserve alternative offered by the current compiled snapshot.");
  }
  return {
    schema: "cna-local-hotseat-command/v1",
    operation: "conditional-opening-reserve-choice",
    session: { ...verifiedShape.session_binding },
    actor: selectedSide,
    requirement_id: candidateId,
    request_id: boundedText(requestId, "request ID", 128),
    value: "tobruk-replacement-reserve",
  };
}

/** Build one unapplied, source-ordered command for every pending split on this side. */
export function prepareFirstLineTruckBatchCommand(snapshot, selectedSide, selectedValues, requestId) {
  if (!SIDES.has(selectedSide)) throw new Error("Choose a side before preparing a command.");
  const verifiedShape = parseHotseatSideView(snapshot, selectedSide);
  if ((verifiedShape.schema !== "cna-local-hotseat-view/v5" && verifiedShape.schema !== "cna-local-hotseat-view/v6" && verifiedShape.schema !== "cna-local-hotseat-view/v7" && verifiedShape.schema !== "cna-local-hotseat-view/v8" && verifiedShape.schema !== "cna-local-hotseat-view/v9" && verifiedShape.schema !== "cna-local-hotseat-view/v10" && verifiedShape.schema !== "cna-local-hotseat-view/v11" && verifiedShape.schema !== "cna-local-hotseat-view/v12" && verifiedShape.schema !== "cna-local-hotseat-view/v13" && verifiedShape.schema !== "cna-local-hotseat-view/v14" && verifiedShape.schema !== "cna-local-hotseat-view/v15" && (verifiedShape.schema !== "cna-local-hotseat-view/v16" && (verifiedShape.schema !== "cna-local-hotseat-view/v17" && verifiedShape.schema !== "cna-local-hotseat-view/v18"))) || !verifiedShape.session_binding) {
    throw new Error("Load a current compiled v5 through v15 snapshot for the selected side first.");
  }
  if (!isRecord(selectedValues)) throw new Error("Choose one offered split for every pending group.");
  const pending = verifiedShape.own.first_line_truck_splits
    .filter((split) => split.recorded_value === null);
  const selectedIds = Object.keys(selectedValues);
  if (pending.length < 2 || selectedIds.length !== pending.length ||
      pending.some((split) => !Object.hasOwn(selectedValues, split.requirement_id))) {
    throw new Error("Choose one offered split for every pending group before preparing a batch.");
  }
  const splits = pending.map((split) => {
    const value = boundedId(selectedValues[split.requirement_id], "split choice");
    if (!split.choices.some((choice) => choice.value === value)) {
      throw new Error("Choose an offered split for every pending group.");
    }
    return { requirement_id: split.requirement_id, value };
  });
  const id = boundedText(requestId, "request ID", 128);
  return {
    schema: "cna-local-hotseat-command/v2",
    operation: "first-line-truck-splits",
    session: { ...verifiedShape.session_binding },
    actor: selectedSide,
    request_id: id,
    splits,
  };
}

/** Build an unapplied confirmation for the exact source-pinned whole fixed group. */
export function prepareFixedOpeningGroupCommand(snapshot, selectedSide, requirementId, location, requestId) {
  if (!SIDES.has(selectedSide)) throw new Error("Choose a side before preparing a command.");
  const verifiedShape = parseHotseatSideView(snapshot, selectedSide);
  if ((verifiedShape.schema !== "cna-local-hotseat-view/v14" && verifiedShape.schema !== "cna-local-hotseat-view/v15" && (verifiedShape.schema !== "cna-local-hotseat-view/v16" && (verifiedShape.schema !== "cna-local-hotseat-view/v17" && verifiedShape.schema !== "cna-local-hotseat-view/v18"))) || !verifiedShape.session_binding) {
    throw new Error("Load a current compiled v14 or v15 snapshot for the selected side first.");
  }
  const group = verifiedShape.own.fixed_groups.find((candidate) => candidate.id === requirementId);
  const requirement = verifiedShape.own.requirements.find((candidate) => candidate.id === requirementId);
  if (!group || !requirement || requirement.recorded_value !== null || group.location !== location ||
      requirement.allowed_values.length !== 1 || requirement.allowed_values[0] !== location || group.unit_ids.length < 2) {
    throw new Error("Choose an unrecorded exact fixed group and location offered by the current compiled snapshot.");
  }
  return {
    schema: group.location_kind === "holding-box" ? "cna-local-hotseat-command/v6" : "cna-local-hotseat-command/v4",
    ...(group.location_kind === "holding-box" ? { location_kind: "holding-box" } : {}),
    operation: "fixed-opening-group-confirmation",
    session: { ...verifiedShape.session_binding },
    actor: selectedSide,
    requirement_id: requirementId,
    request_id: boundedText(requestId, "request ID", 128),
    location,
    unit_ids: [...group.unit_ids],
  };
}

/** Build an unapplied confirmation for one directly verified fixed unit row. */
export function prepareFixedOpeningUnitCommand(snapshot, selectedSide, requirementId, requestId) {
  if (!SIDES.has(selectedSide)) throw new Error("Choose a side before preparing a command.");
  const verifiedShape = parseHotseatSideView(snapshot, selectedSide);
  if ((verifiedShape.schema !== "cna-local-hotseat-view/v14" && verifiedShape.schema !== "cna-local-hotseat-view/v15" && (verifiedShape.schema !== "cna-local-hotseat-view/v16" && (verifiedShape.schema !== "cna-local-hotseat-view/v17" && verifiedShape.schema !== "cna-local-hotseat-view/v18"))) || !verifiedShape.session_binding) {
    throw new Error("Load a current compiled v14 or v15 snapshot for the selected side first.");
  }
  const unit = verifiedShape.own.fixed_units?.find((candidate) => candidate.requirement_id === requirementId);
  const requirement = verifiedShape.own.requirements.find((candidate) => candidate.id === requirementId);
  if (!unit || !requirement || unit.recorded_value !== null || requirement.recorded_value !== null ||
      requirement.allowed_values.length !== 1 || requirement.allowed_values[0] !== unit.location) {
    throw new Error("Choose an unrecorded exact fixed unit and location offered by the current compiled snapshot.");
  }
  return {
    schema: (verifiedShape.schema === "cna-local-hotseat-view/v15" || (verifiedShape.schema === "cna-local-hotseat-view/v16" || (verifiedShape.schema === "cna-local-hotseat-view/v17" || verifiedShape.schema === "cna-local-hotseat-view/v18"))) ? "cna-local-hotseat-command/v5" : "cna-local-hotseat-command/v4",
    operation: "fixed-opening-unit-confirmation",
    session: { ...verifiedShape.session_binding },
    actor: selectedSide,
    requirement_id: requirementId,
    request_id: boundedText(requestId, "request ID", 128),
    location: unit.location,
    ...((verifiedShape.schema === "cna-local-hotseat-view/v15" || (verifiedShape.schema === "cna-local-hotseat-view/v16" || (verifiedShape.schema === "cna-local-hotseat-view/v17" || verifiedShape.schema === "cna-local-hotseat-view/v18"))) ? { location_kind: unit.location_kind } : {}),
    unit_ids: [unit.unit_id],
  };
}

/** In-memory handoff/read gate; a side change or newer file read invalidates old async results. */
export function createHotseatReadGate() {
  let generation = 0;
  let selectedSide = null;
  return {
    selectSide(side) {
      selectedSide = SIDES.has(side) ? side : null;
      generation += 1;
    },
    beginRead(side) {
      const ticket = { generation: ++generation, side };
      return ticket;
    },
    isCurrent(ticket) {
      return ticket.generation === generation && ticket.side === selectedSide;
    },
  };
}

export const MAX_HOTSEAT_VIEW_BYTES = 256 * 1024;
