const HOTSEAT_VIEW_SCHEMAS = new Set([
  "cna-local-hotseat-view/v1",
  "cna-local-hotseat-view/v2",
]);
const SIDES = new Set(["axis", "cw"]);
const MAX_ITEMS = 10000;
const MAX_GROUPS = 1000;
const MAX_TEXT_LENGTH = 256;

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

function validateOwnState(own, viewerSide, schema) {
  const ownKeys = ["required", "recorded", "requirements", "fixed_groups", "initial_units"];
  if (schema === "cna-local-hotseat-view/v2") ownKeys.push("initial_supplies");
  if (!hasExactKeys(own, ownKeys)) {
    throw new Error("The selected side's setup details have an unsupported shape.");
  }
  if (!Array.isArray(own.requirements) || own.requirements.length > MAX_ITEMS ||
      !Array.isArray(own.fixed_groups) || own.fixed_groups.length > MAX_GROUPS ||
      !Array.isArray(own.initial_units) || own.initial_units.length > MAX_ITEMS ||
      (schema === "cna-local-hotseat-view/v2" &&
        (!Array.isArray(own.initial_supplies) || own.initial_supplies.length > MAX_ITEMS))) {
    throw new Error("The selected side's setup lists are invalid or too large.");
  }

  const requirements = own.requirements.map((requirement) => {
    if (!hasExactKeys(requirement, ["id", "allowed_values", "recorded_value"])) {
      throw new Error("A setup requirement has an unsupported shape.");
    }
    const id = boundedId(requirement.id, "requirement ID");
    const allowedValues = uniqueStrings(requirement.allowed_values, "allowed value", 512);
    let recordedValue = null;
    if (requirement.recorded_value !== null) {
      recordedValue = boundedId(requirement.recorded_value, "recorded value");
      if (!allowedValues.includes(recordedValue)) {
        throw new Error("A recorded value is not allowed by its setup requirement.");
      }
    }
    return { id, allowed_values: allowedValues, recorded_value: recordedValue };
  });
  if (new Set(requirements.map(({ id }) => id)).size !== requirements.length) {
    throw new Error("The selected side's requirements repeat an identifier.");
  }

  const fixedGroups = own.fixed_groups.map((group) => {
    if (!hasExactKeys(group, ["id", "location", "unit_ids"])) {
      throw new Error("A fixed group has an unsupported shape.");
    }
    return {
      id: boundedId(group.id, "fixed-group ID"),
      location: boundedId(group.location, "fixed-group location"),
      unit_ids: uniqueStrings(group.unit_ids, "fixed-group unit ID", MAX_ITEMS),
    };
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

  const initialSupplies = schema === "cna-local-hotseat-view/v2"
    ? own.initial_supplies.map((supply) => {
      if (!hasExactKeys(supply, ["inventory_id", "kind", "location", "ammo_points", "fuel_points"])) {
        throw new Error("An initial supply record has an unsupported shape.");
      }
      const ammoPoints = supply.ammo_points;
      const fuelPoints = supply.fuel_points;
      if (supply.kind !== "regular-supply-unit" ||
          !Number.isSafeInteger(ammoPoints) || ammoPoints < 0 || ammoPoints > 40 ||
          !Number.isSafeInteger(fuelPoints) || fuelPoints < 0 || fuelPoints > 60 ||
          (ammoPoints === 0 && fuelPoints === 0)) {
        throw new Error("An initial supply record has invalid stock values.");
      }
      return {
        inventory_id: boundedId(supply.inventory_id, "supply inventory ID"),
        kind: supply.kind,
        location: boundedId(supply.location, "supply location"),
        ammo_points: ammoPoints,
        fuel_points: fuelPoints,
      };
    })
    : [];
  if (new Set(initialSupplies.map(({ inventory_id }) => inventory_id)).size !== initialSupplies.length) {
    throw new Error("The selected side's initial supply records repeat an identifier.");
  }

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
  if (schema === "cna-local-hotseat-view/v2") normalized.initial_supplies = initialSupplies;
  return normalized;
}

/** Validate and copy a deliberately small local hotseat handoff snapshot. */
export function parseHotseatSideView(value, requestedSide) {
  if (!SIDES.has(requestedSide)) throw new Error("Choose a side before loading a local snapshot.");
  if (!hasExactKeys(value, [
    "schema", "viewer_side", "phase", "started", "start_eligible", "own", "opponent_readiness",
  ])) {
    throw new Error("The selected file is not a supported hotseat-side snapshot.");
  }
  if (!HOTSEAT_VIEW_SCHEMAS.has(value.schema)) throw new Error("This hotseat snapshot uses an unsupported version.");
  if (!SIDES.has(value.viewer_side) || value.viewer_side !== requestedSide) {
    throw new Error("The snapshot side does not match the explicit local handoff selection.");
  }
  if (value.phase !== "session.setup" || value.started !== false || value.start_eligible !== false) {
    throw new Error("This snapshot is not an incomplete, Start-blocked setup view.");
  }
  const own = validateOwnState(value.own, requestedSide, value.schema);
  const opponent = value.opponent_readiness;
  if (!hasExactKeys(opponent, ["required", "recorded", "complete"]) ||
      !boundedCount(opponent.required) || !boundedCount(opponent.recorded) ||
      opponent.recorded > opponent.required ||
      typeof opponent.complete !== "boolean" ||
      opponent.complete !== (opponent.recorded === opponent.required)) {
    throw new Error("The coarse opponent-readiness summary is inconsistent.");
  }

  return {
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
