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
  "cna-local-hotseat-view/v18", "cna-local-hotseat-view/v19", "cna-local-hotseat-view/v20", "cna-local-hotseat-view/v21", "cna-local-hotseat-view/v22", "cna-local-hotseat-view/v23", "cna-local-hotseat-view/v24", "cna-local-hotseat-view/v25", "cna-local-hotseat-view/v26", "cna-local-hotseat-view/v27", "cna-local-hotseat-view/v28", "cna-local-hotseat-view/v29", "cna-local-hotseat-view/v30", "cna-local-hotseat-view/v31", "cna-local-hotseat-view/v32", "cna-local-hotseat-view/v33", "cna-local-hotseat-view/v34", "cna-local-hotseat-view/v35", "cna-local-hotseat-view/v36","cna-local-hotseat-view/v37","cna-local-hotseat-view/v38","cna-local-hotseat-view/v39","cna-local-hotseat-view/v40",
]);
const LAND_EXCLUDED = new Set(["unit:it:benina-aa-battery","unit:it:giariabub-oasis-anti-air-bty","unit:it:tobruk-light-aa-bn","unit:it:vii-coastal-defense-arty-aa-group","unit:it:xv-coastal-def-aa-group","unit:it:xvii-anti-air-group","unit:cw:15-laa","unit:cw:57-laa","unit:cw:9-haa"]);
const LAND_KEEP = {"axis":[0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,31,32,33,34,35,36,37,38,39,40,41,42,43,44,45,46,47,48,49,50,51,52,53,54,55,56,57,58,59,60,61,62,63,64,65,66,67,68,69,70,71,72,73,74,75,76,77,78,79,80,81,82,83,84,85,86,87,88,89,90,91,92,93,94,95,96,97,98,99,100,101,102,103,104,105,106,107,108,109,110,111,112,113,114,115,116,117,118,119,121,122,124,125,126,127,128,129,130,131,132,133,134,135,136,137,138,139,140,141,142,143,144,145,146,147,148,149,150,151,152,153,154,155,156,157,158,159,160,161,162,163,164,165,166,167,168,169,170,171,172,173,174,175,176,177,178,179,180,181,182,183,185,186,187,188,189,190,192,193,194,195,196,197,198,199,200,201,203,204,206,207,208,209,210,211,212,213,214,215,216],"cw":[0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,19,20,21,22,23,24,25,26,27,28,29,30,31,32,33,34,35,36,37,38,39,40,41,42,43,44,45,46,47,48,49,50,51,52,54,55,56,57,58,59,60,61,62,63,64,65,67]};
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
  const v17 = (schema === "cna-local-hotseat-view/v17" || (schema === "cna-local-hotseat-view/v18" || (schema === "cna-local-hotseat-view/v19" || (schema === "cna-local-hotseat-view/v20" || (schema === "cna-local-hotseat-view/v21" || (schema === "cna-local-hotseat-view/v22" || (schema === "cna-local-hotseat-view/v23" || (schema === "cna-local-hotseat-view/v24" || (schema === "cna-local-hotseat-view/v25" || (schema === "cna-local-hotseat-view/v26" || (schema === "cna-local-hotseat-view/v27" || (schema === "cna-local-hotseat-view/v28" || (schema === "cna-local-hotseat-view/v29" || (schema === "cna-local-hotseat-view/v30" || (schema === "cna-local-hotseat-view/v31" || (schema === "cna-local-hotseat-view/v32" || (schema === "cna-local-hotseat-view/v33" || (schema === "cna-local-hotseat-view/v34" || (schema === "cna-local-hotseat-view/v35" || (schema === "cna-local-hotseat-view/v36" || (schema === "cna-local-hotseat-view/v37" || (schema === "cna-local-hotseat-view/v38" || (schema === "cna-local-hotseat-view/v39" || schema === "cna-local-hotseat-view/v40")))))))))))))))))))))));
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
  if ((schema === "cna-local-hotseat-view/v18" || (schema === "cna-local-hotseat-view/v19" || (schema === "cna-local-hotseat-view/v20" || (schema === "cna-local-hotseat-view/v21" || (schema === "cna-local-hotseat-view/v22" || (schema === "cna-local-hotseat-view/v23" || (schema === "cna-local-hotseat-view/v24" || (schema === "cna-local-hotseat-view/v25" || (schema === "cna-local-hotseat-view/v26" || (schema === "cna-local-hotseat-view/v27" || (schema === "cna-local-hotseat-view/v28" || (schema === "cna-local-hotseat-view/v29" || (schema === "cna-local-hotseat-view/v30" || (schema === "cna-local-hotseat-view/v31" || (schema === "cna-local-hotseat-view/v32" || (schema === "cna-local-hotseat-view/v33" || (schema === "cna-local-hotseat-view/v34" || (schema === "cna-local-hotseat-view/v35" || (schema === "cna-local-hotseat-view/v36" || (schema === "cna-local-hotseat-view/v37" || (schema === "cna-local-hotseat-view/v38" || (schema === "cna-local-hotseat-view/v39" || schema === "cna-local-hotseat-view/v40"))))))))))))))))))))))) ownKeys.push("opening_harbor");
  if ((schema === "cna-local-hotseat-view/v19" || (schema === "cna-local-hotseat-view/v20" || (schema === "cna-local-hotseat-view/v21" || (schema === "cna-local-hotseat-view/v22" || (schema === "cna-local-hotseat-view/v23" || (schema === "cna-local-hotseat-view/v24" || (schema === "cna-local-hotseat-view/v25" || (schema === "cna-local-hotseat-view/v26" || (schema === "cna-local-hotseat-view/v27" || (schema === "cna-local-hotseat-view/v28" || (schema === "cna-local-hotseat-view/v29" || (schema === "cna-local-hotseat-view/v30" || (schema === "cna-local-hotseat-view/v31" || (schema === "cna-local-hotseat-view/v32" || (schema === "cna-local-hotseat-view/v33" || (schema === "cna-local-hotseat-view/v34" || (schema === "cna-local-hotseat-view/v35" || (schema === "cna-local-hotseat-view/v36" || (schema === "cna-local-hotseat-view/v37" || (schema === "cna-local-hotseat-view/v38" || (schema === "cna-local-hotseat-view/v39" || schema === "cna-local-hotseat-view/v40")))))))))))))))))))))) ownKeys.push("axis_free_placements");
  if ((schema === "cna-local-hotseat-view/v20" || (schema === "cna-local-hotseat-view/v21" || (schema === "cna-local-hotseat-view/v22" || (schema === "cna-local-hotseat-view/v23" || (schema === "cna-local-hotseat-view/v24" || (schema === "cna-local-hotseat-view/v25" || (schema === "cna-local-hotseat-view/v26" || (schema === "cna-local-hotseat-view/v27" || (schema === "cna-local-hotseat-view/v28" || (schema === "cna-local-hotseat-view/v29" || (schema === "cna-local-hotseat-view/v30" || (schema === "cna-local-hotseat-view/v31" || (schema === "cna-local-hotseat-view/v32" || (schema === "cna-local-hotseat-view/v33" || (schema === "cna-local-hotseat-view/v34" || (schema === "cna-local-hotseat-view/v35" || (schema === "cna-local-hotseat-view/v36" || (schema === "cna-local-hotseat-view/v37" || (schema === "cna-local-hotseat-view/v38" || (schema === "cna-local-hotseat-view/v39" || schema === "cna-local-hotseat-view/v40"))))))))))))))))))))) ownKeys.push("cw_free_placements");
  if ((schema === "cna-local-hotseat-view/v21" || (schema === "cna-local-hotseat-view/v22" || (schema === "cna-local-hotseat-view/v23" || (schema === "cna-local-hotseat-view/v24" || (schema === "cna-local-hotseat-view/v25" || (schema === "cna-local-hotseat-view/v26" || (schema === "cna-local-hotseat-view/v27" || (schema === "cna-local-hotseat-view/v28" || (schema === "cna-local-hotseat-view/v29" || (schema === "cna-local-hotseat-view/v30" || (schema === "cna-local-hotseat-view/v31" || (schema === "cna-local-hotseat-view/v32" || (schema === "cna-local-hotseat-view/v33" || (schema === "cna-local-hotseat-view/v34" || (schema === "cna-local-hotseat-view/v35" || (schema === "cna-local-hotseat-view/v36" || (schema === "cna-local-hotseat-view/v37" || (schema === "cna-local-hotseat-view/v38" || (schema === "cna-local-hotseat-view/v39" || schema === "cna-local-hotseat-view/v40")))))))))))))))))))) ownKeys.push("saharan_opening_placement");
  if ((schema === "cna-local-hotseat-view/v22" || (schema === "cna-local-hotseat-view/v23" || (schema === "cna-local-hotseat-view/v24" || (schema === "cna-local-hotseat-view/v25" || (schema === "cna-local-hotseat-view/v26" || (schema === "cna-local-hotseat-view/v27" || (schema === "cna-local-hotseat-view/v28" || (schema === "cna-local-hotseat-view/v29" || (schema === "cna-local-hotseat-view/v30" || (schema === "cna-local-hotseat-view/v31" || (schema === "cna-local-hotseat-view/v32" || (schema === "cna-local-hotseat-view/v33" || (schema === "cna-local-hotseat-view/v34" || (schema === "cna-local-hotseat-view/v35" || (schema === "cna-local-hotseat-view/v36" || (schema === "cna-local-hotseat-view/v37" || (schema === "cna-local-hotseat-view/v38" || (schema === "cna-local-hotseat-view/v39" || schema === "cna-local-hotseat-view/v40"))))))))))))))))))) ownKeys.push("cairo_opening_placements");
  if ((schema === "cna-local-hotseat-view/v23" || (schema === "cna-local-hotseat-view/v24" || (schema === "cna-local-hotseat-view/v25" || (schema === "cna-local-hotseat-view/v26" || (schema === "cna-local-hotseat-view/v27" || (schema === "cna-local-hotseat-view/v28" || (schema === "cna-local-hotseat-view/v29" || (schema === "cna-local-hotseat-view/v30" || (schema === "cna-local-hotseat-view/v31" || (schema === "cna-local-hotseat-view/v32" || (schema === "cna-local-hotseat-view/v33" || (schema === "cna-local-hotseat-view/v34" || (schema === "cna-local-hotseat-view/v35" || (schema === "cna-local-hotseat-view/v36" || (schema === "cna-local-hotseat-view/v37" || (schema === "cna-local-hotseat-view/v38" || (schema === "cna-local-hotseat-view/v39" || schema === "cna-local-hotseat-view/v40")))))))))))))))))) ownKeys.push("alexandria_opening_placements");
  if ((schema === "cna-local-hotseat-view/v24" || (schema === "cna-local-hotseat-view/v25" || (schema === "cna-local-hotseat-view/v26" || (schema === "cna-local-hotseat-view/v27" || (schema === "cna-local-hotseat-view/v28" || (schema === "cna-local-hotseat-view/v29" || (schema === "cna-local-hotseat-view/v30" || (schema === "cna-local-hotseat-view/v31" || (schema === "cna-local-hotseat-view/v32" || (schema === "cna-local-hotseat-view/v33" || (schema === "cna-local-hotseat-view/v34" || (schema === "cna-local-hotseat-view/v35" || (schema === "cna-local-hotseat-view/v36" || (schema === "cna-local-hotseat-view/v37" || (schema === "cna-local-hotseat-view/v38" || (schema === "cna-local-hotseat-view/v39" || schema === "cna-local-hotseat-view/v40"))))))))))))))))) ownKeys.push("supplemental_fixed_rosters");
  if ((schema === "cna-local-hotseat-view/v25" || (schema === "cna-local-hotseat-view/v26" || (schema === "cna-local-hotseat-view/v27" || (schema === "cna-local-hotseat-view/v28" || (schema === "cna-local-hotseat-view/v29" || (schema === "cna-local-hotseat-view/v30" || (schema === "cna-local-hotseat-view/v31" || (schema === "cna-local-hotseat-view/v32" || (schema === "cna-local-hotseat-view/v33" || (schema === "cna-local-hotseat-view/v34" || (schema === "cna-local-hotseat-view/v35" || (schema === "cna-local-hotseat-view/v36" || (schema === "cna-local-hotseat-view/v37" || (schema === "cna-local-hotseat-view/v38" || (schema === "cna-local-hotseat-view/v39" || schema === "cna-local-hotseat-view/v40")))))))))))))))) ownKeys.push("opening_toe");
  if ((schema === "cna-local-hotseat-view/v26" || (schema === "cna-local-hotseat-view/v27" || (schema === "cna-local-hotseat-view/v28" || (schema === "cna-local-hotseat-view/v29" || (schema === "cna-local-hotseat-view/v30" || (schema === "cna-local-hotseat-view/v31" || (schema === "cna-local-hotseat-view/v32" || (schema === "cna-local-hotseat-view/v33" || (schema === "cna-local-hotseat-view/v34" || (schema === "cna-local-hotseat-view/v35" || (schema === "cna-local-hotseat-view/v36" || (schema === "cna-local-hotseat-view/v37" || (schema === "cna-local-hotseat-view/v38" || (schema === "cna-local-hotseat-view/v39" || schema === "cna-local-hotseat-view/v40"))))))))))))))) ownKeys.push("opening_toe_refinements");
  if ((schema === "cna-local-hotseat-view/v27" || (schema === "cna-local-hotseat-view/v28" || (schema === "cna-local-hotseat-view/v29" || (schema === "cna-local-hotseat-view/v30" || (schema === "cna-local-hotseat-view/v31" || (schema === "cna-local-hotseat-view/v32" || (schema === "cna-local-hotseat-view/v33" || (schema === "cna-local-hotseat-view/v34" || (schema === "cna-local-hotseat-view/v35" || (schema === "cna-local-hotseat-view/v36" || (schema === "cna-local-hotseat-view/v37" || (schema === "cna-local-hotseat-view/v38" || (schema === "cna-local-hotseat-view/v39" || schema === "cna-local-hotseat-view/v40")))))))))))))) ownKeys.push("opening_motorisation");
  if ((schema === "cna-local-hotseat-view/v28" || (schema === "cna-local-hotseat-view/v29" || (schema === "cna-local-hotseat-view/v30" || (schema === "cna-local-hotseat-view/v31" || (schema === "cna-local-hotseat-view/v32" || (schema === "cna-local-hotseat-view/v33" || (schema === "cna-local-hotseat-view/v34" || (schema === "cna-local-hotseat-view/v35" || (schema === "cna-local-hotseat-view/v36" || (schema === "cna-local-hotseat-view/v37" || (schema === "cna-local-hotseat-view/v38" || (schema === "cna-local-hotseat-view/v39" || schema === "cna-local-hotseat-view/v40"))))))))))))) ownKeys.push("opening_motorisation_distributions");
  if ((schema === "cna-local-hotseat-view/v29" || (schema === "cna-local-hotseat-view/v30" || (schema === "cna-local-hotseat-view/v31" || (schema === "cna-local-hotseat-view/v32" || (schema === "cna-local-hotseat-view/v33" || (schema === "cna-local-hotseat-view/v34" || (schema === "cna-local-hotseat-view/v35" || (schema === "cna-local-hotseat-view/v36" || (schema === "cna-local-hotseat-view/v37" || (schema === "cna-local-hotseat-view/v38" || (schema === "cna-local-hotseat-view/v39" || schema === "cna-local-hotseat-view/v40")))))))))))) ownKeys.push("remaining_motorisation_distributions");
  if ((schema === "cna-local-hotseat-view/v30" || (schema === "cna-local-hotseat-view/v31" || (schema === "cna-local-hotseat-view/v32" || (schema === "cna-local-hotseat-view/v33" || (schema === "cna-local-hotseat-view/v34" || (schema === "cna-local-hotseat-view/v35" || (schema === "cna-local-hotseat-view/v36" || (schema === "cna-local-hotseat-view/v37" || (schema === "cna-local-hotseat-view/v38" || (schema === "cna-local-hotseat-view/v39" || schema === "cna-local-hotseat-view/v40"))))))))))) ownKeys.push("unattached_motorisation_pools");
  if ((schema === "cna-local-hotseat-view/v31" || (schema === "cna-local-hotseat-view/v32" || (schema === "cna-local-hotseat-view/v33" || (schema === "cna-local-hotseat-view/v34" || (schema === "cna-local-hotseat-view/v35" || (schema === "cna-local-hotseat-view/v36" || (schema === "cna-local-hotseat-view/v37" || (schema === "cna-local-hotseat-view/v38" || (schema === "cna-local-hotseat-view/v39" || schema === "cna-local-hotseat-view/v40")))))))))) ownKeys.push("opening_completion");
  if ((schema === "cna-local-hotseat-view/v32" || (schema === "cna-local-hotseat-view/v33" || (schema === "cna-local-hotseat-view/v34" || (schema === "cna-local-hotseat-view/v35" || (schema === "cna-local-hotseat-view/v36" || (schema === "cna-local-hotseat-view/v37" || (schema === "cna-local-hotseat-view/v38" || (schema === "cna-local-hotseat-view/v39" || schema === "cna-local-hotseat-view/v40"))))))))) ownKeys.push("opening_unit_registry");
  if ((schema === "cna-local-hotseat-view/v33" || (schema === "cna-local-hotseat-view/v34" || (schema === "cna-local-hotseat-view/v35" || (schema === "cna-local-hotseat-view/v36" || (schema === "cna-local-hotseat-view/v37" || (schema === "cna-local-hotseat-view/v38" || (schema === "cna-local-hotseat-view/v39" || schema === "cna-local-hotseat-view/v40")))))))) ownKeys.push("opening_organisation");
  if((schema === "cna-local-hotseat-view/v34" || (schema === "cna-local-hotseat-view/v35" || (schema === "cna-local-hotseat-view/v36" || (schema === "cna-local-hotseat-view/v37" || (schema === "cna-local-hotseat-view/v38" || (schema === "cna-local-hotseat-view/v39" || schema === "cna-local-hotseat-view/v40"))))))) ownKeys.push("opening_logistics");
  if((schema === "cna-local-hotseat-view/v35" || (schema === "cna-local-hotseat-view/v36" || (schema === "cna-local-hotseat-view/v37" || (schema === "cna-local-hotseat-view/v38" || (schema === "cna-local-hotseat-view/v39" || schema === "cna-local-hotseat-view/v40")))))) ownKeys.push("opening_capabilities");
  if ((schema === "cna-local-hotseat-view/v36" || (schema === "cna-local-hotseat-view/v37" || (schema === "cna-local-hotseat-view/v38" || (schema === "cna-local-hotseat-view/v39" || schema === "cna-local-hotseat-view/v40"))))) ownKeys.push("opening_fleet");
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
    const pendingUnattached = (schema === "cna-local-hotseat-view/v30" || (schema === "cna-local-hotseat-view/v31" || (schema === "cna-local-hotseat-view/v32" || (schema === "cna-local-hotseat-view/v33" || (schema === "cna-local-hotseat-view/v34" || (schema === "cna-local-hotseat-view/v35" || (schema === "cna-local-hotseat-view/v36" || (schema === "cna-local-hotseat-view/v37" || (schema === "cna-local-hotseat-view/v38" || (schema === "cna-local-hotseat-view/v39" || schema === "cna-local-hotseat-view/v40")))))))))) && (viewerSide==="axis"? /^setup\.axis\.trucks\.[01]\.unattached-motorisation$/.test(id):/^setup\.cw\.trucks\.[012]\.unattached-motorisation$/.test(id));
    const pendingDistribution = ((schema === "cna-local-hotseat-view/v29" || (schema === "cna-local-hotseat-view/v30" || (schema === "cna-local-hotseat-view/v31" || (schema === "cna-local-hotseat-view/v32" || (schema === "cna-local-hotseat-view/v33" || (schema === "cna-local-hotseat-view/v34" || (schema === "cna-local-hotseat-view/v35" || (schema === "cna-local-hotseat-view/v36" || (schema === "cna-local-hotseat-view/v37" || (schema === "cna-local-hotseat-view/v38" || (schema === "cna-local-hotseat-view/v39" || schema === "cna-local-hotseat-view/v40"))))))))))) && (viewerSide === "axis" ? /^setup\.axis\.deployment\.(2|3|4|9|10|12)\.motorisation-distribution$/.test(id) : /^setup\.cw\.deployment\.(7|8|9|10|11)\.motorisation-distribution$/.test(id))) || (schema === "cna-local-hotseat-view/v28" || (schema === "cna-local-hotseat-view/v29" || (schema === "cna-local-hotseat-view/v30" || (schema === "cna-local-hotseat-view/v31" || (schema === "cna-local-hotseat-view/v32" || (schema === "cna-local-hotseat-view/v33" || (schema === "cna-local-hotseat-view/v34" || (schema === "cna-local-hotseat-view/v35" || (schema === "cna-local-hotseat-view/v36" || (schema === "cna-local-hotseat-view/v37" || (schema === "cna-local-hotseat-view/v38" || (schema === "cna-local-hotseat-view/v39" || schema === "cna-local-hotseat-view/v40")))))))))))) && (viewerSide === "axis" ? /^setup\.axis\.deployment\.(0|1|5|6|7|8)\.motorisation-distribution$/.test(id) : id === "setup.cw.deployment.2.motorisation-distribution");

    if (!Array.isArray(requirement.allowed_values) || requirement.allowed_values.length > 2048 ||
        (requirement.allowed_values.length === 0 && !pendingDummy && !pendingDistribution && !pendingUnattached && !((schema === "cna-local-hotseat-view/v19" || (schema === "cna-local-hotseat-view/v20" || (schema === "cna-local-hotseat-view/v21" || (schema === "cna-local-hotseat-view/v22" || (schema === "cna-local-hotseat-view/v23" || (schema === "cna-local-hotseat-view/v24" || (schema === "cna-local-hotseat-view/v25" || (schema === "cna-local-hotseat-view/v26" || (schema === "cna-local-hotseat-view/v27" || (schema === "cna-local-hotseat-view/v28" || (schema === "cna-local-hotseat-view/v29" || (schema === "cna-local-hotseat-view/v30" || (schema === "cna-local-hotseat-view/v31" || (schema === "cna-local-hotseat-view/v32" || (schema === "cna-local-hotseat-view/v33" || (schema === "cna-local-hotseat-view/v34" || (schema === "cna-local-hotseat-view/v35" || (schema === "cna-local-hotseat-view/v36" || (schema === "cna-local-hotseat-view/v37" || (schema === "cna-local-hotseat-view/v38" || (schema === "cna-local-hotseat-view/v39" || schema === "cna-local-hotseat-view/v40"))))))))))))))))))))) && (/^setup\.axis\.deployment\.(21|23)\.unit\.\d+\.free-location$/.test(id) || ((schema === "cna-local-hotseat-view/v20" || (schema === "cna-local-hotseat-view/v21" || (schema === "cna-local-hotseat-view/v22" || (schema === "cna-local-hotseat-view/v23" || (schema === "cna-local-hotseat-view/v24" || (schema === "cna-local-hotseat-view/v25" || (schema === "cna-local-hotseat-view/v26" || (schema === "cna-local-hotseat-view/v27" || (schema === "cna-local-hotseat-view/v28" || (schema === "cna-local-hotseat-view/v29" || (schema === "cna-local-hotseat-view/v30" || (schema === "cna-local-hotseat-view/v31" || (schema === "cna-local-hotseat-view/v32" || (schema === "cna-local-hotseat-view/v33" || (schema === "cna-local-hotseat-view/v34" || (schema === "cna-local-hotseat-view/v35" || (schema === "cna-local-hotseat-view/v36" || (schema === "cna-local-hotseat-view/v37" || (schema === "cna-local-hotseat-view/v38" || (schema === "cna-local-hotseat-view/v39" || schema === "cna-local-hotseat-view/v40")))))))))))))))))))) && /^setup\.cw\.deployment\.14\.unit\.[0-5]\.free-location$/.test(id)))))) {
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
        if ((schema === "cna-local-hotseat-view/v38" || (schema === "cna-local-hotseat-view/v39" || schema === "cna-local-hotseat-view/v40")) && expected) expected.members=expected.members.filter(r=>!LAND_EXCLUDED.has(r.unit_id));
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
  if ((schema === "cna-local-hotseat-view/v18" || (schema === "cna-local-hotseat-view/v19" || (schema === "cna-local-hotseat-view/v20" || (schema === "cna-local-hotseat-view/v21" || (schema === "cna-local-hotseat-view/v22" || (schema === "cna-local-hotseat-view/v23" || (schema === "cna-local-hotseat-view/v24" || (schema === "cna-local-hotseat-view/v25" || (schema === "cna-local-hotseat-view/v26" || (schema === "cna-local-hotseat-view/v27" || (schema === "cna-local-hotseat-view/v28" || (schema === "cna-local-hotseat-view/v29" || (schema === "cna-local-hotseat-view/v30" || (schema === "cna-local-hotseat-view/v31" || (schema === "cna-local-hotseat-view/v32" || (schema === "cna-local-hotseat-view/v33" || (schema === "cna-local-hotseat-view/v34" || (schema === "cna-local-hotseat-view/v35" || (schema === "cna-local-hotseat-view/v36" || (schema === "cna-local-hotseat-view/v37" || (schema === "cna-local-hotseat-view/v38" || (schema === "cna-local-hotseat-view/v39" || schema === "cna-local-hotseat-view/v40"))))))))))))))))))))))) {
    const expected = {"schema_version":1,"kind":"source-defined-opening-harbor","hex_id":"C4807","place_id":"tobruk","port_efficiency_level":2,"blockship":{"id":"unit:it:the-san-giorgio","present":true},"source_pointer":"/construction/ports/0","oa_source_pointer":"/formations/20/units/22/blockship","sources":[{"path":"data/scenarios/grazianis-offensive.json","sha256":"2058f8b5bb6aa007439648704dce54737519ccf6e2f1ece2613ef762835271b7"},{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c"},{"path":"data/map/places.json","sha256":"87b000f6c57d276698ce31ea8346c674333a330df50d9c7496ab8b73eff0ce95"},{"path":"data/map/hexes.json","sha256":"ea99a78ccbee220bf318c9fd6ccab631fa96c118df7d9d0b9e94904e0978a568"},{"path":"rulings/R-027.md","sha256":"1eb6eb2e3516ec3c9dc72394cc9438028f06ed2e3176553a3f3e37fe31a0010a"},{"path":"rulings/R-151.md","sha256":"9fbdc40dc5d82571d0208b4d7cf0aca99ed37b5492596ff35a769f6a08f9f9c5"}]};
    const canonical = (value) => Array.isArray(value) ? value.map(canonical) : isRecord(value) ? Object.fromEntries(Object.keys(value).sort().map(key => [key, canonical(value[key])])) : value;
    if (JSON.stringify(canonical(own.opening_harbor)) !== JSON.stringify(canonical(expected)) ||
        !sessionBinding || sessionBinding.scenario_id !== "scenario:grazianis-offensive" || sessionBinding.mode !== "land-only") throw new Error("Invalid source-bound opening harbor.");
    normalized.opening_harbor = expected;
  }
  if ((schema === "cna-local-hotseat-view/v19" || (schema === "cna-local-hotseat-view/v20" || (schema === "cna-local-hotseat-view/v21" || (schema === "cna-local-hotseat-view/v22" || (schema === "cna-local-hotseat-view/v23" || (schema === "cna-local-hotseat-view/v24" || (schema === "cna-local-hotseat-view/v25" || (schema === "cna-local-hotseat-view/v26" || (schema === "cna-local-hotseat-view/v27" || (schema === "cna-local-hotseat-view/v28" || (schema === "cna-local-hotseat-view/v29" || (schema === "cna-local-hotseat-view/v30" || (schema === "cna-local-hotseat-view/v31" || (schema === "cna-local-hotseat-view/v32" || (schema === "cna-local-hotseat-view/v33" || (schema === "cna-local-hotseat-view/v34" || (schema === "cna-local-hotseat-view/v35" || (schema === "cna-local-hotseat-view/v36" || (schema === "cna-local-hotseat-view/v37" || (schema === "cna-local-hotseat-view/v38" || (schema === "cna-local-hotseat-view/v39" || schema === "cna-local-hotseat-view/v40")))))))))))))))))))))) {
    const pool = own.axis_free_placements;
    if (viewerSide === "cw") {
      if (pool !== null) throw new Error("Opponent free placement details are private.");
      normalized.axis_free_placements = null;
    } else {
      const expected = {"schema_version":1,"kind":"conservative-axis-free-placement-ab","requirements":[{"id":"setup.axis.deployment.21.unit.0.free-location","unit_id":"unit:it:1st-bn-1-arty-rgppmnto","source_pointer":"/sides/axis/deployments/21/units/0"},{"id":"setup.axis.deployment.21.unit.1.free-location","unit_id":"unit:it:2nd-bn-1-arty-rgppmnto","source_pointer":"/sides/axis/deployments/21/units/1"},{"id":"setup.axis.deployment.21.unit.2.free-location","unit_id":"unit:it:3rd-bn-1-arty-rgppmnto","source_pointer":"/sides/axis/deployments/21/units/2"},{"id":"setup.axis.deployment.21.unit.3.free-location","unit_id":"unit:it:4th-bn-1-arty-rgppmnto","source_pointer":"/sides/axis/deployments/21/units/3"},{"id":"setup.axis.deployment.21.unit.4.free-location","unit_id":"unit:it:xxi-corps-artillery-regt","source_pointer":"/sides/axis/deployments/21/units/4"},{"id":"setup.axis.deployment.21.unit.5.free-location","unit_id":"unit:it:xxvi-corps-artillery-regt","source_pointer":"/sides/axis/deployments/21/units/5"},{"id":"setup.axis.deployment.23.unit.0.free-location","unit_id":"unit:it:xviii-libyan-bn","source_pointer":"/sides/axis/deployments/23/units/0"},{"id":"setup.axis.deployment.23.unit.1.free-location","unit_id":"unit:it:xxxii-libyan-bn","source_pointer":"/sides/axis/deployments/23/units/1"},{"id":"setup.axis.deployment.23.unit.2.free-location","unit_id":"unit:it:147th-artiglieri-bn","source_pointer":"/sides/axis/deployments/23/units/2"},{"id":"setup.axis.deployment.23.unit.3.free-location","unit_id":"unit:it:131st-artiglieri-bn","source_pointer":"/sides/axis/deployments/23/units/3"},{"id":"setup.axis.deployment.23.unit.4.free-location","unit_id":"unit:it:2nd-bn-24th-artiglieri","source_pointer":"/sides/axis/deployments/23/units/4"},{"id":"setup.axis.deployment.23.unit.5.free-location","unit_id":"unit:it:5th-bn-1st-artiglieri","source_pointer":"/sides/axis/deployments/23/units/5"},{"id":"setup.axis.deployment.23.unit.6.free-location","unit_id":"unit:it:6th-gaf-s-di-c-arty-regt","source_pointer":"/sides/axis/deployments/23/units/6"},{"id":"setup.axis.deployment.23.unit.7.free-location","unit_id":"unit:it:16th-gaf-s-di-c-arty-regt","source_pointer":"/sides/axis/deployments/23/units/7"},{"id":"setup.axis.deployment.23.unit.8.free-location","unit_id":"unit:it:22nd-gaf-s-di-c-arty-regt","source_pointer":"/sides/axis/deployments/23/units/8"},{"id":"setup.axis.deployment.23.unit.9.free-location","unit_id":"unit:it:42nd-gaf-s-di-c-arty-regt","source_pointer":"/sides/axis/deployments/23/units/9"},{"id":"setup.axis.deployment.23.unit.10.free-location","unit_id":"unit:it:350th-gaf-s-di-c-arty-regt","source_pointer":"/sides/axis/deployments/23/units/10"}],"sources":[{"path":"data/scenarios/grazianis-offensive.json","sha256":"2058f8b5bb6aa007439648704dce54737519ccf6e2f1ece2613ef762835271b7"},{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c"},{"path":"data/tables/unit-characteristics.json","sha256":"1bdba3d7b82ed934cd42af8414a451c06f7dd05fe6f20bbb8d3f5d4eba691a44"},{"path":"data/tables/stacking-point-values.json","sha256":"3c67dea2606d2b07973842894ab6d90885369724940b561fce7ac8f66869ffd9"},{"path":"data/tables/terrain-effects.json","sha256":"854cbd7b73a3001be1baa0cfb0bcdcdb749898f5bfd1cfee02803307f68e9a25"},{"path":"data/map/regions.json","sha256":"721363b36e44d7e6df4dc76a6784b404b0e68aaf4dad52a64fed612d63409e3d"},{"path":"data/map/sheets.json","sha256":"cdfe6a130c29e8d0705bd5f80222422088bab8fbbc60bc4afc1f5fa368b9bdfc"},{"path":"data/map/seams.json","sha256":"ec848b363a41cb2e6485731a16c443d86dc2347409636be70f78ac2552f4e51c"},{"path":"data/map/hexes.json","sha256":"ea99a78ccbee220bf318c9fd6ccab631fa96c118df7d9d0b9e94904e0978a568"},{"path":"data/map/places.json","sha256":"87b000f6c57d276698ce31ea8346c674333a330df50d9c7496ab8b73eff0ce95"},{"path":"rules/50-stacking-and-zoc.md","sha256":"3624ad8cc4a139c71cd5c8b094121fd2e793fd6b3f53580a9fe10823a15134cc"},{"path":"rules/scenarios/00-reading-scenarios.md","sha256":"a175c00bbbac25851bef07b6417444cb9136ff933a261191854585411bb4ffd0"},{"path":"rulings/R-189.md","sha256":"8f5b17fb6c78ebc8f215a4fd48d0c68633942f80059957c6a307701206ea24de"}]};
      const canonical = (v) => Array.isArray(v) ? v.map(canonical) : isRecord(v) ? Object.fromEntries(Object.keys(v).sort().map(k=>[k,canonical(v[k])])) : v;
      if (!isRecord(pool) || !isRecord(pool.cell_limits) || !sessionBinding ||
          sessionBinding.scenario_id !== "scenario:grazianis-offensive" || sessionBinding.mode !== "land-only") throw new Error("Invalid free placement pool.");
      const {cell_limits, ...metadata} = pool;
      if (JSON.stringify(canonical(metadata)) !== JSON.stringify(canonical(expected)) || Object.keys(cell_limits).length !== 2751 ||
          Object.entries(cell_limits).some(([cell, limit])=> !/^[AB][0-9]{4}$/.test(cell) || ![3,6].includes(limit))) throw new Error("Invalid source-bound free placement pool.");
      const expectedCells = {"3":"A0721,A0722,A0723,A0724,A0820,A0821,A0822,A0823,A0824,A0919,A0921,A0922,A1023,A1120,A1122,A1123,A1220,A1320,A1420,A1421,A4932,A5032,A5033,B5003,B5005,B5101,B5104,B5105,B5106,B5203,B5204,B5205,B5206,B5207,B5304,B5305,B5306,B5307,B5312,B5313,B5314,B5315,B5405,B5406,B5408,B5413,B5414,B5415,B5416,B5506,B5508,B5509,B5511,B5512,B5513,B5514,B5515,B5516,B5517,B5609,B5611,B5612,B5613,B5614,B5615,B5616,B5617,B5618,B5619,B5713,B5714,B5715,B5716,B5718,B5719,B5720,B5721,B5812,B5813,B5814,B5815,B5816,B5817,B5818,B5819,B5820,B5915,B5918","6":"A0101,A0102,A0103,A0104,A0105,A0106,A0107,A0108,A0109,A0110,A0111,A0112,A0113,A0114,A0115,A0116,A0117,A0118,A0119,A0120,A0121,A0122,A0123,A0124,A0125,A0126,A0127,A0128,A0129,A0130,A0131,A0132,A0133,A0201,A0202,A0203,A0204,A0205,A0206,A0207,A0208,A0209,A0210,A0211,A0212,A0213,A0214,A0215,A0216,A0217,A0218,A0219,A0220,A0221,A0222,A0223,A0224,A0225,A0226,A0227,A0228,A0229,A0230,A0231,A0232,A0233,A0301,A0302,A0303,A0304,A0305,A0306,A0307,A0308,A0309,A0310,A0311,A0312,A0313,A0314,A0315,A0316,A0317,A0318,A0319,A0320,A0321,A0322,A0323,A0324,A0325,A0326,A0327,A0328,A0329,A0330,A0331,A0332,A0333,A0401,A0402,A0403,A0404,A0405,A0406,A0407,A0408,A0409,A0410,A0411,A0412,A0413,A0414,A0415,A0416,A0417,A0418,A0419,A0420,A0421,A0422,A0423,A0424,A0425,A0426,A0427,A0428,A0429,A0430,A0431,A0432,A0433,A0501,A0502,A0503,A0504,A0505,A0506,A0507,A0508,A0509,A0510,A0511,A0512,A0513,A0514,A0515,A0516,A0517,A0518,A0519,A0520,A0521,A0522,A0523,A0524,A0525,A0526,A0527,A0528,A0529,A0530,A0531,A0532,A0533,A0601,A0602,A0603,A0604,A0605,A0606,A0607,A0608,A0609,A0610,A0611,A0612,A0613,A0614,A0615,A0616,A0617,A0618,A0619,A0620,A0621,A0622,A0623,A0624,A0625,A0626,A0627,A0628,A0629,A0630,A0631,A0632,A0633,A0701,A0702,A0703,A0704,A0705,A0706,A0707,A0708,A0709,A0710,A0711,A0712,A0713,A0714,A0715,A0716,A0717,A0718,A0719,A0720,A0725,A0726,A0727,A0728,A0729,A0730,A0731,A0732,A0733,A0801,A0802,A0803,A0804,A0805,A0806,A0807,A0808,A0809,A0810,A0811,A0812,A0813,A0814,A0815,A0816,A0818,A0819,A0825,A0826,A0827,A0828,A0829,A0830,A0831,A0832,A0833,A0901,A0902,A0903,A0904,A0905,A0906,A0907,A0908,A0909,A0910,A0911,A0912,A0913,A0914,A0915,A0916,A0917,A0918,A0920,A0923,A0924,A0925,A0926,A0927,A0928,A0929,A0930,A0931,A0932,A0933,A1001,A1002,A1003,A1004,A1005,A1006,A1007,A1008,A1009,A1010,A1011,A1012,A1013,A1014,A1015,A1016,A1017,A1018,A1019,A1020,A1021,A1022,A1024,A1025,A1026,A1027,A1028,A1029,A1030,A1031,A1032,A1033,A1101,A1102,A1103,A1104,A1105,A1106,A1107,A1108,A1109,A1110,A1111,A1112,A1113,A1114,A1115,A1116,A1117,A1118,A1119,A1121,A1124,A1125,A1126,A1127,A1128,A1129,A1130,A1131,A1132,A1133,A1201,A1202,A1203,A1204,A1205,A1206,A1207,A1208,A1209,A1210,A1211,A1212,A1213,A1214,A1215,A1216,A1217,A1218,A1219,A1221,A1222,A1223,A1224,A1225,A1226,A1227,A1228,A1229,A1230,A1231,A1232,A1233,A1301,A1302,A1303,A1304,A1305,A1306,A1307,A1308,A1309,A1310,A1311,A1312,A1313,A1314,A1315,A1316,A1317,A1319,A1321,A1322,A1323,A1324,A1325,A1326,A1327,A1328,A1329,A1330,A1331,A1332,A1333,A1401,A1402,A1403,A1404,A1405,A1406,A1407,A1408,A1409,A1410,A1411,A1412,A1413,A1414,A1415,A1416,A1417,A1418,A1419,A1422,A1423,A1424,A1425,A1426,A1427,A1428,A1429,A1430,A1431,A1432,A1433,A1501,A1502,A1503,A1504,A1505,A1506,A1507,A1508,A1509,A1510,A1511,A1512,A1513,A1514,A1515,A1516,A1517,A1518,A1519,A1521,A1522,A1523,A1524,A1525,A1526,A1527,A1528,A1529,A1530,A1531,A1532,A1533,A1601,A1602,A1603,A1604,A1605,A1606,A1607,A1608,A1609,A1610,A1611,A1612,A1613,A1614,A1615,A1616,A1617,A1618,A1619,A1620,A1621,A1623,A1624,A1625,A1626,A1627,A1628,A1629,A1630,A1631,A1632,A1633,A1701,A1702,A1703,A1704,A1705,A1706,A1707,A1708,A1709,A1710,A1711,A1712,A1713,A1714,A1715,A1716,A1717,A1718,A1719,A1720,A1721,A1722,A1723,A1724,A1725,A1726,A1727,A1728,A1729,A1730,A1731,A1732,A1733,A1801,A1802,A1803,A1804,A1805,A1806,A1807,A1808,A1809,A1810,A1811,A1812,A1813,A1814,A1818,A1819,A1820,A1821,A1822,A1823,A1824,A1826,A1827,A1828,A1830,A1831,A1832,A1833,A1901,A1902,A1903,A1904,A1905,A1906,A1907,A1908,A1909,A1910,A1911,A1912,A1920,A1921,A1922,A1923,A1924,A1925,A1926,A1927,A1928,A1929,A1930,A1931,A1932,A1933,A2001,A2002,A2003,A2004,A2006,A2007,A2008,A2009,A2022,A2023,A2024,A2025,A2026,A2027,A2028,A2029,A2030,A2031,A2033,A2101,A2102,A2103,A2104,A2105,A2106,A2107,A2108,A2110,A2123,A2124,A2125,A2126,A2127,A2128,A2129,A2130,A2131,A2132,A2133,A2201,A2202,A2203,A2204,A2205,A2206,A2207,A2208,A2224,A2225,A2226,A2227,A2228,A2229,A2230,A2231,A2232,A2233,A2301,A2302,A2303,A2304,A2305,A2306,A2307,A2308,A2325,A2326,A2327,A2328,A2329,A2330,A2331,A2333,A2401,A2402,A2403,A2404,A2405,A2406,A2425,A2426,A2427,A2428,A2429,A2430,A2431,A2432,A2433,A2501,A2502,A2503,A2504,A2505,A2506,A2527,A2528,A2529,A2530,A2531,A2532,A2533,A2601,A2602,A2603,A2604,A2605,A2627,A2628,A2630,A2631,A2632,A2633,A2701,A2702,A2704,A2728,A2729,A2730,A2731,A2732,A2733,A2801,A2828,A2829,A2830,A2831,A2832,A2833,A2929,A2930,A2931,A2932,A2933,A3029,A3030,A3031,A3032,A3033,A3129,A3130,A3131,A3132,A3133,A3229,A3230,A3231,A3232,A3329,A3330,A3332,A3333,A3428,A3429,A3430,A3431,A3432,A3433,A3528,A3529,A3530,A3531,A3532,A3533,A3627,A3628,A3629,A3630,A3631,A3632,A3633,A3728,A3730,A3731,A3732,A3733,A3827,A3828,A3829,A3830,A3831,A3832,A3833,A3927,A3928,A3929,A3930,A3931,A3932,A4026,A4027,A4028,A4029,A4030,A4031,A4032,A4033,A4128,A4129,A4131,A4132,A4133,A4226,A4227,A4228,A4229,A4230,A4231,A4233,A4326,A4327,A4328,A4330,A4331,A4332,A4333,A4426,A4427,A4428,A4429,A4430,A4431,A4432,A4433,A4527,A4528,A4529,A4530,A4531,A4532,A4533,A4627,A4628,A4629,A4630,A4631,A4632,A4633,A4729,A4730,A4731,A4732,A4733,A4828,A4831,A4832,A4833,A4929,A4930,A4931,A4933,A5029,A5030,A5031,A5130,A5131,A5132,A5133,A5231,A5232,A5233,A5332,A5333,A5432,A5433,A5533,B0101,B0102,B0103,B0104,B0105,B0106,B0107,B0108,B0109,B0110,B0111,B0112,B0113,B0114,B0115,B0116,B0117,B0118,B0119,B0120,B0121,B0122,B0123,B0124,B0125,B0126,B0127,B0128,B0129,B0130,B0131,B0132,B0133,B0201,B0202,B0203,B0204,B0205,B0206,B0207,B0208,B0209,B0210,B0211,B0212,B0213,B0214,B0215,B0216,B0217,B0218,B0219,B0220,B0221,B0222,B0223,B0224,B0225,B0226,B0227,B0228,B0229,B0230,B0231,B0232,B0233,B0301,B0302,B0303,B0304,B0305,B0306,B0307,B0308,B0309,B0310,B0311,B0312,B0313,B0314,B0315,B0316,B0317,B0318,B0319,B0320,B0321,B0322,B0323,B0324,B0325,B0326,B0327,B0328,B0329,B0330,B0331,B0332,B0333,B0401,B0402,B0403,B0404,B0405,B0406,B0407,B0408,B0409,B0410,B0411,B0412,B0413,B0414,B0415,B0416,B0417,B0418,B0419,B0420,B0421,B0422,B0423,B0424,B0425,B0426,B0427,B0428,B0429,B0430,B0431,B0432,B0433,B0501,B0502,B0503,B0504,B0505,B0506,B0507,B0508,B0509,B0510,B0511,B0512,B0514,B0515,B0516,B0517,B0518,B0519,B0520,B0521,B0522,B0523,B0524,B0525,B0526,B0527,B0528,B0529,B0530,B0531,B0532,B0533,B0601,B0602,B0603,B0604,B0605,B0606,B0607,B0608,B0609,B0610,B0611,B0612,B0613,B0614,B0615,B0616,B0617,B0618,B0619,B0620,B0621,B0622,B0623,B0624,B0625,B0626,B0627,B0628,B0629,B0630,B0631,B0632,B0633,B0701,B0702,B0703,B0704,B0705,B0706,B0708,B0709,B0710,B0711,B0713,B0714,B0715,B0716,B0717,B0718,B0719,B0720,B0721,B0722,B0723,B0724,B0725,B0726,B0727,B0728,B0729,B0730,B0731,B0732,B0733,B0801,B0802,B0803,B0804,B0805,B0806,B0807,B0808,B0809,B0810,B0811,B0812,B0813,B0814,B0815,B0816,B0817,B0818,B0819,B0820,B0821,B0822,B0823,B0824,B0825,B0826,B0827,B0828,B0829,B0830,B0831,B0832,B0833,B0901,B0902,B0903,B0904,B0905,B0906,B0907,B0908,B0909,B0910,B0911,B0912,B0913,B0914,B0915,B0916,B0917,B0918,B0919,B0920,B0921,B0922,B0923,B0924,B0925,B0926,B0927,B0928,B0929,B0930,B0931,B0932,B0933,B1001,B1002,B1003,B1004,B1005,B1006,B1007,B1008,B1009,B1010,B1011,B1012,B1013,B1014,B1015,B1016,B1017,B1018,B1019,B1020,B1021,B1022,B1023,B1024,B1025,B1026,B1027,B1028,B1029,B1030,B1031,B1032,B1033,B1101,B1102,B1103,B1104,B1105,B1106,B1107,B1108,B1109,B1110,B1111,B1112,B1113,B1114,B1115,B1116,B1117,B1118,B1119,B1120,B1121,B1122,B1123,B1124,B1125,B1126,B1127,B1128,B1129,B1130,B1131,B1132,B1133,B1201,B1202,B1203,B1204,B1205,B1206,B1207,B1208,B1209,B1210,B1211,B1212,B1213,B1214,B1215,B1216,B1217,B1218,B1219,B1220,B1221,B1222,B1223,B1224,B1225,B1226,B1227,B1228,B1229,B1230,B1231,B1232,B1233,B1301,B1302,B1303,B1304,B1305,B1306,B1307,B1308,B1309,B1310,B1311,B1312,B1313,B1314,B1315,B1316,B1317,B1318,B1319,B1320,B1321,B1322,B1323,B1324,B1325,B1326,B1327,B1328,B1329,B1330,B1331,B1332,B1333,B1401,B1402,B1403,B1404,B1405,B1406,B1407,B1408,B1409,B1410,B1411,B1412,B1413,B1414,B1415,B1416,B1417,B1418,B1419,B1420,B1421,B1422,B1423,B1424,B1425,B1426,B1427,B1428,B1429,B1430,B1431,B1432,B1433,B1501,B1502,B1503,B1504,B1505,B1506,B1507,B1508,B1509,B1510,B1511,B1512,B1513,B1514,B1515,B1516,B1517,B1518,B1519,B1520,B1521,B1522,B1523,B1524,B1525,B1526,B1527,B1528,B1529,B1530,B1531,B1532,B1533,B1601,B1602,B1603,B1604,B1605,B1606,B1607,B1608,B1609,B1610,B1611,B1612,B1613,B1614,B1615,B1616,B1617,B1618,B1619,B1620,B1621,B1622,B1623,B1624,B1625,B1626,B1627,B1628,B1629,B1630,B1631,B1632,B1633,B1701,B1702,B1703,B1704,B1705,B1706,B1707,B1708,B1709,B1710,B1711,B1712,B1713,B1714,B1715,B1716,B1717,B1718,B1719,B1720,B1721,B1722,B1723,B1724,B1725,B1726,B1727,B1728,B1729,B1730,B1731,B1732,B1733,B1801,B1802,B1803,B1804,B1805,B1806,B1807,B1808,B1809,B1810,B1811,B1812,B1813,B1814,B1815,B1816,B1817,B1818,B1819,B1820,B1821,B1822,B1823,B1824,B1825,B1826,B1827,B1828,B1829,B1830,B1831,B1832,B1833,B1901,B1902,B1903,B1904,B1905,B1906,B1907,B1908,B1909,B1910,B1911,B1912,B1913,B1914,B1915,B1916,B1917,B1918,B1919,B1920,B1921,B1922,B1923,B1924,B1925,B1926,B1927,B1928,B1929,B1930,B1931,B1932,B1933,B2001,B2002,B2003,B2004,B2005,B2006,B2007,B2008,B2009,B2010,B2011,B2012,B2013,B2014,B2015,B2016,B2017,B2018,B2019,B2020,B2021,B2022,B2023,B2024,B2025,B2026,B2027,B2028,B2029,B2030,B2031,B2032,B2033,B2101,B2102,B2103,B2104,B2105,B2106,B2107,B2108,B2109,B2110,B2111,B2112,B2113,B2114,B2115,B2116,B2117,B2118,B2119,B2120,B2121,B2122,B2123,B2124,B2125,B2126,B2127,B2128,B2129,B2130,B2131,B2132,B2133,B2201,B2202,B2203,B2204,B2205,B2206,B2207,B2208,B2209,B2210,B2211,B2212,B2213,B2214,B2215,B2216,B2217,B2218,B2219,B2220,B2221,B2222,B2223,B2224,B2225,B2226,B2227,B2228,B2229,B2230,B2231,B2232,B2233,B2301,B2302,B2303,B2304,B2305,B2306,B2307,B2308,B2309,B2310,B2311,B2312,B2313,B2314,B2315,B2316,B2317,B2318,B2319,B2320,B2321,B2322,B2323,B2324,B2325,B2326,B2327,B2328,B2329,B2330,B2331,B2332,B2333,B2401,B2402,B2403,B2404,B2405,B2406,B2407,B2408,B2409,B2410,B2411,B2412,B2413,B2414,B2415,B2416,B2417,B2418,B2419,B2420,B2421,B2422,B2423,B2424,B2425,B2426,B2427,B2428,B2429,B2430,B2431,B2432,B2433,B2501,B2502,B2503,B2504,B2505,B2506,B2507,B2508,B2509,B2510,B2511,B2512,B2513,B2514,B2515,B2516,B2517,B2518,B2519,B2520,B2521,B2522,B2523,B2524,B2525,B2526,B2527,B2528,B2529,B2530,B2531,B2532,B2533,B2601,B2603,B2604,B2605,B2606,B2607,B2608,B2609,B2610,B2611,B2612,B2613,B2614,B2615,B2616,B2617,B2618,B2619,B2620,B2621,B2622,B2623,B2624,B2625,B2626,B2627,B2628,B2629,B2630,B2631,B2632,B2633,B2701,B2702,B2703,B2704,B2705,B2706,B2707,B2708,B2709,B2710,B2711,B2712,B2713,B2714,B2715,B2716,B2717,B2718,B2719,B2720,B2721,B2722,B2723,B2724,B2725,B2726,B2727,B2728,B2729,B2730,B2731,B2732,B2733,B2801,B2802,B2803,B2804,B2805,B2806,B2807,B2808,B2809,B2810,B2811,B2812,B2813,B2814,B2815,B2816,B2817,B2818,B2819,B2820,B2821,B2822,B2823,B2824,B2825,B2826,B2827,B2828,B2829,B2830,B2831,B2832,B2833,B2901,B2902,B2903,B2904,B2905,B2906,B2907,B2908,B2909,B2910,B2911,B2912,B2913,B2914,B2915,B2916,B2917,B2918,B2919,B2920,B2921,B2922,B2923,B2924,B2925,B2926,B2927,B2928,B2929,B2930,B2931,B2932,B2933,B3001,B3003,B3004,B3005,B3006,B3007,B3008,B3009,B3010,B3011,B3012,B3013,B3014,B3015,B3016,B3017,B3018,B3019,B3020,B3021,B3022,B3023,B3024,B3025,B3026,B3027,B3028,B3029,B3030,B3031,B3032,B3033,B3101,B3102,B3103,B3104,B3105,B3106,B3107,B3108,B3109,B3110,B3111,B3112,B3113,B3114,B3115,B3116,B3117,B3118,B3119,B3120,B3121,B3122,B3123,B3124,B3125,B3126,B3127,B3128,B3129,B3130,B3131,B3132,B3133,B3201,B3202,B3203,B3204,B3205,B3206,B3207,B3209,B3210,B3211,B3212,B3213,B3214,B3215,B3216,B3217,B3218,B3219,B3220,B3221,B3222,B3223,B3224,B3225,B3226,B3227,B3228,B3229,B3230,B3231,B3232,B3233,B3301,B3302,B3303,B3304,B3305,B3306,B3307,B3308,B3309,B3310,B3311,B3312,B3313,B3314,B3315,B3316,B3317,B3318,B3319,B3320,B3321,B3322,B3323,B3324,B3325,B3326,B3327,B3328,B3329,B3330,B3331,B3332,B3333,B3401,B3402,B3403,B3404,B3405,B3407,B3408,B3409,B3410,B3411,B3412,B3413,B3414,B3415,B3416,B3417,B3418,B3419,B3420,B3421,B3422,B3423,B3424,B3425,B3426,B3427,B3428,B3429,B3430,B3431,B3432,B3433,B3501,B3502,B3503,B3504,B3505,B3506,B3507,B3508,B3509,B3510,B3511,B3512,B3513,B3514,B3515,B3516,B3517,B3518,B3519,B3520,B3521,B3522,B3523,B3524,B3525,B3526,B3527,B3528,B3529,B3530,B3531,B3532,B3533,B3601,B3602,B3603,B3604,B3605,B3606,B3607,B3608,B3609,B3610,B3611,B3612,B3613,B3614,B3615,B3616,B3617,B3618,B3619,B3620,B3621,B3622,B3623,B3624,B3625,B3626,B3627,B3628,B3629,B3630,B3631,B3632,B3633,B3701,B3702,B3703,B3704,B3705,B3706,B3707,B3708,B3709,B3710,B3711,B3712,B3713,B3714,B3716,B3717,B3718,B3719,B3720,B3721,B3722,B3723,B3724,B3725,B3726,B3727,B3728,B3729,B3730,B3731,B3732,B3733,B3801,B3802,B3803,B3804,B3805,B3806,B3807,B3808,B3809,B3810,B3811,B3812,B3813,B3814,B3815,B3816,B3817,B3818,B3819,B3820,B3821,B3822,B3823,B3824,B3825,B3826,B3827,B3828,B3829,B3830,B3831,B3832,B3833,B3901,B3902,B3903,B3904,B3905,B3906,B3907,B3908,B3909,B3910,B3911,B3912,B3913,B3914,B3915,B3916,B3917,B3918,B3919,B3920,B3921,B3922,B3923,B3924,B3925,B3926,B3927,B3928,B3929,B3930,B3931,B3932,B3933,B4001,B4002,B4003,B4005,B4006,B4007,B4008,B4009,B4010,B4011,B4012,B4013,B4014,B4015,B4016,B4017,B4018,B4019,B4020,B4021,B4022,B4023,B4024,B4025,B4026,B4027,B4028,B4029,B4030,B4031,B4032,B4033,B4101,B4102,B4103,B4104,B4105,B4106,B4107,B4108,B4109,B4110,B4111,B4112,B4113,B4114,B4115,B4116,B4117,B4118,B4119,B4120,B4121,B4122,B4123,B4124,B4125,B4126,B4127,B4128,B4129,B4130,B4131,B4132,B4133,B4201,B4202,B4203,B4204,B4205,B4206,B4207,B4208,B4209,B4210,B4211,B4212,B4213,B4214,B4215,B4216,B4217,B4218,B4219,B4220,B4221,B4222,B4224,B4225,B4226,B4227,B4228,B4229,B4230,B4231,B4232,B4233,B4301,B4302,B4303,B4304,B4305,B4306,B4307,B4308,B4309,B4310,B4311,B4312,B4313,B4314,B4315,B4316,B4317,B4318,B4319,B4320,B4321,B4322,B4323,B4324,B4325,B4326,B4327,B4328,B4329,B4330,B4331,B4332,B4333,B4401,B4402,B4403,B4404,B4405,B4406,B4407,B4408,B4409,B4410,B4411,B4412,B4413,B4414,B4415,B4416,B4417,B4418,B4419,B4420,B4421,B4422,B4423,B4424,B4425,B4426,B4427,B4428,B4429,B4430,B4431,B4433,B4501,B4502,B4503,B4504,B4505,B4506,B4507,B4508,B4509,B4510,B4511,B4512,B4513,B4514,B4515,B4516,B4517,B4518,B4519,B4520,B4521,B4522,B4523,B4524,B4525,B4526,B4527,B4528,B4529,B4530,B4531,B4532,B4533,B4601,B4602,B4603,B4604,B4605,B4606,B4607,B4608,B4609,B4610,B4611,B4612,B4613,B4614,B4615,B4616,B4617,B4618,B4619,B4620,B4621,B4622,B4623,B4624,B4625,B4626,B4627,B4628,B4629,B4630,B4631,B4632,B4633,B4701,B4702,B4703,B4704,B4705,B4706,B4707,B4708,B4709,B4710,B4711,B4712,B4713,B4714,B4715,B4716,B4717,B4718,B4719,B4720,B4721,B4722,B4723,B4724,B4725,B4726,B4727,B4728,B4729,B4730,B4731,B4732,B4733,B4801,B4802,B4803,B4804,B4805,B4806,B4807,B4808,B4809,B4811,B4812,B4813,B4814,B4815,B4816,B4817,B4818,B4819,B4820,B4821,B4822,B4823,B4824,B4825,B4826,B4827,B4828,B4829,B4830,B4831,B4832,B4833,B4902,B4903,B4904,B4905,B4906,B4907,B4908,B4909,B4910,B4911,B4912,B4913,B4914,B4915,B4916,B4917,B4918,B4919,B4920,B4922,B4923,B4924,B4925,B4926,B4927,B4928,B4929,B4930,B4931,B4932,B5001,B5002,B5004,B5006,B5007,B5008,B5009,B5010,B5011,B5012,B5013,B5014,B5015,B5016,B5017,B5018,B5019,B5020,B5021,B5022,B5023,B5024,B5025,B5026,B5027,B5028,B5029,B5030,B5031,B5102,B5103,B5107,B5108,B5109,B5110,B5111,B5112,B5113,B5114,B5115,B5116,B5117,B5118,B5119,B5120,B5121,B5122,B5123,B5124,B5125,B5126,B5127,B5128,B5129,B5130,B5131,B5201,B5202,B5208,B5209,B5210,B5211,B5212,B5213,B5214,B5215,B5216,B5217,B5218,B5219,B5220,B5221,B5222,B5223,B5224,B5225,B5226,B5227,B5228,B5301,B5302,B5303,B5308,B5309,B5310,B5311,B5316,B5317,B5318,B5319,B5320,B5321,B5322,B5323,B5324,B5325,B5326,B5327,B5328,B5329,B5330,B5401,B5402,B5403,B5404,B5409,B5411,B5412,B5417,B5418,B5419,B5420,B5421,B5422,B5423,B5424,B5425,B5426,B5427,B5428,B5429,B5430,B5502,B5503,B5505,B5507,B5510,B5519,B5520,B5521,B5522,B5523,B5524,B5525,B5527,B5528,B5529,B5530,B5602,B5603,B5604,B5606,B5608,B5620,B5621,B5622,B5623,B5624,B5625,B5626,B5627,B5628,B5629,B5630,B5704,B5705,B5706,B5707,B5708,B5709,B5710,B5711,B5712,B5722,B5723,B5724,B5725,B5726,B5727,B5728,B5729,B5806,B5807,B5808,B5809,B5810,B5811,B5821,B5822,B5823,B5824,B5825,B5826,B5911,B5912,B5913,B5914,B5921,B5922,B5923,B5924,B6013,B6014,B6015,B6016,B6017,B6018,B6019,B6020,B6021,B6022,B6113,B6114,B6115,B6119"};
      for (const cap of [3,6]) if (Object.keys(cell_limits).filter(c=>cell_limits[c]===cap).sort().join(",") !== expectedCells[cap]) throw new Error("Free placement cells differ from the verified pool.");
      const counts = {};
      for (const r of pool.requirements) {
        const choice = requirements.find(item=>item.id === r.id);
        if (!choice || (choice.recorded_value === null ? choice.allowed_values.length !== 0 : choice.allowed_values.length !== 1 || !Object.hasOwn(cell_limits, choice.recorded_value))) throw new Error("Invalid free placement record.");
        if (choice.recorded_value !== null) counts[choice.recorded_value]=(counts[choice.recorded_value]??0)+1;
      }
      if (Object.keys(counts).some(cell=>counts[cell]>cell_limits[cell])) throw new Error("Free placement capacity exceeded.");
      normalized.axis_free_placements = pool;
    }
  }
  if ((schema === "cna-local-hotseat-view/v20" || (schema === "cna-local-hotseat-view/v21" || (schema === "cna-local-hotseat-view/v22" || (schema === "cna-local-hotseat-view/v23" || (schema === "cna-local-hotseat-view/v24" || (schema === "cna-local-hotseat-view/v25" || (schema === "cna-local-hotseat-view/v26" || (schema === "cna-local-hotseat-view/v27" || (schema === "cna-local-hotseat-view/v28" || (schema === "cna-local-hotseat-view/v29" || (schema === "cna-local-hotseat-view/v30" || (schema === "cna-local-hotseat-view/v31" || (schema === "cna-local-hotseat-view/v32" || (schema === "cna-local-hotseat-view/v33" || (schema === "cna-local-hotseat-view/v34" || (schema === "cna-local-hotseat-view/v35" || (schema === "cna-local-hotseat-view/v36" || (schema === "cna-local-hotseat-view/v37" || (schema === "cna-local-hotseat-view/v38" || (schema === "cna-local-hotseat-view/v39" || schema === "cna-local-hotseat-view/v40"))))))))))))))))))))) {
    const pool = own.cw_free_placements;
    if (viewerSide === "axis") {
      if (pool !== null) throw new Error("Opponent free placement details are private.");
      normalized.cw_free_placements = null;
    } else {
      const expected = {"schema_version":1,"kind":"conservative-cw-free-placement-de","requirements":[{"id":"setup.cw.deployment.14.unit.0.free-location","unit_id":"unit:cw:8-med","source_pointer":"/sides/cw/deployments/14/units/0"},{"id":"setup.cw.deployment.14.unit.1.free-location","unit_id":"unit:cw:65th-anti-tank-regt","source_pointer":"/sides/cw/deployments/14/units/1"},{"id":"setup.cw.deployment.14.unit.2.free-location","unit_id":"unit:cw:149th-anti-tank-regt","source_pointer":"/sides/cw/deployments/14/units/2"},{"id":"setup.cw.deployment.14.unit.3.free-location","unit_id":"unit:cw:9-haa","source_pointer":"/sides/cw/deployments/14/units/3"},{"id":"setup.cw.deployment.14.unit.4.free-location","unit_id":"unit:cw:15-laa","source_pointer":"/sides/cw/deployments/14/units/4"},{"id":"setup.cw.deployment.14.unit.5.free-location","unit_id":"unit:cw:57-laa","source_pointer":"/sides/cw/deployments/14/units/5"}],"sources":[{"path":"data/scenarios/grazianis-offensive.json","sha256":"2058f8b5bb6aa007439648704dce54737519ccf6e2f1ece2613ef762835271b7"},{"path":"data/oa/cw.json","sha256":"456fce8a1e2917cb3ad2488ba8cde5f5f418a8bd08190fdf0e25c70202fdebe2"},{"path":"data/tables/unit-characteristics.json","sha256":"1bdba3d7b82ed934cd42af8414a451c06f7dd05fe6f20bbb8d3f5d4eba691a44"},{"path":"data/tables/stacking-point-values.json","sha256":"3c67dea2606d2b07973842894ab6d90885369724940b561fce7ac8f66869ffd9"},{"path":"data/tables/terrain-effects.json","sha256":"854cbd7b73a3001be1baa0cfb0bcdcdb749898f5bfd1cfee02803307f68e9a25"},{"path":"data/map/regions.json","sha256":"721363b36e44d7e6df4dc76a6784b404b0e68aaf4dad52a64fed612d63409e3d"},{"path":"data/map/sheets.json","sha256":"cdfe6a130c29e8d0705bd5f80222422088bab8fbbc60bc4afc1f5fa368b9bdfc"},{"path":"data/map/seams.json","sha256":"ec848b363a41cb2e6485731a16c443d86dc2347409636be70f78ac2552f4e51c"},{"path":"data/map/hexes.json","sha256":"ea99a78ccbee220bf318c9fd6ccab631fa96c118df7d9d0b9e94904e0978a568"},{"path":"data/map/places.json","sha256":"87b000f6c57d276698ce31ea8346c674333a330df50d9c7496ab8b73eff0ce95"},{"path":"rules/50-stacking-and-zoc.md","sha256":"3624ad8cc4a139c71cd5c8b094121fd2e793fd6b3f53580a9fe10823a15134cc"},{"path":"rules/95-abstract-logistics-and-air.md","sha256":"a104df36c5bff48b653b73d59fab58a201e4b089f2729ff252db6983e0d7daea"},{"path":"rules/scenarios/00-reading-scenarios.md","sha256":"a175c00bbbac25851bef07b6417444cb9136ff933a261191854585411bb4ffd0"},{"path":"rulings/R-189.md","sha256":"8f5b17fb6c78ebc8f215a4fd48d0c68633942f80059957c6a307701206ea24de"}]};
      if((schema === "cna-local-hotseat-view/v38" || (schema === "cna-local-hotseat-view/v39" || schema === "cna-local-hotseat-view/v40"))) expected.requirements=expected.requirements.filter(r=>!LAND_EXCLUDED.has(r.unit_id));
      const canonical = (v) => Array.isArray(v) ? v.map(canonical) : isRecord(v) ? Object.fromEntries(Object.keys(v).sort().map(k=>[k,canonical(v[k])])) : v;
      if (!isRecord(pool) || !isRecord(pool.cell_limits) || !sessionBinding ||
          sessionBinding.scenario_id !== "scenario:grazianis-offensive" || sessionBinding.mode !== "land-only") throw new Error("Invalid free placement pool.");
      const {cell_limits, ...metadata} = pool;
      if (JSON.stringify(canonical(metadata)) !== JSON.stringify(canonical(expected)) || Object.keys(cell_limits).length !== 2339 ||
          Object.entries(cell_limits).some(([cell, limit])=> !/^[DE][0-9]{4}$/.test(cell) || ![3,6].includes(limit))) throw new Error("Invalid source-bound free placement pool.");
      const expectedCells = {"3":"D1713,D2120,D2223,D2332,E1020,E1121,E1122","6":"D0101,D0102,D0103,D0104,D0105,D0106,D0107,D0108,D0109,D0110,D0111,D0112,D0113,D0114,D0115,D0116,D0117,D0118,D0119,D0120,D0121,D0122,D0123,D0124,D0125,D0126,D0127,D0128,D0129,D0130,D0131,D0132,D0133,D0201,D0202,D0203,D0204,D0205,D0206,D0207,D0208,D0209,D0210,D0211,D0212,D0213,D0214,D0215,D0216,D0217,D0218,D0219,D0220,D0221,D0222,D0223,D0224,D0225,D0226,D0227,D0228,D0229,D0230,D0231,D0232,D0233,D0301,D0302,D0303,D0304,D0305,D0306,D0307,D0308,D0309,D0310,D0311,D0312,D0313,D0314,D0315,D0316,D0317,D0318,D0319,D0320,D0321,D0322,D0323,D0324,D0325,D0326,D0327,D0328,D0329,D0330,D0331,D0332,D0333,D0401,D0402,D0403,D0404,D0405,D0406,D0407,D0408,D0409,D0410,D0411,D0412,D0413,D0414,D0415,D0416,D0417,D0418,D0419,D0420,D0421,D0422,D0423,D0424,D0425,D0426,D0427,D0428,D0429,D0430,D0431,D0432,D0433,D0501,D0502,D0503,D0504,D0505,D0506,D0507,D0508,D0509,D0510,D0511,D0512,D0513,D0514,D0515,D0516,D0517,D0518,D0519,D0520,D0521,D0522,D0523,D0524,D0525,D0526,D0527,D0528,D0529,D0530,D0531,D0532,D0533,D0601,D0602,D0603,D0604,D0605,D0606,D0607,D0608,D0609,D0610,D0611,D0612,D0613,D0614,D0615,D0616,D0617,D0618,D0619,D0620,D0621,D0622,D0623,D0624,D0625,D0626,D0627,D0628,D0629,D0630,D0631,D0632,D0633,D0701,D0702,D0703,D0704,D0705,D0706,D0707,D0708,D0709,D0710,D0711,D0712,D0713,D0714,D0715,D0716,D0717,D0718,D0719,D0720,D0721,D0722,D0723,D0724,D0725,D0726,D0727,D0728,D0729,D0730,D0731,D0732,D0733,D0801,D0802,D0803,D0804,D0805,D0806,D0807,D0808,D0809,D0810,D0811,D0812,D0813,D0814,D0815,D0816,D0817,D0818,D0819,D0820,D0821,D0822,D0823,D0824,D0825,D0826,D0827,D0828,D0829,D0830,D0831,D0832,D0833,D0901,D0902,D0903,D0904,D0905,D0906,D0907,D0908,D0909,D0910,D0911,D0912,D0913,D0914,D0915,D0916,D0917,D0918,D0919,D0920,D0921,D0922,D0923,D0924,D0925,D0926,D0927,D0928,D0929,D0930,D0931,D0932,D0933,D1001,D1002,D1003,D1004,D1005,D1006,D1007,D1009,D1010,D1011,D1012,D1013,D1014,D1015,D1016,D1017,D1018,D1019,D1020,D1021,D1022,D1023,D1024,D1025,D1026,D1027,D1028,D1029,D1030,D1031,D1032,D1033,D1101,D1102,D1103,D1104,D1105,D1106,D1107,D1108,D1109,D1110,D1111,D1112,D1113,D1114,D1115,D1116,D1117,D1118,D1119,D1120,D1121,D1122,D1123,D1124,D1125,D1126,D1127,D1128,D1129,D1130,D1131,D1132,D1133,D1201,D1202,D1203,D1204,D1205,D1206,D1207,D1208,D1209,D1210,D1211,D1212,D1213,D1214,D1215,D1216,D1217,D1218,D1219,D1220,D1221,D1222,D1223,D1224,D1225,D1226,D1227,D1228,D1229,D1230,D1231,D1232,D1233,D1301,D1302,D1303,D1304,D1305,D1306,D1307,D1308,D1309,D1310,D1311,D1312,D1313,D1314,D1315,D1316,D1317,D1318,D1319,D1320,D1321,D1322,D1323,D1324,D1325,D1326,D1327,D1328,D1329,D1330,D1331,D1332,D1333,D1401,D1402,D1403,D1404,D1405,D1406,D1407,D1408,D1409,D1410,D1411,D1412,D1413,D1414,D1415,D1416,D1417,D1418,D1419,D1420,D1421,D1422,D1423,D1424,D1425,D1426,D1427,D1428,D1429,D1430,D1431,D1432,D1433,D1501,D1502,D1503,D1504,D1505,D1506,D1507,D1508,D1509,D1510,D1511,D1512,D1513,D1514,D1515,D1516,D1517,D1518,D1519,D1520,D1521,D1522,D1523,D1524,D1525,D1526,D1527,D1528,D1529,D1530,D1531,D1532,D1533,D1601,D1602,D1603,D1604,D1605,D1606,D1607,D1608,D1609,D1610,D1611,D1612,D1613,D1614,D1615,D1616,D1617,D1618,D1619,D1620,D1621,D1622,D1623,D1624,D1625,D1626,D1627,D1628,D1629,D1630,D1631,D1632,D1633,D1701,D1702,D1703,D1704,D1705,D1706,D1707,D1708,D1709,D1710,D1711,D1712,D1714,D1715,D1716,D1717,D1718,D1719,D1720,D1721,D1722,D1723,D1724,D1725,D1726,D1727,D1728,D1729,D1730,D1731,D1732,D1733,D1801,D1802,D1803,D1804,D1805,D1806,D1807,D1808,D1809,D1810,D1811,D1812,D1813,D1814,D1815,D1816,D1817,D1818,D1819,D1820,D1821,D1822,D1823,D1824,D1825,D1826,D1827,D1828,D1829,D1830,D1831,D1832,D1833,D1901,D1902,D1903,D1904,D1905,D1906,D1907,D1908,D1909,D1910,D1911,D1912,D1913,D1914,D1915,D1916,D1917,D1918,D1919,D1920,D1921,D1922,D1923,D1924,D1925,D1926,D1927,D1928,D1929,D1930,D1931,D1932,D1933,D2001,D2002,D2003,D2004,D2005,D2006,D2007,D2008,D2009,D2010,D2011,D2012,D2013,D2014,D2015,D2016,D2017,D2018,D2019,D2020,D2021,D2022,D2023,D2024,D2025,D2026,D2027,D2028,D2029,D2030,D2031,D2032,D2033,D2101,D2102,D2103,D2104,D2105,D2106,D2107,D2108,D2109,D2110,D2111,D2112,D2113,D2114,D2115,D2116,D2117,D2118,D2119,D2121,D2122,D2123,D2124,D2125,D2126,D2127,D2128,D2129,D2130,D2131,D2132,D2133,D2201,D2202,D2203,D2204,D2205,D2206,D2207,D2208,D2209,D2210,D2211,D2212,D2213,D2214,D2215,D2216,D2217,D2218,D2219,D2220,D2221,D2222,D2224,D2225,D2226,D2227,D2228,D2229,D2230,D2231,D2232,D2233,D2301,D2302,D2303,D2304,D2305,D2306,D2307,D2308,D2309,D2310,D2311,D2312,D2313,D2314,D2315,D2316,D2317,D2318,D2319,D2320,D2321,D2322,D2323,D2324,D2325,D2326,D2327,D2328,D2329,D2330,D2331,D2333,D2401,D2402,D2403,D2404,D2405,D2406,D2407,D2408,D2409,D2410,D2411,D2412,D2413,D2414,D2415,D2416,D2417,D2418,D2419,D2420,D2421,D2422,D2423,D2424,D2425,D2426,D2427,D2428,D2429,D2430,D2431,D2432,D2433,D2501,D2502,D2503,D2504,D2505,D2506,D2507,D2508,D2509,D2510,D2511,D2512,D2513,D2514,D2515,D2516,D2517,D2518,D2519,D2520,D2521,D2522,D2523,D2524,D2525,D2526,D2527,D2528,D2529,D2530,D2531,D2532,D2533,D2601,D2602,D2603,D2604,D2605,D2606,D2607,D2608,D2609,D2610,D2611,D2612,D2613,D2614,D2615,D2616,D2617,D2618,D2619,D2620,D2621,D2622,D2623,D2624,D2625,D2626,D2627,D2628,D2629,D2630,D2631,D2632,D2633,D2701,D2702,D2703,D2704,D2705,D2706,D2707,D2708,D2709,D2710,D2711,D2712,D2713,D2714,D2715,D2716,D2717,D2718,D2719,D2720,D2721,D2722,D2723,D2724,D2725,D2726,D2727,D2728,D2729,D2730,D2731,D2732,D2733,D2801,D2802,D2803,D2804,D2805,D2806,D2807,D2808,D2809,D2810,D2811,D2812,D2813,D2815,D2816,D2817,D2818,D2819,D2820,D2821,D2822,D2823,D2824,D2825,D2826,D2827,D2828,D2829,D2830,D2831,D2832,D2833,D2901,D2902,D2904,D2905,D2906,D2907,D2908,D2910,D2911,D2912,D2913,D2914,D2915,D2916,D2917,D2918,D2919,D2920,D2921,D2922,D2923,D2924,D2925,D2926,D2927,D2928,D2929,D2930,D2931,D2932,D2933,D3001,D3002,D3003,D3004,D3005,D3006,D3007,D3008,D3009,D3010,D3011,D3012,D3013,D3014,D3016,D3017,D3018,D3019,D3020,D3021,D3022,D3023,D3024,D3025,D3026,D3027,D3028,D3029,D3030,D3031,D3032,D3033,D3101,D3102,D3103,D3104,D3105,D3106,D3107,D3108,D3109,D3110,D3111,D3112,D3113,D3114,D3116,D3117,D3118,D3119,D3120,D3121,D3122,D3123,D3124,D3125,D3126,D3127,D3128,D3129,D3130,D3131,D3132,D3133,D3201,D3202,D3203,D3204,D3205,D3206,D3207,D3208,D3209,D3210,D3211,D3212,D3213,D3214,D3215,D3216,D3217,D3218,D3219,D3220,D3221,D3222,D3223,D3224,D3225,D3226,D3228,D3229,D3230,D3233,D3301,D3302,D3303,D3304,D3305,D3306,D3307,D3308,D3309,D3310,D3311,D3312,D3313,D3314,D3315,D3316,D3317,D3318,D3319,D3320,D3321,D3322,D3324,D3325,D3327,D3330,D3331,D3401,D3402,D3403,D3404,D3405,D3406,D3407,D3408,D3409,D3410,D3411,D3412,D3413,D3414,D3415,D3417,D3419,D3420,D3421,D3422,D3501,D3502,D3503,D3504,D3505,D3506,D3507,D3508,D3509,D3510,D3511,D3512,D3513,D3514,D3515,D3518,D3519,D3521,D3522,D3601,D3602,D3603,D3604,D3605,D3606,D3607,D3608,D3609,D3610,D3611,D3613,D3614,D3701,D3702,D3703,D3704,D3705,D3706,D3707,D3708,D3709,D3710,D3711,D3712,D3713,D3715,D3801,D3802,D3803,D3804,D3805,D3806,D3807,D3808,D3809,D3810,D3811,D3901,D3902,D3904,D3905,D3906,D3907,D3908,D4001,D4002,E0101,E0102,E0103,E0104,E0105,E0106,E0107,E0108,E0109,E0110,E0111,E0112,E0113,E0114,E0115,E0116,E0117,E0118,E0119,E0120,E0121,E0122,E0123,E0124,E0125,E0126,E0127,E0128,E0129,E0130,E0131,E0132,E0133,E0134,E0201,E0202,E0203,E0204,E0205,E0206,E0207,E0208,E0209,E0210,E0211,E0212,E0213,E0214,E0215,E0216,E0217,E0218,E0219,E0220,E0221,E0222,E0223,E0224,E0225,E0226,E0227,E0228,E0229,E0230,E0231,E0232,E0233,E0301,E0302,E0303,E0304,E0305,E0306,E0307,E0308,E0309,E0310,E0311,E0312,E0313,E0314,E0315,E0316,E0317,E0318,E0319,E0320,E0321,E0322,E0323,E0324,E0325,E0326,E0327,E0328,E0329,E0330,E0331,E0332,E0333,E0334,E0401,E0402,E0403,E0404,E0405,E0406,E0407,E0408,E0409,E0410,E0411,E0412,E0413,E0414,E0415,E0416,E0417,E0418,E0419,E0420,E0421,E0422,E0423,E0424,E0425,E0426,E0427,E0428,E0429,E0430,E0431,E0432,E0433,E0501,E0502,E0503,E0504,E0505,E0506,E0507,E0508,E0509,E0510,E0511,E0512,E0513,E0514,E0515,E0516,E0517,E0518,E0519,E0520,E0521,E0522,E0523,E0524,E0525,E0526,E0527,E0528,E0529,E0530,E0531,E0532,E0533,E0534,E0601,E0602,E0603,E0604,E0605,E0606,E0607,E0608,E0609,E0610,E0611,E0612,E0613,E0614,E0615,E0616,E0617,E0618,E0619,E0620,E0621,E0622,E0623,E0624,E0625,E0626,E0627,E0628,E0629,E0630,E0631,E0632,E0633,E0701,E0702,E0703,E0704,E0705,E0706,E0707,E0708,E0709,E0710,E0711,E0712,E0713,E0714,E0715,E0716,E0717,E0718,E0719,E0720,E0721,E0722,E0723,E0724,E0725,E0726,E0727,E0728,E0729,E0730,E0731,E0732,E0733,E0734,E0801,E0802,E0803,E0804,E0805,E0806,E0807,E0808,E0809,E0810,E0811,E0812,E0813,E0814,E0815,E0816,E0817,E0818,E0819,E0820,E0823,E0824,E0825,E0826,E0827,E0828,E0829,E0830,E0831,E0832,E0833,E0901,E0902,E0903,E0904,E0905,E0906,E0907,E0908,E0909,E0910,E0911,E0912,E0913,E0914,E0915,E0916,E0917,E0918,E0919,E0920,E0921,E0922,E0923,E0925,E0926,E0927,E0928,E0929,E0930,E0931,E0932,E0933,E0934,E1001,E1002,E1003,E1004,E1005,E1006,E1007,E1008,E1009,E1010,E1011,E1012,E1013,E1014,E1015,E1016,E1017,E1018,E1019,E1021,E1022,E1023,E1024,E1025,E1026,E1027,E1028,E1029,E1030,E1031,E1032,E1033,E1101,E1102,E1103,E1104,E1105,E1106,E1107,E1108,E1109,E1110,E1111,E1112,E1113,E1114,E1115,E1116,E1117,E1118,E1119,E1120,E1123,E1124,E1125,E1126,E1127,E1128,E1129,E1130,E1131,E1132,E1133,E1134,E1201,E1202,E1203,E1204,E1205,E1206,E1207,E1208,E1209,E1210,E1211,E1212,E1213,E1214,E1215,E1216,E1217,E1218,E1219,E1220,E1221,E1222,E1223,E1224,E1225,E1226,E1227,E1228,E1229,E1230,E1231,E1232,E1233,E1301,E1302,E1303,E1304,E1305,E1306,E1307,E1308,E1309,E1310,E1311,E1312,E1313,E1314,E1315,E1316,E1317,E1318,E1319,E1320,E1321,E1322,E1323,E1324,E1325,E1326,E1327,E1328,E1329,E1330,E1331,E1332,E1333,E1334,E1401,E1402,E1403,E1404,E1405,E1406,E1407,E1408,E1409,E1410,E1411,E1412,E1413,E1414,E1415,E1416,E1417,E1418,E1419,E1420,E1421,E1422,E1423,E1424,E1425,E1426,E1427,E1428,E1429,E1431,E1432,E1433,E1501,E1502,E1503,E1504,E1505,E1506,E1507,E1508,E1509,E1510,E1511,E1512,E1513,E1514,E1515,E1516,E1517,E1518,E1519,E1520,E1521,E1522,E1523,E1524,E1525,E1526,E1527,E1528,E1529,E1530,E1531,E1532,E1533,E1534,E1601,E1602,E1603,E1604,E1605,E1606,E1607,E1608,E1609,E1610,E1611,E1612,E1613,E1614,E1615,E1616,E1617,E1618,E1619,E1620,E1621,E1622,E1623,E1624,E1625,E1626,E1627,E1628,E1629,E1630,E1631,E1632,E1633,E1701,E1702,E1703,E1704,E1705,E1706,E1707,E1708,E1709,E1710,E1711,E1712,E1713,E1714,E1715,E1716,E1717,E1718,E1719,E1720,E1721,E1722,E1723,E1724,E1725,E1726,E1727,E1729,E1731,E1732,E1733,E1734,E1801,E1802,E1803,E1804,E1805,E1806,E1807,E1808,E1809,E1810,E1811,E1812,E1813,E1814,E1815,E1816,E1817,E1818,E1819,E1820,E1821,E1822,E1823,E1824,E1825,E1826,E1827,E1828,E1831,E1832,E1833,E1901,E1902,E1903,E1904,E1905,E1906,E1907,E1908,E1909,E1910,E1911,E1912,E1913,E1914,E1915,E1916,E1917,E1918,E1919,E1920,E1921,E1922,E1923,E1924,E1925,E1926,E1927,E1928,E1929,E1932,E1933,E1934,E2001,E2002,E2003,E2004,E2005,E2006,E2007,E2008,E2009,E2010,E2011,E2012,E2013,E2014,E2015,E2016,E2017,E2018,E2019,E2020,E2021,E2022,E2023,E2025,E2026,E2027,E2028,E2029,E2030,E2032,E2033,E2101,E2102,E2103,E2104,E2105,E2106,E2107,E2108,E2109,E2110,E2111,E2112,E2113,E2114,E2115,E2116,E2117,E2118,E2119,E2120,E2121,E2122,E2123,E2124,E2125,E2126,E2127,E2128,E2129,E2130,E2131,E2134,E2201,E2202,E2203,E2204,E2205,E2206,E2207,E2208,E2209,E2210,E2211,E2212,E2213,E2214,E2215,E2216,E2217,E2218,E2219,E2220,E2221,E2222,E2223,E2224,E2225,E2226,E2227,E2228,E2229,E2230,E2231,E2232,E2233,E2301,E2302,E2303,E2304,E2305,E2306,E2307,E2308,E2309,E2310,E2311,E2312,E2313,E2314,E2315,E2316,E2317,E2318,E2319,E2320,E2321,E2322,E2323,E2324,E2325,E2326,E2327,E2328,E2329,E2330,E2331,E2332,E2333,E2334,E2401,E2402,E2403,E2404,E2405,E2406,E2407,E2408,E2409,E2410,E2411,E2412,E2413,E2414,E2415,E2416,E2417,E2419,E2420,E2421,E2422,E2423,E2424,E2425,E2426,E2427,E2428,E2429,E2430,E2431,E2432,E2433,E2501,E2502,E2503,E2504,E2505,E2506,E2507,E2508,E2509,E2510,E2511,E2512,E2513,E2514,E2515,E2516,E2517,E2518,E2519,E2521,E2522,E2523,E2524,E2525,E2526,E2527,E2528,E2529,E2530,E2531,E2532,E2533,E2534,E2601,E2602,E2603,E2604,E2605,E2606,E2607,E2608,E2609,E2610,E2611,E2612,E2613,E2614,E2615,E2616,E2617,E2618,E2619,E2620,E2621,E2622,E2623,E2624,E2625,E2626,E2627,E2628,E2629,E2630,E2631,E2633,E2701,E2702,E2703,E2704,E2705,E2706,E2707,E2708,E2709,E2710,E2711,E2712,E2713,E2714,E2715,E2716,E2717,E2718,E2719,E2720,E2721,E2722,E2723,E2724,E2725,E2726,E2727,E2728,E2729,E2730,E2731,E2732,E2733,E2734,E2801,E2802,E2803,E2804,E2805,E2806,E2807,E2808,E2809,E2810,E2811,E2812,E2813,E2814,E2815,E2816,E2817,E2818,E2819,E2820,E2821,E2822,E2823,E2824,E2825,E2826,E2827,E2828,E2830,E2831,E2832,E2833,E2901,E2902,E2903,E2904,E2905,E2906,E2907,E2908,E2909,E2910,E2911,E2912,E2913,E2914,E2915,E2916,E2917,E2918,E2919,E2920,E2921,E2922,E2923,E2924,E2925,E2926,E2927,E2928,E2929,E2930,E2931,E2932,E2933,E2934,E3001,E3003,E3004,E3005,E3006,E3008,E3009,E3010,E3011,E3012,E3013,E3014,E3015,E3016,E3017,E3018,E3019,E3020,E3021,E3022,E3023,E3024,E3025,E3026,E3028,E3029,E3030,E3031,E3032,E3033,E3101,E3107,E3108,E3110,E3111,E3112,E3113,E3114,E3115,E3116,E3117,E3118,E3119,E3120,E3121,E3122,E3123,E3124,E3125,E3126,E3127,E3128,E3129,E3130,E3131,E3132,E3133,E3134,E3208,E3209,E3210,E3211,E3213,E3214,E3215,E3216,E3217,E3218,E3219,E3220,E3221,E3222,E3223,E3224,E3225,E3226,E3227,E3228,E3229,E3230,E3231,E3232,E3233,E3310,E3313,E3314,E3315,E3316,E3317,E3318,E3319,E3320,E3321,E3322,E3323,E3324,E3325,E3326,E3327,E3328,E3329,E3330,E3331,E3332,E3333,E3334,E3411,E3415,E3416,E3417,E3418,E3419,E3420,E3421,E3422,E3423,E3424,E3425,E3426,E3427,E3428,E3429,E3430,E3431,E3432,E3433,E3513,E3514,E3515,E3517,E3518,E3519,E3520,E3521,E3522,E3523,E3524,E3525,E3526,E3527,E3528,E3529,E3530,E3531,E3532,E3533,E3534,E3615,E3616,E3617,E3618,E3619,E3620,E3621,E3622,E3623,E3624,E3625,E3626,E3627,E3628,E3629,E3630,E3631,E3632,E3633,E3715,E3716,E3718,E3719,E3720,E3721,E3722,E3723,E3724,E3725,E3726,E3727,E3728,E3729,E3730,E3731,E3732,E3733,E3734,E3818,E3819,E3820,E3821,E3822,E3823,E3824,E3825,E3826,E3827,E3828,E3829,E3830,E3831,E3832,E3833,E3919,E3920,E3927,E3928,E3929,E3930,E3931,E3932,E3933,E3934,E4026,E4027,E4028,E4029,E4030,E4031,E4032,E4033,E4127,E4128,E4129,E4130,E4228,E4229"};
      for (const cap of [3,6]) if (Object.keys(cell_limits).filter(c=>cell_limits[c]===cap).sort().join(",") !== expectedCells[cap]) throw new Error("Free placement cells differ from the verified pool.");
      const counts = {};
      for (const r of pool.requirements) {
        const choice = requirements.find(item=>item.id === r.id);
        if (!choice || (choice.recorded_value === null ? choice.allowed_values.length !== 0 : choice.allowed_values.length !== 1 || !Object.hasOwn(cell_limits, choice.recorded_value))) throw new Error("Invalid free placement record.");
        if (choice.recorded_value !== null) counts[choice.recorded_value]=(counts[choice.recorded_value]??0)+1;
      }
      if (Object.keys(counts).some(cell=>counts[cell]>cell_limits[cell])) throw new Error("Free placement capacity exceeded.");
      normalized.cw_free_placements = pool;
    }
  }
  if ((schema === "cna-local-hotseat-view/v20" || (schema === "cna-local-hotseat-view/v21" || (schema === "cna-local-hotseat-view/v22" || (schema === "cna-local-hotseat-view/v23" || (schema === "cna-local-hotseat-view/v24" || (schema === "cna-local-hotseat-view/v25" || (schema === "cna-local-hotseat-view/v26" || (schema === "cna-local-hotseat-view/v27" || (schema === "cna-local-hotseat-view/v28" || (schema === "cna-local-hotseat-view/v29" || (schema === "cna-local-hotseat-view/v30" || (schema === "cna-local-hotseat-view/v31" || (schema === "cna-local-hotseat-view/v32" || (schema === "cna-local-hotseat-view/v33" || (schema === "cna-local-hotseat-view/v34" || (schema === "cna-local-hotseat-view/v35" || (schema === "cna-local-hotseat-view/v36" || (schema === "cna-local-hotseat-view/v37" || (schema === "cna-local-hotseat-view/v38" || (schema === "cna-local-hotseat-view/v39" || schema === "cna-local-hotseat-view/v40"))))))))))))))))))))) {
    const pool = viewerSide === "axis" ? normalized.axis_free_placements : normalized.cw_free_placements;
    const roster = new Set(pool.requirements.map(r => r.id));
    if (requirements.some(r => r.id.endsWith(".free-location") && !roster.has(r.id))) throw new Error("Unexpected or opponent free placement requirement.");
  }
  if ((schema === "cna-local-hotseat-view/v21" || (schema === "cna-local-hotseat-view/v22" || (schema === "cna-local-hotseat-view/v23" || (schema === "cna-local-hotseat-view/v24" || (schema === "cna-local-hotseat-view/v25" || (schema === "cna-local-hotseat-view/v26" || (schema === "cna-local-hotseat-view/v27" || (schema === "cna-local-hotseat-view/v28" || (schema === "cna-local-hotseat-view/v29" || (schema === "cna-local-hotseat-view/v30" || (schema === "cna-local-hotseat-view/v31" || (schema === "cna-local-hotseat-view/v32" || (schema === "cna-local-hotseat-view/v33" || (schema === "cna-local-hotseat-view/v34" || (schema === "cna-local-hotseat-view/v35" || (schema === "cna-local-hotseat-view/v36" || (schema === "cna-local-hotseat-view/v37" || (schema === "cna-local-hotseat-view/v38" || (schema === "cna-local-hotseat-view/v39" || schema === "cna-local-hotseat-view/v40")))))))))))))))))))) {
    const group = own.saharan_opening_placement;
    const id = "setup.axis.deployment.22.saharan-location";
    if (viewerSide === "cw") {
      if (group !== null || requirements.some(r=>r.id===id)) throw new Error("Opponent Saharan placement is private.");
      normalized.saharan_opening_placement = null;
    } else {
      const expected = {"schema_version":1,"kind":"saharan-opening-whole-roster-location","id":"setup.axis.deployment.22.saharan-location","source_pointer":"/sides/axis/deployments/22","members":[{"unit_id":"unit:it:saharan-detachment-hq","nominal_parent":null},{"unit_id":"unit:it:1-saharan-libyan-bn","nominal_parent":"unit:it:saharan-detachment-hq"},{"unit_id":"unit:it:2-saharan-libyan-bn","nominal_parent":"unit:it:saharan-detachment-hq"},{"unit_id":"unit:it:sahara-machinegun-bn","nominal_parent":"unit:it:saharan-detachment-hq"},{"unit_id":"unit:it:sahara-mtr-machinegun-coy","nominal_parent":"unit:it:saharan-detachment-hq"},{"unit_id":"unit:it:saharan-artillery-battery","nominal_parent":"unit:it:saharan-detachment-hq"},{"unit_id":"unit:it:meharisiti-camel-cavalry","nominal_parent":"unit:it:saharan-detachment-hq"}],"center":"C0716","radius":3,"conservative_sp_ceiling":5,"locations":["C0414","C0415","C0416","C0417","C0514","C0515","C0516","C0517","C0518","C0613","C0614","C0615","C0616","C0617","C0618","C0713","C0714","C0715","C0717","C0718","C0813","C0814","C0815","C0816","C0818","C0914","C0915","C0916","C0917","C1015","C1016","C1017"],"sources":[{"path":"data/scenarios/grazianis-offensive.json","sha256":"2058f8b5bb6aa007439648704dce54737519ccf6e2f1ece2613ef762835271b7"},{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c"},{"path":"data/tables/unit-characteristics.json","sha256":"1bdba3d7b82ed934cd42af8414a451c06f7dd05fe6f20bbb8d3f5d4eba691a44"},{"path":"data/tables/stacking-point-values.json","sha256":"3c67dea2606d2b07973842894ab6d90885369724940b561fce7ac8f66869ffd9"},{"path":"data/tables/terrain-effects.json","sha256":"854cbd7b73a3001be1baa0cfb0bcdcdb749898f5bfd1cfee02803307f68e9a25"},{"path":"data/map/regions.json","sha256":"721363b36e44d7e6df4dc76a6784b404b0e68aaf4dad52a64fed612d63409e3d"},{"path":"data/map/sheets.json","sha256":"cdfe6a130c29e8d0705bd5f80222422088bab8fbbc60bc4afc1f5fa368b9bdfc"},{"path":"data/map/seams.json","sha256":"ec848b363a41cb2e6485731a16c443d86dc2347409636be70f78ac2552f4e51c"},{"path":"data/map/hexes.json","sha256":"ea99a78ccbee220bf318c9fd6ccab631fa96c118df7d9d0b9e94904e0978a568"},{"path":"data/map/places.json","sha256":"87b000f6c57d276698ce31ea8346c674333a330df50d9c7496ab8b73eff0ce95"},{"path":"rules/50-stacking-and-zoc.md","sha256":"3624ad8cc4a139c71cd5c8b094121fd2e793fd6b3f53580a9fe10823a15134cc"},{"path":"rules/scenarios/00-reading-scenarios.md","sha256":"a175c00bbbac25851bef07b6417444cb9136ff933a261191854585411bb4ffd0"},{"path":"rules/95-abstract-logistics-and-air.md","sha256":"a104df36c5bff48b653b73d59fab58a201e4b089f2729ff252db6983e0d7daea"},{"path":"rulings/R-189.md","sha256":"8f5b17fb6c78ebc8f215a4fd48d0c68633942f80059957c6a307701206ea24de"}]};
      const canonical = v => Array.isArray(v) ? v.map(canonical) : isRecord(v) ? Object.fromEntries(Object.keys(v).sort().map(k=>[k,canonical(v[k])])) : v;
      const requirement = requirements.find(r=>r.id===id);
      if (!isRecord(group) || !sessionBinding || sessionBinding.scenario_id !== "scenario:grazianis-offensive" || sessionBinding.mode !== "land-only" ||
          JSON.stringify(canonical(group)) !== JSON.stringify(canonical(expected)) || !requirement ||
          JSON.stringify([...requirement.allowed_values].sort()) !== JSON.stringify(expected.locations) ||
          (requirement.recorded_value !== null && !expected.locations.includes(requirement.recorded_value))) throw new Error("Invalid source-bound Saharan placement.");
      normalized.saharan_opening_placement = group;
    }
  }
  if ((schema === "cna-local-hotseat-view/v22" || (schema === "cna-local-hotseat-view/v23" || (schema === "cna-local-hotseat-view/v24" || (schema === "cna-local-hotseat-view/v25" || (schema === "cna-local-hotseat-view/v26" || (schema === "cna-local-hotseat-view/v27" || (schema === "cna-local-hotseat-view/v28" || (schema === "cna-local-hotseat-view/v29" || (schema === "cna-local-hotseat-view/v30" || (schema === "cna-local-hotseat-view/v31" || (schema === "cna-local-hotseat-view/v32" || (schema === "cna-local-hotseat-view/v33" || (schema === "cna-local-hotseat-view/v34" || (schema === "cna-local-hotseat-view/v35" || (schema === "cna-local-hotseat-view/v36" || (schema === "cna-local-hotseat-view/v37" || (schema === "cna-local-hotseat-view/v38" || (schema === "cna-local-hotseat-view/v39" || schema === "cna-local-hotseat-view/v40"))))))))))))))))))) {
    const pool = own.cairo_opening_placements;
    const ids = ["setup.cw.deployment.12.city-location","setup.cw.deployment.13.city-location"];
    if (viewerSide === "axis") {
      if (pool !== null || requirements.some(r=>ids.includes(r.id))) throw new Error("Opponent Cairo placement is private.");
      normalized.cairo_opening_placements = null;
    } else {
      const expected = {"schema_version":1,"kind":"cairo-helwan-whole-roster-choices","cell_limits":{"E1430":8,"E1730":8,"E1830":8,"E1930":8,"E1931":8},"groups":[{"id":"setup.cw.deployment.12.city-location","source_pointer":"/sides/cw/deployments/12","members":[{"unit_id":"unit:cw:6-aus-hq","nominal_parent":null},{"unit_id":"unit:cw:16-aus-hq","nominal_parent":"unit:cw:6-aus-hq"},{"unit_id":"unit:cw:2-1-aus","nominal_parent":"unit:cw:16-aus-hq"},{"unit_id":"unit:cw:2-2-aus","nominal_parent":"unit:cw:16-aus-hq"},{"unit_id":"unit:cw:2-3-aus","nominal_parent":"unit:cw:16-aus-hq"},{"unit_id":"unit:cw:17-aus-hq","nominal_parent":"unit:cw:6-aus-hq"},{"unit_id":"unit:cw:2-5-aus","nominal_parent":"unit:cw:17-aus-hq"},{"unit_id":"unit:cw:2-6-aus","nominal_parent":"unit:cw:17-aus-hq"},{"unit_id":"unit:cw:2-7-aus","nominal_parent":"unit:cw:17-aus-hq"},{"unit_id":"unit:cw:6-auscav","nominal_parent":"unit:cw:6-aus-hq"}],"locations":["E1430","E1730","E1830","E1930","E1931"],"conservative_sp_ceiling":7,"source_status":"in-training"},{"id":"setup.cw.deployment.13.city-location","source_pointer":"/sides/cw/deployments/13","members":[{"unit_id":"unit:cw:8-fld","nominal_parent":null},{"unit_id":"unit:cw:1-wlch","nominal_parent":null},{"unit_id":"unit:cw:1-ches","nominal_parent":null},{"unit_id":"unit:cw:2-kor","nominal_parent":null}],"locations":["E1730","E1830","E1930","E1931"],"conservative_sp_ceiling":4,"source_status":null}],"sources":[{"path":"data/scenarios/grazianis-offensive.json","sha256":"2058f8b5bb6aa007439648704dce54737519ccf6e2f1ece2613ef762835271b7"},{"path":"data/oa/cw.json","sha256":"456fce8a1e2917cb3ad2488ba8cde5f5f418a8bd08190fdf0e25c70202fdebe2"},{"path":"data/tables/unit-characteristics.json","sha256":"1bdba3d7b82ed934cd42af8414a451c06f7dd05fe6f20bbb8d3f5d4eba691a44"},{"path":"data/tables/stacking-point-values.json","sha256":"3c67dea2606d2b07973842894ab6d90885369724940b561fce7ac8f66869ffd9"},{"path":"data/tables/terrain-effects.json","sha256":"854cbd7b73a3001be1baa0cfb0bcdcdb749898f5bfd1cfee02803307f68e9a25"},{"path":"data/map/hexes.json","sha256":"ea99a78ccbee220bf318c9fd6ccab631fa96c118df7d9d0b9e94904e0978a568"},{"path":"data/map/places.json","sha256":"87b000f6c57d276698ce31ea8346c674333a330df50d9c7496ab8b73eff0ce95"},{"path":"rules/50-stacking-and-zoc.md","sha256":"3624ad8cc4a139c71cd5c8b094121fd2e793fd6b3f53580a9fe10823a15134cc"},{"path":"rules/scenarios/00-reading-scenarios.md","sha256":"a175c00bbbac25851bef07b6417444cb9136ff933a261191854585411bb4ffd0"},{"path":"rules/95-abstract-logistics-and-air.md","sha256":"a104df36c5bff48b653b73d59fab58a201e4b089f2729ff252db6983e0d7daea"},{"path":"rules/10-units-and-state.md","sha256":"09362ea60871dbcd933f735f21b4fc4d136e488cf9e4f9eed507cfb4a9e44c78"},{"path":"rules/scenarios/10-the-italians.md","sha256":"45fa1467b7403d851ac0cd55366229796a0dad5014b4d60d40de60b7b4c56a9e"},{"path":"rulings/R-189.md","sha256":"8f5b17fb6c78ebc8f215a4fd48d0c68633942f80059957c6a307701206ea24de"}]};
      const canonical = v => Array.isArray(v) ? v.map(canonical) : isRecord(v) ? Object.fromEntries(Object.keys(v).sort().map(k=>[k,canonical(v[k])])) : v;
      if (!isRecord(pool) || !sessionBinding || sessionBinding.scenario_id !== "scenario:grazianis-offensive" || sessionBinding.mode !== "land-only" ||
          JSON.stringify(canonical(pool)) !== JSON.stringify(canonical(expected))) throw new Error("Invalid source-bound Cairo placement.");
      const usage = {};
      for (const group of pool.groups) {
        const requirement = requirements.find(r=>r.id===group.id);
        if (!requirement || JSON.stringify([...requirement.allowed_values].sort()) !== JSON.stringify(group.locations) ||
            (requirement.recorded_value !== null && !group.locations.includes(requirement.recorded_value))) throw new Error("Invalid Cairo placement record.");
        if (requirement.recorded_value !== null) usage[requirement.recorded_value] = (usage[requirement.recorded_value]??0)+group.conservative_sp_ceiling;
      }
      if (Object.entries(usage).some(([cell,used])=>used>pool.cell_limits[cell])) throw new Error("Cairo opening placement exceeds shared city capacity.");
      if (requirements.some(r=>r.id.endsWith(".city-location") && !ids.includes(r.id))) throw new Error("Unexpected Cairo placement requirement.");
      normalized.cairo_opening_placements = pool;
    }
  }
  if ((schema === "cna-local-hotseat-view/v23" || (schema === "cna-local-hotseat-view/v24" || (schema === "cna-local-hotseat-view/v25" || (schema === "cna-local-hotseat-view/v26" || (schema === "cna-local-hotseat-view/v27" || (schema === "cna-local-hotseat-view/v28" || (schema === "cna-local-hotseat-view/v29" || (schema === "cna-local-hotseat-view/v30" || (schema === "cna-local-hotseat-view/v31" || (schema === "cna-local-hotseat-view/v32" || (schema === "cna-local-hotseat-view/v33" || (schema === "cna-local-hotseat-view/v34" || (schema === "cna-local-hotseat-view/v35" || (schema === "cna-local-hotseat-view/v36" || (schema === "cna-local-hotseat-view/v37" || (schema === "cna-local-hotseat-view/v38" || (schema === "cna-local-hotseat-view/v39" || schema === "cna-local-hotseat-view/v40")))))))))))))))))) {
    const pool = own.alexandria_opening_placements;
    const ids = ["setup.cw.deployment.11.alexandria-location","setup.cw.deployment.15.alexandria-marker-location"];
    if (viewerSide === "axis") {
      if (pool !== null || requirements.some(r=>ids.includes(r.id))) throw new Error("Opponent Alexandria placement is private.");
      normalized.alexandria_opening_placements = null;
    } else {
      const expected = {"schema_version":1,"kind":"alexandria-roster-and-loose-marker-choices","cell_limits":{"E3613":8,"E3714":8},"group":{"id":"setup.cw.deployment.11.alexandria-location","source_pointer":"/sides/cw/deployments/11","members":[{"unit_id":"unit:cw:2-nz-hq","nominal_parent":null},{"unit_id":"unit:cw:4-nz-hq","nominal_parent":"unit:cw:2-nz-hq"},{"unit_id":"unit:cw:18-nz","nominal_parent":"unit:cw:4-nz-hq"},{"unit_id":"unit:cw:19-nz","nominal_parent":"unit:cw:4-nz-hq"},{"unit_id":"unit:cw:20-nz","nominal_parent":"unit:cw:4-nz-hq"},{"unit_id":"unit:cw:27-nz","nominal_parent":"unit:cw:2-nz-hq"},{"unit_id":"unit:cw:2-nz-cv","nominal_parent":"unit:cw:2-nz-hq"},{"unit_id":"unit:cw:4-nz-fld","nominal_parent":"unit:cw:2-nz-hq"}],"locations":["E3613","E3714"],"conservative_sp_ceiling":6},"marker":{"id":"setup.cw.deployment.15.alexandria-marker-location","source_pointer":"/sides/cw/deployments/15","kind":"loose-broken-down-vehicles","contents":[{"weapon_id":"weapon:cw:a9-cruiser","toe_points":2},{"weapon_id":"weapon:cw:a10-cruiser","toe_points":1}],"locations":["E3613","E3714"],"conservative_sp_ceiling":0},"sources":[{"path":"data/scenarios/grazianis-offensive.json","sha256":"2058f8b5bb6aa007439648704dce54737519ccf6e2f1ece2613ef762835271b7"},{"path":"data/oa/cw.json","sha256":"456fce8a1e2917cb3ad2488ba8cde5f5f418a8bd08190fdf0e25c70202fdebe2"},{"path":"data/tables/unit-characteristics.json","sha256":"1bdba3d7b82ed934cd42af8414a451c06f7dd05fe6f20bbb8d3f5d4eba691a44"},{"path":"data/tables/stacking-point-values.json","sha256":"3c67dea2606d2b07973842894ab6d90885369724940b561fce7ac8f66869ffd9"},{"path":"data/tables/terrain-effects.json","sha256":"854cbd7b73a3001be1baa0cfb0bcdcdb749898f5bfd1cfee02803307f68e9a25"},{"path":"data/map/hexes.json","sha256":"ea99a78ccbee220bf318c9fd6ccab631fa96c118df7d9d0b9e94904e0978a568"},{"path":"data/map/places.json","sha256":"87b000f6c57d276698ce31ea8346c674333a330df50d9c7496ab8b73eff0ce95"},{"path":"rules/50-stacking-and-zoc.md","sha256":"3624ad8cc4a139c71cd5c8b094121fd2e793fd6b3f53580a9fe10823a15134cc"},{"path":"rules/scenarios/00-reading-scenarios.md","sha256":"a175c00bbbac25851bef07b6417444cb9136ff933a261191854585411bb4ffd0"},{"path":"rules/95-abstract-logistics-and-air.md","sha256":"a104df36c5bff48b653b73d59fab58a201e4b089f2729ff252db6983e0d7daea"},{"path":"rules/scenarios/10-the-italians.md","sha256":"45fa1467b7403d851ac0cd55366229796a0dad5014b4d60d40de60b7b4c56a9e"},{"path":"rulings/R-189.md","sha256":"8f5b17fb6c78ebc8f215a4fd48d0c68633942f80059957c6a307701206ea24de"},{"path":"rules/90-special.md","sha256":"0c466a3b064d9d66b98c2880000b1161916b6b3510baadd9165e42651d4bf322"},{"path":"rulings/R-098.md","sha256":"002510c10f92c01dfec06793952df7d32e210eb6870bbb9f745b6e480f31ccda"},{"path":"data/tables/weapon-systems.json","sha256":"1d42754e43dba22328753ef449a895236fcbf08210a0fbc9646ee2b56e600dbe"}]};
      const canonical = v => Array.isArray(v) ? v.map(canonical) : isRecord(v) ? Object.fromEntries(Object.keys(v).sort().map(k=>[k,canonical(v[k])])) : v;
      if (!isRecord(pool) || !sessionBinding || sessionBinding.scenario_id !== "scenario:grazianis-offensive" || sessionBinding.mode !== "land-only" ||
          JSON.stringify(canonical(pool)) !== JSON.stringify(canonical(expected))) throw new Error("Invalid source-bound Alexandria placement.");
      for (const item of [pool.group,pool.marker]) {
        const requirement = requirements.find(r=>r.id===item.id);
        if (!requirement || JSON.stringify([...requirement.allowed_values].sort()) !== JSON.stringify(item.locations) ||
            (requirement.recorded_value !== null && !item.locations.includes(requirement.recorded_value))) throw new Error("Invalid Alexandria placement record.");
      }
      if (requirements.some(r=>/\.alexandria(-marker)?-location$/.test(r.id) && !ids.includes(r.id))) throw new Error("Unexpected Alexandria placement requirement.");
      normalized.alexandria_opening_placements = pool;
    }
  }
  if ((schema === "cna-local-hotseat-view/v24" || (schema === "cna-local-hotseat-view/v25" || (schema === "cna-local-hotseat-view/v26" || (schema === "cna-local-hotseat-view/v27" || (schema === "cna-local-hotseat-view/v28" || (schema === "cna-local-hotseat-view/v29" || (schema === "cna-local-hotseat-view/v30" || (schema === "cna-local-hotseat-view/v31" || (schema === "cna-local-hotseat-view/v32" || (schema === "cna-local-hotseat-view/v33" || (schema === "cna-local-hotseat-view/v34" || (schema === "cna-local-hotseat-view/v35" || (schema === "cna-local-hotseat-view/v36" || (schema === "cna-local-hotseat-view/v37" || (schema === "cna-local-hotseat-view/v38" || (schema === "cna-local-hotseat-view/v39" || schema === "cna-local-hotseat-view/v40"))))))))))))))))) {
    const groups = own.supplemental_fixed_rosters;
    const expected = {"axis":[{"id":"setup.axis.deployment.0.supplemental-roster","base_requirement_id":"setup.axis.deployment.0.group.location","base_unit_ids":["unit:it:1st-ccnn-div-hq","unit:it:im-tank-bn"],"location":"C4218","source_pointer":"/sides/axis/deployments/0","members":[{"unit_id":"unit:it:219th-legion-hq","nominal_parent":"unit:it:1st-ccnn-div-hq"},{"unit_id":"unit:it:129th-infantry-bn","nominal_parent":"unit:it:219th-legion-hq"},{"unit_id":"unit:it:133rd-infantry-bn","nominal_parent":"unit:it:219th-legion-hq"},{"unit_id":"unit:it:146th-infantry-bn","nominal_parent":"unit:it:219th-legion-hq"},{"unit_id":"unit:it:233rd-legion-hq","nominal_parent":"unit:it:1st-ccnn-div-hq"},{"unit_id":"unit:it:114th-infantry-bn","nominal_parent":"unit:it:233rd-legion-hq"},{"unit_id":"unit:it:116th-infantry-bn","nominal_parent":"unit:it:233rd-legion-hq"},{"unit_id":"unit:it:118th-infantry-bn","nominal_parent":"unit:it:233rd-legion-hq"},{"unit_id":"unit:it:201st-machinegun-bn","nominal_parent":"unit:it:1st-ccnn-div-hq"},{"unit_id":"unit:it:201st-artillery-regt","nominal_parent":"unit:it:1st-ccnn-div-hq"},{"unit_id":"unit:it:201st-engineer-bn","nominal_parent":"unit:it:1st-ccnn-div-hq"},{"unit_id":"unit:it:201st-bersaglieri-mitrg-coy","nominal_parent":"unit:it:1st-ccnn-div-hq"}]},{"id":"setup.axis.deployment.1.supplemental-roster","base_requirement_id":"setup.axis.deployment.1.group.location","base_unit_ids":["unit:it:63rd-cirene-div-hq","unit:it:lxiiil-tank-bn"],"location":"C4120","source_pointer":"/sides/axis/deployments/1","members":[{"unit_id":"unit:it:157th-infantry-regt-hq","nominal_parent":"unit:it:63rd-cirene-div-hq"},{"unit_id":"unit:it:i-157-infantry-bn","nominal_parent":"unit:it:157th-infantry-regt-hq"},{"unit_id":"unit:it:ii-157-infantry-bn","nominal_parent":"unit:it:157th-infantry-regt-hq"},{"unit_id":"unit:it:iii-157-infantry-bn","nominal_parent":"unit:it:157th-infantry-regt-hq"},{"unit_id":"unit:it:158th-infantry-regt-hq","nominal_parent":"unit:it:63rd-cirene-div-hq"},{"unit_id":"unit:it:i-158-infantry-bn","nominal_parent":"unit:it:158th-infantry-regt-hq"},{"unit_id":"unit:it:ii-158-infantry-bn","nominal_parent":"unit:it:158th-infantry-regt-hq"},{"unit_id":"unit:it:iii-158-infantry-bn","nominal_parent":"unit:it:158th-infantry-regt-hq"},{"unit_id":"unit:it:63-machinegun-bn","nominal_parent":"unit:it:63rd-cirene-div-hq"},{"unit_id":"unit:it:63-anti-tank-coy","nominal_parent":"unit:it:63rd-cirene-div-hq"},{"unit_id":"unit:it:45th-artillery-regt","nominal_parent":"unit:it:63rd-cirene-div-hq"},{"unit_id":"unit:it:63-engineer-bn","nominal_parent":"unit:it:63rd-cirene-div-hq"},{"unit_id":"unit:it:63-bersaglieri-mitrg-coy","nominal_parent":"unit:it:63rd-cirene-div-hq"}]},{"id":"setup.axis.deployment.2.supplemental-roster","base_requirement_id":"setup.axis.deployment.2.unit.0.location","base_unit_ids":["unit:it:1st-libyan-infantry-hq"],"location":"C4020","source_pointer":"/sides/axis/deployments/2","members":[{"unit_id":"unit:it:1st-libyan-regt-hq","nominal_parent":"unit:it:1st-libyan-infantry-hq"},{"unit_id":"unit:it:viii-libyan-bn","nominal_parent":"unit:it:1st-libyan-regt-hq"},{"unit_id":"unit:it:ix-libyan-bn","nominal_parent":"unit:it:1st-libyan-regt-hq"},{"unit_id":"unit:it:x-libyan-bn","nominal_parent":"unit:it:1st-libyan-regt-hq"},{"unit_id":"unit:it:2nd-libyan-regt-hq","nominal_parent":"unit:it:1st-libyan-infantry-hq"},{"unit_id":"unit:it:xi-libyan-bn","nominal_parent":"unit:it:2nd-libyan-regt-hq"},{"unit_id":"unit:it:xii-libyan-bn","nominal_parent":"unit:it:2nd-libyan-regt-hq"},{"unit_id":"unit:it:xiii-libyan-bn","nominal_parent":"unit:it:2nd-libyan-regt-hq"},{"unit_id":"unit:it:1st-libyan-artillery-regt","nominal_parent":"unit:it:1st-libyan-infantry-hq"},{"unit_id":"unit:it:1st-libyan-anti-tank-coy","nominal_parent":"unit:it:1st-libyan-infantry-hq"}]},{"id":"setup.axis.deployment.3.supplemental-roster","base_requirement_id":"setup.axis.deployment.3.group.location","base_unit_ids":["unit:it:2nd-libyan-infantry-hq","unit:it:ixl-tank-bn"],"location":"C3920","source_pointer":"/sides/axis/deployments/3","members":[{"unit_id":"unit:it:3rd-libyan-regt-hq","nominal_parent":"unit:it:2nd-libyan-infantry-hq"},{"unit_id":"unit:it:ii-libyan-bn","nominal_parent":"unit:it:3rd-libyan-regt-hq"},{"unit_id":"unit:it:vi-libyan-bn","nominal_parent":"unit:it:3rd-libyan-regt-hq"},{"unit_id":"unit:it:vii-libyan-bn","nominal_parent":"unit:it:3rd-libyan-regt-hq"},{"unit_id":"unit:it:4th-libyan-regt-hq","nominal_parent":"unit:it:2nd-libyan-infantry-hq"},{"unit_id":"unit:it:xiv-libyan-bn","nominal_parent":"unit:it:4th-libyan-regt-hq"},{"unit_id":"unit:it:xv-libyan-bn","nominal_parent":"unit:it:4th-libyan-regt-hq"},{"unit_id":"unit:it:xvi-libyan-bn","nominal_parent":"unit:it:4th-libyan-regt-hq"},{"unit_id":"unit:it:2nd-libyan-artillery-regt","nominal_parent":"unit:it:2nd-libyan-infantry-hq"}]},{"id":"setup.axis.deployment.5.supplemental-roster","base_requirement_id":"setup.axis.deployment.5.group.location","base_unit_ids":["unit:it:62nd-marmarica-div-hq","unit:it:lxiil-tank-bn"],"location":"C3918","source_pointer":"/sides/axis/deployments/5","members":[{"unit_id":"unit:it:115th-infantry-regt-hq","nominal_parent":"unit:it:62nd-marmarica-div-hq"},{"unit_id":"unit:it:i-115-infantry-bn","nominal_parent":"unit:it:115th-infantry-regt-hq"},{"unit_id":"unit:it:ii-115-infantry-bn","nominal_parent":"unit:it:115th-infantry-regt-hq"},{"unit_id":"unit:it:iii-115-infantry-bn","nominal_parent":"unit:it:115th-infantry-regt-hq"},{"unit_id":"unit:it:116th-infantry-regt-hq","nominal_parent":"unit:it:62nd-marmarica-div-hq"},{"unit_id":"unit:it:i-116-infantry-bn","nominal_parent":"unit:it:116th-infantry-regt-hq"},{"unit_id":"unit:it:ii-116-infantry-bn","nominal_parent":"unit:it:116th-infantry-regt-hq"},{"unit_id":"unit:it:iii-116-infantry-bn","nominal_parent":"unit:it:116th-infantry-regt-hq"},{"unit_id":"unit:it:62-machinegun-bn","nominal_parent":"unit:it:62nd-marmarica-div-hq"},{"unit_id":"unit:it:62-anti-tank-coy","nominal_parent":"unit:it:62nd-marmarica-div-hq"},{"unit_id":"unit:it:44th-artillery-regt","nominal_parent":"unit:it:62nd-marmarica-div-hq"},{"unit_id":"unit:it:62-engineer-bn","nominal_parent":"unit:it:62nd-marmarica-div-hq"}]},{"id":"setup.axis.deployment.6.supplemental-roster","base_requirement_id":"setup.axis.deployment.6.group.location","base_unit_ids":["unit:it:maletti-div-hq","unit:it:iim-tank-bn"],"location":"C3617","source_pointer":"/sides/axis/deployments/6","members":[{"unit_id":"unit:it:i-libyan-mtr-regt-hq","nominal_parent":"unit:it:maletti-div-hq"},{"unit_id":"unit:it:i-libyan-mtr-bn","nominal_parent":"unit:it:i-libyan-mtr-regt-hq"},{"unit_id":"unit:it:iii-libyan-mtr-bn","nominal_parent":"unit:it:i-libyan-mtr-regt-hq"},{"unit_id":"unit:it:v-libyan-mtr-bn","nominal_parent":"unit:it:i-libyan-mtr-regt-hq"},{"unit_id":"unit:it:5th-libyan-regt-hq","nominal_parent":"unit:it:maletti-div-hq"},{"unit_id":"unit:it:xvii-libyan-bn","nominal_parent":"unit:it:5th-libyan-regt-hq"},{"unit_id":"unit:it:xix-libyan-bn","nominal_parent":"unit:it:5th-libyan-regt-hq"},{"unit_id":"unit:it:sahariano-camel-regt-hq","nominal_parent":"unit:it:maletti-div-hq"},{"unit_id":"unit:it:1-sahariano-camel-bn","nominal_parent":"unit:it:sahariano-camel-regt-hq"},{"unit_id":"unit:it:2-sahariano-camel-bn","nominal_parent":"unit:it:sahariano-camel-regt-hq"},{"unit_id":"unit:it:3-sahariano-camel-bn","nominal_parent":"unit:it:sahariano-camel-regt-hq"},{"unit_id":"unit:it:1st-maletti-artillery-bn","nominal_parent":"unit:it:maletti-div-hq"},{"unit_id":"unit:it:2nd-maletti-artillery-bn","nominal_parent":"unit:it:maletti-div-hq"}]},{"id":"setup.axis.deployment.7.supplemental-roster","base_requirement_id":"setup.axis.deployment.7.unit.0.location","base_unit_ids":["unit:it:64th-catanzaro-div-hq"],"location":"C4707","source_pointer":"/sides/axis/deployments/7","members":[{"unit_id":"unit:it:141st-infantry-regt-hq","nominal_parent":"unit:it:64th-catanzaro-div-hq"},{"unit_id":"unit:it:i-141-infantry-bn","nominal_parent":"unit:it:141st-infantry-regt-hq"},{"unit_id":"unit:it:ii-141-infantry-bn","nominal_parent":"unit:it:141st-infantry-regt-hq"},{"unit_id":"unit:it:iii-141-infantry-bn","nominal_parent":"unit:it:141st-infantry-regt-hq"},{"unit_id":"unit:it:142nd-infantry-regt-hq","nominal_parent":"unit:it:64th-catanzaro-div-hq"},{"unit_id":"unit:it:i-142-infantry-bn","nominal_parent":"unit:it:142nd-infantry-regt-hq"},{"unit_id":"unit:it:ii-142-infantry-bn","nominal_parent":"unit:it:142nd-infantry-regt-hq"},{"unit_id":"unit:it:iii-142-infantry-bn","nominal_parent":"unit:it:142nd-infantry-regt-hq"},{"unit_id":"unit:it:64th-machinegun-bn","nominal_parent":"unit:it:64th-catanzaro-div-hq"},{"unit_id":"unit:it:64th-anti-tank-coy","nominal_parent":"unit:it:64th-catanzaro-div-hq"},{"unit_id":"unit:it:203rd-artillery-regt","nominal_parent":"unit:it:64th-catanzaro-div-hq"},{"unit_id":"unit:it:64th-engineer-bn","nominal_parent":"unit:it:64th-catanzaro-div-hq"}]},{"id":"setup.axis.deployment.8.supplemental-roster","base_requirement_id":"setup.axis.deployment.8.unit.0.location","base_unit_ids":["unit:it:4th-ccnn-div-hq"],"location":"C4507","source_pointer":"/sides/axis/deployments/8","members":[{"unit_id":"unit:it:240th-legion-hq","nominal_parent":"unit:it:4th-ccnn-div-hq"},{"unit_id":"unit:it:70th-infantry-bn","nominal_parent":"unit:it:240th-legion-hq"},{"unit_id":"unit:it:119th-infantry-bn","nominal_parent":"unit:it:240th-legion-hq"},{"unit_id":"unit:it:176th-infantry-bn","nominal_parent":"unit:it:240th-legion-hq"},{"unit_id":"unit:it:270th-legion-hq","nominal_parent":"unit:it:4th-ccnn-div-hq"},{"unit_id":"unit:it:3rd-infantry-bn","nominal_parent":"unit:it:270th-legion-hq"},{"unit_id":"unit:it:17th-infantry-bn","nominal_parent":"unit:it:270th-legion-hq"},{"unit_id":"unit:it:170th-infantry-bn","nominal_parent":"unit:it:270th-legion-hq"},{"unit_id":"unit:it:204th-machinegun-bn","nominal_parent":"unit:it:4th-ccnn-div-hq"},{"unit_id":"unit:it:204th-artillery-regt","nominal_parent":"unit:it:4th-ccnn-div-hq"},{"unit_id":"unit:it:204th-engineer-bn","nominal_parent":"unit:it:4th-ccnn-div-hq"}]},{"id":"setup.axis.deployment.12.supplemental-roster","base_requirement_id":"setup.axis.deployment.12.unit.0.location","base_unit_ids":["unit:it:libyan-parachute-regt-hq"],"location":"B5504","source_pointer":"/sides/axis/deployments/12","members":[{"unit_id":"unit:it:1st-libyan-parachute-bn","nominal_parent":"unit:it:libyan-parachute-regt-hq"},{"unit_id":"unit:it:1st-carabinieri-ccrr-bn","nominal_parent":"unit:it:libyan-parachute-regt-hq"}]}],"cw":[{"id":"setup.cw.deployment.10.supplemental-roster","base_requirement_id":"setup.cw.deployment.10.unit.0.location","base_unit_ids":["unit:cw:16th-infantry-bde-hq"],"location":"E1829","source_pointer":"/sides/cw/deployments/10","members":[{"unit_id":"unit:cw:2-qns","nominal_parent":"unit:cw:16th-infantry-bde-hq"},{"unit_id":"unit:cw:2-leicst","nominal_parent":"unit:cw:16th-infantry-bde-hq"},{"unit_id":"unit:cw:1-a-s","nominal_parent":"unit:cw:16th-infantry-bde-hq"}]}]}[viewerSide];
    const canonical = v => Array.isArray(v) ? v.map(canonical) : isRecord(v) ? Object.fromEntries(Object.keys(v).sort().map(k=>[k,canonical(v[k])])) : v;
    if (!Array.isArray(groups) || !sessionBinding || sessionBinding.scenario_id !== "scenario:grazianis-offensive" || sessionBinding.mode !== "land-only" ||
        JSON.stringify(canonical(groups)) !== JSON.stringify(canonical(expected))) throw new Error("Invalid or opponent supplemental roster projection.");
    const ids = groups.map(g=>g.id);
    if (requirements.some(r=>r.id.endsWith(".supplemental-roster") && !ids.includes(r.id))) throw new Error("Unexpected supplemental roster requirement.");
    for (const group of groups) {
      const requirement = requirements.find(r=>r.id===group.id);
      const base = requirements.find(r=>r.id===group.base_requirement_id);
      if (!requirement || !base || JSON.stringify(requirement.allowed_values)!==JSON.stringify([group.location]) ||
          JSON.stringify(base.allowed_values)!==JSON.stringify([group.location]) ||
          (requirement.recorded_value!==null && (requirement.recorded_value!==group.location || base.recorded_value!==group.location))) throw new Error("Invalid supplemental roster base or placement record.");
    }
    normalized.supplemental_fixed_rosters = groups;
  }
  if ((schema === "cna-local-hotseat-view/v25" || (schema === "cna-local-hotseat-view/v26" || (schema === "cna-local-hotseat-view/v27" || (schema === "cna-local-hotseat-view/v28" || (schema === "cna-local-hotseat-view/v29" || (schema === "cna-local-hotseat-view/v30" || (schema === "cna-local-hotseat-view/v31" || (schema === "cna-local-hotseat-view/v32" || (schema === "cna-local-hotseat-view/v33" || (schema === "cna-local-hotseat-view/v34" || (schema === "cna-local-hotseat-view/v35" || (schema === "cna-local-hotseat-view/v36" || (schema === "cna-local-hotseat-view/v37" || (schema === "cna-local-hotseat-view/v38" || (schema === "cna-local-hotseat-view/v39" || schema === "cna-local-hotseat-view/v40")))))))))))))))) {
    const rows=own.opening_toe;
    const fields=["unit_id","requirement_id","oa_pointer","id_code","printed_maximum_toe","printed_toe_mark","current_toe_points","basis","unresolved_reason","weapon_system_points","weapon_system_points_status"];
    // Compact exact source tuples; never expand cross-side placement pools.
    const expected={"axis":[["unit:it:1-saharan-libyan-bn","setup.axis.deployment.22.saharan-location","/formations/18/units/1","x",5,"N",5,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:1-sahariano-camel-bn","setup.axis.deployment.6.supplemental-roster","/formations/7/units/9","zz",5,"N",5,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:10th-gaf-s-di-c-arty-regt","setup.axis.deployment.9.group.location","/formations/21/units/8","ll",9,null,null,"unresolved","source-uncertain",[],"not-derived"],["unit:it:114th-infantry-bn","setup.axis.deployment.0.supplemental-roster","/formations/30/units/6","x",5,"N",5,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:115th-infantry-regt-hq","setup.axis.deployment.5.supplemental-roster","/formations/35/units/1","h",1,null,null,"unresolved","headquarters-strength-separate",[],"not-derived"],["unit:it:116th-infantry-bn","setup.axis.deployment.0.supplemental-roster","/formations/30/units/7","x",5,"N",5,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:116th-infantry-regt-hq","setup.axis.deployment.5.supplemental-roster","/formations/35/units/5","h",1,null,null,"unresolved","headquarters-strength-separate",[],"not-derived"],["unit:it:118th-infantry-bn","setup.axis.deployment.0.supplemental-roster","/formations/30/units/8","x",5,"N",5,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:119th-infantry-bn","setup.axis.deployment.8.supplemental-roster","/formations/32/units/3","x",5,"N",5,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:129th-infantry-bn","setup.axis.deployment.0.supplemental-roster","/formations/30/units/2","x",5,"N",5,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:131st-artiglieri-bn","setup.axis.deployment.23.unit.3.free-location","/formations/28/units/5","mm",4,null,2,"oa-explicit-toe-lines",null,[{"weapon_id":"weapon:it:100-17-howitzer","points":2}],"verified"],["unit:it:131st-infantry-bn","setup.axis.deployment.24.group.location","/formations/29/units/6","x",5,"N",5,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:132nd-infantry-bn","setup.axis.deployment.24.group.location","/formations/29/units/7","x",5,"N",5,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:133rd-infantry-bn","setup.axis.deployment.0.supplemental-roster","/formations/30/units/3","x",5,"N",5,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:135th-infantry-bn","setup.axis.deployment.24.group.location","/formations/29/units/8","x",5,"N",5,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:138th-infantry-bn","setup.axis.deployment.24.group.location","/formations/29/units/2","x",5,"N",5,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:140th-infantry-bn","setup.axis.deployment.24.group.location","/formations/29/units/3","x",5,"N",5,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:141st-infantry-regt-hq","setup.axis.deployment.7.supplemental-roster","/formations/13/units/1","h",1,null,null,"unresolved","headquarters-strength-separate",[],"not-derived"],["unit:it:142nd-infantry-regt-hq","setup.axis.deployment.7.supplemental-roster","/formations/13/units/5","h",1,null,null,"unresolved","headquarters-strength-separate",[],"not-derived"],["unit:it:145th-infantry-bn","setup.axis.deployment.24.group.location","/formations/29/units/4","x",5,"N",5,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:146th-infantry-bn","setup.axis.deployment.0.supplemental-roster","/formations/30/units/4","x",5,"N",5,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:147th-artiglieri-bn","setup.axis.deployment.23.unit.2.free-location","/formations/28/units/6","mm",4,null,2,"oa-explicit-toe-lines",null,[{"weapon_id":"weapon:it:75-27-gun","points":2}],"verified"],["unit:it:156th-infantry-bn","setup.axis.deployment.24.group.location","/formations/31/units/2","x",5,"N",5,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:157th-infantry-regt-hq","setup.axis.deployment.1.supplemental-roster","/formations/36/units/1","h",1,null,null,"unresolved","headquarters-strength-separate",[],"not-derived"],["unit:it:158th-infantry-bn","setup.axis.deployment.24.group.location","/formations/31/units/3","x",5,"N",5,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:158th-infantry-regt-hq","setup.axis.deployment.1.supplemental-roster","/formations/36/units/5","h",1,null,null,"unresolved","headquarters-strength-separate",[],"not-derived"],["unit:it:16th-gaf-s-di-c-arty-regt","setup.axis.deployment.23.unit.7.free-location","/formations/28/units/1","mm",4,null,2,"oa-explicit-toe-lines",null,[{"weapon_id":"weapon:it:75-18-gun-howitzer","points":2}],"verified"],["unit:it:170th-infantry-bn","setup.axis.deployment.8.supplemental-roster","/formations/32/units/8","x",5,"N",5,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:176th-infantry-bn","setup.axis.deployment.8.supplemental-roster","/formations/32/units/4","x",5,"N",5,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:17th-infantry-bn","setup.axis.deployment.8.supplemental-roster","/formations/32/units/7","x",5,"N",5,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:1st-bn-1-arty-rgppmnto","setup.axis.deployment.21.unit.0.free-location","/formations/28/units/13","mm",4,null,3,"oa-explicit-toe-lines",null,[{"weapon_id":"weapon:it:75-27-gun","points":3}],"verified"],["unit:it:1st-carabinieri-ccrr-bn","setup.axis.deployment.12.supplemental-roster","/formations/27/units/9","x",5,"N",5,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:1st-ccnn-div-hq","setup.axis.deployment.0.group.location","/formations/30/units/0","g",1,"N",null,"unresolved","headquarters-strength-separate",[],"not-derived"],["unit:it:1st-libyan-anti-tank-coy","setup.axis.deployment.2.supplemental-roster","/formations/2/units/10","rr",2,null,2,"oa-explicit-toe-lines",null,[{"weapon_id":"weapon:it:47-32-mod-37","points":2}],"verified"],["unit:it:1st-libyan-artillery-regt","setup.axis.deployment.2.supplemental-roster","/formations/2/units/9","jj",12,null,6,"oa-explicit-toe-lines",null,[{"weapon_id":"weapon:it:75-27-gun","points":6}],"verified"],["unit:it:1st-libyan-infantry-hq","setup.axis.deployment.2.unit.0.location","/formations/2/units/0","b","(1)","N",null,"unresolved","headquarters-strength-separate",[],"not-derived"],["unit:it:1st-libyan-parachute-bn","setup.axis.deployment.12.supplemental-roster","/formations/27/units/8","x",5,"N",5,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:1st-libyan-regt-hq","setup.axis.deployment.2.supplemental-roster","/formations/2/units/1","h",1,null,null,"unresolved","headquarters-strength-separate",[],"not-derived"],["unit:it:1st-maletti-artillery-bn","setup.axis.deployment.6.supplemental-roster","/formations/7/units/12","mm",4,null,3,"oa-explicit-toe-lines",null,[{"weapon_id":"weapon:it:75-27-gun","points":3}],"verified"],["unit:it:1st-marine-bn","setup.axis.deployment.10.group.location","/formations/20/units/9","x",5,"N",5,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:1st-tobruk-cd-arty-group","setup.axis.deployment.10.group.location","/formations/20/units/16","pp","8AA",null,null,"unresolved","nonnumeric-or-nonpositive-maximum",[],"not-derived"],["unit:it:2-saharan-libyan-bn","setup.axis.deployment.22.saharan-location","/formations/18/units/2","x",5,"N",5,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:2-sahariano-camel-bn","setup.axis.deployment.6.supplemental-roster","/formations/7/units/10","zz",5,"N",5,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:201st-artillery-regt","setup.axis.deployment.0.supplemental-roster","/formations/30/units/10","kk","9+3",null,null,"unresolved","nonnumeric-or-nonpositive-maximum",[],"not-derived"],["unit:it:201st-bersaglieri-mitrg-coy","setup.axis.deployment.0.supplemental-roster","/formations/30/units/12","aaa",1,"N",1,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:201st-engineer-bn","setup.axis.deployment.0.supplemental-roster","/formations/30/units/11","bbb","(1)","N",null,"unresolved","nonnumeric-or-nonpositive-maximum",[],"not-derived"],["unit:it:201st-machinegun-bn","setup.axis.deployment.0.supplemental-roster","/formations/30/units/9","bb",2,"N",2,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:202nd-artillery-regt","setup.axis.deployment.24.group.location","/formations/29/units/10","kk","9+3",null,null,"unresolved","nonnumeric-or-nonpositive-maximum",[],"not-derived"],["unit:it:202nd-bersaglieri-mitrg-coy","setup.axis.deployment.24.group.location","/formations/29/units/12","aaa",1,"N",1,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:202nd-engineer-bn","setup.axis.deployment.24.group.location","/formations/29/units/11","bbb","(1)","N",null,"unresolved","nonnumeric-or-nonpositive-maximum",[],"not-derived"],["unit:it:202nd-machinegun-bn","setup.axis.deployment.24.group.location","/formations/29/units/9","bb",2,"N",2,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:203rd-artillery-regt","setup.axis.deployment.7.supplemental-roster","/formations/13/units/11","kk","9+3",null,null,"unresolved","nonnumeric-or-nonpositive-maximum",[],"not-derived"],["unit:it:203rd-engineer-bn","setup.axis.deployment.24.group.location","/formations/31/units/6","bbb","(1)","N",null,"unresolved","nonnumeric-or-nonpositive-maximum",[],"not-derived"],["unit:it:203rd-machinegun-bn","setup.axis.deployment.24.group.location","/formations/31/units/4","bb",2,"N",2,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:204th-artillery-regt","setup.axis.deployment.8.supplemental-roster","/formations/32/units/10","kk","9+3",null,null,"unresolved","nonnumeric-or-nonpositive-maximum",[],"not-derived"],["unit:it:204th-engineer-bn","setup.axis.deployment.8.supplemental-roster","/formations/32/units/11","bbb","(1)","N",null,"unresolved","nonnumeric-or-nonpositive-maximum",[],"not-derived"],["unit:it:204th-machinegun-bn","setup.axis.deployment.8.supplemental-roster","/formations/32/units/9","bb",2,"N",2,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:214th-artillery-regt","setup.axis.deployment.24.group.location","/formations/31/units/5","kk","9+3",null,null,"unresolved","nonnumeric-or-nonpositive-maximum",[],"not-derived"],["unit:it:219th-legion-hq","setup.axis.deployment.0.supplemental-roster","/formations/30/units/1","g",1,null,null,"unresolved","headquarters-strength-separate",[],"not-derived"],["unit:it:22nd-gaf-s-di-c-arty-regt","setup.axis.deployment.23.unit.8.free-location","/formations/28/units/2","mm",4,null,3,"oa-explicit-toe-lines",null,[{"weapon_id":"weapon:it:75-27-gun","points":3}],"verified"],["unit:it:231st-legion-hq","setup.axis.deployment.24.group.location","/formations/29/units/5","g",1,null,null,"unresolved","headquarters-strength-separate",[],"not-derived"],["unit:it:233rd-legion-hq","setup.axis.deployment.0.supplemental-roster","/formations/30/units/5","g",1,null,null,"unresolved","headquarters-strength-separate",[],"not-derived"],["unit:it:238th-legion-hq","setup.axis.deployment.24.group.location","/formations/29/units/1","g",1,null,null,"unresolved","headquarters-strength-separate",[],"not-derived"],["unit:it:240th-legion-hq","setup.axis.deployment.8.supplemental-roster","/formations/32/units/1","h",1,null,null,"unresolved","headquarters-strength-separate",[],"not-derived"],["unit:it:250th-legion-hq","setup.axis.deployment.24.group.location","/formations/31/units/0","g",1,"N",null,"unresolved","headquarters-strength-separate",[],"not-derived"],["unit:it:270th-legion-hq","setup.axis.deployment.8.supplemental-roster","/formations/32/units/5","h",1,null,null,"unresolved","headquarters-strength-separate",[],"not-derived"],["unit:it:2nd-bn-1-arty-rgppmnto","setup.axis.deployment.21.unit.1.free-location","/formations/28/units/14","mm",4,null,3,"oa-explicit-toe-lines",null,[{"weapon_id":"weapon:it:75-18-gun-howitzer","points":3}],"verified"],["unit:it:2nd-bn-24th-artiglieri","setup.axis.deployment.23.unit.4.free-location","/formations/28/units/10","mm",4,null,3,"oa-explicit-toe-lines",null,[{"weapon_id":"weapon:it:75-27-gun","points":3}],"verified"],["unit:it:2nd-ccnn-div-hq","setup.axis.deployment.24.group.location","/formations/29/units/0","g",1,"N",null,"unresolved","headquarters-strength-separate",[],"not-derived"],["unit:it:2nd-libyan-artillery-regt","setup.axis.deployment.3.supplemental-roster","/formations/3/units/9","jj",12,null,12,"oa-explicit-toe-lines",null,[{"weapon_id":"weapon:it:75-27-gun","points":9},{"weapon_id":"weapon:it:100-17-howitzer","points":3}],"verified"],["unit:it:2nd-libyan-infantry-hq","setup.axis.deployment.3.group.location","/formations/3/units/0","b","(1)","N",null,"unresolved","headquarters-strength-separate",[],"not-derived"],["unit:it:2nd-libyan-regt-hq","setup.axis.deployment.2.supplemental-roster","/formations/2/units/5","h",1,null,null,"unresolved","headquarters-strength-separate",[],"not-derived"],["unit:it:2nd-maletti-artillery-bn","setup.axis.deployment.6.supplemental-roster","/formations/7/units/13","mm",4,null,2,"oa-explicit-toe-lines",null,[{"weapon_id":"weapon:it:75-18-gun-howitzer","points":2}],"verified"],["unit:it:2nd-marine-bn","setup.axis.deployment.10.group.location","/formations/20/units/10","x",5,"N",5,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:2nd-tobruk-cd-arty-group","setup.axis.deployment.10.group.location","/formations/20/units/17","pp","8AA",null,null,"unresolved","nonnumeric-or-nonpositive-maximum",[],"not-derived"],["unit:it:3-sahariano-camel-bn","setup.axis.deployment.6.supplemental-roster","/formations/7/units/11","zz",5,"N",5,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:30-gaf-antitank-bn","setup.axis.deployment.9.group.location","/formations/21/units/5","qq",6,null,6,"oa-explicit-toe-lines",null,[{"weapon_id":"weapon:it:47-32-mod-37","points":6}],"verified"],["unit:it:30th-gaf-s-di-c-hq","setup.axis.deployment.9.group.location","/formations/21/units/0","f","(1)","N",null,"unresolved","headquarters-strength-separate",[],"not-derived"],["unit:it:31st-gaf-s-di-c-hq","setup.axis.deployment.10.group.location","/formations/20/units/0","f","(1)","N",null,"unresolved","headquarters-strength-separate",[],"not-derived"],["unit:it:32nd-gaf-s-di-c-hq","setup.axis.deployment.10.group.location","/formations/20/units/4","f","(1)","N",null,"unresolved","headquarters-strength-separate",[],"not-derived"],["unit:it:350th-gaf-s-di-c-arty-regt","setup.axis.deployment.23.unit.10.free-location","/formations/28/units/4","mm",4,null,2,"oa-explicit-toe-lines",null,[{"weapon_id":"weapon:it:105-28-gun","points":2}],"verified"],["unit:it:3rd-bn-1-arty-rgppmnto","setup.axis.deployment.21.unit.2.free-location","/formations/28/units/15","mm",4,null,3,"oa-explicit-toe-lines",null,[{"weapon_id":"weapon:it:105-28-gun","points":3}],"verified"],["unit:it:3rd-infantry-bn","setup.axis.deployment.8.supplemental-roster","/formations/32/units/6","x",5,"N",5,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:3rd-libyan-regt-hq","setup.axis.deployment.3.supplemental-roster","/formations/3/units/1","h",1,null,null,"unresolved","headquarters-strength-separate",[],"not-derived"],["unit:it:3rd-marine-bn","setup.axis.deployment.10.group.location","/formations/20/units/11","x",5,"N",5,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:3rd-tobruk-cd-arty-group","setup.axis.deployment.10.group.location","/formations/20/units/18","pp","8AA",null,null,"unresolved","nonnumeric-or-nonpositive-maximum",[],"not-derived"],["unit:it:42nd-gaf-s-di-c-arty-regt","setup.axis.deployment.23.unit.9.free-location","/formations/28/units/3","mm",4,null,4,"oa-explicit-toe-lines",null,[{"weapon_id":"weapon:it:100-17-howitzer","points":4}],"verified"],["unit:it:44th-artillery-regt","setup.axis.deployment.5.supplemental-roster","/formations/35/units/11","kk","9+3",null,null,"unresolved","nonnumeric-or-nonpositive-maximum",[],"not-derived"],["unit:it:45th-artillery-regt","setup.axis.deployment.1.supplemental-roster","/formations/36/units/11","kk","9+3",null,null,"unresolved","nonnumeric-or-nonpositive-maximum",[],"not-derived"],["unit:it:4th-bn-1-arty-rgppmnto","setup.axis.deployment.21.unit.3.free-location","/formations/28/units/16","mm",4,null,3,"oa-explicit-toe-lines",null,[{"weapon_id":"weapon:it:100-17-howitzer","points":3}],"verified"],["unit:it:4th-ccnn-div-hq","setup.axis.deployment.8.unit.0.location","/formations/32/units/0","b","(1)","N",null,"unresolved","headquarters-strength-separate",[],"not-derived"],["unit:it:4th-fanterie-mtr-regt","setup.axis.deployment.25.unit.0.location","/formations/27/units/10","m",10,"N",10,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:4th-libyan-regt-hq","setup.axis.deployment.3.supplemental-roster","/formations/3/units/5","h",1,null,null,"unresolved","headquarters-strength-separate",[],"not-derived"],["unit:it:4th-tobruk-cd-arty-group","setup.axis.deployment.10.group.location","/formations/20/units/19","pp","8AA",null,null,"unresolved","nonnumeric-or-nonpositive-maximum",[],"not-derived"],["unit:it:54th-territorial-inf-regt","setup.axis.deployment.13.group.location","/formations/22/units/0","m",10,"N",10,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:5th-artiglieri-regt","setup.axis.deployment.10.group.location","/formations/20/units/13","mm",4,null,2,"oa-explicit-toe-lines",null,[{"weapon_id":"weapon:it:100-17-howitzer","points":2}],"verified"],["unit:it:5th-bn-1st-artiglieri","setup.axis.deployment.23.unit.5.free-location","/formations/28/units/9","mm",4,null,4,"oa-explicit-toe-lines",null,[{"weapon_id":"weapon:it:75-27-gun","points":4}],"verified"],["unit:it:5th-libyan-regt-hq","setup.axis.deployment.6.supplemental-roster","/formations/7/units/5","f","(1)","N",null,"unresolved","headquarters-strength-separate",[],"not-derived"],["unit:it:5th-tobruk-cd-arty-group","setup.axis.deployment.10.group.location","/formations/20/units/20","pp","8AA",null,null,"unresolved","nonnumeric-or-nonpositive-maximum",[],"not-derived"],["unit:it:62-anti-tank-coy","setup.axis.deployment.5.supplemental-roster","/formations/35/units/10","rr",2,null,2,"oa-explicit-toe-lines",null,[{"weapon_id":"weapon:it:47-32-mod-37","points":2}],"verified"],["unit:it:62-engineer-bn","setup.axis.deployment.5.supplemental-roster","/formations/35/units/12","bbb","(1)","N",null,"unresolved","nonnumeric-or-nonpositive-maximum",[],"not-derived"],["unit:it:62-machinegun-bn","setup.axis.deployment.5.supplemental-roster","/formations/35/units/9","bb",2,"N",2,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:62nd-marmarica-div-hq","setup.axis.deployment.5.group.location","/formations/35/units/0","b","(1)","N",null,"unresolved","headquarters-strength-separate",[],"not-derived"],["unit:it:63-anti-tank-coy","setup.axis.deployment.1.supplemental-roster","/formations/36/units/10","rr",2,null,2,"oa-explicit-toe-lines",null,[{"weapon_id":"weapon:it:47-32-mod-37","points":2}],"verified"],["unit:it:63-bersaglieri-mitrg-coy","setup.axis.deployment.1.supplemental-roster","/formations/36/units/13","aaa",1,"N",1,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:63-engineer-bn","setup.axis.deployment.1.supplemental-roster","/formations/36/units/12","bbb","(1)","N",null,"unresolved","nonnumeric-or-nonpositive-maximum",[],"not-derived"],["unit:it:63-machinegun-bn","setup.axis.deployment.1.supplemental-roster","/formations/36/units/9","bb",2,"N",2,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:63rd-cirene-div-hq","setup.axis.deployment.1.group.location","/formations/36/units/0","b","(1)","N",null,"unresolved","headquarters-strength-separate",[],"not-derived"],["unit:it:64th-anti-tank-coy","setup.axis.deployment.7.supplemental-roster","/formations/13/units/10","rr",2,null,2,"oa-explicit-toe-lines",null,[{"weapon_id":"weapon:it:47-32-mod-37","points":2}],"verified"],["unit:it:64th-catanzaro-div-hq","setup.axis.deployment.7.unit.0.location","/formations/13/units/0","b","(1)","N",null,"unresolved","headquarters-strength-separate",[],"not-derived"],["unit:it:64th-engineer-bn","setup.axis.deployment.7.supplemental-roster","/formations/13/units/12","bbb","(1)","N",null,"unresolved","nonnumeric-or-nonpositive-maximum",[],"not-derived"],["unit:it:64th-machinegun-bn","setup.axis.deployment.7.supplemental-roster","/formations/13/units/9","bb",2,"N",2,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:6th-artiglieri-regt","setup.axis.deployment.10.group.location","/formations/20/units/14","mm",4,null,2,"oa-explicit-toe-lines",null,[{"weapon_id":"weapon:it:149mm-vichy-french","points":2}],"verified"],["unit:it:6th-gaf-s-di-c-arty-regt","setup.axis.deployment.23.unit.6.free-location","/formations/28/units/0","mm",4,null,3,"oa-explicit-toe-lines",null,[{"weapon_id":"weapon:it:75-27-gun","points":3}],"verified"],["unit:it:70th-infantry-bn","setup.axis.deployment.8.supplemental-roster","/formations/32/units/2","x",5,"N",5,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:7th-artiglieri-regt","setup.axis.deployment.10.group.location","/formations/20/units/15","mm",4,null,2,"oa-explicit-toe-lines",null,[{"weapon_id":"weapon:it:149-13-howitzer","points":2}],"verified"],["unit:it:81st-infantry-bn","setup.axis.deployment.24.group.location","/formations/31/units/1","x",5,"N",5,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:8th-gaf-s-di-c-arty-regt","setup.axis.deployment.9.group.location","/formations/21/units/6","ll",9,null,null,"unresolved","source-uncertain",[],"not-derived"],["unit:it:9th-gaf-s-di-c-arty-regt","setup.axis.deployment.9.group.location","/formations/21/units/7","ll",9,null,null,"unresolved","source-uncertain",[],"not-derived"],["unit:it:aresca-1st-regt-hq","setup.axis.deployment.4.group.location","/formations/4/units/1","d","(1)",null,null,"unresolved","headquarters-strength-separate",[],"not-derived"],["unit:it:benina-aa-battery","setup.axis.deployment.19.unit.0.location","/formations/24/units/3","uu",3,null,2,"oa-explicit-toe-lines",null,[{"weapon_id":"weapon:it:light-20mm-m-35-breda","points":2}],"verified"],["unit:it:egug-garrison-bn","setup.axis.deployment.18.unit.0.location","/formations/24/units/2","ee",1,"N",1,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:fort-maddalenna-garrison-bn","setup.axis.deployment.17.unit.0.location","/formations/24/units/1","q",3,"U@2",2,"oa-understrength-mark",null,[],"not-derived"],["unit:it:giariabub-oasis-anti-air-bty","setup.axis.deployment.15.group.location","/formations/23/units/5","uu",3,null,3,"oa-explicit-toe-lines",null,[{"weapon_id":"weapon:it:light-20mm-m-35-breda","points":3}],"verified"],["unit:it:giariabub-oasis-anti-tank-coy","setup.axis.deployment.15.group.location","/formations/23/units/3","rr",2,null,2,"oa-explicit-toe-lines",null,[{"weapon_id":"weapon:it:47-32-mod-37","points":2}],"verified"],["unit:it:giariabub-oasis-artillery-bty","setup.axis.deployment.15.group.location","/formations/23/units/4","mm",4,null,1,"oa-explicit-toe-lines",null,[{"weapon_id":"weapon:it:65-17-gun","points":1}],"verified"],["unit:it:giariabub-oasis-infantry-bn","setup.axis.deployment.15.group.location","/formations/23/units/1","gg",1,"N",1,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:giariabub-oasis-mg-bn","setup.axis.deployment.15.group.location","/formations/23/units/2","y",6,"U@4",4,"oa-understrength-mark",null,[],"not-derived"],["unit:it:giariabub-oasis-mtr-mg-bn","setup.axis.deployment.15.group.location","/formations/23/units/0","hh",1,"N",1,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:i-115-infantry-bn","setup.axis.deployment.5.supplemental-roster","/formations/35/units/2","u",7,"N",7,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:i-116-infantry-bn","setup.axis.deployment.5.supplemental-roster","/formations/35/units/6","u",7,"N",7,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:i-141-infantry-bn","setup.axis.deployment.7.supplemental-roster","/formations/13/units/2","u",7,"N",7,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:i-142-infantry-bn","setup.axis.deployment.7.supplemental-roster","/formations/13/units/6","u",7,"N",7,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:i-157-infantry-bn","setup.axis.deployment.1.supplemental-roster","/formations/36/units/2","u",7,"N",7,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:i-158-infantry-bn","setup.axis.deployment.1.supplemental-roster","/formations/36/units/6","u",7,"N",7,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:i-30-gaf-s-di-c-bn","setup.axis.deployment.9.group.location","/formations/21/units/1","u",7,"N",7,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:i-31-gaf-s-di-c-bn","setup.axis.deployment.10.group.location","/formations/20/units/1","x",5,"N",5,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:i-32-gaf-s-di-c-bn","setup.axis.deployment.10.group.location","/formations/20/units/5","v",6,"N",6,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:i-libyan-mtr-bn","setup.axis.deployment.6.supplemental-roster","/formations/7/units/2","w",5,"N",5,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:i-libyan-mtr-regt-hq","setup.axis.deployment.6.supplemental-roster","/formations/7/units/1","f","(1)","N",null,"unresolved","headquarters-strength-separate",[],"not-derived"],["unit:it:ii-115-infantry-bn","setup.axis.deployment.5.supplemental-roster","/formations/35/units/3","u",7,"N",7,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:ii-116-infantry-bn","setup.axis.deployment.5.supplemental-roster","/formations/35/units/7","u",7,"N",7,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:ii-141-infantry-bn","setup.axis.deployment.7.supplemental-roster","/formations/13/units/3","u",7,"N",7,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:ii-142-infantry-bn","setup.axis.deployment.7.supplemental-roster","/formations/13/units/7","u",7,"N",7,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:ii-157-infantry-bn","setup.axis.deployment.1.supplemental-roster","/formations/36/units/3","u",7,"N",7,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:ii-158-infantry-bn","setup.axis.deployment.1.supplemental-roster","/formations/36/units/7","u",7,"N",7,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:ii-30-gaf-s-di-c-bn","setup.axis.deployment.9.group.location","/formations/21/units/2","u",7,"N",7,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:ii-31-gaf-s-di-c-bn","setup.axis.deployment.10.group.location","/formations/20/units/2","x",5,"N",5,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:ii-32-gaf-s-di-c-bn","setup.axis.deployment.10.group.location","/formations/20/units/6","v",6,"N",6,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:ii-libyan-bn","setup.axis.deployment.3.supplemental-roster","/formations/3/units/2","x",5,"N",5,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:ii-libyan-coastal-defense-bn","setup.axis.deployment.11.group.location","/formations/19/units/0","x",5,"N",5,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:iii-115-infantry-bn","setup.axis.deployment.5.supplemental-roster","/formations/35/units/4","u",7,"N",7,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:iii-116-infantry-bn","setup.axis.deployment.5.supplemental-roster","/formations/35/units/8","u",7,"N",7,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:iii-141-infantry-bn","setup.axis.deployment.7.supplemental-roster","/formations/13/units/4","u",7,"N",7,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:iii-142-infantry-bn","setup.axis.deployment.7.supplemental-roster","/formations/13/units/8","u",7,"N",7,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:iii-157-infantry-bn","setup.axis.deployment.1.supplemental-roster","/formations/36/units/4","u",7,"N",7,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:iii-158-infantry-bn","setup.axis.deployment.1.supplemental-roster","/formations/36/units/8","u",7,"N",7,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:iii-30-gaf-s-di-c-bn","setup.axis.deployment.9.group.location","/formations/21/units/3","u",7,"N",7,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:iii-31-gaf-s-di-c-bn","setup.axis.deployment.10.group.location","/formations/20/units/3","x",5,"N",5,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:iii-32-gaf-s-di-c-bn","setup.axis.deployment.10.group.location","/formations/20/units/7","v",6,"N",6,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:iii-libyan-mtr-bn","setup.axis.deployment.6.supplemental-roster","/formations/7/units/3","w",5,"N",5,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:iim-tank-bn","setup.axis.deployment.6.group.location","/formations/4/units/11","l",7,null,7,"oa-explicit-toe-lines",null,[{"weapon_id":"weapon:it:m-11-39","points":7}],"verified"],["unit:it:im-tank-bn","setup.axis.deployment.0.group.location","/formations/4/units/5","l",7,null,7,"oa-explicit-toe-lines",null,[{"weapon_id":"weapon:it:m-11-39","points":7}],"verified"],["unit:it:iv-coastal-def-arty-group","setup.axis.deployment.13.group.location","/formations/22/units/1","pp","8AA",null,null,"unresolved","nonnumeric-or-nonpositive-maximum",[],"not-derived"],["unit:it:ix-libyan-bn","setup.axis.deployment.2.supplemental-roster","/formations/2/units/3","x",5,"N",5,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:ixl-tank-bn","setup.axis.deployment.3.group.location","/formations/4/units/7","k",9,null,9,"oa-explicit-toe-lines",null,[{"weapon_id":"weapon:it:cv-33-l3-35","points":9}],"verified"],["unit:it:libyan-parachute-regt-hq","setup.axis.deployment.12.unit.0.location","/formations/27/units/7","f","(1)","N",null,"unresolved","headquarters-strength-separate",[],"not-derived"],["unit:it:libyan-tank-command-hq","setup.axis.deployment.10.group.location","/formations/4/units/0","d","(1)",null,null,"unresolved","headquarters-strength-separate",[],"not-derived"],["unit:it:lxiiil-tank-bn","setup.axis.deployment.1.group.location","/formations/4/units/4","k",9,null,9,"oa-explicit-toe-lines",null,[{"weapon_id":"weapon:it:cv-33-l3-35","points":9}],"verified"],["unit:it:lxiil-tank-bn","setup.axis.deployment.5.group.location","/formations/4/units/3","k",9,null,9,"oa-explicit-toe-lines",null,[{"weapon_id":"weapon:it:cv-33-l3-35","points":9}],"verified"],["unit:it:lxil-tank-bn","setup.axis.deployment.9.group.location","/formations/4/units/10","k",9,null,9,"oa-explicit-toe-lines",null,[{"weapon_id":"weapon:it:cv-33-l3-35","points":9}],"verified"],["unit:it:lxl-tank-bn","setup.axis.deployment.9.group.location","/formations/4/units/9","k",9,null,9,"oa-explicit-toe-lines",null,[{"weapon_id":"weapon:it:cv-33-l3-35","points":9}],"verified"],["unit:it:maletti-div-hq","setup.axis.deployment.6.group.location","/formations/7/units/0","b","(1)","N",null,"unresolved","headquarters-strength-separate",[],"not-derived"],["unit:it:marine-regimental-hq","setup.axis.deployment.10.group.location","/formations/20/units/8","f","(1)","N",null,"unresolved","headquarters-strength-separate",[],"not-derived"],["unit:it:mechili-garrison-bn","setup.axis.deployment.14.unit.0.location","/formations/24/units/4","r",3,"U@2",2,"oa-understrength-mark",null,[],"not-derived"],["unit:it:meharisiti-camel-cavalry","setup.axis.deployment.22.saharan-location","/formations/18/units/6","yy",5,"U@2",2,"oa-understrength-mark",null,[],"not-derived"],["unit:it:sahara-machinegun-bn","setup.axis.deployment.22.saharan-location","/formations/18/units/3","z",5,"N",5,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:sahara-mtr-machinegun-coy","setup.axis.deployment.22.saharan-location","/formations/18/units/4","hh",1,"N",1,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:saharan-artillery-battery","setup.axis.deployment.22.saharan-location","/formations/18/units/5","mm",4,null,null,"unresolved","weapon-total-exceeds-maximum",[],"not-derived"],["unit:it:saharan-detachment-hq","setup.axis.deployment.22.saharan-location","/formations/18/units/0","b","(1)","N",null,"unresolved","headquarters-strength-separate",[],"not-derived"],["unit:it:sahariano-camel-regt-hq","setup.axis.deployment.6.supplemental-roster","/formations/7/units/8","f","(1)","N",null,"unresolved","headquarters-strength-separate",[],"not-derived"],["unit:it:sceferzen-oasis-garrison-bn","setup.axis.deployment.16.unit.0.location","/formations/24/units/0","dd",1,"N",1,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:soluch-garrison-arty-regt","setup.axis.deployment.20.group.location","/formations/24/units/6","jj",12,null,12,"oa-explicit-toe-lines",null,[{"weapon_id":"weapon:it:100-17-howitzer","points":12}],"verified"],["unit:it:soluch-garrison-at-coy","setup.axis.deployment.20.group.location","/formations/24/units/5","rr",2,null,2,"oa-explicit-toe-lines",null,[{"weapon_id":"weapon:it:47-32-mod-37","points":2}],"verified"],["unit:it:tobruk-light-aa-bn","setup.axis.deployment.10.group.location","/formations/20/units/21","ss",8,null,8,"oa-explicit-toe-lines",null,[{"weapon_id":"weapon:it:i-light","points":8}],"verified"],["unit:it:trivioli-2nd-regt-hq","setup.axis.deployment.9.group.location","/formations/4/units/6","d","(1)",null,null,"unresolved","headquarters-strength-separate",[],"not-derived"],["unit:it:v-coastal-defense-arty-group","setup.axis.deployment.9.group.location","/formations/21/units/9","pp","8AA",null,null,"unresolved","nonnumeric-or-nonpositive-maximum",[],"not-derived"],["unit:it:v-libyan-mtr-bn","setup.axis.deployment.6.supplemental-roster","/formations/7/units/4","w",5,"N",5,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:vec-machinegun-bn","setup.axis.deployment.9.group.location","/formations/21/units/4","aa",3,"N",3,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:vi-coastal-def-arty-group","setup.axis.deployment.13.group.location","/formations/22/units/2","pp","8AA",null,null,"unresolved","nonnumeric-or-nonpositive-maximum",[],"not-derived"],["unit:it:vi-libyan-bn","setup.axis.deployment.3.supplemental-roster","/formations/3/units/3","x",5,"N",5,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:vii-coastal-defense-arty-aa-group","setup.axis.deployment.11.group.location","/formations/19/units/1","tt",6,null,6,"oa-explicit-toe-lines",null,[{"weapon_id":"weapon:it:i-light","points":6}],"verified"],["unit:it:vii-libyan-bn","setup.axis.deployment.3.supplemental-roster","/formations/3/units/4","x",5,"N",5,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:viii-ii-engineer-bn","setup.axis.deployment.11.group.location","/formations/19/units/3","bb",2,"N",2,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:viii-libyan-bn","setup.axis.deployment.2.supplemental-roster","/formations/2/units/2","x",5,"N",5,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:x-corps-artillery-regt","setup.axis.deployment.20.group.location","/formations/28/units/21","kk","9+3",null,null,"unresolved","nonnumeric-or-nonpositive-maximum",[],"not-derived"],["unit:it:x-libyan-bn","setup.axis.deployment.2.supplemental-roster","/formations/2/units/4","x",5,"N",5,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:xi-libyan-bn","setup.axis.deployment.2.supplemental-roster","/formations/2/units/6","x",5,"N",5,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:xii-libyan-bn","setup.axis.deployment.2.supplemental-roster","/formations/2/units/7","x",5,"N",5,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:xiii-libyan-bn","setup.axis.deployment.2.supplemental-roster","/formations/2/units/8","x",5,"N",5,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:xiv-libyan-bn","setup.axis.deployment.3.supplemental-roster","/formations/3/units/6","x",5,"N",5,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:xix-libyan-bn","setup.axis.deployment.6.supplemental-roster","/formations/7/units/7","x",5,"N",5,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:xv-coastal-def-aa-group","setup.axis.deployment.13.group.location","/formations/22/units/3","tt",6,null,6,"oa-explicit-toe-lines",null,[{"weapon_id":"weapon:it:light-20mm-m-35-breda","points":6}],"verified"],["unit:it:xv-libyan-bn","setup.axis.deployment.3.supplemental-roster","/formations/3/units/7","x",5,"N",5,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:xvi-libyan-bn","setup.axis.deployment.3.supplemental-roster","/formations/3/units/8","x",5,"N",5,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:xvii-anti-air-group","setup.axis.deployment.9.group.location","/formations/21/units/10","ss",8,null,8,"oa-explicit-toe-lines",null,[{"weapon_id":"weapon:it:light-20mm-m-35-breda","points":8}],"verified"],["unit:it:xvii-libyan-bn","setup.axis.deployment.6.supplemental-roster","/formations/7/units/6","x",5,"N",5,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:xviii-libyan-bn","setup.axis.deployment.23.unit.0.free-location","/formations/26/units/0","x",5,"N",5,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:xx-corps-artillery-regt","setup.axis.deployment.11.group.location","/formations/19/units/2","ll",9,null,6,"oa-explicit-toe-lines",null,[{"weapon_id":"weapon:it:100-17-howitzer","points":6}],"verified"],["unit:it:xxi-corps-artillery-regt","setup.axis.deployment.21.unit.4.free-location","/formations/28/units/22","kk","9+3",null,null,"unresolved","nonnumeric-or-nonpositive-maximum",[],"not-derived"],["unit:it:xxii-corps-artillery-regt","setup.axis.deployment.24.group.location","/formations/28/units/23","kk","9+3",null,null,"unresolved","nonnumeric-or-nonpositive-maximum",[],"not-derived"],["unit:it:xxiii-corps-artillery-regt","setup.axis.deployment.24.group.location","/formations/28/units/24","kk","9+3",null,null,"unresolved","nonnumeric-or-nonpositive-maximum",[],"not-derived"],["unit:it:xxil-tank-bn","setup.axis.deployment.4.group.location","/formations/4/units/2","k",9,null,9,"oa-explicit-toe-lines",null,[{"weapon_id":"weapon:it:cv-33-l3-35","points":9}],"verified"],["unit:it:xxl-tank-bn","setup.axis.deployment.9.group.location","/formations/4/units/8","k",9,null,9,"oa-explicit-toe-lines",null,[{"weapon_id":"weapon:it:cv-33-l3-35","points":9}],"verified"],["unit:it:xxvi-corps-artillery-regt","setup.axis.deployment.21.unit.5.free-location","/formations/28/units/26","kk","9+3",null,null,"unresolved","nonnumeric-or-nonpositive-maximum",[],"not-derived"],["unit:it:xxxi-libyan-coast-def-bn","setup.axis.deployment.10.group.location","/formations/20/units/12","x",5,"N",5,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:it:xxxii-libyan-bn","setup.axis.deployment.23.unit.1.free-location","/formations/26/units/1","x",5,"N",5,"oa-n-mark-equals-maximum",null,[],"not-derived"]],"cw":[["unit:cw:1-6-rajrf","setup.cw.deployment.9.group.location","/formations/1/units/11","p",6,"N",6,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:cw:1-a-s","setup.cw.deployment.10.supplemental-roster","/formations/3/units/9","m",6,"N",null,"unresolved","source-uncertain",[],"not-derived"],["unit:cw:1-buffs","setup.cw.deployment.7.group.location","/formations/7/units/0","p",6,"N",6,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:cw:1-ches","setup.cw.deployment.13.city-location","/formations/7/units/6","u",3,"N",3,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:cw:1-cih","setup.cw.deployment.9.group.location","/formations/1/units/13","ll",8,"N",8,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:cw:1-dur-lt","setup.cw.deployment.7.group.location","/formations/3/units/13","m",6,"N",6,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:cw:1-essex","setup.cw.deployment.7.group.location","/formations/3/units/12","m",6,"N",6,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:cw:1-fr-mtr-marine","setup.cw.deployment.1.unit.0.location","/formations/12/units/0","v",1,"N",null,"unresolved","oa-arrival-not-deployed",[],"not-derived"],["unit:cw:1-hamp","setup.cw.deployment.7.group.location","/formations/7/units/2","p",6,"N",6,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:cw:1-krrc","setup.cw.deployment.2.group.location","/formations/0/units/9","n",6,"N",6,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:cw:1-rfslr","setup.cw.deployment.9.group.location","/formations/1/units/2","p",6,"N",6,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:cw:1-rnf","setup.cw.deployment.3.group.location","/formations/7/units/7","u",3,"N",3,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:cw:1-rtr","setup.cw.deployment.4.unit.0.location","/formations/0/units/5","g","10\u2020",null,null,"unresolved","nonnumeric-or-nonpositive-maximum",[],"not-derived"],["unit:cw:1-sostff","setup.cw.deployment.7.group.location","/formations/7/units/4","p",6,"N",6,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:cw:1-wlch","setup.cw.deployment.13.city-location","/formations/11/units/0","m",6,"N",6,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:cw:11-hus","setup.cw.deployment.6.unit.0.location","/formations/0/units/13","ll",8,"U@6",6,"oa-understrength-mark",null,[],"not-derived"],["unit:cw:11-in-hq","setup.cw.deployment.9.group.location","/formations/1/units/9","a",null,"N",null,"unresolved","headquarters-strength-separate",[],"not-derived"],["unit:cw:149th-anti-tank-regt","setup.cw.deployment.14.unit.2.free-location","/formations/8/units/6","aa",8,null,8,"oa-explicit-toe-lines",null,[{"weapon_id":"weapon:cw:2-pounder","points":8}],"verified"],["unit:cw:15-laa","setup.cw.deployment.14.unit.4.free-location","/formations/10/units/3","ee",6,null,6,"oa-explicit-toe-lines",null,[{"weapon_id":"weapon:cw:light-aa-bofors-40mm","points":6}],"verified"],["unit:cw:16-aus-hq","setup.cw.deployment.12.city-location","/formations/5/units/1","f",1,"N",null,"unresolved","headquarters-strength-separate",[],"not-derived"],["unit:cw:16th-infantry-bde-hq","setup.cw.deployment.10.unit.0.location","/formations/3/units/6","c",3,null,null,"unresolved","headquarters-strength-separate",[],"not-derived"],["unit:cw:17-aus-hq","setup.cw.deployment.12.city-location","/formations/5/units/5","e",1,"N",null,"unresolved","headquarters-strength-separate",[],"not-derived"],["unit:cw:18-nz","setup.cw.deployment.11.alexandria-location","/formations/4/units/2","m",6,"N",6,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:cw:19-nz","setup.cw.deployment.11.alexandria-location","/formations/4/units/3","m",6,"N",6,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:cw:2-1-aus","setup.cw.deployment.12.city-location","/formations/5/units/2","p",6,"N",6,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:cw:2-2-aus","setup.cw.deployment.12.city-location","/formations/5/units/3","p",6,"N",6,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:cw:2-3-aus","setup.cw.deployment.12.city-location","/formations/5/units/4","p",6,"N",6,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:cw:2-5-aus","setup.cw.deployment.12.city-location","/formations/5/units/6","p",6,"N",6,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:cw:2-6-aus","setup.cw.deployment.12.city-location","/formations/5/units/7","p",6,"N",6,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:cw:2-7-aus","setup.cw.deployment.12.city-location","/formations/5/units/8","p",6,"N",6,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:cw:2-cmrn","setup.cw.deployment.9.group.location","/formations/1/units/10","p",6,"N",6,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:cw:2-kor","setup.cw.deployment.13.city-location","/formations/7/units/3","m",6,"N",6,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:cw:2-leicst","setup.cw.deployment.10.supplemental-roster","/formations/3/units/8","m",6,"N",6,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:cw:2-nz-cv","setup.cw.deployment.11.alexandria-location","/formations/4/units/15","ll",8,"N",8,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:cw:2-nz-hq","setup.cw.deployment.11.alexandria-location","/formations/4/units/0","a",null,"N",null,"unresolved","headquarters-strength-separate",[],"not-derived"],["unit:cw:2-qns","setup.cw.deployment.10.supplemental-roster","/formations/3/units/7","m",6,"N",6,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:cw:2-rflbde","setup.cw.deployment.5.unit.0.location","/formations/0/units/10","n",6,"N",6,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:cw:2-sctgds","setup.cw.deployment.0.group.location","/formations/7/units/5","p",6,"N",6,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:cw:20-nz","setup.cw.deployment.11.alexandria-location","/formations/4/units/4","m",6,"N",6,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:cw:25-fld","setup.cw.deployment.9.group.location","/formations/1/units/15","x",6,null,6,"oa-explicit-toe-lines",null,[{"weapon_id":"weapon:cw:3-7in-howitzer","points":6}],"verified"],["unit:cw:27-nz","setup.cw.deployment.11.alexandria-location","/formations/4/units/14","u",3,"U@2",2,"oa-understrength-mark",null,[],"not-derived"],["unit:cw:3-1-pjb","setup.cw.deployment.9.group.location","/formations/1/units/3","p",6,"N",6,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:cw:3-cldgds","setup.cw.deployment.2.group.location","/formations/7/units/1","p",6,"N",6,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:cw:3-rha","setup.cw.deployment.3.group.location","/formations/0/units/11","aa",8,null,6,"oa-explicit-toe-lines",null,[{"weapon_id":"weapon:cw:2-pounder","points":6}],"verified"],["unit:cw:31-fld","setup.cw.deployment.0.group.location","/formations/1/units/16","x",6,null,6,"oa-explicit-toe-lines",null,[{"weapon_id":"weapon:cw:18-pounder-gun","points":6}],"verified"],["unit:cw:4-6-rajrf","setup.cw.deployment.9.group.location","/formations/1/units/4","p",6,"N",6,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:cw:4-7-rajpt","setup.cw.deployment.9.group.location","/formations/1/units/12","p",6,"N",6,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:cw:4-in-hq","setup.cw.deployment.9.group.location","/formations/1/units/0","a",null,"N",null,"unresolved","headquarters-strength-separate",[],"not-derived"],["unit:cw:4-nz-fld","setup.cw.deployment.11.alexandria-location","/formations/4/units/17","x",6,null,6,"oa-explicit-toe-lines",null,[{"weapon_id":"weapon:cw:3-7in-howitzer","points":6}],"verified"],["unit:cw:4-nz-hq","setup.cw.deployment.11.alexandria-location","/formations/4/units/1","a",null,"N",null,"unresolved","headquarters-strength-separate",[],"not-derived"],["unit:cw:4-rha","setup.cw.deployment.2.group.location","/formations/0/units/12","x",6,null,6,"oa-explicit-toe-lines",null,[{"weapon_id":"weapon:cw:18-25-pounder-gun","points":6}],"verified"],["unit:cw:4th-armored-bde-hq","setup.cw.deployment.8.group.location","/formations/0/units/1","b","(1)",null,null,"unresolved","headquarters-strength-separate",[],"not-derived"],["unit:cw:5-in-hq","setup.cw.deployment.9.group.location","/formations/1/units/1","a",null,"N",null,"unresolved","headquarters-strength-separate",[],"not-derived"],["unit:cw:57-laa","setup.cw.deployment.14.unit.5.free-location","/formations/10/units/13","ee",6,null,6,"oa-explicit-toe-lines",null,[{"weapon_id":"weapon:cw:light-aa-bofors-40mm","points":6}],"verified"],["unit:cw:6-aus-hq","setup.cw.deployment.12.city-location","/formations/5/units/0","a",null,"N",null,"unresolved","headquarters-strength-separate",[],"not-derived"],["unit:cw:6-auscav","setup.cw.deployment.12.city-location","/formations/5/units/13","ll",8,"N",8,"oa-n-mark-equals-maximum",null,[],"not-derived"],["unit:cw:6-rtr","setup.cw.deployment.8.group.location","/formations/0/units/2","g","10\u2020",null,null,"unresolved","nonnumeric-or-nonpositive-maximum",[],"not-derived"],["unit:cw:65th-anti-tank-regt","setup.cw.deployment.14.unit.1.free-location","/formations/8/units/1","aa",8,null,6,"oa-explicit-toe-lines",null,[{"weapon_id":"weapon:cw:2-pounder","points":6}],"verified"],["unit:cw:7-hus","setup.cw.deployment.8.group.location","/formations/0/units/3","g","10\u2020",null,null,"unresolved","nonnumeric-or-nonpositive-maximum",[],"not-derived"],["unit:cw:7-med","setup.cw.deployment.2.group.location","/formations/9/units/15","x",6,null,6,"oa-explicit-toe-lines",null,[{"weapon_id":"weapon:cw:60-pounder-gun","points":6}],"verified"],["unit:cw:7-spt-hq","setup.cw.deployment.8.group.location","/formations/0/units/7","a",null,"N",null,"unresolved","headquarters-strength-separate",[],"not-derived"],["unit:cw:7th-armored-bde-hq","setup.cw.deployment.8.group.location","/formations/0/units/4","d","(1)",null,null,"unresolved","headquarters-strength-separate",[],"not-derived"],["unit:cw:7th-armored-div-hq","setup.cw.deployment.8.group.location","/formations/0/units/0","b","(1)",null,null,"unresolved","headquarters-strength-separate",[],"not-derived"],["unit:cw:8-fld","setup.cw.deployment.13.city-location","/formations/9/units/2","x",6,null,6,"oa-explicit-toe-lines",null,[{"weapon_id":"weapon:cw:25-pounder-gun","points":6}],"verified"],["unit:cw:8-hus","setup.cw.deployment.8.group.location","/formations/0/units/6","g","10\u2020",null,null,"unresolved","nonnumeric-or-nonpositive-maximum",[],"not-derived"],["unit:cw:8-med","setup.cw.deployment.14.unit.0.free-location","/formations/9/units/16","x",6,null,4,"oa-explicit-toe-lines",null,[{"weapon_id":"weapon:cw:6in-howitzer","points":1},{"weapon_id":"weapon:cw:60-pounder-gun","points":3}],"verified"],["unit:cw:9-haa","setup.cw.deployment.14.unit.3.free-location","/formations/10/units/17","gg",2,null,2,"oa-explicit-toe-lines",null,[{"weapon_id":"weapon:cw:heavy-aa-3-7in","points":2}],"verified"],["unit:cw:selby-force-the-matruh-garrison","setup.cw.deployment.7.group.location","/formations/2/units/0","a",null,null,null,"unresolved","oa-arrival-not-deployed",[],"not-derived"]]}[viewerSide];
    if((schema === "cna-local-hotseat-view/v38" || (schema === "cna-local-hotseat-view/v39" || schema === "cna-local-hotseat-view/v40"))) for(let i=expected.length-1;i>=0;i--) if(LAND_EXCLUDED.has(expected[i][0])) expected.splice(i,1);
    const canonical = v => Array.isArray(v) ? v.map(canonical) : isRecord(v) ? Object.fromEntries(Object.keys(v).sort().map(k=>[k,canonical(v[k])])) : v;
    if (!Array.isArray(rows) || rows.length!==expected.length || !sessionBinding ||
        sessionBinding.scenario_id!=="scenario:grazianis-offensive" || sessionBinding.mode!=="land-only") throw new Error("Invalid source-bound opening TOE roster.");
    for (const [i,row] of rows.entries()) {
      if (!hasExactKeys(row,[...fields,"recorded_location","confirmed_current_toe_points"]) ||
          JSON.stringify(canonical(fields.map(k=>row[k])))!==JSON.stringify(canonical(expected[i]))) throw new Error("Invalid or opponent opening TOE evidence.");
      const requirement=requirements.find(r=>r.id===row.requirement_id);
      if (!requirement || row.recorded_location!==requirement.recorded_value ||
          row.confirmed_current_toe_points!==(requirement.recorded_value===null ? null : row.current_toe_points)) throw new Error("Opening TOE is not bound to its saved placement.");
    }
    normalized.opening_toe=rows;
  }
  if ((schema === "cna-local-hotseat-view/v26" || (schema === "cna-local-hotseat-view/v27" || (schema === "cna-local-hotseat-view/v28" || (schema === "cna-local-hotseat-view/v29" || (schema === "cna-local-hotseat-view/v30" || (schema === "cna-local-hotseat-view/v31" || (schema === "cna-local-hotseat-view/v32" || (schema === "cna-local-hotseat-view/v33" || (schema === "cna-local-hotseat-view/v34" || (schema === "cna-local-hotseat-view/v35" || (schema === "cna-local-hotseat-view/v36" || (schema === "cna-local-hotseat-view/v37" || (schema === "cna-local-hotseat-view/v38" || (schema === "cna-local-hotseat-view/v39" || schema === "cna-local-hotseat-view/v40"))))))))))))))) {
    const rows=own.opening_toe_refinements;
    const fields=["unit_id","requirement_id","scope","basis","current_toe_points","printed_maximum_toe","component_limits","weapon_system_points","weapon_system_points_status"];
    const expected={"axis":[["unit:it:115th-infantry-regt-hq","setup.axis.deployment.5.supplemental-roster","headquarters-own-component","hq-own-explicit-lines",1,1,[{"role":"hq-own-toe","current":1,"maximum":1}],[{"weapon_id":"weapon:it:65-17-gun","points":1}],"verified"],["unit:it:116th-infantry-regt-hq","setup.axis.deployment.5.supplemental-roster","headquarters-own-component","hq-own-explicit-lines",1,1,[{"role":"hq-own-toe","current":1,"maximum":1}],[{"weapon_id":"weapon:it:65-17-gun","points":1}],"verified"],["unit:it:141st-infantry-regt-hq","setup.axis.deployment.7.supplemental-roster","headquarters-own-component","hq-own-explicit-lines",1,1,[{"role":"hq-own-toe","current":1,"maximum":1}],[{"weapon_id":"weapon:it:65-17-gun","points":1}],"verified"],["unit:it:142nd-infantry-regt-hq","setup.axis.deployment.7.supplemental-roster","headquarters-own-component","hq-own-explicit-lines",1,1,[{"role":"hq-own-toe","current":1,"maximum":1}],[{"weapon_id":"weapon:it:65-17-gun","points":1}],"verified"],["unit:it:157th-infantry-regt-hq","setup.axis.deployment.1.supplemental-roster","headquarters-own-component","hq-own-explicit-lines",1,1,[{"role":"hq-own-toe","current":1,"maximum":1}],[{"weapon_id":"weapon:it:65-17-gun","points":1}],"verified"],["unit:it:158th-infantry-regt-hq","setup.axis.deployment.1.supplemental-roster","headquarters-own-component","hq-own-explicit-lines",1,1,[{"role":"hq-own-toe","current":1,"maximum":1}],[{"weapon_id":"weapon:it:65-17-gun","points":1}],"verified"],["unit:it:1st-ccnn-div-hq","setup.axis.deployment.0.group.location","headquarters-own-component","hq-own-numeric-normal-mark",1,1,[{"role":"hq-own-toe","current":1,"maximum":1}],[],"not-derived"],["unit:it:1st-libyan-regt-hq","setup.axis.deployment.2.supplemental-roster","headquarters-own-component","hq-own-explicit-lines",1,1,[{"role":"hq-own-toe","current":1,"maximum":1}],[{"weapon_id":"weapon:it:65-17-gun","points":1}],"verified"],["unit:it:1st-tobruk-cd-arty-group","setup.axis.deployment.10.group.location","counter-strength","italian-coastal-artillery-aa",2,"8AA",[{"role":"artillery-toe","current":2,"maximum":null},{"role":"aa-toe","current":0,"maximum":8}],[{"weapon_id":"weapon:it:149-13-howitzer","points":2}],"verified"],["unit:it:201st-artillery-regt","setup.axis.deployment.0.supplemental-roster","counter-strength","italian-artillery-aa-compound",11,"9+3",[{"role":"artillery-toe","current":9,"maximum":9},{"role":"aa-toe","current":2,"maximum":3}],[{"weapon_id":"weapon:it:75-27-gun","points":6},{"weapon_id":"weapon:it:100-17-howitzer","points":3},{"weapon_id":"weapon:it:heavy-75-46-mod-34","points":2}],"verified"],["unit:it:202nd-artillery-regt","setup.axis.deployment.24.group.location","counter-strength","italian-artillery-aa-compound",11,"9+3",[{"role":"artillery-toe","current":9,"maximum":9},{"role":"aa-toe","current":2,"maximum":3}],[{"weapon_id":"weapon:it:75-18-gun-howitzer","points":3},{"weapon_id":"weapon:it:100-17-howitzer","points":6},{"weapon_id":"weapon:it:heavy-75-46-mod-34","points":2}],"verified"],["unit:it:203rd-artillery-regt","setup.axis.deployment.7.supplemental-roster","counter-strength","italian-artillery-aa-compound",12,"9+3",[{"role":"artillery-toe","current":9,"maximum":9},{"role":"aa-toe","current":3,"maximum":3}],[{"weapon_id":"weapon:it:75-18-gun-howitzer","points":6},{"weapon_id":"weapon:it:105-28-gun","points":3},{"weapon_id":"weapon:it:light-20mm-m-35-breda","points":3}],"verified"],["unit:it:204th-artillery-regt","setup.axis.deployment.8.supplemental-roster","counter-strength","italian-artillery-aa-compound",11,"9+3",[{"role":"artillery-toe","current":9,"maximum":9},{"role":"aa-toe","current":2,"maximum":3}],[{"weapon_id":"weapon:it:75-18-gun-howitzer","points":6},{"weapon_id":"weapon:it:105-28-gun","points":3},{"weapon_id":"weapon:it:heavy-75-46-mod-34","points":2}],"verified"],["unit:it:214th-artillery-regt","setup.axis.deployment.24.group.location","counter-strength","italian-artillery-aa-compound",9,"9+3",[{"role":"artillery-toe","current":9,"maximum":9},{"role":"aa-toe","current":0,"maximum":3}],[{"weapon_id":"weapon:it:75-18-gun-howitzer","points":6},{"weapon_id":"weapon:it:100-17-howitzer","points":3}],"verified"],["unit:it:219th-legion-hq","setup.axis.deployment.0.supplemental-roster","headquarters-own-component","hq-own-explicit-lines",1,1,[{"role":"hq-own-toe","current":1,"maximum":1}],[{"weapon_id":"weapon:it:65-17-gun","points":1}],"verified"],["unit:it:231st-legion-hq","setup.axis.deployment.24.group.location","headquarters-own-component","hq-own-explicit-lines",1,1,[{"role":"hq-own-toe","current":1,"maximum":1}],[{"weapon_id":"weapon:it:65-17-gun","points":1}],"verified"],["unit:it:233rd-legion-hq","setup.axis.deployment.0.supplemental-roster","headquarters-own-component","hq-own-explicit-lines",1,1,[{"role":"hq-own-toe","current":1,"maximum":1}],[{"weapon_id":"weapon:it:65-17-gun","points":1}],"verified"],["unit:it:238th-legion-hq","setup.axis.deployment.24.group.location","headquarters-own-component","hq-own-explicit-lines",1,1,[{"role":"hq-own-toe","current":1,"maximum":1}],[{"weapon_id":"weapon:it:65-17-gun","points":1}],"verified"],["unit:it:240th-legion-hq","setup.axis.deployment.8.supplemental-roster","headquarters-own-component","hq-own-explicit-lines",1,1,[{"role":"hq-own-toe","current":1,"maximum":1}],[{"weapon_id":"weapon:it:65-17-gun","points":1}],"verified"],["unit:it:250th-legion-hq","setup.axis.deployment.24.group.location","headquarters-own-component","hq-own-numeric-normal-mark",1,1,[{"role":"hq-own-toe","current":1,"maximum":1}],[],"not-derived"],["unit:it:270th-legion-hq","setup.axis.deployment.8.supplemental-roster","headquarters-own-component","hq-own-explicit-lines",1,1,[{"role":"hq-own-toe","current":1,"maximum":1}],[{"weapon_id":"weapon:it:65-17-gun","points":1}],"verified"],["unit:it:2nd-ccnn-div-hq","setup.axis.deployment.24.group.location","headquarters-own-component","hq-own-numeric-normal-mark",1,1,[{"role":"hq-own-toe","current":1,"maximum":1}],[],"not-derived"],["unit:it:2nd-libyan-regt-hq","setup.axis.deployment.2.supplemental-roster","headquarters-own-component","hq-own-explicit-lines",1,1,[{"role":"hq-own-toe","current":1,"maximum":1}],[{"weapon_id":"weapon:it:65-17-gun","points":1}],"verified"],["unit:it:2nd-tobruk-cd-arty-group","setup.axis.deployment.10.group.location","counter-strength","italian-coastal-artillery-aa",12,"8AA",[{"role":"artillery-toe","current":6,"maximum":null},{"role":"aa-toe","current":6,"maximum":8}],[{"weapon_id":"weapon:it:100-17-howitzer","points":6},{"weapon_id":"weapon:it:i-light","points":6}],"verified"],["unit:it:3rd-libyan-regt-hq","setup.axis.deployment.3.supplemental-roster","headquarters-own-component","hq-own-explicit-lines",1,1,[{"role":"hq-own-toe","current":1,"maximum":1}],[{"weapon_id":"weapon:it:65-17-gun","points":1}],"verified"],["unit:it:3rd-tobruk-cd-arty-group","setup.axis.deployment.10.group.location","counter-strength","italian-coastal-artillery-aa",12,"8AA",[{"role":"artillery-toe","current":4,"maximum":null},{"role":"aa-toe","current":8,"maximum":8}],[{"weapon_id":"weapon:it:75-18-gun-howitzer","points":4},{"weapon_id":"weapon:it:i-light","points":8}],"verified"],["unit:it:44th-artillery-regt","setup.axis.deployment.5.supplemental-roster","counter-strength","italian-artillery-aa-compound",12,"9+3",[{"role":"artillery-toe","current":9,"maximum":9},{"role":"aa-toe","current":3,"maximum":3}],[{"weapon_id":"weapon:it:75-27-gun","points":6},{"weapon_id":"weapon:it:105-28-gun","points":3},{"weapon_id":"weapon:it:light-20mm-m-35-breda","points":3}],"verified"],["unit:it:45th-artillery-regt","setup.axis.deployment.1.supplemental-roster","counter-strength","italian-artillery-aa-compound",12,"9+3",[{"role":"artillery-toe","current":9,"maximum":9},{"role":"aa-toe","current":3,"maximum":3}],[{"weapon_id":"weapon:it:75-18-gun-howitzer","points":6},{"weapon_id":"weapon:it:100-17-howitzer","points":3},{"weapon_id":"weapon:it:light-20mm-m-35-breda","points":3}],"verified"],["unit:it:4th-libyan-regt-hq","setup.axis.deployment.3.supplemental-roster","headquarters-own-component","hq-own-explicit-lines",1,1,[{"role":"hq-own-toe","current":1,"maximum":1}],[{"weapon_id":"weapon:it:65-17-gun","points":1}],"verified"],["unit:it:4th-tobruk-cd-arty-group","setup.axis.deployment.10.group.location","counter-strength","italian-coastal-artillery-aa",10,"8AA",[{"role":"artillery-toe","current":6,"maximum":null},{"role":"aa-toe","current":4,"maximum":8}],[{"weapon_id":"weapon:it:105-28-gun","points":6},{"weapon_id":"weapon:it:i-heavy","points":4}],"verified"],["unit:it:5th-tobruk-cd-arty-group","setup.axis.deployment.10.group.location","counter-strength","italian-coastal-artillery-aa",8,"8AA",[{"role":"artillery-toe","current":6,"maximum":null},{"role":"aa-toe","current":2,"maximum":8}],[{"weapon_id":"weapon:it:149-13-howitzer","points":6},{"weapon_id":"weapon:it:i-heavy","points":2}],"verified"],["unit:it:aresca-1st-regt-hq","setup.axis.deployment.4.group.location","headquarters-own-component","hq-own-explicit-lines",1,"(1)",[{"role":"hq-own-toe","current":1,"maximum":null}],[{"weapon_id":"weapon:it:cv-33-l3-35","points":1}],"verified"],["unit:it:iv-coastal-def-arty-group","setup.axis.deployment.13.group.location","counter-strength","italian-coastal-artillery-aa",5,"8AA",[{"role":"artillery-toe","current":5,"maximum":null},{"role":"aa-toe","current":0,"maximum":8}],[{"weapon_id":"weapon:it:75-18-gun-howitzer","points":5}],"verified"],["unit:it:libyan-tank-command-hq","setup.axis.deployment.10.group.location","headquarters-own-component","hq-own-explicit-lines",1,"(1)",[{"role":"hq-own-toe","current":1,"maximum":null}],[{"weapon_id":"weapon:it:m-11-39","points":1}],"verified"],["unit:it:saharan-artillery-battery","setup.axis.deployment.22.saharan-location","counter-strength","explicit-deployed-toe-exception",5,4,[{"role":"deployment-toe","current":5,"maximum":4}],[{"weapon_id":"weapon:it:65-17-gun","points":3},{"weapon_id":"weapon:it:light-20mm-m-35-breda","points":2}],"verified"],["unit:it:trivioli-2nd-regt-hq","setup.axis.deployment.9.group.location","headquarters-own-component","hq-own-explicit-lines",1,"(1)",[{"role":"hq-own-toe","current":1,"maximum":null}],[{"weapon_id":"weapon:it:cv-33-l3-35","points":1}],"verified"],["unit:it:v-coastal-defense-arty-group","setup.axis.deployment.9.group.location","counter-strength","italian-coastal-artillery-aa",3,"8AA",[{"role":"artillery-toe","current":3,"maximum":null},{"role":"aa-toe","current":0,"maximum":8}],[{"weapon_id":"weapon:it:75-27-gun","points":1},{"weapon_id":"weapon:it:100-17-howitzer","points":1},{"weapon_id":"weapon:it:105-28-gun","points":1}],"verified"],["unit:it:vi-coastal-def-arty-group","setup.axis.deployment.13.group.location","counter-strength","italian-coastal-artillery-aa",2,"8AA",[{"role":"artillery-toe","current":2,"maximum":null},{"role":"aa-toe","current":0,"maximum":8}],[{"weapon_id":"weapon:it:75-18-gun-howitzer","points":2}],"verified"],["unit:it:x-corps-artillery-regt","setup.axis.deployment.20.group.location","counter-strength","italian-artillery-aa-compound",4,"9+3",[{"role":"artillery-toe","current":4,"maximum":9},{"role":"aa-toe","current":0,"maximum":3}],[{"weapon_id":"weapon:it:100-17-howitzer","points":4}],"verified"],["unit:it:xxi-corps-artillery-regt","setup.axis.deployment.21.unit.4.free-location","counter-strength","italian-artillery-aa-compound",12,"9+3",[{"role":"artillery-toe","current":9,"maximum":9},{"role":"aa-toe","current":3,"maximum":3}],[{"weapon_id":"weapon:it:75-27-gun","points":3},{"weapon_id":"weapon:it:100-17-howitzer","points":6},{"weapon_id":"weapon:it:light-20mm-m-35-breda","points":3}],"verified"],["unit:it:xxii-corps-artillery-regt","setup.axis.deployment.24.group.location","counter-strength","italian-artillery-aa-compound",12,"9+3",[{"role":"artillery-toe","current":9,"maximum":9},{"role":"aa-toe","current":3,"maximum":3}],[{"weapon_id":"weapon:it:100-17-howitzer","points":9},{"weapon_id":"weapon:it:light-20mm-m-35-breda","points":3}],"verified"],["unit:it:xxiii-corps-artillery-regt","setup.axis.deployment.24.group.location","counter-strength","italian-artillery-aa-compound",12,"9+3",[{"role":"artillery-toe","current":9,"maximum":9},{"role":"aa-toe","current":3,"maximum":3}],[{"weapon_id":"weapon:it:100-17-howitzer","points":9},{"weapon_id":"weapon:it:light-20mm-m-35-breda","points":3}],"verified"],["unit:it:xxvi-corps-artillery-regt","setup.axis.deployment.21.unit.5.free-location","counter-strength","italian-artillery-aa-compound",12,"9+3",[{"role":"artillery-toe","current":9,"maximum":9},{"role":"aa-toe","current":3,"maximum":3}],[{"weapon_id":"weapon:it:75-27-gun","points":9},{"weapon_id":"weapon:it:light-20mm-m-35-breda","points":3}],"verified"]],"cw":[["unit:cw:1-fr-mtr-marine","setup.cw.deployment.1.unit.0.location","counter-strength","r096-normal-mark",1,1,[{"role":"counter-toe","current":1,"maximum":1}],[],"not-derived"],["unit:cw:1-rtr","setup.cw.deployment.4.unit.0.location","counter-strength","cw-tank-footnoted-maximum",7,"10\u2020",[{"role":"tank-toe","current":7,"maximum":10}],[{"weapon_id":"weapon:cw:a9-cruiser","points":7}],"verified"],["unit:cw:16-aus-hq","setup.cw.deployment.12.city-location","headquarters-own-component","hq-own-numeric-normal-mark",1,1,[{"role":"hq-own-toe","current":1,"maximum":1}],[],"not-derived"],["unit:cw:16th-infantry-bde-hq","setup.cw.deployment.10.unit.0.location","headquarters-own-component","hq-own-explicit-lines",3,3,[{"role":"hq-own-toe","current":3,"maximum":3}],[{"weapon_id":"weapon:cw:3-7in-howitzer","points":3}],"verified"],["unit:cw:4th-armored-bde-hq","setup.cw.deployment.8.group.location","headquarters-own-component","hq-own-explicit-lines",1,"(1)",[{"role":"hq-own-toe","current":1,"maximum":null}],[{"weapon_id":"weapon:cw:mark-vi-light","points":1}],"verified"],["unit:cw:6-rtr","setup.cw.deployment.8.group.location","counter-strength","cw-tank-footnoted-maximum",10,"10\u2020",[{"role":"tank-toe","current":10,"maximum":10}],[{"weapon_id":"weapon:cw:mark-vi-light","points":10}],"verified"],["unit:cw:7-hus","setup.cw.deployment.8.group.location","counter-strength","cw-tank-footnoted-maximum",10,"10\u2020",[{"role":"tank-toe","current":10,"maximum":10}],[{"weapon_id":"weapon:cw:mark-vi-light","points":10}],"verified"],["unit:cw:7th-armored-bde-hq","setup.cw.deployment.8.group.location","headquarters-own-component","hq-own-explicit-lines",1,"(1)",[{"role":"hq-own-toe","current":1,"maximum":null}],[{"weapon_id":"weapon:cw:a9-cruiser","points":1}],"verified"],["unit:cw:7th-armored-div-hq","setup.cw.deployment.8.group.location","headquarters-own-component","hq-own-explicit-lines",1,"(1)",[{"role":"hq-own-toe","current":1,"maximum":null}],[{"weapon_id":"weapon:cw:mark-vi-light","points":1}],"verified"],["unit:cw:8-hus","setup.cw.deployment.8.group.location","counter-strength","cw-tank-footnoted-maximum",7,"10\u2020",[{"role":"tank-toe","current":7,"maximum":10}],[{"weapon_id":"weapon:cw:a10-cruiser","points":7}],"verified"]]}[viewerSide];
    if((schema === "cna-local-hotseat-view/v38" || (schema === "cna-local-hotseat-view/v39" || schema === "cna-local-hotseat-view/v40"))) { const replacements={"unit:it:1st-tobruk-cd-arty-group":["unit:it:1st-tobruk-cd-arty-group","setup.axis.deployment.10.group.location","counter-strength","italian-coastal-artillery-aa",2,"8AA",[{"role":"artillery-toe","current":2,"maximum":null},{"role":"aa-toe","current":0,"maximum":0}],[{"weapon_id":"weapon:it:149-13-howitzer","points":2}],"verified"],"unit:it:201st-artillery-regt":["unit:it:201st-artillery-regt","setup.axis.deployment.0.supplemental-roster","counter-strength","italian-artillery-aa-compound",9,"9+3",[{"role":"artillery-toe","current":9,"maximum":9},{"role":"aa-toe","current":0,"maximum":3}],[{"weapon_id":"weapon:it:75-27-gun","points":6},{"weapon_id":"weapon:it:100-17-howitzer","points":3}],"verified"],"unit:it:202nd-artillery-regt":["unit:it:202nd-artillery-regt","setup.axis.deployment.24.group.location","counter-strength","italian-artillery-aa-compound",9,"9+3",[{"role":"artillery-toe","current":9,"maximum":9},{"role":"aa-toe","current":0,"maximum":3}],[{"weapon_id":"weapon:it:75-18-gun-howitzer","points":3},{"weapon_id":"weapon:it:100-17-howitzer","points":6}],"verified"],"unit:it:204th-artillery-regt":["unit:it:204th-artillery-regt","setup.axis.deployment.8.supplemental-roster","counter-strength","italian-artillery-aa-compound",9,"9+3",[{"role":"artillery-toe","current":9,"maximum":9},{"role":"aa-toe","current":0,"maximum":3}],[{"weapon_id":"weapon:it:75-18-gun-howitzer","points":6},{"weapon_id":"weapon:it:105-28-gun","points":3}],"verified"],"unit:it:2nd-tobruk-cd-arty-group":["unit:it:2nd-tobruk-cd-arty-group","setup.axis.deployment.10.group.location","counter-strength","italian-coastal-artillery-aa",6,"8AA",[{"role":"artillery-toe","current":6,"maximum":null},{"role":"aa-toe","current":0,"maximum":0}],[{"weapon_id":"weapon:it:100-17-howitzer","points":6}],"verified"],"unit:it:3rd-tobruk-cd-arty-group":["unit:it:3rd-tobruk-cd-arty-group","setup.axis.deployment.10.group.location","counter-strength","italian-coastal-artillery-aa",4,"8AA",[{"role":"artillery-toe","current":4,"maximum":null},{"role":"aa-toe","current":0,"maximum":0}],[{"weapon_id":"weapon:it:75-18-gun-howitzer","points":4}],"verified"],"unit:it:4th-tobruk-cd-arty-group":["unit:it:4th-tobruk-cd-arty-group","setup.axis.deployment.10.group.location","counter-strength","italian-coastal-artillery-aa",6,"8AA",[{"role":"artillery-toe","current":6,"maximum":null},{"role":"aa-toe","current":0,"maximum":0}],[{"weapon_id":"weapon:it:105-28-gun","points":6}],"verified"],"unit:it:5th-tobruk-cd-arty-group":["unit:it:5th-tobruk-cd-arty-group","setup.axis.deployment.10.group.location","counter-strength","italian-coastal-artillery-aa",6,"8AA",[{"role":"artillery-toe","current":6,"maximum":null},{"role":"aa-toe","current":0,"maximum":0}],[{"weapon_id":"weapon:it:149-13-howitzer","points":6}],"verified"],"unit:it:iv-coastal-def-arty-group":["unit:it:iv-coastal-def-arty-group","setup.axis.deployment.13.group.location","counter-strength","italian-coastal-artillery-aa",5,"8AA",[{"role":"artillery-toe","current":5,"maximum":null},{"role":"aa-toe","current":0,"maximum":0}],[{"weapon_id":"weapon:it:75-18-gun-howitzer","points":5}],"verified"],"unit:it:v-coastal-defense-arty-group":["unit:it:v-coastal-defense-arty-group","setup.axis.deployment.9.group.location","counter-strength","italian-coastal-artillery-aa",3,"8AA",[{"role":"artillery-toe","current":3,"maximum":null},{"role":"aa-toe","current":0,"maximum":0}],[{"weapon_id":"weapon:it:75-27-gun","points":1},{"weapon_id":"weapon:it:100-17-howitzer","points":1},{"weapon_id":"weapon:it:105-28-gun","points":1}],"verified"],"unit:it:vi-coastal-def-arty-group":["unit:it:vi-coastal-def-arty-group","setup.axis.deployment.13.group.location","counter-strength","italian-coastal-artillery-aa",2,"8AA",[{"role":"artillery-toe","current":2,"maximum":null},{"role":"aa-toe","current":0,"maximum":0}],[{"weapon_id":"weapon:it:75-18-gun-howitzer","points":2}],"verified"]}; for(let i=0;i<expected.length;i++) if(replacements[expected[i][0]]) expected[i]=replacements[expected[i][0]]; }
    if((schema === "cna-local-hotseat-view/v39" || schema === "cna-local-hotseat-view/v40")){ expected.push(...{"axis":[["unit:it:10th-gaf-s-di-c-arty-regt","setup.axis.deployment.9.group.location","counter-strength","reviewed-artillery-explicit-lines",7,9,[{"role":"artillery-toe","current":7,"maximum":9}],[{"weapon_id":"weapon:it:105-28-gun","points":4},{"weapon_id":"weapon:it:100-17-howitzer","points":3}],"verified"],["unit:it:8th-gaf-s-di-c-arty-regt","setup.axis.deployment.9.group.location","counter-strength","reviewed-artillery-explicit-lines",4,9,[{"role":"artillery-toe","current":4,"maximum":9}],[{"weapon_id":"weapon:it:100-17-howitzer","points":4}],"verified"],["unit:it:9th-gaf-s-di-c-arty-regt","setup.axis.deployment.9.group.location","counter-strength","reviewed-artillery-explicit-lines",6,9,[{"role":"artillery-toe","current":6,"maximum":9}],[{"weapon_id":"weapon:it:100-17-howitzer","points":4},{"weapon_id":"weapon:it:75-27-gun","points":2}],"verified"]],"cw":[["unit:cw:1-a-s","setup.cw.deployment.10.supplemental-roster","counter-strength","scenario-deployment-normal-mark",6,6,[{"role":"counter-toe","current":6,"maximum":6}],[],"not-derived"],["unit:cw:17-aus-hq","setup.cw.deployment.12.city-location","headquarters-own-component","reviewed-hq-own-normal-mark",1,1,[{"role":"hq-own-toe","current":1,"maximum":1}],[],"not-derived"]]}[viewerSide]); expected.sort((a,b)=>a[0]<b[0]?-1:a[0]>b[0]?1:0); }
    const canonical = v => Array.isArray(v) ? v.map(canonical) : isRecord(v) ? Object.fromEntries(Object.keys(v).sort().map(k=>[k,canonical(v[k])])) : v;
    if (!Array.isArray(rows) || rows.length!==expected.length || !sessionBinding ||
        sessionBinding.scenario_id!=="scenario:grazianis-offensive" || sessionBinding.mode!=="land-only") throw new Error("Invalid source-bound TOE refinements.");
    for (const [i,row] of rows.entries()) {
      if (!hasExactKeys(row,[...fields,"recorded_location","confirmed_current_toe_points"]) ||
          JSON.stringify(canonical(fields.map(k=>row[k])))!==JSON.stringify(canonical(expected[i]))) throw new Error("Invalid or opponent TOE refinement.");
      const prior=normalized.opening_toe.find(r=>r.unit_id===row.unit_id);
      const requirement=requirements.find(r=>r.id===row.requirement_id);
      if (!prior || prior.current_toe_points!==null || prior.requirement_id!==row.requirement_id || prior.printed_maximum_toe!==row.printed_maximum_toe ||
          !requirement || row.recorded_location!==requirement.recorded_value ||
          row.confirmed_current_toe_points!==(requirement.recorded_value===null ? null : row.current_toe_points)) throw new Error("TOE refinement is not bound to prior unresolved evidence and saved placement.");
    }
    normalized.opening_toe_refinements=rows;
  }
  if ((schema === "cna-local-hotseat-view/v27" || (schema === "cna-local-hotseat-view/v28" || (schema === "cna-local-hotseat-view/v29" || (schema === "cna-local-hotseat-view/v30" || (schema === "cna-local-hotseat-view/v31" || (schema === "cna-local-hotseat-view/v32" || (schema === "cna-local-hotseat-view/v33" || (schema === "cna-local-hotseat-view/v34" || (schema === "cna-local-hotseat-view/v35" || (schema === "cna-local-hotseat-view/v36" || (schema === "cna-local-hotseat-view/v37" || (schema === "cna-local-hotseat-view/v38" || (schema === "cna-local-hotseat-view/v39" || schema === "cna-local-hotseat-view/v40")))))))))))))) {
    const rows=own.opening_motorisation;
    const expected={"axis":[],"cw":[{"id":"setup.cw.deployment.1.motorisation-confirmation","base_requirement_id":"setup.cw.deployment.1.unit.0.location","location":"C3926","unit_id":"unit:cw:1-fr-mtr-marine","truck_counts":{"medium":2},"pool_points":2,"current_toe_points":1,"printed_cpa":"10+","historical_battalion_priority":false,"attached_points":2,"transport_points":1,"nontransport_attached_points":1,"pending_points":0},{"id":"setup.cw.deployment.2.motorisation-confirmation","base_requirement_id":"setup.cw.deployment.2.group.location","location":"C3922","unit_id":"unit:cw:1-krrc","truck_counts":{"medium":15,"heavy":5},"pool_points":20,"current_toe_points":6,"printed_cpa":"10+","historical_battalion_priority":true,"attached_points":6,"transport_points":6,"nontransport_attached_points":0,"pending_points":14},{"id":"setup.cw.deployment.4.motorisation-confirmation","base_requirement_id":"setup.cw.deployment.4.unit.0.location","location":"C3520","unit_id":"unit:cw:1-rtr","truck_counts":{"medium":5},"pool_points":5,"current_toe_points":7,"printed_cpa":25,"historical_battalion_priority":false,"attached_points":5,"transport_points":0,"nontransport_attached_points":5,"pending_points":0},{"id":"setup.cw.deployment.5.motorisation-confirmation","base_requirement_id":"setup.cw.deployment.5.unit.0.location","location":"C3320","unit_id":"unit:cw:2-rflbde","truck_counts":{"medium":10},"pool_points":10,"current_toe_points":6,"printed_cpa":"10+","historical_battalion_priority":true,"attached_points":10,"transport_points":6,"nontransport_attached_points":4,"pending_points":0},{"id":"setup.cw.deployment.6.motorisation-confirmation","base_requirement_id":"setup.cw.deployment.6.unit.0.location","location":"C3020","unit_id":"unit:cw:11-hus","truck_counts":{"medium":3},"pool_points":3,"current_toe_points":6,"printed_cpa":45,"historical_battalion_priority":false,"attached_points":3,"transport_points":0,"nontransport_attached_points":3,"pending_points":0}]}[viewerSide];
    const canonical=v=>Array.isArray(v)?v.map(canonical):isRecord(v)?Object.fromEntries(Object.keys(v).sort().map(k=>[k,canonical(v[k])])):v;
    if (!Array.isArray(rows) || rows.length!==expected.length) throw new Error("Invalid private opening motorisation");
    for (const [i,row] of rows.entries()) {
      const {confirmed,...metadata}=row;
      const req=requirements.find(r=>r.id===row.id);
      const base=requirements.find(r=>r.id===row.base_requirement_id);
      if (JSON.stringify(canonical(metadata))!==JSON.stringify(canonical(expected[i])) || !req || !base ||
          confirmed!==(req.recorded_value===row.location) ||
          (confirmed && base.recorded_value!==row.location) ||
          (req.recorded_value!==null && !confirmed)) throw new Error("Invalid opening motorisation confirmation");
    }
    normalized.opening_motorisation=rows;
  }
  if ((schema === "cna-local-hotseat-view/v28" || (schema === "cna-local-hotseat-view/v29" || (schema === "cna-local-hotseat-view/v30" || (schema === "cna-local-hotseat-view/v31" || (schema === "cna-local-hotseat-view/v32" || (schema === "cna-local-hotseat-view/v33" || (schema === "cna-local-hotseat-view/v34" || (schema === "cna-local-hotseat-view/v35" || (schema === "cna-local-hotseat-view/v36" || (schema === "cna-local-hotseat-view/v37" || (schema === "cna-local-hotseat-view/v38" || (schema === "cna-local-hotseat-view/v39" || schema === "cna-local-hotseat-view/v40"))))))))))))) {
    const rows=own.opening_motorisation_distributions;
    const expected={"axis":[{"id":"setup.axis.deployment.0.motorisation-distribution","location":"C4218","pool_points":35,"previously_attached_points":0,"distribution_points":35,"prerequisites":[{"id":"setup.axis.deployment.0.group.location","value":"C4218"},{"id":"setup.axis.deployment.0.supplemental-roster","value":"C4218"}],"recipients":[{"unit_id":"unit:it:201st-artillery-regt","minimum_points":0,"transport_toe_points":0,"printed_cpa":15},{"unit_id":"unit:it:201st-engineer-bn","minimum_points":0,"transport_toe_points":0,"printed_cpa":25},{"unit_id":"unit:it:201st-bersaglieri-mitrg-coy","minimum_points":0,"transport_toe_points":0,"printed_cpa":25}]},{"id":"setup.axis.deployment.1.motorisation-distribution","location":"C4120","pool_points":50,"previously_attached_points":0,"distribution_points":50,"prerequisites":[{"id":"setup.axis.deployment.1.group.location","value":"C4120"},{"id":"setup.axis.deployment.1.supplemental-roster","value":"C4120"}],"recipients":[{"unit_id":"unit:it:63-anti-tank-coy","minimum_points":0,"transport_toe_points":0,"printed_cpa":15},{"unit_id":"unit:it:45th-artillery-regt","minimum_points":0,"transport_toe_points":0,"printed_cpa":15},{"unit_id":"unit:it:63-engineer-bn","minimum_points":0,"transport_toe_points":0,"printed_cpa":25},{"unit_id":"unit:it:63-bersaglieri-mitrg-coy","minimum_points":0,"transport_toe_points":0,"printed_cpa":25}]},{"id":"setup.axis.deployment.5.motorisation-distribution","location":"C3918","pool_points":45,"previously_attached_points":0,"distribution_points":45,"prerequisites":[{"id":"setup.axis.deployment.5.group.location","value":"C3918"},{"id":"setup.axis.deployment.5.supplemental-roster","value":"C3918"}],"recipients":[{"unit_id":"unit:it:62-anti-tank-coy","minimum_points":0,"transport_toe_points":0,"printed_cpa":15},{"unit_id":"unit:it:44th-artillery-regt","minimum_points":0,"transport_toe_points":0,"printed_cpa":15},{"unit_id":"unit:it:62-engineer-bn","minimum_points":0,"transport_toe_points":0,"printed_cpa":25}]},{"id":"setup.axis.deployment.6.motorisation-distribution","location":"C3617","pool_points":35,"previously_attached_points":0,"distribution_points":35,"prerequisites":[{"id":"setup.axis.deployment.6.group.location","value":"C3617"},{"id":"setup.axis.deployment.6.supplemental-roster","value":"C3617"}],"recipients":[{"unit_id":"unit:it:i-libyan-mtr-bn","minimum_points":5,"transport_toe_points":5,"printed_cpa":"10+"},{"unit_id":"unit:it:iii-libyan-mtr-bn","minimum_points":5,"transport_toe_points":5,"printed_cpa":"10+"},{"unit_id":"unit:it:v-libyan-mtr-bn","minimum_points":5,"transport_toe_points":5,"printed_cpa":"10+"},{"unit_id":"unit:it:1st-maletti-artillery-bn","minimum_points":0,"transport_toe_points":0,"printed_cpa":15},{"unit_id":"unit:it:2nd-maletti-artillery-bn","minimum_points":0,"transport_toe_points":0,"printed_cpa":15}]},{"id":"setup.axis.deployment.7.motorisation-distribution","location":"C4707","pool_points":35,"previously_attached_points":0,"distribution_points":35,"prerequisites":[{"id":"setup.axis.deployment.7.unit.0.location","value":"C4707"},{"id":"setup.axis.deployment.7.supplemental-roster","value":"C4707"}],"recipients":[{"unit_id":"unit:it:64th-anti-tank-coy","minimum_points":0,"transport_toe_points":0,"printed_cpa":15},{"unit_id":"unit:it:203rd-artillery-regt","minimum_points":0,"transport_toe_points":0,"printed_cpa":15},{"unit_id":"unit:it:64th-engineer-bn","minimum_points":0,"transport_toe_points":0,"printed_cpa":25}]},{"id":"setup.axis.deployment.8.motorisation-distribution","location":"C4507","pool_points":35,"previously_attached_points":0,"distribution_points":35,"prerequisites":[{"id":"setup.axis.deployment.8.unit.0.location","value":"C4507"},{"id":"setup.axis.deployment.8.supplemental-roster","value":"C4507"}],"recipients":[{"unit_id":"unit:it:204th-artillery-regt","minimum_points":0,"transport_toe_points":0,"printed_cpa":15},{"unit_id":"unit:it:204th-engineer-bn","minimum_points":0,"transport_toe_points":0,"printed_cpa":25}]}],"cw":[{"id":"setup.cw.deployment.2.motorisation-distribution","location":"C3922","pool_points":20,"previously_attached_points":6,"distribution_points":14,"prerequisites":[{"id":"setup.cw.deployment.2.group.location","value":"C3922"},{"id":"setup.cw.deployment.2.motorisation-confirmation","value":"C3922"},{"id":"setup.cw.deployment.5.motorisation-confirmation","value":"C3320"}],"recipients":[{"unit_id":"unit:cw:1-krrc","minimum_points":0,"transport_toe_points":0,"printed_cpa":"10+"},{"unit_id":"unit:cw:3-cldgds","minimum_points":0,"transport_toe_points":6,"printed_cpa":10},{"unit_id":"unit:cw:4-rha","minimum_points":0,"transport_toe_points":0,"printed_cpa":20},{"unit_id":"unit:cw:7-med","minimum_points":0,"transport_toe_points":0,"printed_cpa":20}]}]}[viewerSide];
    const canonical=v=>Array.isArray(v)?v.map(canonical):isRecord(v)?Object.fromEntries(Object.keys(v).sort().map(k=>[k,canonical(v[k])])):v;
    if (!Array.isArray(rows) || rows.length!==expected.length) throw new Error("Invalid private motorisation distribution");
    for(const [i,row] of rows.entries()){
      const {allocations,...metadata}=row;
      const req=requirements.find(r=>r.id===row.id);
      if(JSON.stringify(canonical(metadata))!==JSON.stringify(canonical(expected[i])) || !req) throw new Error("Invalid motorisation distribution metadata");
      if(req.recorded_value===null){
        if(allocations!==null || req.allowed_values.length!==0) throw new Error("Unconfirmed allocation must be empty");
      } else {
        const points=parseMotorisationDistribution(row,req.recorded_value);
        if(!points || req.allowed_values.length!==1 || req.allowed_values[0]!==req.recorded_value || !row.prerequisites.every(p=>requirements.some(r=>r.id===p.id&&r.recorded_value===p.value))) throw new Error("Invalid motorisation distribution record");
        const expectedAllocations=row.recipients.map((r,i)=>{
          const n=points[i], transport=r.transport_toe_points>0 && n>=r.transport_toe_points?r.transport_toe_points:0;
          return {unit_id:r.unit_id,attached_points:n,transport_points:transport,nontransport_attached_points:n-transport};
        });
        if(JSON.stringify(canonical(allocations))!==JSON.stringify(canonical(expectedAllocations))) throw new Error("Invalid attached point accounting");
      }
    }
    if((schema !== "cna-local-hotseat-view/v29" && (schema !== "cna-local-hotseat-view/v30" && (schema !== "cna-local-hotseat-view/v31" && (schema !== "cna-local-hotseat-view/v32" && (schema !== "cna-local-hotseat-view/v33" && (schema !== "cna-local-hotseat-view/v34" && (schema !== "cna-local-hotseat-view/v35" && (schema !== "cna-local-hotseat-view/v36" && (schema !== "cna-local-hotseat-view/v37" && (schema !== "cna-local-hotseat-view/v38" && (schema !== "cna-local-hotseat-view/v39" && schema !== "cna-local-hotseat-view/v40"))))))))))) && requirements.some(r=>r.id.endsWith(".motorisation-distribution") && !rows.some(row=>row.id===r.id))) throw new Error("Unexpected or opponent motorisation distribution requirement");
    normalized.opening_motorisation_distributions=rows;
  }
  if ((schema === "cna-local-hotseat-view/v29" || (schema === "cna-local-hotseat-view/v30" || (schema === "cna-local-hotseat-view/v31" || (schema === "cna-local-hotseat-view/v32" || (schema === "cna-local-hotseat-view/v33" || (schema === "cna-local-hotseat-view/v34" || (schema === "cna-local-hotseat-view/v35" || (schema === "cna-local-hotseat-view/v36" || (schema === "cna-local-hotseat-view/v37" || (schema === "cna-local-hotseat-view/v38" || (schema === "cna-local-hotseat-view/v39" || schema === "cna-local-hotseat-view/v40")))))))))))) {
    const rows=own.remaining_motorisation_distributions;
    const expected={"axis":[{"id":"setup.axis.deployment.2.motorisation-distribution","location":"C4020","locations":["C4020"],"location_requirement_id":"setup.axis.deployment.2.unit.0.location","pool_points":15,"previously_attached_points":0,"distribution_points":15,"prerequisites":[{"id":"setup.axis.deployment.2.unit.0.location","value":"C4020"},{"id":"setup.axis.deployment.2.supplemental-roster","value":"C4020"},{"id":"setup.axis.deployment.6.motorisation-distribution","recorded":true}],"recipients":[{"unit_id":"unit:it:1st-libyan-anti-tank-coy","minimum_points":0,"transport_toe_points":0,"printed_cpa":15},{"unit_id":"unit:it:1st-libyan-artillery-regt","minimum_points":0,"transport_toe_points":0,"printed_cpa":15},{"unit_id":"unit:it:viii-libyan-bn","minimum_points":0,"transport_toe_points":5,"printed_cpa":10},{"unit_id":"unit:it:ix-libyan-bn","minimum_points":0,"transport_toe_points":5,"printed_cpa":10},{"unit_id":"unit:it:x-libyan-bn","minimum_points":0,"transport_toe_points":5,"printed_cpa":10},{"unit_id":"unit:it:xi-libyan-bn","minimum_points":0,"transport_toe_points":5,"printed_cpa":10},{"unit_id":"unit:it:xii-libyan-bn","minimum_points":0,"transport_toe_points":5,"printed_cpa":10},{"unit_id":"unit:it:xiii-libyan-bn","minimum_points":0,"transport_toe_points":5,"printed_cpa":10}]},{"id":"setup.axis.deployment.3.motorisation-distribution","location":"C3920","locations":["C3920"],"location_requirement_id":"setup.axis.deployment.3.group.location","pool_points":15,"previously_attached_points":0,"distribution_points":15,"prerequisites":[{"id":"setup.axis.deployment.3.group.location","value":"C3920"},{"id":"setup.axis.deployment.3.supplemental-roster","value":"C3920"},{"id":"setup.axis.deployment.6.motorisation-distribution","recorded":true}],"recipients":[{"unit_id":"unit:it:ixl-tank-bn","minimum_points":0,"transport_toe_points":0,"printed_cpa":30},{"unit_id":"unit:it:2nd-libyan-artillery-regt","minimum_points":0,"transport_toe_points":0,"printed_cpa":15}]},{"id":"setup.axis.deployment.4.motorisation-distribution","location":"C3919","locations":["C3919"],"location_requirement_id":"setup.axis.deployment.4.group.location","pool_points":10,"previously_attached_points":0,"distribution_points":10,"prerequisites":[{"id":"setup.axis.deployment.4.group.location","value":"C3919"},{"id":"setup.axis.deployment.6.motorisation-distribution","recorded":true}],"recipients":[{"unit_id":"unit:it:xxil-tank-bn","minimum_points":0,"transport_toe_points":0,"printed_cpa":30}]},{"id":"setup.axis.deployment.9.motorisation-distribution","location":"C4321","locations":["C4321"],"location_requirement_id":"setup.axis.deployment.9.group.location","pool_points":20,"previously_attached_points":0,"distribution_points":20,"prerequisites":[{"id":"setup.axis.deployment.9.group.location","value":"C4321"},{"id":"setup.axis.deployment.6.motorisation-distribution","recorded":true}],"recipients":[{"unit_id":"unit:it:30-gaf-antitank-bn","minimum_points":0,"transport_toe_points":0,"printed_cpa":15},{"unit_id":"unit:it:lxil-tank-bn","minimum_points":0,"transport_toe_points":0,"printed_cpa":30},{"unit_id":"unit:it:lxl-tank-bn","minimum_points":0,"transport_toe_points":0,"printed_cpa":30},{"unit_id":"unit:it:xxl-tank-bn","minimum_points":0,"transport_toe_points":0,"printed_cpa":30},{"unit_id":"unit:it:xvii-anti-air-group","minimum_points":0,"transport_toe_points":0,"printed_cpa":15}]},{"id":"setup.axis.deployment.10.motorisation-distribution","location":"C4807","locations":["C4807"],"location_requirement_id":"setup.axis.deployment.10.group.location","pool_points":5,"previously_attached_points":0,"distribution_points":5,"prerequisites":[{"id":"setup.axis.deployment.10.group.location","value":"C4807"},{"id":"setup.axis.deployment.6.motorisation-distribution","recorded":true}],"recipients":[{"unit_id":"unit:it:5th-artiglieri-regt","minimum_points":0,"transport_toe_points":0,"printed_cpa":15},{"unit_id":"unit:it:6th-artiglieri-regt","minimum_points":0,"transport_toe_points":0,"printed_cpa":15},{"unit_id":"unit:it:7th-artiglieri-regt","minimum_points":0,"transport_toe_points":0,"printed_cpa":15},{"unit_id":"unit:it:tobruk-light-aa-bn","minimum_points":0,"transport_toe_points":0,"printed_cpa":15}]},{"id":"setup.axis.deployment.12.motorisation-distribution","location":"B5504","locations":["B5504"],"location_requirement_id":"setup.axis.deployment.12.unit.0.location","pool_points":5,"previously_attached_points":0,"distribution_points":5,"prerequisites":[{"id":"setup.axis.deployment.12.unit.0.location","value":"B5504"},{"id":"setup.axis.deployment.12.supplemental-roster","value":"B5504"},{"id":"setup.axis.deployment.6.motorisation-distribution","recorded":true}],"recipients":[{"unit_id":"unit:it:1st-carabinieri-ccrr-bn","minimum_points":0,"transport_toe_points":5,"printed_cpa":10},{"unit_id":"unit:it:1st-libyan-parachute-bn","minimum_points":0,"transport_toe_points":5,"printed_cpa":10}]}],"cw":[{"id":"setup.cw.deployment.7.motorisation-distribution","location":"D3714","locations":["D3714"],"location_requirement_id":"setup.cw.deployment.7.group.location","pool_points":20,"previously_attached_points":0,"distribution_points":20,"prerequisites":[{"id":"setup.cw.deployment.7.group.location","value":"D3714"},{"id":"setup.cw.deployment.2.motorisation-confirmation","value":"C3922"},{"id":"setup.cw.deployment.5.motorisation-confirmation","value":"C3320"}],"recipients":[{"unit_id":"unit:cw:1-buffs","minimum_points":0,"transport_toe_points":6,"printed_cpa":10},{"unit_id":"unit:cw:1-dur-lt","minimum_points":0,"transport_toe_points":6,"printed_cpa":10},{"unit_id":"unit:cw:1-essex","minimum_points":0,"transport_toe_points":6,"printed_cpa":10},{"unit_id":"unit:cw:1-hamp","minimum_points":0,"transport_toe_points":6,"printed_cpa":10},{"unit_id":"unit:cw:1-sostff","minimum_points":0,"transport_toe_points":6,"printed_cpa":10}]},{"id":"setup.cw.deployment.8.motorisation-distribution","location":"D3612","locations":["D3612"],"location_requirement_id":"setup.cw.deployment.8.group.location","pool_points":10,"previously_attached_points":0,"distribution_points":10,"prerequisites":[{"id":"setup.cw.deployment.8.group.location","value":"D3612"},{"id":"setup.cw.deployment.2.motorisation-confirmation","value":"C3922"},{"id":"setup.cw.deployment.5.motorisation-confirmation","value":"C3320"}],"recipients":[{"unit_id":"unit:cw:6-rtr","minimum_points":0,"transport_toe_points":0,"printed_cpa":25},{"unit_id":"unit:cw:7-hus","minimum_points":0,"transport_toe_points":0,"printed_cpa":25},{"unit_id":"unit:cw:8-hus","minimum_points":0,"transport_toe_points":0,"printed_cpa":25}]},{"id":"setup.cw.deployment.9.motorisation-distribution","location":"D3615","locations":["D3615"],"location_requirement_id":"setup.cw.deployment.9.group.location","pool_points":22,"previously_attached_points":0,"distribution_points":22,"prerequisites":[{"id":"setup.cw.deployment.9.group.location","value":"D3615"},{"id":"setup.cw.deployment.2.motorisation-confirmation","value":"C3922"},{"id":"setup.cw.deployment.5.motorisation-confirmation","value":"C3320"}],"recipients":[{"unit_id":"unit:cw:1-6-rajrf","minimum_points":0,"transport_toe_points":6,"printed_cpa":10},{"unit_id":"unit:cw:1-cih","minimum_points":0,"transport_toe_points":0,"printed_cpa":45},{"unit_id":"unit:cw:1-rfslr","minimum_points":0,"transport_toe_points":6,"printed_cpa":10},{"unit_id":"unit:cw:2-cmrn","minimum_points":0,"transport_toe_points":6,"printed_cpa":10},{"unit_id":"unit:cw:25-fld","minimum_points":0,"transport_toe_points":0,"printed_cpa":20},{"unit_id":"unit:cw:3-1-pjb","minimum_points":0,"transport_toe_points":6,"printed_cpa":10},{"unit_id":"unit:cw:4-6-rajrf","minimum_points":0,"transport_toe_points":6,"printed_cpa":10},{"unit_id":"unit:cw:4-7-rajpt","minimum_points":0,"transport_toe_points":6,"printed_cpa":10}]},{"id":"setup.cw.deployment.10.motorisation-distribution","location":"E1829","locations":["E1829"],"location_requirement_id":"setup.cw.deployment.10.unit.0.location","pool_points":20,"previously_attached_points":0,"distribution_points":20,"prerequisites":[{"id":"setup.cw.deployment.10.unit.0.location","value":"E1829"},{"id":"setup.cw.deployment.10.supplemental-roster","value":"E1829"},{"id":"setup.cw.deployment.2.motorisation-confirmation","value":"C3922"},{"id":"setup.cw.deployment.5.motorisation-confirmation","value":"C3320"}],"recipients":[{"unit_id":"unit:cw:2-leicst","minimum_points":0,"transport_toe_points":6,"printed_cpa":10},{"unit_id":"unit:cw:2-qns","minimum_points":0,"transport_toe_points":6,"printed_cpa":10}]},{"id":"setup.cw.deployment.11.motorisation-distribution","location":"E3613/E3714","locations":["E3613","E3714"],"location_requirement_id":"setup.cw.deployment.11.alexandria-location","pool_points":20,"previously_attached_points":0,"distribution_points":20,"prerequisites":[{"id":"setup.cw.deployment.11.alexandria-location","values":["E3613","E3714"]},{"id":"setup.cw.deployment.2.motorisation-confirmation","value":"C3922"},{"id":"setup.cw.deployment.5.motorisation-confirmation","value":"C3320"}],"recipients":[{"unit_id":"unit:cw:18-nz","minimum_points":0,"transport_toe_points":6,"printed_cpa":10},{"unit_id":"unit:cw:19-nz","minimum_points":0,"transport_toe_points":6,"printed_cpa":10},{"unit_id":"unit:cw:20-nz","minimum_points":0,"transport_toe_points":6,"printed_cpa":10},{"unit_id":"unit:cw:27-nz","minimum_points":0,"transport_toe_points":2,"printed_cpa":8},{"unit_id":"unit:cw:2-nz-cv","minimum_points":0,"transport_toe_points":0,"printed_cpa":45},{"unit_id":"unit:cw:4-nz-fld","minimum_points":0,"transport_toe_points":0,"printed_cpa":20}]}]}[viewerSide];
    if((schema === "cna-local-hotseat-view/v38" || (schema === "cna-local-hotseat-view/v39" || schema === "cna-local-hotseat-view/v40"))) for(const row of expected) row.recipients=row.recipients.filter(r=>!LAND_EXCLUDED.has(r.unit_id));
    if((schema === "cna-local-hotseat-view/v39" || schema === "cna-local-hotseat-view/v40")){const changed={"setup.axis.deployment.9.motorisation-distribution":[{"unit_id":"unit:it:10th-gaf-s-di-c-arty-regt","minimum_points":0,"transport_toe_points":0,"printed_cpa":15},{"unit_id":"unit:it:30-gaf-antitank-bn","minimum_points":0,"transport_toe_points":0,"printed_cpa":15},{"unit_id":"unit:it:8th-gaf-s-di-c-arty-regt","minimum_points":0,"transport_toe_points":0,"printed_cpa":15},{"unit_id":"unit:it:9th-gaf-s-di-c-arty-regt","minimum_points":0,"transport_toe_points":0,"printed_cpa":15},{"unit_id":"unit:it:lxil-tank-bn","minimum_points":0,"transport_toe_points":0,"printed_cpa":30},{"unit_id":"unit:it:lxl-tank-bn","minimum_points":0,"transport_toe_points":0,"printed_cpa":30},{"unit_id":"unit:it:xxl-tank-bn","minimum_points":0,"transport_toe_points":0,"printed_cpa":30}],"setup.cw.deployment.10.motorisation-distribution":[{"unit_id":"unit:cw:1-a-s","minimum_points":0,"transport_toe_points":6,"printed_cpa":10},{"unit_id":"unit:cw:2-leicst","minimum_points":0,"transport_toe_points":6,"printed_cpa":10},{"unit_id":"unit:cw:2-qns","minimum_points":0,"transport_toe_points":6,"printed_cpa":10}]};for(const row of expected) if(changed[row.id]) row.recipients=changed[row.id];}
    const canonical=v=>Array.isArray(v)?v.map(canonical):isRecord(v)?Object.fromEntries(Object.keys(v).sort().map(k=>[k,canonical(v[k])])):v;
    if(!Array.isArray(rows)||rows.length!==expected.length) throw new Error("Invalid remaining private motorisation distribution");
    for(const [i,row] of rows.entries()){
      const {allocations,recorded_location,...metadata}=row;
      const req=requirements.find(r=>r.id===row.id), location=requirements.find(r=>r.id===row.location_requirement_id);
      if(JSON.stringify(canonical(metadata))!==JSON.stringify(canonical(expected[i]))||!req||!location||recorded_location!==location.recorded_value||(recorded_location!==null&&!row.locations.includes(recorded_location))) throw new Error("Invalid remaining motorisation or recorded location");
      if(req.recorded_value===null){
        if(allocations!==null||req.allowed_values.length!==0) throw new Error("Unconfirmed allocation must be empty");
      } else {
        const points=parseMotorisationDistribution(row,req.recorded_value);
        if(!points||req.allowed_values.length!==1||req.allowed_values[0]!==req.recorded_value||recorded_location===null||!row.prerequisites.every(p=>motorisationPrerequisite(requirements,p))) throw new Error("Invalid remaining motorisation record");
        const expectedAllocations=row.recipients.map((r,i)=>{
          const n=points[i],transport=r.transport_toe_points>0&&n>=r.transport_toe_points?r.transport_toe_points:0;
          return {unit_id:r.unit_id,attached_points:n,transport_points:transport,nontransport_attached_points:n-transport};
        });
        if(JSON.stringify(canonical(allocations))!==JSON.stringify(canonical(expectedAllocations))) throw new Error("Invalid remaining point accounting");
      }
    }
    if(requirements.some(r=>r.id.endsWith(".motorisation-distribution")&&![...rows,...normalized.opening_motorisation_distributions].some(row=>row.id===r.id))) throw new Error("Unexpected or opponent motorisation distribution");
    normalized.remaining_motorisation_distributions=rows;
  }
  if((schema === "cna-local-hotseat-view/v30" || (schema === "cna-local-hotseat-view/v31" || (schema === "cna-local-hotseat-view/v32" || (schema === "cna-local-hotseat-view/v33" || (schema === "cna-local-hotseat-view/v34" || (schema === "cna-local-hotseat-view/v35" || (schema === "cna-local-hotseat-view/v36" || (schema === "cna-local-hotseat-view/v37" || (schema === "cna-local-hotseat-view/v38" || (schema === "cna-local-hotseat-view/v39" || schema === "cna-local-hotseat-view/v40"))))))))))){
    const projection=own.unattached_motorisation_pools;
    const expected={"axis":{"air_facility_exclusion":{"source_pointer":"/sides/axis/trucks/2","points":50},"pools":[{"id":"setup.axis.trucks.0.unattached-motorisation","source_pointer":"/sides/axis/trucks/0","truck_counts":{"light":25,"medium":140,"heavy":40},"points":180,"locations":["tripoli"],"max_locations":1,"cargo":"not-selected"},{"id":"setup.axis.trucks.1.unattached-motorisation","source_pointer":"/sides/axis/trucks/1","truck_counts":{"light":30,"medium":100,"heavy":25},"points":125,"locations":["A4827","B0513"],"max_locations":2,"cargo":"not-selected"}]},"cw":{"air_facility_exclusion":{"source_pointer":"/sides/cw/trucks/3","points":50},"pools":[{"id":"setup.cw.trucks.0.unattached-motorisation","source_pointer":"/sides/cw/trucks/0","truck_counts":{"medium":40,"heavy":10},"points":50,"locations":["E1730","E1829","E1830","E1930","E1931"],"max_locations":5,"cargo":"not-selected"},{"id":"setup.cw.trucks.1.unattached-motorisation","source_pointer":"/sides/cw/trucks/1","truck_counts":{"light":10,"medium":20},"points":20,"locations":["E3613","E3714"],"max_locations":2,"cargo":"not-selected"},{"id":"setup.cw.trucks.2.unattached-motorisation","source_pointer":"/sides/cw/trucks/2","truck_counts":{"light":15,"medium":40,"heavy":5},"points":45,"locations":["E1430","E1730","E1829","E1830","E1930","E1931","E3613","E3714"],"max_locations":8,"cargo":"not-selected"}]}}[viewerSide];
    const canonical=v=>Array.isArray(v)?v.map(canonical):isRecord(v)?Object.fromEntries(Object.keys(v).sort().map(k=>[k,canonical(v[k])])):v;
    if(!hasExactKeys(projection,["air_facility_exclusion","pools"])||!Array.isArray(projection.pools)||projection.pools.length!==expected.pools.length||JSON.stringify(canonical(projection.air_facility_exclusion))!==JSON.stringify(canonical(expected.air_facility_exclusion))) throw new Error("Invalid private unattached motorisation");
    for(const [i,row] of projection.pools.entries()){
      const {allocations,...metadata}=row;
      const req=requirements.find(r=>r.id===row.id);
      if(JSON.stringify(canonical(metadata))!==JSON.stringify(canonical(expected.pools[i]))||!req) throw new Error("Invalid unattached motorisation metadata");
      if(req.recorded_value===null){
        if(allocations!==null||req.allowed_values.length!==0) throw new Error("Unconfirmed unattached pool must be empty");
      } else {
        const parsed=parseUnattachedAllocation(row,req.recorded_value);
        if(!parsed||req.allowed_values.length!==1||req.allowed_values[0]!==req.recorded_value||JSON.stringify(canonical(allocations))!==JSON.stringify(canonical(parsed))) throw new Error("Invalid unattached motorisation accounting");
      }
    }
    if(requirements.some(r=>r.id.endsWith(".unattached-motorisation")&&!projection.pools.some(p=>p.id===r.id))) throw new Error("Unexpected or opponent unattached motorisation");
    normalized.unattached_motorisation_pools=projection;
  }
  if((schema === "cna-local-hotseat-view/v31" || (schema === "cna-local-hotseat-view/v32" || (schema === "cna-local-hotseat-view/v33" || (schema === "cna-local-hotseat-view/v34" || (schema === "cna-local-hotseat-view/v35" || (schema === "cna-local-hotseat-view/v36" || (schema === "cna-local-hotseat-view/v37" || (schema === "cna-local-hotseat-view/v38" || (schema === "cna-local-hotseat-view/v39" || schema === "cna-local-hotseat-view/v40")))))))))){
    const projection=own.opening_completion;
    const expected={"axis":{"deployment_rows":[{"row":0,"requirements":["setup.axis.deployment.0.group.location","setup.axis.deployment.0.supplemental-roster"],"counter_count":14},{"row":1,"requirements":["setup.axis.deployment.1.group.location","setup.axis.deployment.1.supplemental-roster"],"counter_count":15},{"row":2,"requirements":["setup.axis.deployment.2.supplemental-roster","setup.axis.deployment.2.unit.0.location"],"counter_count":11},{"row":3,"requirements":["setup.axis.deployment.3.group.location","setup.axis.deployment.3.supplemental-roster"],"counter_count":11},{"row":4,"requirements":["setup.axis.deployment.4.group.location"],"counter_count":2},{"row":5,"requirements":["setup.axis.deployment.5.group.location","setup.axis.deployment.5.supplemental-roster"],"counter_count":14},{"row":6,"requirements":["setup.axis.deployment.6.group.location","setup.axis.deployment.6.supplemental-roster"],"counter_count":15},{"row":7,"requirements":["setup.axis.deployment.7.supplemental-roster","setup.axis.deployment.7.unit.0.location"],"counter_count":13},{"row":8,"requirements":["setup.axis.deployment.8.supplemental-roster","setup.axis.deployment.8.unit.0.location"],"counter_count":12},{"row":9,"requirements":["setup.axis.deployment.9.group.location"],"counter_count":15},{"row":10,"requirements":["setup.axis.deployment.10.group.location"],"counter_count":23},{"row":11,"requirements":["setup.axis.deployment.11.group.location"],"counter_count":4},{"row":12,"requirements":["setup.axis.deployment.12.supplemental-roster","setup.axis.deployment.12.unit.0.location"],"counter_count":3},{"row":13,"requirements":["setup.axis.deployment.13.group.location"],"counter_count":4},{"row":14,"requirements":["setup.axis.deployment.14.unit.0.location"],"counter_count":1},{"row":15,"requirements":["setup.axis.deployment.15.group.location"],"counter_count":6},{"row":16,"requirements":["setup.axis.deployment.16.unit.0.location"],"counter_count":1},{"row":17,"requirements":["setup.axis.deployment.17.unit.0.location"],"counter_count":1},{"row":18,"requirements":["setup.axis.deployment.18.unit.0.location"],"counter_count":1},{"row":19,"requirements":["setup.axis.deployment.19.unit.0.location"],"counter_count":1},{"row":20,"requirements":["setup.axis.deployment.20.group.location"],"counter_count":3},{"row":21,"requirements":["setup.axis.deployment.21.unit.0.free-location","setup.axis.deployment.21.unit.1.free-location","setup.axis.deployment.21.unit.2.free-location","setup.axis.deployment.21.unit.3.free-location","setup.axis.deployment.21.unit.4.free-location","setup.axis.deployment.21.unit.5.free-location"],"counter_count":6},{"row":22,"requirements":["setup.axis.deployment.22.saharan-location"],"counter_count":7},{"row":23,"requirements":["setup.axis.deployment.23.unit.0.free-location","setup.axis.deployment.23.unit.1.free-location","setup.axis.deployment.23.unit.10.free-location","setup.axis.deployment.23.unit.2.free-location","setup.axis.deployment.23.unit.3.free-location","setup.axis.deployment.23.unit.4.free-location","setup.axis.deployment.23.unit.5.free-location","setup.axis.deployment.23.unit.6.free-location","setup.axis.deployment.23.unit.7.free-location","setup.axis.deployment.23.unit.8.free-location","setup.axis.deployment.23.unit.9.free-location"],"counter_count":11},{"row":24,"requirements":["setup.axis.deployment.24.group.location"],"counter_count":22},{"row":25,"requirements":["setup.axis.deployment.25.unit.0.location"],"counter_count":1}],"counter_count":217,"unresolved_toe":[{"unit_id":"unit:it:10th-gaf-s-di-c-arty-regt","reason":"source-uncertain"},{"unit_id":"unit:it:1st-libyan-infantry-hq","reason":"headquarters-strength-separate"},{"unit_id":"unit:it:201st-engineer-bn","reason":"nonnumeric-or-nonpositive-maximum"},{"unit_id":"unit:it:202nd-engineer-bn","reason":"nonnumeric-or-nonpositive-maximum"},{"unit_id":"unit:it:203rd-engineer-bn","reason":"nonnumeric-or-nonpositive-maximum"},{"unit_id":"unit:it:204th-engineer-bn","reason":"nonnumeric-or-nonpositive-maximum"},{"unit_id":"unit:it:2nd-libyan-infantry-hq","reason":"headquarters-strength-separate"},{"unit_id":"unit:it:30th-gaf-s-di-c-hq","reason":"headquarters-strength-separate"},{"unit_id":"unit:it:31st-gaf-s-di-c-hq","reason":"headquarters-strength-separate"},{"unit_id":"unit:it:32nd-gaf-s-di-c-hq","reason":"headquarters-strength-separate"},{"unit_id":"unit:it:4th-ccnn-div-hq","reason":"headquarters-strength-separate"},{"unit_id":"unit:it:5th-libyan-regt-hq","reason":"headquarters-strength-separate"},{"unit_id":"unit:it:62-engineer-bn","reason":"nonnumeric-or-nonpositive-maximum"},{"unit_id":"unit:it:62nd-marmarica-div-hq","reason":"headquarters-strength-separate"},{"unit_id":"unit:it:63-engineer-bn","reason":"nonnumeric-or-nonpositive-maximum"},{"unit_id":"unit:it:63rd-cirene-div-hq","reason":"headquarters-strength-separate"},{"unit_id":"unit:it:64th-catanzaro-div-hq","reason":"headquarters-strength-separate"},{"unit_id":"unit:it:64th-engineer-bn","reason":"nonnumeric-or-nonpositive-maximum"},{"unit_id":"unit:it:8th-gaf-s-di-c-arty-regt","reason":"source-uncertain"},{"unit_id":"unit:it:9th-gaf-s-di-c-arty-regt","reason":"source-uncertain"},{"unit_id":"unit:it:i-libyan-mtr-regt-hq","reason":"headquarters-strength-separate"},{"unit_id":"unit:it:libyan-parachute-regt-hq","reason":"headquarters-strength-separate"},{"unit_id":"unit:it:maletti-div-hq","reason":"headquarters-strength-separate"},{"unit_id":"unit:it:marine-regimental-hq","reason":"headquarters-strength-separate"},{"unit_id":"unit:it:saharan-detachment-hq","reason":"headquarters-strength-separate"},{"unit_id":"unit:it:sahariano-camel-regt-hq","reason":"headquarters-strength-separate"}],"cargo":{"id":"setup.axis.opening.no-extra-cargo","prerequisites":["setup.axis.deployment.0.motorisation-distribution","setup.axis.deployment.1.motorisation-distribution","setup.axis.deployment.10.motorisation-distribution","setup.axis.deployment.12.motorisation-distribution","setup.axis.deployment.2.motorisation-distribution","setup.axis.deployment.3.motorisation-distribution","setup.axis.deployment.4.motorisation-distribution","setup.axis.deployment.5.motorisation-distribution","setup.axis.deployment.6.motorisation-distribution","setup.axis.deployment.7.motorisation-distribution","setup.axis.deployment.8.motorisation-distribution","setup.axis.deployment.9.motorisation-distribution","setup.axis.trucks.0.unattached-motorisation","setup.axis.trucks.1.unattached-motorisation"],"value":"no-extra-cargo"},"repair":{"id":"setup.axis.opening.repair-facilities","value":"confirm-source-facilities","facilities":[{"location":"tripoli","location_kind":"box","kind":"major"},{"location":"C4807","location_kind":"hex","kind":"temporary"},{"location":"A4827","location_kind":"hex","kind":"temporary"}]},"source_blockers":["authoritative-unit-and-active-organisation-state","first-turn-source-session-transition","unverified-opening-toe","initial-september-convoy-plan-60.37-r097"]},"cw":{"deployment_rows":[{"row":0,"requirements":["setup.cw.deployment.0.group.location"],"counter_count":2},{"row":1,"requirements":["setup.cw.deployment.1.unit.0.location"],"counter_count":1},{"row":2,"requirements":["setup.cw.deployment.2.group.location"],"counter_count":4},{"row":3,"requirements":["setup.cw.deployment.3.group.location"],"counter_count":2},{"row":4,"requirements":["setup.cw.deployment.4.unit.0.location"],"counter_count":1},{"row":5,"requirements":["setup.cw.deployment.5.unit.0.location"],"counter_count":1},{"row":6,"requirements":["setup.cw.deployment.6.unit.0.location"],"counter_count":1},{"row":7,"requirements":["setup.cw.deployment.7.group.location"],"counter_count":6},{"row":8,"requirements":["setup.cw.deployment.8.group.location"],"counter_count":7},{"row":9,"requirements":["setup.cw.deployment.9.group.location"],"counter_count":11},{"row":10,"requirements":["setup.cw.deployment.10.supplemental-roster","setup.cw.deployment.10.unit.0.location"],"counter_count":4},{"row":11,"requirements":["setup.cw.deployment.11.alexandria-location"],"counter_count":8},{"row":12,"requirements":["setup.cw.deployment.12.city-location"],"counter_count":10},{"row":13,"requirements":["setup.cw.deployment.13.city-location"],"counter_count":4},{"row":14,"requirements":["setup.cw.deployment.14.unit.0.free-location","setup.cw.deployment.14.unit.1.free-location","setup.cw.deployment.14.unit.2.free-location","setup.cw.deployment.14.unit.3.free-location","setup.cw.deployment.14.unit.4.free-location","setup.cw.deployment.14.unit.5.free-location"],"counter_count":6},{"row":15,"requirements":["setup.cw.deployment.15.alexandria-marker-location"],"counter_count":0}],"counter_count":68,"unresolved_toe":[{"unit_id":"unit:cw:1-a-s","reason":"source-uncertain"},{"unit_id":"unit:cw:11-in-hq","reason":"headquarters-strength-separate"},{"unit_id":"unit:cw:17-aus-hq","reason":"headquarters-strength-separate"},{"unit_id":"unit:cw:2-nz-hq","reason":"headquarters-strength-separate"},{"unit_id":"unit:cw:4-in-hq","reason":"headquarters-strength-separate"},{"unit_id":"unit:cw:4-nz-hq","reason":"headquarters-strength-separate"},{"unit_id":"unit:cw:5-in-hq","reason":"headquarters-strength-separate"},{"unit_id":"unit:cw:6-aus-hq","reason":"headquarters-strength-separate"},{"unit_id":"unit:cw:7-spt-hq","reason":"headquarters-strength-separate"},{"unit_id":"unit:cw:selby-force-the-matruh-garrison","reason":"oa-arrival-not-deployed"}],"cargo":{"id":"setup.cw.opening.no-extra-cargo","prerequisites":["setup.cw.deployment.0.group.location.first-line-truck-motorisation","setup.cw.deployment.1.motorisation-confirmation","setup.cw.deployment.10.motorisation-distribution","setup.cw.deployment.11.motorisation-distribution","setup.cw.deployment.2.motorisation-confirmation","setup.cw.deployment.2.motorisation-distribution","setup.cw.deployment.3.group.location.first-line-truck-motorisation","setup.cw.deployment.4.motorisation-confirmation","setup.cw.deployment.5.motorisation-confirmation","setup.cw.deployment.6.motorisation-confirmation","setup.cw.deployment.7.motorisation-distribution","setup.cw.deployment.8.motorisation-distribution","setup.cw.deployment.9.motorisation-distribution","setup.cw.trucks.0.unattached-motorisation","setup.cw.trucks.1.unattached-motorisation","setup.cw.trucks.2.unattached-motorisation"],"value":"no-extra-cargo"},"repair":{"id":"setup.cw.opening.repair-facilities","value":"confirm-source-facilities","facilities":[{"location":"E1730","location_kind":"hex","kind":"major"},{"location":"E1829","location_kind":"hex","kind":"major"},{"location":"E1830","location_kind":"hex","kind":"major"},{"location":"E1930","location_kind":"hex","kind":"major"},{"location":"E1931","location_kind":"hex","kind":"major"},{"location":"E3613","location_kind":"hex","kind":"major"},{"location":"E3714","location_kind":"hex","kind":"major"},{"location":"D3714","location_kind":"hex","kind":"temporary"}]},"source_blockers":["authoritative-unit-and-active-organisation-state","first-turn-source-session-transition","unverified-opening-toe"]}}[viewerSide];
    if((schema === "cna-local-hotseat-view/v38" || (schema === "cna-local-hotseat-view/v39" || schema === "cna-local-hotseat-view/v40"))){ const changed={"axis":{"9":{"row":9,"requirements":["setup.axis.deployment.9.group.location"],"counter_count":14},"10":{"row":10,"requirements":["setup.axis.deployment.10.group.location"],"counter_count":22},"11":{"row":11,"requirements":["setup.axis.deployment.11.group.location"],"counter_count":3},"13":{"row":13,"requirements":["setup.axis.deployment.13.group.location"],"counter_count":3},"15":{"row":15,"requirements":["setup.axis.deployment.15.group.location"],"counter_count":5},"19":{"row":19,"requirements":[],"counter_count":0}},"cw":{"14":{"row":14,"requirements":["setup.cw.deployment.14.unit.0.free-location","setup.cw.deployment.14.unit.1.free-location","setup.cw.deployment.14.unit.2.free-location"],"counter_count":3}}}[viewerSide]; expected.deployment_rows=expected.deployment_rows.map(r=>changed[r.row]??r); expected.counter_count=viewerSide==="axis"?211:65; }
    if((schema === "cna-local-hotseat-view/v39" || schema === "cna-local-hotseat-view/v40")) expected.unresolved_toe=expected.unresolved_toe.filter(r=>!["unit:cw:1-a-s","unit:cw:17-aus-hq","unit:it:8th-gaf-s-di-c-arty-regt","unit:it:9th-gaf-s-di-c-arty-regt","unit:it:10th-gaf-s-di-c-arty-regt"].includes(r.unit_id));
    if(schema==="cna-local-hotseat-view/v40"&&viewerSide==="axis") expected.unresolved_toe=[];
    const canonical=v=>Array.isArray(v)?v.map(canonical):isRecord(v)?Object.fromEntries(Object.keys(v).sort().map(k=>[k,canonical(v[k])])):v;
    const {required_records,missing_records,reserve_pending,recorded_deployment_rows,cargo,repair,actual_state,...meta}=projection;
    const {confirmed:cargoConfirmed,...cargoMeta}=cargo;
    const {confirmed:repairConfirmed,...repairMeta}=repair;
    if(JSON.stringify(canonical({...meta,cargo:cargoMeta,repair:repairMeta}))!==JSON.stringify(canonical(expected))) throw new Error("Invalid opening completion evidence");
    const record=id=>requirements.find(r=>r.id===id)?.recorded_value;
    const missing=requirements.filter(r=>r.recorded_value===null).map(r=>r.id);
    const reserves=conditionalReserves.filter(r=>r.allocation_status==="unresolved").map(r=>r.candidate_id);
    if(required_records!==requirements.length||JSON.stringify(missing_records)!==JSON.stringify(missing)||JSON.stringify(reserve_pending)!==JSON.stringify(reserves)||
       recorded_deployment_rows!==projection.deployment_rows.filter(r=>r.requirements.every(id=>typeof record(id)==="string")).length||
       !projection.deployment_rows.every(r=>r.requirements.every(id=>requirements.some(q=>q.id===id)))||
       cargoConfirmed!==(record(cargo.id)===cargo.value)||repairConfirmed!==(record(repair.id)===repair.value)||
       (cargoConfirmed&&!cargo.prerequisites.every(id=>typeof record(id)==="string"))||
       !requirements.some(r=>r.id===cargo.id)||!requirements.some(r=>r.id===repair.id)) throw new Error("Invalid saved opening completion accounting");
    const expectedActual={authoritative_unit_count:(schema === "cna-local-hotseat-view/v32" || (schema === "cna-local-hotseat-view/v33" || (schema === "cna-local-hotseat-view/v34" || (schema === "cna-local-hotseat-view/v35" || (schema === "cna-local-hotseat-view/v36" || (schema === "cna-local-hotseat-view/v37" || (schema === "cna-local-hotseat-view/v38" || (schema === "cna-local-hotseat-view/v39" || schema === "cna-local-hotseat-view/v40"))))))))?normalized.opening_toe.filter(r=>r.recorded_location!==null).length:initialUnits.length,expected_regular_supply_count:viewerSide==="axis"?22:15,
      recorded_regular_supply_count:initialSupplies.filter(r=>r.kind==="regular-supply-unit").length,expected_dummy_count:viewerSide==="axis"?6:3,
      confirmed_dummy_count:openingDummySupplyGroups.reduce((n,g)=>n+g.marker_ids.length,0),
      unresolved_supply_rows:viewerSide==="axis"?[{source_pointer:"/abstractions/air_and_logistics/replaces/axis/supply/3",location:"B5925",count:1,fuel_points:10,ammo_points:null,reason:"printed-dash-unresolved"}]:[]};
    if(JSON.stringify(canonical(actual_state))!==JSON.stringify(canonical(expectedActual)))throw new Error("Invalid opening actual state census");
    normalized.opening_completion=projection;
  }
  if((schema === "cna-local-hotseat-view/v32" || (schema === "cna-local-hotseat-view/v33" || (schema === "cna-local-hotseat-view/v34" || (schema === "cna-local-hotseat-view/v35" || (schema === "cna-local-hotseat-view/v36" || (schema === "cna-local-hotseat-view/v37" || (schema === "cna-local-hotseat-view/v38" || (schema === "cna-local-hotseat-view/v39" || schema === "cna-local-hotseat-view/v40"))))))))){
    const rows=normalized.opening_toe, refinements=new Map(normalized.opening_toe_refinements.map(r=>[r.unit_id,r]));
    const confirmed=rows.filter(r=>r.recorded_location!==null);
    const hq=confirmed.filter(r=>refinements.get(r.unit_id)?.scope==="headquarters-own-component").length;
    const counter=confirmed.filter(r=>r.current_toe_points!==null || refinements.get(r.unit_id)?.scope==="counter-strength").length;
    const explicit=fixedGroups.filter(g=>requirements.some(r=>r.id===g.id&&r.recorded_value!==null)).reduce((n,g)=>n+g.attachments.length+g.opening_relationships.length,0);
    const naIds=(schema === "cna-local-hotseat-view/v37" || (schema === "cna-local-hotseat-view/v38" || (schema === "cna-local-hotseat-view/v39" || schema === "cna-local-hotseat-view/v40")))?rows.filter(r=>["unit:cw:11-in-hq","unit:cw:2-nz-hq","unit:cw:4-in-hq","unit:cw:4-nz-hq","unit:cw:5-in-hq","unit:cw:6-aus-hq","unit:cw:7-spt-hq","unit:cw:selby-force-the-matruh-garrison"].includes(r.unit_id)).map(r=>r.unit_id).sort():[];
    const na=confirmed.filter(r=>naIds.includes(r.unit_id)).length;
    const conditionalHq=schema==="cna-local-hotseat-view/v40"?rows.filter(r=>r.printed_toe_mark==="N"&&r.printed_maximum_toe==="(1)"&&["b","f"].includes(r.id_code)).map(r=>r.unit_id).sort():[];
    const conditionalEngineer=schema==="cna-local-hotseat-view/v40"?rows.filter(r=>r.printed_toe_mark==="N"&&r.printed_maximum_toe==="(1)"&&r.id_code==="bbb").map(r=>r.unit_id).sort():[];
    const conditional=confirmed.filter(r=>conditionalHq.includes(r.unit_id)||conditionalEngineer.includes(r.unit_id)).length;
    const expected={expected_units:rows.length,confirmed_units:confirmed.length,counter_strength:counter,headquarters_own_component:hq,unknown_strength:confirmed.length-counter-hq-na-conditional,
      ...(schema==="cna-local-hotseat-view/v40"?{conditional_normal_one:conditional,conditional_headquarters_ids:conditionalHq,conditional_engineer_ids:conditionalEngineer}:{}),
      ...((schema === "cna-local-hotseat-view/v37" || (schema === "cna-local-hotseat-view/v38" || (schema === "cna-local-hotseat-view/v39" || schema === "cna-local-hotseat-view/v40")))?{headquarters_own_component_not_applicable:na,headquarters_own_component_not_applicable_ids:naIds}:{}),
      explicit_active_relations:explicit,unresolved_active_relations:confirmed.length-explicit,holding_box_units:confirmed.filter(r=>["tripoli","tripolitania"].includes(r.recorded_location)).length,
      legacy_seed_overlap:initialUnits.filter(u=>confirmed.some(r=>r.unit_id===u.unit_id && r.recorded_location===u.location)).length};
    const summary=own.opening_unit_registry;
    if(!hasExactKeys(summary,Object.keys(expected))||Object.entries(expected).some(([k,v])=>JSON.stringify(summary[k])!==JSON.stringify(v))||normalized.opening_completion.actual_state.authoritative_unit_count!==summary.confirmed_units)throw new Error("Invalid authoritative opening unit registry");
    normalized.opening_unit_registry=summary;
  }
  if((schema === "cna-local-hotseat-view/v33" || (schema === "cna-local-hotseat-view/v34" || (schema === "cna-local-hotseat-view/v35" || (schema === "cna-local-hotseat-view/v36" || (schema === "cna-local-hotseat-view/v37" || (schema === "cna-local-hotseat-view/v38" || (schema === "cna-local-hotseat-view/v39" || schema === "cna-local-hotseat-view/v40")))))))){
    const organisation=own.opening_organisation, units=normalized.opening_toe;
    const expected={"axis":[[179,false,false,false,null],[180,false,false,false,null],[null,false,false,false,null],[61,false,false,false,null],[102,false,false,false,null],[61,false,false,false,null],[102,false,false,false,null],[61,false,false,false,null],[63,false,false,false,null],[58,false,false,false,null],[null,false,false,false,null],[60,false,false,false,null],[60,false,false,false,null],[58,false,false,false,null],[60,false,false,false,null],[62,false,false,false,null],[62,false,false,false,null],[109,false,false,false,null],[109,false,false,false,null],[62,false,false,false,null],[58,false,false,false,null],[null,false,false,false,null],[64,false,false,false,null],[107,false,false,false,null],[64,false,false,false,null],[107,false,false,false,null],[null,false,false,false,null],[65,false,false,false,null],[63,false,false,false,null],[65,false,false,false,null],[null,false,false,false,null],[166,false,false,false,null],[null,false,false,false,null],[35,false,false,false,null],[35,false,false,false,null],[null,false,false,false,null],[166,false,false,false,null],[35,false,false,false,null],[172,false,false,false,null],[173,false,false,false,null],[null,false,false,false,null],[179,false,false,false,null],[180,false,false,false,null],[32,false,false,false,null],[32,false,false,false,null],[32,false,false,false,null],[32,false,false,false,null],[68,false,false,false,null],[68,false,false,false,null],[68,false,false,false,null],[68,false,false,false,null],[109,false,false,false,null],[null,false,false,false,null],[null,false,false,false,null],[90,false,false,false,null],[90,false,false,false,null],[90,false,false,false,null],[null,false,false,false,null],[32,false,false,false,null],[null,false,false,false,null],[68,false,false,false,null],[32,false,false,false,null],[68,false,false,false,null],[90,false,false,false,null],[null,false,false,false,null],[90,false,false,false,null],[null,false,false,false,null],[null,false,false,false,null],[null,false,false,false,null],[70,false,false,false,null],[null,false,false,false,null],[35,false,false,false,null],[172,false,false,false,null],[173,false,false,false,null],[null,false,false,false,null],[180,false,false,false,null],[null,false,false,false,null],[null,false,false,false,null],[null,false,false,false,null],[null,false,false,false,null],[null,false,false,false,null],[null,false,false,false,null],[65,false,false,false,null],[70,false,false,false,null],[173,false,false,false,null],[null,false,false,false,null],[null,false,false,false,null],[102,false,false,false,null],[107,false,false,false,null],[null,false,false,false,null],[null,false,false,false,null],[null,false,false,false,null],[70,false,false,false,null],[null,false,false,false,null],[null,false,false,false,null],[null,false,false,false,null],[null,false,false,false,null],[172,false,false,false,null],[null,false,false,false,null],[102,false,false,false,null],[102,false,false,false,null],[102,false,false,false,null],[null,false,false,false,null],[107,false,false,false,null],[107,false,false,false,null],[107,false,false,false,null],[107,false,false,false,null],[null,false,false,false,null],[109,false,false,false,null],[null,false,false,false,null],[109,false,false,false,null],[109,false,false,false,null],[null,false,false,false,null],[null,false,false,false,null],[63,false,false,false,null],[null,false,false,false,null],[64,false,false,false,null],[null,false,false,false,null],[null,false,false,false,null],[167,false,true,false,null],[null,false,false,false,null],[null,false,false,false,null],[null,false,false,false,null],[null,false,false,false,null],[null,false,false,false,null],[null,false,false,false,null],[null,false,false,false,null],[null,false,false,false,null],[null,false,false,false,null],[4,false,false,false,null],[6,false,false,false,null],[17,false,false,false,null],[18,false,false,false,null],[23,false,false,false,null],[25,false,false,false,null],[77,false,false,false,null],[78,false,false,false,null],[79,false,false,false,null],[139,false,false,false,null],[172,false,false,false,null],[4,false,false,false,null],[6,false,false,false,null],[17,false,false,false,null],[18,false,false,false,null],[23,false,false,false,null],[25,false,false,false,null],[77,false,false,false,null],[78,false,false,false,null],[79,false,false,false,null],[83,false,false,false,null],[null,false,false,false,null],[4,false,false,false,null],[6,false,false,false,null],[17,false,false,false,null],[18,false,false,false,null],[23,false,false,false,null],[25,false,false,false,null],[77,false,false,false,null],[78,false,false,false,null],[79,false,false,false,null],[139,false,false,false,null],[185,true,false,false,172],[119,true,false,false,32],[null,false,false,false,null],[37,false,false,false,null],[185,true,false,false,70],[null,false,false,false,null],[null,false,false,false,null],[119,true,false,false,107],[119,true,false,false,102],[185,false,false,false,null],[185,false,false,false,null],[null,false,false,false,null],[null,false,false,false,null],[null,false,false,false,null],[179,false,false,false,null],[179,false,false,false,null],[179,false,false,false,null],[179,false,false,false,null],[null,false,false,false,null],[172,false,false,false,null],[null,false,false,false,null],[null,false,false,false,null],[null,false,false,false,null],[null,false,false,false,null],[167,false,true,false,null],[null,false,false,false,null],[139,false,false,false,null],[null,false,false,false,null],[null,false,false,false,null],[83,false,false,false,null],[null,false,false,false,null],[83,false,false,false,null],[null,false,false,false,null],[37,false,false,false,null],[null,false,false,false,null],[37,false,false,false,null],[71,false,false,false,null],[71,false,false,false,null],[71,false,false,false,null],[92,false,false,false,null],[97,false,false,false,null],[null,false,false,false,null],[92,false,false,false,null],[92,false,false,false,null],[null,false,false,false,null],[97,false,false,false,null],[null,false,false,false,null],[null,false,false,false,null],[null,false,false,false,null],[null,false,false,false,null],[null,false,false,false,null],[119,false,false,false,null],[185,false,false,false,null],[null,false,false,false,null],[null,false,false,false,null],[null,false,false,false,null]],"cw":[[16,false,false,false,null],[20,false,false,false,null],[67,false,false,false,null],[null,false,false,false,null],[47,false,false,false,null],["unit:cw:23rd-infantry-bde-hq",false,false,false,67],["unit:cw:23rd-infantry-bde-hq",false,false,false,67],[null,false,false,false,null],[67,false,false,false,null],[60,true,false,false,null],[52,false,false,false,null],[null,false,false,false,null],[61,true,false,false,null],[null,false,false,false,67],[null,false,false,false,null],["unknown",true,false,false,null],[47,false,false,false,null],[null,false,false,false,null],[null,false,false,false,null],[54,false,false,true,null],["unit:cw:70th-infantry-div-hq",false,false,false,null],[54,false,false,true,null],[49,false,false,false,null],[49,false,false,false,null],[19,false,false,true,null],[19,false,false,true,null],[19,false,false,true,null],[21,false,false,true,null],[21,false,false,true,null],[21,false,false,true,null],[16,false,false,false,null],[null,false,false,false,null],[20,false,false,false,null],[34,false,true,false,null],[null,false,false,false,null],[20,false,false,false,null],[60,true,false,false,null],[null,false,false,false,null],[49,false,false,false,null],[47,false,false,false,null],[34,false,true,false,null],[52,false,false,false,null],[null,false,false,false,null],[60,true,false,false,null],[47,true,false,false,null],[52,false,false,false,null],[16,false,false,false,null],[null,false,false,false,null],[34,false,true,false,null],[34,false,true,false,null],[60,true,false,false,null],[62,false,false,false,null],[47,false,false,false,null],[null,false,false,false,null],[null,false,false,true,null],[54,false,false,true,null],[51,false,false,false,null],[null,false,false,false,null],[51,false,false,false,null],[null,false,false,false,null],[62,false,false,false,null],[62,false,false,false,null],[null,false,false,false,null],[null,false,false,false,null],[61,false,false,false,null],[null,false,false,false,null],[null,false,false,false,null],[null,false,false,false,null]]}[viewerSide];
    if((schema === "cna-local-hotseat-view/v38" || (schema === "cna-local-hotseat-view/v39" || schema === "cna-local-hotseat-view/v40"))){const keep=LAND_KEEP[viewerSide]; const remap=n=>typeof n==="number"?keep.indexOf(n):n; const selected=keep.map(i=>expected[i].map((x,j)=>j===0||j===4?remap(x):x)); expected.splice(0,expected.length,...selected); }
    const id="setup."+viewerSide+".opening.organisation",value="confirm-source-organisation";
    const prerequisites=[...new Set(units.map(r=>r.requirement_id))].sort();
    const req=requirements.find(r=>r.id===id);
    if(!hasExactKeys(organisation,["id","value","prerequisites","confirmed","dispositions"])||organisation.id!==id||organisation.value!==value||
       JSON.stringify(organisation.prerequisites)!==JSON.stringify(prerequisites)||!req||organisation.confirmed!==(req.recorded_value===value)||
       (req.recorded_value!==null&&!organisation.confirmed))throw new Error("Invalid opening organisation claim");
    if(organisation.confirmed){
      if(units.some(r=>r.recorded_location===null))throw new Error("Opening organisation requires all owner placements");
      const dispositions=expected.map(([paper,detached,alone,training,explicit],i)=>{
        const child=units[i], parent=typeof paper==="number"?units[paper]:null;
        let physical=null,reason;
        if(explicit!==null){if(child.recorded_location!==units[explicit].recorded_location)throw new Error("Explicit attachment location differs");physical=explicit;reason="explicit";}
        else if(detached)reason="source-detached";
        else if(alone)reason="alone-hq";
        else if(paper==="unknown")reason="paper-unresolved";
        else if(parent){if(child.recorded_location!==parent.recorded_location)reason="separate-location";
          else if(["tripoli","tripolitania"].includes(child.recorded_location))reason="box-unresolved";
          else {physical=paper;reason="assigned-same-hex";}}
        else reason=paper===null?"independent":"absent-parent";
        return [paper,physical,reason,training];
      });
      if(JSON.stringify(organisation.dispositions)!==JSON.stringify(dispositions))throw new Error("Invalid current paper assignment or physical attachment");
    }else if(organisation.dispositions!==null)throw new Error("Unconfirmed organisation has no current dispositions");
    normalized.opening_organisation=organisation;
  }
  if((schema === "cna-local-hotseat-view/v34" || (schema === "cna-local-hotseat-view/v35" || (schema === "cna-local-hotseat-view/v36" || (schema === "cna-local-hotseat-view/v37" || (schema === "cna-local-hotseat-view/v38" || (schema === "cna-local-hotseat-view/v39" || schema === "cna-local-hotseat-view/v40"))))))){
    const ledger=own.opening_logistics, axis=viewerSide==="axis";
    let first=0,transport=0,unattached=0;
    const add=(n,t)=>{first+=n;transport+=t;};
    const priority=normalized.opening_motorisation.filter(r=>r.historical_battalion_priority&&r.confirmed).length===2;
    for(const split of normalized.first_line_truck_splits){
      const choice=split.choices.find(c=>c.value===split.recorded_value);
      if(choice)for(const a of choice.allocations){
        const needed=a.unit_id==="unit:cw:2-sctgds"?6:a.unit_id==="unit:cw:1-rnf"?3:0;
        add(a.motorisation_points,priority&&needed>0&&a.motorisation_points>=needed?needed:0);
      }
    }
    for(const row of normalized.opening_motorisation)if(row.confirmed)add(row.attached_points,row.transport_points);
    for(const row of [...normalized.opening_motorisation_distributions,...normalized.remaining_motorisation_distributions])for(const a of row.allocations??[])add(a.attached_points,a.transport_points);
    for(const row of normalized.unattached_motorisation_pools.pools)for(const a of row.allocations??[])unattached+=a.points;
    const regular=initialSupplies.filter(r=>r.kind==="regular-supply-unit");
    const expected={first_line_points:first,transport_points:transport,nontransport_points:first-transport,
      unattached_points:unattached,regular_supply_count:regular.length+(axis?1:0),
      known_fuel_points:regular.reduce((n,r)=>n+r.fuel_points,axis?10:0),
      known_ammo_points:regular.reduce((n,r)=>n+r.ammo_points,0),
      unknown_ammo_supply_count:axis?1:0,dummy_supply_count:openingDummySupplyGroups.reduce((n,g)=>n+g.marker_ids.length,0),
      repair_count:normalized.opening_completion.repair.confirmed?normalized.opening_completion.repair.facilities.length:0,
      no_extra_cargo_confirmed:normalized.opening_completion.cargo.confirmed};
    if(!hasExactKeys(ledger,Object.keys(expected))||Object.keys(expected).some(k=>ledger[k]!==expected[k])||
        first>(axis?305:147)||unattached>(axis?305:115)||transport>first||
        (ledger.no_extra_cargo_confirmed&&(first!==(axis?305:147)||unattached!==(axis?305:115))))throw new Error("Invalid typed opening logistics ledger");
    normalized.opening_logistics=ledger;
  }
  if((schema === "cna-local-hotseat-view/v35" || (schema === "cna-local-hotseat-view/v36" || (schema === "cna-local-hotseat-view/v37" || (schema === "cna-local-hotseat-view/v38" || (schema === "cna-local-hotseat-view/v39" || schema === "cna-local-hotseat-view/v40")))))){
    const metadata={"axis":[[10,10,1],[10,10,0],[15,15,0],[10,10,1],["20*",20,0],[10,10,1],["20*",20,0],[10,10,1],[10,10,1],[10,10,1],[15,15,0],[10,10,1],[10,10,1],[10,10,1],[10,10,1],[10,10,1],[10,10,1],["20*",20,0],["20*",20,0],[10,10,1],[10,10,1],[15,15,0],[10,10,1],["20*",20,0],[10,10,1],["20*",20,0],[15,15,0],[10,10,1],[10,10,1],[10,10,1],[15,15,0],[10,10,1],[20,20,0],[15,15,0],[15,15,0],[30,30,0],[10,10,1],["20*",20,0],[15,15,0],[10,10,1],[0,0,0],[10,10,1],[10,10,0],[15,15,0],[25,25,0],[25,25,0],[8,8,1],[15,15,0],[25,25,0],[25,25,0],[8,8,1],[15,15,0],[25,25,0],[8,8,1],[15,15,0],[25,25,0],[8,8,1],[15,15,0],[20,null,0],[15,15,0],[20,null,0],[20,null,0],[20,null,0],["20*",20,0],[20,20,0],["20*",20,0],[15,15,0],[15,15,0],[20,20,0],[15,15,0],[30,30,0],["20*",20,0],[15,15,0],[10,10,1],[0,0,0],[10,10,0],[15,15,0],[20,20,0],[20,20,0],[20,20,0],[15,15,0],[15,15,0],[10,10,1],["20*",20,0],[10,10,1],[0,0,0],[15,15,0],[15,15,0],[15,15,0],[15,15,0],[30,30,0],[10,10,1],["20*",20,0],[0,0,0],[10,10,1],[15,15,0],[15,15,0],[20,20,0],[0,0,0],[15,15,0],[25,25,0],[8,8,1],[30,30,0],[15,15,0],[25,25,0],[25,25,0],[8,8,1],[30,30,0],[15,15,0],[30,30,0],[25,25,0],[8,8,1],[15,15,0],[15,15,0],[10,10,1],[15,15,0],[10,10,1],[15,15,0],[15,15,0],["30*",30,0],[15,15,0],[15,15,0],[15,15,0],[15,15,0],[15,15,0],[15,15,0],[10,10,1],[8,8,1],["8+",8,1],[10,10,1],[10,10,1],[10,10,1],[10,10,1],[10,10,1],[10,10,1],[10,10,1],[10,10,1],[10,10,1],["10+",10,1],[20,20,0],[10,10,1],[10,10,1],[10,10,1],[10,10,1],[10,10,1],[10,10,1],[10,10,1],[10,10,1],[10,10,1],[10,10,1],[10,10,1],[10,10,1],[10,10,1],[10,10,1],[10,10,1],[10,10,1],[10,10,1],[10,10,1],[10,10,1],[10,10,1],["10+",10,1],[30,null,0],[30,null,0],[0,0,0],[10,10,1],[30,null,0],[20,20,0],["30*",30,0],[30,null,0],[30,null,0],[30,null,0],[30,null,0],[30,30,0],[20,20,0],[15,15,0],[15,15,0],[8,8,1],["8+",8,1],[15,15,0],[30,30,0],[20,20,0],[15,15,0],[15,15,0],[15,15,0],[15,null,0],["30*",30,0],[0,0,0],["10+",10,1],[8,8,1],[0,0,0],[10,10,1],[15,null,0],[10,10,1],[8,8,1],[10,10,1],[15,15,0],[10,10,1],[10,10,1],[10,10,1],[10,10,1],[10,10,1],[10,10,1],[15,15,0],[10,10,1],[10,10,1],[15,15,0],[10,10,1],[10,10,1],[15,15,0],[15,15,0],[15,15,0],[15,15,0],[30,null,0],[30,null,0],[15,15,0],[10,10,1],[10,10,1]],"cw":[[10,10,1],[10,10,1],[10,10,1],[8,8,1],[45,45,0],[10,10,1],[10,10,1],["10+",10,1],[10,10,1],["10+",10,1],[10,10,1],[8,8,1],[25,25,0],[10,10,1],[10,10,1],[45,45,0],[30,30,0],[15,15,0],[15,15,0],[20,20,0],[30,null,0],[20,20,0],[10,10,1],[10,10,1],[10,10,1],[10,10,1],[10,10,1],[10,10,1],[10,10,1],[10,10,1],[10,10,1],[10,10,1],[10,10,1],[45,45,0],[30,30,0],[10,10,1],["10+",10,1],[10,10,1],[10,10,1],[20,null,0],[8,8,1],[10,10,1],[10,10,1],[15,15,0],[20,null,0],[10,10,1],[10,10,1],[30,30,0],[20,null,0],[30,30,0],[20,null,0],["30*",30,0],[30,30,0],[15,15,0],[30,30,0],[45,45,0],[25,null,0],[15,15,0],[25,null,0],[20,null,0],[30,30,0],["20*",20,0],["30*",30,0],[20,null,0],[25,null,0],[20,null,0],[15,15,0],[30,30,0]]}[viewerSide];
    if((schema === "cna-local-hotseat-view/v38" || (schema === "cna-local-hotseat-view/v39" || schema === "cna-local-hotseat-view/v40"))){ const selected=LAND_KEEP[viewerSide].map(i=>metadata[i]); metadata.splice(0,metadata.length,...selected); }
    const units=normalized.opening_toe, ref=new Map(normalized.opening_toe_refinements.map(r=>[r.unit_id,r]));
    const org=normalized.opening_organisation.dispositions, points=new Map();
    const add=(id,n)=>points.set(id,(points.get(id)??0)+n);
    const priority=normalized.opening_motorisation.filter(r=>r.historical_battalion_priority&&r.confirmed).length===2;
    for(const split of normalized.first_line_truck_splits){
      const choice=split.choices.find(c=>c.value===split.recorded_value);
      if(choice)for(const a of choice.allocations){
        const n=a.unit_id==="unit:cw:2-sctgds"?6:a.unit_id==="unit:cw:1-rnf"?3:0;
        add(a.unit_id,priority&&n>0&&a.motorisation_points>=n?n:0);
      }
    }
    for(const r of normalized.opening_motorisation)if(r.confirmed)add(r.unit_id,r.transport_points);
    for(const r of [...normalized.opening_motorisation_distributions,...normalized.remaining_motorisation_distributions])for(const a of r.allocations??[])add(a.unit_id,a.transport_points);
    const children=new Map(), uncertain=new Set();
    const rows=units.map((r,i)=>{
      if(r.recorded_location===null)return null;
      const [printed,base,transport]=metadata[i], e=ref.get(r.unit_id);
      let flags=0, move=base, nonmove=base;
      if(r.current_toe_points===null&&!e)flags|=1;
      if(["tripoli","tripolitania"].includes(r.recorded_location))flags|=8;
      if(!org)flags|=2;
      else {const [paper,parent,reason,training]=org[i];
        if(training)flags|=16;
        if(parent!==null){flags|=4;children.set(parent,[...(children.get(parent)??[]),i]);}
        if(["box-unresolved","paper-unresolved"].includes(reason)){flags|=2;if(typeof paper==="number")uncertain.add(paper);}
      }
      const n=points.get(r.unit_id)??0, strength=e?.scope==="counter-strength"?e.current_toe_points:r.current_toe_points;
      if(base===0){flags|=64;move=null;nonmove=10;}
      else if(base===null){flags|=32;}
      else if(transport===1&&n>0&&strength===n){flags|=128;move=20;nonmove=20;}
      return [printed,move,nonmove,null,null,flags];
    });
    const visiting=new Set(),done=new Set();
    const min=(a,b)=>a===null||b===null?null:Math.min(a,b);
    const solve=i=>{
      if(done.has(i))return;
      if(visiting.has(i)||!rows[i])throw new Error("Invalid physical attachment tree");
      visiting.add(i);const r=rows[i];let move=r[1],nonmove=r[2],blocked=!!(r[5]&(1|2|8|32))||uncertain.has(i),training=!!(r[5]&16);
      for(const k of children.get(i)??[]){solve(k);const c=rows[k];blocked||=!!(c[5]&256);training||=!!(c[5]&16);move=min(move,c[3]);nonmove=min(nonmove,c[4]);}
      if(blocked)r[5]|=256;else{r[3]=move;r[4]=nonmove;}
      if(training)r[5]|=16;visiting.delete(i);done.add(i);
    };
    rows.forEach((r,i)=>{if(r)solve(i);});
    if(JSON.stringify(own.opening_capabilities)!==JSON.stringify(rows))throw new Error("Invalid opening capability allowance or attachment readiness");
    normalized.opening_capabilities=rows;
  }
  if((schema==="cna-local-hotseat-view/v36"||(schema === "cna-local-hotseat-view/v37" || (schema === "cna-local-hotseat-view/v38" || (schema === "cna-local-hotseat-view/v39" || schema === "cna-local-hotseat-view/v40"))))){
    const fleet=own.opening_fleet, req=requirements.find(r=>r.id==="setup.cw.opening.fleet-ports");
    if(viewerSide==="axis"){
      if(fleet!==null||req)throw new Error("Opponent fleet must be private");
      normalized.opening_fleet=null;
    }else{
      const ships=[["valiant","BB",null],["arethusa","CL","one-of-cruisers"],["dido","CLAA","one-of-cruisers"],["euryalus","CLAA","one-of-cruisers"],...["airedale","bedouin","jervis","lance","ledbury","mohawk","nubian"].map(s=>[s,"DD","two-of-destroyers"])];
      const dd=ships.slice(4).map(r=>r[0]), choices=[];
      for(const c of [null,"arethusa","dido","euryalus"]){
        for(const pair of [[],...dd.flatMap((a,i)=>dd.slice(i+1).map(b=>[a,b]))]){
          const names=[...(c?[c]:[]),...pair];
          choices.push(names.length?"valletta-"+names.join("-"):"alexandria-all");
        }
      }
      choices.sort();
      if(!req||JSON.stringify(req.allowed_values)!==JSON.stringify(choices)||
        !hasExactKeys(fleet,["id","confirmed","roster","first_sail","undamaged","may_fire_before_first_sail","ratings_status"])||
        fleet.id!==req.id||fleet.confirmed!==(req.recorded_value!==null)||
        !hasExactKeys(fleet.first_sail,["game_turn","opstage"])||fleet.first_sail.game_turn!==2||fleet.first_sail.opstage!==1||
        fleet.undamaged!==true||fleet.may_fire_before_first_sail!==true||fleet.ratings_status!=="unverified-secondary-only"||
        !Array.isArray(fleet.roster)||fleet.roster.length!==ships.length)throw new Error("Invalid fleet source evidence");
      const selected=req.recorded_value?.startsWith("valletta-")?req.recorded_value.slice(9).split("-"):[];
      for(let i=0;i<ships.length;i++){
        const [ship,type,malta]=ships[i], row=fleet.roster[i];
        if(!hasExactKeys(row,["ship","type","malta_option","port"])||row.ship!==ship||row.type!==type||row.malta_option!==malta||
          row.port!==(fleet.confirmed?(selected.includes(ship)?"valletta":"alexandria"):null))throw new Error("Invalid fleet port roster");
      }
      normalized.opening_fleet=fleet;
    }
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
  const v15 = isRecord(value) && (value.schema === "cna-local-hotseat-view/v15" || (value.schema === "cna-local-hotseat-view/v16" || (value.schema === "cna-local-hotseat-view/v17" || (value.schema === "cna-local-hotseat-view/v18" || (value.schema === "cna-local-hotseat-view/v19" || (value.schema === "cna-local-hotseat-view/v20" || (value.schema === "cna-local-hotseat-view/v21" || (value.schema === "cna-local-hotseat-view/v22" || (value.schema === "cna-local-hotseat-view/v23" || (value.schema === "cna-local-hotseat-view/v24" || (value.schema === "cna-local-hotseat-view/v25" || (value.schema === "cna-local-hotseat-view/v26" || (value.schema === "cna-local-hotseat-view/v27" || (value.schema === "cna-local-hotseat-view/v28" || (value.schema === "cna-local-hotseat-view/v29" || (value.schema === "cna-local-hotseat-view/v30" || (value.schema === "cna-local-hotseat-view/v31" || (value.schema === "cna-local-hotseat-view/v32" || (value.schema === "cna-local-hotseat-view/v33" || (value.schema === "cna-local-hotseat-view/v34" || (value.schema === "cna-local-hotseat-view/v35" || (value.schema === "cna-local-hotseat-view/v36" || (value.schema === "cna-local-hotseat-view/v37" || (value.schema === "cna-local-hotseat-view/v38" || (value.schema === "cna-local-hotseat-view/v39" || value.schema === "cna-local-hotseat-view/v40")))))))))))))))))))))))));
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
  if ((verifiedShape.schema !== "cna-local-hotseat-view/v5" && verifiedShape.schema !== "cna-local-hotseat-view/v6" && verifiedShape.schema !== "cna-local-hotseat-view/v7" && verifiedShape.schema !== "cna-local-hotseat-view/v8" && verifiedShape.schema !== "cna-local-hotseat-view/v9" && verifiedShape.schema !== "cna-local-hotseat-view/v10" && verifiedShape.schema !== "cna-local-hotseat-view/v11" && verifiedShape.schema !== "cna-local-hotseat-view/v12" && verifiedShape.schema !== "cna-local-hotseat-view/v13" && verifiedShape.schema !== "cna-local-hotseat-view/v14" && verifiedShape.schema !== "cna-local-hotseat-view/v15" && (verifiedShape.schema !== "cna-local-hotseat-view/v16" && (verifiedShape.schema !== "cna-local-hotseat-view/v17" && (verifiedShape.schema !== "cna-local-hotseat-view/v18" && (verifiedShape.schema !== "cna-local-hotseat-view/v19" && (verifiedShape.schema !== "cna-local-hotseat-view/v20" && (verifiedShape.schema !== "cna-local-hotseat-view/v21" && (verifiedShape.schema !== "cna-local-hotseat-view/v22" && (verifiedShape.schema !== "cna-local-hotseat-view/v23" && (verifiedShape.schema !== "cna-local-hotseat-view/v24" && (verifiedShape.schema !== "cna-local-hotseat-view/v25" && (verifiedShape.schema !== "cna-local-hotseat-view/v26" && (verifiedShape.schema !== "cna-local-hotseat-view/v27" && (verifiedShape.schema !== "cna-local-hotseat-view/v28" && (verifiedShape.schema !== "cna-local-hotseat-view/v29" && (verifiedShape.schema !== "cna-local-hotseat-view/v30" && (verifiedShape.schema !== "cna-local-hotseat-view/v31" && (verifiedShape.schema !== "cna-local-hotseat-view/v32" && (verifiedShape.schema !== "cna-local-hotseat-view/v33" && (verifiedShape.schema !== "cna-local-hotseat-view/v34" && (verifiedShape.schema !== "cna-local-hotseat-view/v35" && (verifiedShape.schema !== "cna-local-hotseat-view/v36" && (verifiedShape.schema !== "cna-local-hotseat-view/v37" && (verifiedShape.schema !== "cna-local-hotseat-view/v38" && (verifiedShape.schema !== "cna-local-hotseat-view/v39" && verifiedShape.schema !== "cna-local-hotseat-view/v40"))))))))))))))))))))))))) || !verifiedShape.session_binding) {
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
  if ((verifiedShape.schema !== "cna-local-hotseat-view/v10" && verifiedShape.schema !== "cna-local-hotseat-view/v11" && verifiedShape.schema !== "cna-local-hotseat-view/v12" && verifiedShape.schema !== "cna-local-hotseat-view/v13" && verifiedShape.schema !== "cna-local-hotseat-view/v14" && verifiedShape.schema !== "cna-local-hotseat-view/v15" && (verifiedShape.schema !== "cna-local-hotseat-view/v16" && (verifiedShape.schema !== "cna-local-hotseat-view/v17" && (verifiedShape.schema !== "cna-local-hotseat-view/v18" && (verifiedShape.schema !== "cna-local-hotseat-view/v19" && (verifiedShape.schema !== "cna-local-hotseat-view/v20" && (verifiedShape.schema !== "cna-local-hotseat-view/v21" && (verifiedShape.schema !== "cna-local-hotseat-view/v22" && (verifiedShape.schema !== "cna-local-hotseat-view/v23" && (verifiedShape.schema !== "cna-local-hotseat-view/v24" && (verifiedShape.schema !== "cna-local-hotseat-view/v25" && (verifiedShape.schema !== "cna-local-hotseat-view/v26" && (verifiedShape.schema !== "cna-local-hotseat-view/v27" && (verifiedShape.schema !== "cna-local-hotseat-view/v28" && (verifiedShape.schema !== "cna-local-hotseat-view/v29" && (verifiedShape.schema !== "cna-local-hotseat-view/v30" && (verifiedShape.schema !== "cna-local-hotseat-view/v31" && (verifiedShape.schema !== "cna-local-hotseat-view/v32" && (verifiedShape.schema !== "cna-local-hotseat-view/v33" && (verifiedShape.schema !== "cna-local-hotseat-view/v34" && (verifiedShape.schema !== "cna-local-hotseat-view/v35" && (verifiedShape.schema !== "cna-local-hotseat-view/v36" && (verifiedShape.schema !== "cna-local-hotseat-view/v37" && (verifiedShape.schema !== "cna-local-hotseat-view/v38" && (verifiedShape.schema !== "cna-local-hotseat-view/v39" && verifiedShape.schema !== "cna-local-hotseat-view/v40"))))))))))))))))))))))))) || !verifiedShape.session_binding) {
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
  if ((verifiedShape.schema !== "cna-local-hotseat-view/v11" && verifiedShape.schema !== "cna-local-hotseat-view/v12" && verifiedShape.schema !== "cna-local-hotseat-view/v13" && verifiedShape.schema !== "cna-local-hotseat-view/v14" && verifiedShape.schema !== "cna-local-hotseat-view/v15" && (verifiedShape.schema !== "cna-local-hotseat-view/v16" && (verifiedShape.schema !== "cna-local-hotseat-view/v17" && (verifiedShape.schema !== "cna-local-hotseat-view/v18" && (verifiedShape.schema !== "cna-local-hotseat-view/v19" && (verifiedShape.schema !== "cna-local-hotseat-view/v20" && (verifiedShape.schema !== "cna-local-hotseat-view/v21" && (verifiedShape.schema !== "cna-local-hotseat-view/v22" && (verifiedShape.schema !== "cna-local-hotseat-view/v23" && (verifiedShape.schema !== "cna-local-hotseat-view/v24" && (verifiedShape.schema !== "cna-local-hotseat-view/v25" && (verifiedShape.schema !== "cna-local-hotseat-view/v26" && (verifiedShape.schema !== "cna-local-hotseat-view/v27" && (verifiedShape.schema !== "cna-local-hotseat-view/v28" && (verifiedShape.schema !== "cna-local-hotseat-view/v29" && (verifiedShape.schema !== "cna-local-hotseat-view/v30" && (verifiedShape.schema !== "cna-local-hotseat-view/v31" && (verifiedShape.schema !== "cna-local-hotseat-view/v32" && (verifiedShape.schema !== "cna-local-hotseat-view/v33" && (verifiedShape.schema !== "cna-local-hotseat-view/v34" && (verifiedShape.schema !== "cna-local-hotseat-view/v35" && (verifiedShape.schema !== "cna-local-hotseat-view/v36" && (verifiedShape.schema !== "cna-local-hotseat-view/v37" && (verifiedShape.schema !== "cna-local-hotseat-view/v38" && (verifiedShape.schema !== "cna-local-hotseat-view/v39" && verifiedShape.schema !== "cna-local-hotseat-view/v40"))))))))))))))))))))))))) || !verifiedShape.session_binding) {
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
  if ((verifiedShape.schema !== "cna-local-hotseat-view/v10" && verifiedShape.schema !== "cna-local-hotseat-view/v11" && verifiedShape.schema !== "cna-local-hotseat-view/v12" && verifiedShape.schema !== "cna-local-hotseat-view/v13" && verifiedShape.schema !== "cna-local-hotseat-view/v14" && verifiedShape.schema !== "cna-local-hotseat-view/v15" && (verifiedShape.schema !== "cna-local-hotseat-view/v16" && (verifiedShape.schema !== "cna-local-hotseat-view/v17" && (verifiedShape.schema !== "cna-local-hotseat-view/v18" && (verifiedShape.schema !== "cna-local-hotseat-view/v19" && (verifiedShape.schema !== "cna-local-hotseat-view/v20" && (verifiedShape.schema !== "cna-local-hotseat-view/v21" && (verifiedShape.schema !== "cna-local-hotseat-view/v22" && (verifiedShape.schema !== "cna-local-hotseat-view/v23" && (verifiedShape.schema !== "cna-local-hotseat-view/v24" && (verifiedShape.schema !== "cna-local-hotseat-view/v25" && (verifiedShape.schema !== "cna-local-hotseat-view/v26" && (verifiedShape.schema !== "cna-local-hotseat-view/v27" && (verifiedShape.schema !== "cna-local-hotseat-view/v28" && (verifiedShape.schema !== "cna-local-hotseat-view/v29" && (verifiedShape.schema !== "cna-local-hotseat-view/v30" && (verifiedShape.schema !== "cna-local-hotseat-view/v31" && (verifiedShape.schema !== "cna-local-hotseat-view/v32" && (verifiedShape.schema !== "cna-local-hotseat-view/v33" && (verifiedShape.schema !== "cna-local-hotseat-view/v34" && (verifiedShape.schema !== "cna-local-hotseat-view/v35" && (verifiedShape.schema !== "cna-local-hotseat-view/v36" && (verifiedShape.schema !== "cna-local-hotseat-view/v37" && (verifiedShape.schema !== "cna-local-hotseat-view/v38" && (verifiedShape.schema !== "cna-local-hotseat-view/v39" && verifiedShape.schema !== "cna-local-hotseat-view/v40"))))))))))))))))))))))))) || !verifiedShape.session_binding) {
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
  if ((verifiedShape.schema !== "cna-local-hotseat-view/v5" && verifiedShape.schema !== "cna-local-hotseat-view/v6" && verifiedShape.schema !== "cna-local-hotseat-view/v7" && verifiedShape.schema !== "cna-local-hotseat-view/v8" && verifiedShape.schema !== "cna-local-hotseat-view/v9" && verifiedShape.schema !== "cna-local-hotseat-view/v10" && verifiedShape.schema !== "cna-local-hotseat-view/v11" && verifiedShape.schema !== "cna-local-hotseat-view/v12" && verifiedShape.schema !== "cna-local-hotseat-view/v13" && verifiedShape.schema !== "cna-local-hotseat-view/v14" && verifiedShape.schema !== "cna-local-hotseat-view/v15" && (verifiedShape.schema !== "cna-local-hotseat-view/v16" && (verifiedShape.schema !== "cna-local-hotseat-view/v17" && (verifiedShape.schema !== "cna-local-hotseat-view/v18" && (verifiedShape.schema !== "cna-local-hotseat-view/v19" && (verifiedShape.schema !== "cna-local-hotseat-view/v20" && (verifiedShape.schema !== "cna-local-hotseat-view/v21" && (verifiedShape.schema !== "cna-local-hotseat-view/v22" && (verifiedShape.schema !== "cna-local-hotseat-view/v23" && (verifiedShape.schema !== "cna-local-hotseat-view/v24" && (verifiedShape.schema !== "cna-local-hotseat-view/v25" && (verifiedShape.schema !== "cna-local-hotseat-view/v26" && (verifiedShape.schema !== "cna-local-hotseat-view/v27" && (verifiedShape.schema !== "cna-local-hotseat-view/v28" && (verifiedShape.schema !== "cna-local-hotseat-view/v29" && (verifiedShape.schema !== "cna-local-hotseat-view/v30" && (verifiedShape.schema !== "cna-local-hotseat-view/v31" && (verifiedShape.schema !== "cna-local-hotseat-view/v32" && (verifiedShape.schema !== "cna-local-hotseat-view/v33" && (verifiedShape.schema !== "cna-local-hotseat-view/v34" && (verifiedShape.schema !== "cna-local-hotseat-view/v35" && (verifiedShape.schema !== "cna-local-hotseat-view/v36" && (verifiedShape.schema !== "cna-local-hotseat-view/v37" && (verifiedShape.schema !== "cna-local-hotseat-view/v38" && (verifiedShape.schema !== "cna-local-hotseat-view/v39" && verifiedShape.schema !== "cna-local-hotseat-view/v40"))))))))))))))))))))))))) || !verifiedShape.session_binding) {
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
  if ((verifiedShape.schema !== "cna-local-hotseat-view/v14" && verifiedShape.schema !== "cna-local-hotseat-view/v15" && (verifiedShape.schema !== "cna-local-hotseat-view/v16" && (verifiedShape.schema !== "cna-local-hotseat-view/v17" && (verifiedShape.schema !== "cna-local-hotseat-view/v18" && (verifiedShape.schema !== "cna-local-hotseat-view/v19" && (verifiedShape.schema !== "cna-local-hotseat-view/v20" && (verifiedShape.schema !== "cna-local-hotseat-view/v21" && (verifiedShape.schema !== "cna-local-hotseat-view/v22" && (verifiedShape.schema !== "cna-local-hotseat-view/v23" && (verifiedShape.schema !== "cna-local-hotseat-view/v24" && (verifiedShape.schema !== "cna-local-hotseat-view/v25" && (verifiedShape.schema !== "cna-local-hotseat-view/v26" && (verifiedShape.schema !== "cna-local-hotseat-view/v27" && (verifiedShape.schema !== "cna-local-hotseat-view/v28" && (verifiedShape.schema !== "cna-local-hotseat-view/v29" && (verifiedShape.schema !== "cna-local-hotseat-view/v30" && (verifiedShape.schema !== "cna-local-hotseat-view/v31" && (verifiedShape.schema !== "cna-local-hotseat-view/v32" && (verifiedShape.schema !== "cna-local-hotseat-view/v33" && (verifiedShape.schema !== "cna-local-hotseat-view/v34" && (verifiedShape.schema !== "cna-local-hotseat-view/v35" && (verifiedShape.schema !== "cna-local-hotseat-view/v36" && (verifiedShape.schema !== "cna-local-hotseat-view/v37" && (verifiedShape.schema !== "cna-local-hotseat-view/v38" && (verifiedShape.schema !== "cna-local-hotseat-view/v39" && verifiedShape.schema !== "cna-local-hotseat-view/v40"))))))))))))))))))))))))) || !verifiedShape.session_binding) {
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
  if ((verifiedShape.schema !== "cna-local-hotseat-view/v14" && verifiedShape.schema !== "cna-local-hotseat-view/v15" && (verifiedShape.schema !== "cna-local-hotseat-view/v16" && (verifiedShape.schema !== "cna-local-hotseat-view/v17" && (verifiedShape.schema !== "cna-local-hotseat-view/v18" && (verifiedShape.schema !== "cna-local-hotseat-view/v19" && (verifiedShape.schema !== "cna-local-hotseat-view/v20" && (verifiedShape.schema !== "cna-local-hotseat-view/v21" && (verifiedShape.schema !== "cna-local-hotseat-view/v22" && (verifiedShape.schema !== "cna-local-hotseat-view/v23" && (verifiedShape.schema !== "cna-local-hotseat-view/v24" && (verifiedShape.schema !== "cna-local-hotseat-view/v25" && (verifiedShape.schema !== "cna-local-hotseat-view/v26" && (verifiedShape.schema !== "cna-local-hotseat-view/v27" && (verifiedShape.schema !== "cna-local-hotseat-view/v28" && (verifiedShape.schema !== "cna-local-hotseat-view/v29" && (verifiedShape.schema !== "cna-local-hotseat-view/v30" && (verifiedShape.schema !== "cna-local-hotseat-view/v31" && (verifiedShape.schema !== "cna-local-hotseat-view/v32" && (verifiedShape.schema !== "cna-local-hotseat-view/v33" && (verifiedShape.schema !== "cna-local-hotseat-view/v34" && (verifiedShape.schema !== "cna-local-hotseat-view/v35" && (verifiedShape.schema !== "cna-local-hotseat-view/v36" && (verifiedShape.schema !== "cna-local-hotseat-view/v37" && (verifiedShape.schema !== "cna-local-hotseat-view/v38" && (verifiedShape.schema !== "cna-local-hotseat-view/v39" && verifiedShape.schema !== "cna-local-hotseat-view/v40"))))))))))))))))))))))))) || !verifiedShape.session_binding) {
    throw new Error("Load a current compiled v14 or v15 snapshot for the selected side first.");
  }
  const unit = verifiedShape.own.fixed_units?.find((candidate) => candidate.requirement_id === requirementId);
  const requirement = verifiedShape.own.requirements.find((candidate) => candidate.id === requirementId);
  if (!unit || !requirement || unit.recorded_value !== null || requirement.recorded_value !== null ||
      requirement.allowed_values.length !== 1 || requirement.allowed_values[0] !== unit.location) {
    throw new Error("Choose an unrecorded exact fixed unit and location offered by the current compiled snapshot.");
  }
  return {
    schema: (verifiedShape.schema === "cna-local-hotseat-view/v15" || (verifiedShape.schema === "cna-local-hotseat-view/v16" || (verifiedShape.schema === "cna-local-hotseat-view/v17" || (verifiedShape.schema === "cna-local-hotseat-view/v18" || (verifiedShape.schema === "cna-local-hotseat-view/v19" || (verifiedShape.schema === "cna-local-hotseat-view/v20" || (verifiedShape.schema === "cna-local-hotseat-view/v21" || (verifiedShape.schema === "cna-local-hotseat-view/v22" || (verifiedShape.schema === "cna-local-hotseat-view/v23" || (verifiedShape.schema === "cna-local-hotseat-view/v24" || (verifiedShape.schema === "cna-local-hotseat-view/v25" || (verifiedShape.schema === "cna-local-hotseat-view/v26" || (verifiedShape.schema === "cna-local-hotseat-view/v27" || (verifiedShape.schema === "cna-local-hotseat-view/v28" || (verifiedShape.schema === "cna-local-hotseat-view/v29" || (verifiedShape.schema === "cna-local-hotseat-view/v30" || (verifiedShape.schema === "cna-local-hotseat-view/v31" || (verifiedShape.schema === "cna-local-hotseat-view/v32" || (verifiedShape.schema === "cna-local-hotseat-view/v33" || (verifiedShape.schema === "cna-local-hotseat-view/v34" || (verifiedShape.schema === "cna-local-hotseat-view/v35" || (verifiedShape.schema === "cna-local-hotseat-view/v36" || (verifiedShape.schema === "cna-local-hotseat-view/v37" || (verifiedShape.schema === "cna-local-hotseat-view/v38" || (verifiedShape.schema === "cna-local-hotseat-view/v39" || verifiedShape.schema === "cna-local-hotseat-view/v40"))))))))))))))))))))))))) ? "cna-local-hotseat-command/v5" : "cna-local-hotseat-command/v4",
    operation: "fixed-opening-unit-confirmation",
    session: { ...verifiedShape.session_binding },
    actor: selectedSide,
    requirement_id: requirementId,
    request_id: boundedText(requestId, "request ID", 128),
    location: unit.location,
    ...((verifiedShape.schema === "cna-local-hotseat-view/v15" || (verifiedShape.schema === "cna-local-hotseat-view/v16" || (verifiedShape.schema === "cna-local-hotseat-view/v17" || (verifiedShape.schema === "cna-local-hotseat-view/v18" || (verifiedShape.schema === "cna-local-hotseat-view/v19" || (verifiedShape.schema === "cna-local-hotseat-view/v20" || (verifiedShape.schema === "cna-local-hotseat-view/v21" || (verifiedShape.schema === "cna-local-hotseat-view/v22" || (verifiedShape.schema === "cna-local-hotseat-view/v23" || (verifiedShape.schema === "cna-local-hotseat-view/v24" || (verifiedShape.schema === "cna-local-hotseat-view/v25" || (verifiedShape.schema === "cna-local-hotseat-view/v26" || (verifiedShape.schema === "cna-local-hotseat-view/v27" || (verifiedShape.schema === "cna-local-hotseat-view/v28" || (verifiedShape.schema === "cna-local-hotseat-view/v29" || (verifiedShape.schema === "cna-local-hotseat-view/v30" || (verifiedShape.schema === "cna-local-hotseat-view/v31" || (verifiedShape.schema === "cna-local-hotseat-view/v32" || (verifiedShape.schema === "cna-local-hotseat-view/v33" || (verifiedShape.schema === "cna-local-hotseat-view/v34" || (verifiedShape.schema === "cna-local-hotseat-view/v35" || (verifiedShape.schema === "cna-local-hotseat-view/v36" || (verifiedShape.schema === "cna-local-hotseat-view/v37" || (verifiedShape.schema === "cna-local-hotseat-view/v38" || (verifiedShape.schema === "cna-local-hotseat-view/v39" || verifiedShape.schema === "cna-local-hotseat-view/v40"))))))))))))))))))))))))) ? { location_kind: unit.location_kind } : {}),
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

export function prepareAxisFreePlacementCommand(snapshot, side, requirementId, value, requestId) {
  const view=parseHotseatSideView(snapshot, side);
  const pool=side === "axis" ? view.own.axis_free_placements : view.own.cw_free_placements;
  if (!pool || !pool.requirements.some(r=>r.id===requirementId) ||
    !view.own.requirements.some(r=>r.id===requirementId && r.recorded_value===null) ||
    !Object.hasOwn(pool.cell_limits,value) ||
    view.own.requirements.filter(r=>pool.requirements.some(p=>p.id===r.id) && r.recorded_value===value).length>=pool.cell_limits[value]) throw new Error("Choose an available verified free-placement cell.");
  return {schema:"cna-local-hotseat-command/v1",operation:side === "axis" ? "axis-free-opening-placement" : "cw-free-opening-placement",session:{...view.session_binding},actor:side,requirement_id:requirementId,request_id:boundedText(requestId,"request ID",128),value};
}

export function prepareSaharanOpeningPlacementCommand(snapshot, value, requestId) {
  const view = parseHotseatSideView(snapshot, "axis");
  const group = view.own.saharan_opening_placement;
  if (!group || !group.locations.includes(value) ||
      !view.own.requirements.some(r=>r.id===group.id && r.recorded_value===null)) throw new Error("Choose an available verified Saharan placement.");
  return {schema:"cna-local-hotseat-command/v1",operation:"saharan-opening-placement",session:{...view.session_binding},actor:"axis",requirement_id:group.id,request_id:boundedText(requestId,"request ID",128),value};
}

export function prepareCairoOpeningPlacementCommand(snapshot, requirementId, value, requestId) {
  const view = parseHotseatSideView(snapshot, "cw");
  const pool = view.own.cairo_opening_placements;
  const group = pool?.groups.find(g=>g.id===requirementId);
  if (!group || !group.locations.includes(value) ||
      !view.own.requirements.some(r=>r.id===group.id && r.recorded_value===null)) throw new Error("Choose an available verified Cairo placement.");
  const used = pool.groups.filter(g=>g.id!==group.id && view.own.requirements.some(r=>r.id===g.id && r.recorded_value===value)).reduce((n,g)=>n+g.conservative_sp_ceiling,0);
  if (used+group.conservative_sp_ceiling>pool.cell_limits[value]) throw new Error("Cairo opening placement exceeds shared city capacity.");
  return {schema:"cna-local-hotseat-command/v1",operation:"cairo-opening-placement",session:{...view.session_binding},actor:"cw",requirement_id:group.id,request_id:boundedText(requestId,"request ID",128),value};
}

export function prepareAlexandriaOpeningPlacementCommand(snapshot, requirementId, value, requestId) {
  const view = parseHotseatSideView(snapshot, "cw");
  const pool = view.own.alexandria_opening_placements;
  const item = pool && [pool.group,pool.marker].find(g=>g.id===requirementId);
  if (!item || !item.locations.includes(value) ||
      !view.own.requirements.some(r=>r.id===item.id && r.recorded_value===null)) throw new Error("Choose an available verified Alexandria placement.");
  return {schema:"cna-local-hotseat-command/v1",operation:"alexandria-opening-placement",session:{...view.session_binding},actor:"cw",requirement_id:item.id,request_id:boundedText(requestId,"request ID",128),value};
}

export function prepareSupplementalFixedRosterCommand(snapshot, side, requirementId, requestId) {
  const view = parseHotseatSideView(snapshot, side);
  const group = view.own.supplemental_fixed_rosters?.find(g=>g.id===requirementId);
  if (!group || !view.own.requirements.some(r=>r.id===group.id && r.recorded_value===null) ||
      !view.own.requirements.some(r=>r.id===group.base_requirement_id && r.recorded_value===group.location)) throw new Error("Confirm the verified fixed base before its supplemental roster.");
  return {schema:"cna-local-hotseat-command/v1",operation:"supplemental-fixed-roster-confirmation",session:{...view.session_binding},actor:side,requirement_id:group.id,request_id:boundedText(requestId,"request ID",128),value:group.location};
}

export function prepareOpeningMotorisationCommand(snapshot, requirementId, requestId) {
  const view=parseHotseatSideView(snapshot,"cw");
  const row=view.own.opening_motorisation?.find(r=>r.id===requirementId);
  if (!row || row.confirmed || !view.own.requirements.some(r=>r.id===row.base_requirement_id && r.recorded_value===row.location)) throw new Error("Confirm the fixed placement before its motorisation.");
  return {schema:"cna-local-hotseat-command/v1",operation:"opening-motorisation-confirmation",session:{...view.session_binding},actor:"cw",requirement_id:row.id,request_id:boundedText(requestId,"request ID",128),value:row.location};
}

function parseMotorisationDistribution(row, value){
  if(typeof value!=="string" || !/^alloc-(0|[1-9][0-9]*)(-(0|[1-9][0-9]*))*$/.test(value)) return null;
  const points=value.slice(6).split("-").map(Number);
  if(points.length!==row.recipients.length || points.some((n,i)=>!Number.isSafeInteger(n)||n<row.recipients[i].minimum_points||n>row.distribution_points)||points.reduce((a,b)=>a+b,0)!==row.distribution_points) return null;
  return points;
}

export function prepareMotorisationDistributionCommand(snapshot,side,id,points,requestId){
  const view=parseHotseatSideView(snapshot,side);
  const row=[...(view.own.opening_motorisation_distributions??[]),...(view.own.remaining_motorisation_distributions??[])].find(r=>r.id===id);
  const value="alloc-"+points.join("-");
  if(!row || row.allocations!==null || !parseMotorisationDistribution(row,value) || !row.prerequisites.every(p=>motorisationPrerequisite(view.own.requirements,p))) throw new Error("Confirm required placements and priority allocations; distribute exactly the available points.");
  return {schema:"cna-local-hotseat-command/v1",operation:"opening-motorisation-distribution",session:{...view.session_binding},actor:side,requirement_id:id,request_id:boundedText(requestId,"request ID",128),value};
}

function motorisationPrerequisite(requirements,p){
  const record=requirements.find(r=>r.id===p.id)?.recorded_value;
  return typeof record==="string"&&(p.value===record||p.values?.includes(record)||p.recorded===true);
}

function parseUnattachedAllocation(row,value){
  if(typeof value!=="string"||value.length>128||!value.startsWith("at-"))return null;
  const parts=value.slice(3).split("-");
  if(parts.length%2!==0||parts.length<2||parts.length/2>row.max_locations)return null;
  const allocations=[];
  let total=0,last="";
  for(let i=0;i<parts.length;i+=2){
    const location=parts[i],count=parts[i+1],points=Number(count);
    if(location<=last||!row.locations.includes(location)||!Number.isSafeInteger(points)||points<=0||points>row.points||String(points)!==count)return null;
    allocations.push({location,points});total+=points;last=location;
  }
  return total===row.points?allocations:null;
}

export function prepareUnattachedMotorisationCommand(snapshot,side,id,points,requestId){
  const view=parseHotseatSideView(snapshot,side);
  const row=view.own.unattached_motorisation_pools?.pools.find(r=>r.id===id);
  if(!row||row.allocations!==null||!Array.isArray(points)||points.length!==row.locations.length||points.some(n=>!Number.isSafeInteger(n)||n<0)) throw new Error("Choose a verified unattached pool and nonnegative points");
  const value="at-"+row.locations.flatMap((cell,i)=>points[i]>0?[cell,String(points[i])]:[]).join("-");
  if(!parseUnattachedAllocation(row,value))throw new Error("Distribute exactly the available unattached motorisation points");
  return {schema:"cna-local-hotseat-command/v1",operation:"unattached-motorisation-placement",session:{...view.session_binding},actor:side,requirement_id:id,request_id:boundedText(requestId,"request ID",128),value};
}

export function prepareOpeningCompletionCommand(snapshot,side,choice,requestId){
  const view=parseHotseatSideView(snapshot,side);
  const projection=view.own.opening_completion;
  const row=choice==="cargo"?projection?.cargo:choice==="repair"?projection?.repair:null;
  if(!row||row.confirmed||(choice==="cargo"&&!row.prerequisites.every(id=>view.own.requirements.some(r=>r.id===id&&r.recorded_value!==null))))throw new Error("Opening completion choice is not ready");
  return {schema:"cna-local-hotseat-command/v1",operation:"opening-completion-confirmation",session:{...view.session_binding},actor:side,requirement_id:row.id,request_id:boundedText(requestId,"request ID",128),value:row.value};
}

export function prepareOpeningOrganisationCommand(snapshot,side,requestId){
  const view=parseHotseatSideView(snapshot,side);
  const row=view.own.opening_organisation;
  if(!row||row.confirmed||!row.prerequisites.every(id=>view.own.requirements.some(r=>r.id===id&&r.recorded_value!==null)))throw new Error("Confirm every opening unit placement first");
  return {schema:"cna-local-hotseat-command/v1",operation:"opening-completion-confirmation",session:{...view.session_binding},actor:side,requirement_id:row.id,request_id:boundedText(requestId,"request ID",128),value:row.value};
}

export function prepareOpeningFleetCommand(snapshot,side,value,requestId){
  const view=parseHotseatSideView(snapshot,side), fleet=view.own.opening_fleet;
  const req=view.own.requirements.find(r=>r.id===fleet?.id);
  if(side!=="cw"||!fleet||fleet.confirmed||!req?.allowed_values.includes(value)||!view.session_binding)throw new Error("Invalid fleet choice");
  return {schema:"cna-local-hotseat-command/v1",operation:"opening-completion-confirmation",session:{...view.session_binding},actor:side,requirement_id:fleet.id,request_id:boundedText(requestId,"request ID",128),value};
}
