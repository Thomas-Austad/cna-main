export type HotseatSide = "axis" | "cw";

export type HotseatSideView = {
  schema: "cna-local-hotseat-view/v1";
  viewer_side: HotseatSide;
  phase: "session.setup";
  started: false;
  start_eligible: false;
  own: {
    required: number;
    recorded: number;
    requirements: Array<{
      id: string;
      allowed_values: string[];
      recorded_value: string | null;
    }>;
    fixed_groups: Array<{ id: string; location: string; unit_ids: string[] }>;
    initial_units: Array<{
      unit_id: string;
      side: HotseatSide;
      nation: string;
      location: string;
      unit_type: string;
      current_toe_points: number;
      maximum_toe_points: number;
    }>;
  };
  opponent_readiness: { required: number; recorded: number; complete: boolean };
};

export function parseHotseatSideView(value: unknown, requestedSide: HotseatSide): HotseatSideView;
export function createHotseatReadGate(): {
  selectSide(side: HotseatSide | ""): void;
  beginRead(side: HotseatSide): { generation: number; side: HotseatSide };
  isCurrent(ticket: { generation: number; side: HotseatSide }): boolean;
};
export const MAX_HOTSEAT_VIEW_BYTES: number;
