const PROJECTION_SCHEMA = "cna-setup-progress/v1";

const BLOCKER_LABELS = Object.freeze({
  fixed_groups_pending: "Fixed groups are still pending",
  deployment_choices_pending: "Deployment choices are still pending",
  opening_supply_pending: "Opening supply groups are still pending",
  setup_incomplete: "Setup has not been validated",
  start_blocked: "Start remains blocked",
});

function isRecord(value) {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function hasExactKeys(value, expected) {
  const actual = Object.keys(value).sort();
  const allowed = [...expected].sort();
  return actual.length === allowed.length && actual.every((key, index) => key === allowed[index]);
}

function boundedCount(value, maximum) {
  return Number.isSafeInteger(value) && value >= 0 && value <= maximum;
}

/** Validate and copy the deliberately small, versioned setup-progress projection. */
export function parseSetupProgressProjection(value) {
  if (!isRecord(value) || !hasExactKeys(value, ["schema", "status", "fixed_groups", "recorded_choice_count", "blockers"])) {
    throw new Error("The selected file is not a setup-progress export.");
  }
  if (value.schema !== PROJECTION_SCHEMA || (value.status !== "pending" && value.status !== "started")) {
    throw new Error("This setup-progress export uses an unsupported version or status.");
  }
  if (!isRecord(value.fixed_groups) || !hasExactKeys(value.fixed_groups, ["verified", "total"])) {
    throw new Error("The fixed-group summary is invalid.");
  }
  const { verified, total } = value.fixed_groups;
  if (!boundedCount(verified, 1000) || !boundedCount(total, 1000) || total === 0 || verified > total) {
    throw new Error("The fixed-group counts are invalid.");
  }
  if (!boundedCount(value.recorded_choice_count, 10000) || !Array.isArray(value.blockers) || value.blockers.length > 8) {
    throw new Error("The setup progress counts or blockers are invalid.");
  }
  if (value.blockers.some((item) => typeof item !== "string" || !Object.hasOwn(BLOCKER_LABELS, item))) {
    throw new Error("The export contains an unsupported blocker label.");
  }
  if (new Set(value.blockers).size !== value.blockers.length) {
    throw new Error("The export repeats a blocker label.");
  }
  if (value.status === "pending" && !value.blockers.includes("start_blocked")) {
    throw new Error("A pending setup export must keep Start blocked.");
  }
  if (value.status === "started" && value.blockers.includes("start_blocked")) {
    throw new Error("A started setup export cannot still report Start blocked.");
  }

  return {
    schema: PROJECTION_SCHEMA,
    status: value.status,
    fixed_groups: { verified, total },
    recorded_choice_count: value.recorded_choice_count,
    blockers: [...value.blockers],
  };
}

export function setupProgressBlockerLabel(blocker) {
  return BLOCKER_LABELS[blocker];
}

export const MAX_SETUP_PROGRESS_BYTES = 16 * 1024;
