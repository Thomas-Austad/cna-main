export type SetupProgressBlocker =
  | "fixed_groups_pending"
  | "deployment_choices_pending"
  | "opening_supply_pending"
  | "setup_incomplete"
  | "start_blocked";

export type SetupProgressProjection = {
  schema: "cna-setup-progress/v1";
  status: "pending" | "started";
  fixed_groups: { verified: number; total: number };
  recorded_choice_count: number;
  blockers: SetupProgressBlocker[];
};

export function parseSetupProgressProjection(value: unknown): SetupProgressProjection;
export function setupProgressBlockerLabel(blocker: SetupProgressBlocker): string;
export const MAX_SETUP_PROGRESS_BYTES: number;
