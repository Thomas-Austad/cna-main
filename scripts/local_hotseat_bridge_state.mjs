export function sameHotseatBinding(left, right) {
  if (!left || !right || typeof left !== "object" || typeof right !== "object") return false;
  const keys = [
    "scenario_id", "mode", "contract_sha256", "bundle_id", "content_sha256", "source_commit",
    "source_tree", "policy_fingerprint", "snapshot_digest", "store_version",
  ];
  return keys.every((key) => Object.hasOwn(left, key) && Object.hasOwn(right, key) && left[key] === right[key])
    && Object.keys(left).length === keys.length && Object.keys(right).length === keys.length;
}

export function commandIsRecorded(view, command) {
  if (!view || view.viewer_side !== command?.actor || !view.own || !Array.isArray(view.own.requirements)) return false;
  if (command.schema === "cna-local-hotseat-command/v2") {
    return Array.isArray(command.splits) && command.splits.length > 0 && command.splits.every((split) =>
      view.own.requirements.some((entry) => entry.id === split.requirement_id && entry.recorded_value === split.value));
  }
  const requirement = view.own.requirements.find((entry) => entry.id === command.requirement_id);
  if (!requirement) return false;
  if (command.schema === "cna-local-hotseat-command/v1") {
    return requirement.recorded_value === command.value;
  }
  if (command.schema === "cna-local-hotseat-command/v3") {
    const value = command.location ?? command.distribution;
    return typeof value === "string" && requirement.recorded_value === value;
  }
  if (command.schema === "cna-local-hotseat-command/v4" || command.schema === "cna-local-hotseat-command/v5" || command.schema === "cna-local-hotseat-command/v6") {
    if (requirement.recorded_value !== command.location || !Array.isArray(command.unit_ids)) return false;
    if (command.operation === "fixed-opening-group-confirmation") {
      return (command.schema === "cna-local-hotseat-command/v4" || command.schema === "cna-local-hotseat-command/v6") && Array.isArray(view.own.fixed_groups) && view.own.fixed_groups.some((group) =>
        group.id === command.requirement_id && group.location === command.location &&
        (command.schema === "cna-local-hotseat-command/v6" ? (view.schema === "cna-local-hotseat-view/v16" || (view.schema === "cna-local-hotseat-view/v17" || (view.schema === "cna-local-hotseat-view/v18" || (view.schema === "cna-local-hotseat-view/v19" || (view.schema === "cna-local-hotseat-view/v20" || (view.schema === "cna-local-hotseat-view/v21" || (view.schema === "cna-local-hotseat-view/v22" || (view.schema === "cna-local-hotseat-view/v23" || (view.schema === "cna-local-hotseat-view/v24" || (view.schema === "cna-local-hotseat-view/v25" || (view.schema === "cna-local-hotseat-view/v26" || (view.schema === "cna-local-hotseat-view/v27" || (view.schema === "cna-local-hotseat-view/v28" || (view.schema === "cna-local-hotseat-view/v29" || (view.schema === "cna-local-hotseat-view/v30" || (view.schema === "cna-local-hotseat-view/v31" || (view.schema === "cna-local-hotseat-view/v32" || (view.schema === "cna-local-hotseat-view/v33" || (view.schema === "cna-local-hotseat-view/v34" || view.schema === "cna-local-hotseat-view/v35"))))))))))))))))))) && group.location_kind === command.location_kind : (group.location_kind ?? "fixed-hex") === "fixed-hex") &&
        Array.isArray(group.unit_ids) && group.unit_ids.length === command.unit_ids.length &&
        group.unit_ids.every((unitId, index) => unitId === command.unit_ids[index]));
    }
    return command.operation === "fixed-opening-unit-confirmation" && command.unit_ids.length === 1 &&
      Array.isArray(view.own.fixed_units) && view.own.fixed_units.some((unit) =>
        unit.requirement_id === command.requirement_id && unit.unit_id === command.unit_ids[0] &&
        unit.location === command.location && unit.recorded_value === command.location &&
        (command.schema === "cna-local-hotseat-command/v5"
          ? (view.schema === "cna-local-hotseat-view/v15" || (view.schema === "cna-local-hotseat-view/v16" || (view.schema === "cna-local-hotseat-view/v17" || (view.schema === "cna-local-hotseat-view/v18" || (view.schema === "cna-local-hotseat-view/v19" || (view.schema === "cna-local-hotseat-view/v20" || (view.schema === "cna-local-hotseat-view/v21" || (view.schema === "cna-local-hotseat-view/v22" || (view.schema === "cna-local-hotseat-view/v23" || (view.schema === "cna-local-hotseat-view/v24" || (view.schema === "cna-local-hotseat-view/v25" || (view.schema === "cna-local-hotseat-view/v26" || (view.schema === "cna-local-hotseat-view/v27" || (view.schema === "cna-local-hotseat-view/v28" || (view.schema === "cna-local-hotseat-view/v29" || (view.schema === "cna-local-hotseat-view/v30" || (view.schema === "cna-local-hotseat-view/v31" || (view.schema === "cna-local-hotseat-view/v32" || (view.schema === "cna-local-hotseat-view/v33" || (view.schema === "cna-local-hotseat-view/v34" || view.schema === "cna-local-hotseat-view/v35")))))))))))))))))))) && (unit.location_kind ?? "fixed-hex") === command.location_kind
          : (unit.location_kind ?? "fixed-hex") === "fixed-hex"));
  }
  return false;
}

/** Apply once, then distinguish a verified record, a verified rejection, and uncertain outcomes. */
export async function applyAndRefresh({ apply, refresh, beforeView, command }) {
  let applyError = null;
  try {
    await apply();
  } catch (error) {
    applyError = error;
  }
  let view;
  try {
    view = await refresh();
  } catch {
    return applyError
      ? { outcome: "unknown", error: "The command outcome is unknown. Reload the live view before continuing; do not retry this command." }
      : { outcome: "committed-needs-refresh", error: "The compiled runtime accepted the command, but the saved view could not be refreshed. Reload before continuing; do not repeat the command." };
  }
  const unchanged = sameHotseatBinding(view.session_binding, beforeView?.session_binding);
  if (applyError?.authoritativeRejection === true && unchanged) {
    return { outcome: "rejected", view, error: "The compiled runtime rejected the command. The saved session is unchanged." };
  }
  if (!unchanged && !commandIsRecorded(beforeView, command) && commandIsRecorded(view, command)) {
    return { outcome: "recorded", view };
  }
  return {
    outcome: "unknown",
    view,
    error: "The command outcome could not be verified. Reload the live view before continuing; do not retry this command.",
  };
}

/** Map a successful view or verified apply outcome onto its HTTP response. */
export function bridgeResponseStatus(path, result) {
  if (path === "/api/view") return result?.view ? 200 : 503;
  if (path === "/api/map-sheet") return result?.map ? 200 : 503;
  if (path === "/api/nearby") return result?.preview ? 200 : 503;
  return result?.outcome === "recorded" ? 200 : result?.outcome === "rejected" ? 409 : result?.outcome === "committed-needs-refresh" ? 202 : 503;
}
