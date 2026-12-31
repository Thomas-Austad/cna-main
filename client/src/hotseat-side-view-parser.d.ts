export type HotseatSide = "axis" | "cw";
export type PrintedChartCell =
  | { kind: "numeric"; value: number }
  | { kind: "printed"; value: string }
  | { kind: "blank" };

type HotseatSideViewBase = {
  viewer_side: HotseatSide;

  phase: "session.setup";
  started: false;
  start_eligible: false;
  own: {
    axis_free_placements?: {schema_version: number; kind: string; requirements: Array<{id:string;unit_id:string;source_pointer:string}>; cell_limits: Record<string,number>; sources: Array<{path:string;sha256:string}>} | null;
    opening_motorisation_distributions?: Array<{id:string;location:string;pool_points:number;previously_attached_points:number;distribution_points:number;prerequisites:Array<{id:string;value:string}>;recipients:Array<{unit_id:string;minimum_points:number;transport_toe_points:number;printed_cpa:number|string}>;allocations:null|Array<{unit_id:string;attached_points:number;transport_points:number;nontransport_attached_points:number}>}>;
    opening_fleet?: {id:string;confirmed:boolean;roster:Array<{ship:string;type:string;malta_option:string|null;port:string|null}>;first_sail:{game_turn:number;opstage:number};undamaged:boolean;may_fire_before_first_sail:boolean;ratings_status:string}|null;
    opening_capabilities?: Array<null|[number|string,number|null,number|null,number|null,number|null,number]>;
    opening_logistics?: {first_line_points:number;transport_points:number;nontransport_points:number;unattached_points:number;regular_supply_count:number;known_fuel_points:number;known_ammo_points:number;unknown_ammo_supply_count:number;dummy_supply_count:number;repair_count:number;no_extra_cargo_confirmed:boolean};
    opening_organisation?: {id:string;value:string;prerequisites:string[];confirmed:boolean;dispositions:null|Array<[number|string|null,number|null,string,boolean]>};
    opening_unit_registry?: {expected_units:number;confirmed_units:number;counter_strength:number;headquarters_own_component:number;unknown_strength:number;headquarters_own_component_not_applicable?:number;headquarters_own_component_not_applicable_ids?:string[];conditional_normal_one?:number;conditional_headquarters_ids?:string[];conditional_engineer_ids?:string[];explicit_active_relations:number;unresolved_active_relations:number;holding_box_units:number;legacy_seed_overlap:number};
    opening_completion?: {deployment_rows:Array<{row:number;requirements:string[];counter_count:number}>;counter_count:number;unresolved_toe:Array<{unit_id:string;reason:string}>;cargo:{id:string;value:string;prerequisites:string[];confirmed:boolean};repair:{id:string;value:string;facilities:Array<{location:string;location_kind:string;kind:string}>;confirmed:boolean};source_blockers:string[];recorded_deployment_rows:number;required_records:number;missing_records:string[];reserve_pending:string[];actual_state:{authoritative_unit_count:number;expected_regular_supply_count:number;recorded_regular_supply_count:number;expected_dummy_count:number;confirmed_dummy_count:number;unresolved_supply_rows:Array<{source_pointer:string;location:string;count:number;fuel_points:number;ammo_points:null;reason:string}>}};
    unattached_motorisation_pools?: {air_facility_exclusion:{source_pointer:string;points:number};pools:Array<{id:string;source_pointer:string;truck_counts:Record<string,number>;points:number;locations:string[];max_locations:number;cargo:string;allocations:null|Array<{location:string;points:number}>}>};
    remaining_motorisation_distributions?: Array<{id:string;location:string;locations:string[];location_requirement_id:string;recorded_location:string|null;pool_points:number;previously_attached_points:number;distribution_points:number;prerequisites:Array<{id:string;value?:string;values?:string[];recorded?:boolean}>;recipients:Array<{unit_id:string;minimum_points:number;transport_toe_points:number;printed_cpa:number|string}>;allocations:null|Array<{unit_id:string;attached_points:number;transport_points:number;nontransport_attached_points:number}>}>;
    opening_motorisation?: Array<{id:string;base_requirement_id:string;location:string;unit_id:string;truck_counts:Record<string,number>;pool_points:number;current_toe_points:number;printed_cpa:string|number;historical_battalion_priority:boolean;attached_points:number;transport_points:number;nontransport_attached_points:number;pending_points:number;confirmed:boolean}>;
    opening_toe_refinements?: Array<{unit_id:string;requirement_id:string;scope:string;basis:string;current_toe_points:number;printed_maximum_toe:number|string|null;component_limits:Array<{role:string;current:number;maximum:number|null}>;weapon_system_points:Array<{weapon_id:string;points:number}>;weapon_system_points_status:string;recorded_location:string|null;confirmed_current_toe_points:number|null}>;
    opening_toe?: Array<{unit_id:string;requirement_id:string;oa_pointer:string;id_code:string|null;printed_maximum_toe:number|string|null;printed_toe_mark:string|null;current_toe_points:number|null;basis:string;unresolved_reason:string|null;weapon_system_points:Array<{weapon_id:string;points:number}>;weapon_system_points_status:string;recorded_location:string|null;confirmed_current_toe_points:number|null}>;
    supplemental_fixed_rosters?: Array<{id:string;base_requirement_id:string;base_unit_ids:string[];location:string;source_pointer:string;members:Array<{unit_id:string;nominal_parent:string}>}>;
    alexandria_opening_placements?: {schema_version:number;kind:string;cell_limits:Record<string,number>;group:{id:string;source_pointer:string;members:Array<{unit_id:string;nominal_parent:string|null}>;locations:string[];conservative_sp_ceiling:number};marker:{id:string;source_pointer:string;kind:string;contents:Array<{weapon_id:string;toe_points:number}>;locations:string[];conservative_sp_ceiling:number};sources:Array<{path:string;sha256:string}>}|null;
    cairo_opening_placements?: {schema_version:number;kind:string;cell_limits:Record<string,number>;groups:Array<{id:string;source_pointer:string;members:Array<{unit_id:string;nominal_parent:string|null}>;locations:string[];conservative_sp_ceiling:number;source_status:string|null}>;sources:Array<{path:string;sha256:string}>}|null;
    saharan_opening_placement?: {schema_version:number;kind:string;id:string;source_pointer:string;members:Array<{unit_id:string;nominal_parent:string|null}>;center:string;radius:number;conservative_sp_ceiling:number;locations:string[];sources:Array<{path:string;sha256:string}>}|null;
    cw_free_placements?: {schema_version: number; kind: string; requirements: Array<{id:string;unit_id:string;source_pointer:string}>; cell_limits: Record<string,number>; sources: Array<{path:string;sha256:string}>} | null;
    opening_harbor?: { schema_version: 1; kind: "source-defined-opening-harbor"; hex_id: "C4807"; place_id: "tobruk"; port_efficiency_level: 2; blockship: {id: string; present: true}; source_pointer: string; oa_source_pointer: string; sources: Array<{path: string; sha256: string}> };
    required: number;
    recorded: number;
    requirements: Array<{
      id: string;
      allowed_values: string[];
      recorded_value: string | null;
    }>;
    fixed_groups: Array<{
      id: string;
      location: string;
      location_kind?: "fixed-hex" | "holding-box";
      oa_members?: Array<{ unit_id: string; assigned_parent: string | null; oa_source: { path: string; sha256: string; pointer: string } }>;
      unit_ids: string[];
      attachments?: Array<{ unit_id: string; attached_to: string; assigned_parent: string }>;
      opening_relationships?: Array<{
        unit_id: string;
        active_parent: string;
        scenario_relation: "attached" | "assigned";
        scenario_source_pointer: string;
        oa_assigned_parent: string | null;
        oa_source: { path: string; sha256: string; pointer: string };
      }>;
      starting_attachment_rule?: { reference: string; path: string; sha256: string } | null;
    }>;
    initial_units: Array<{
      unit_id: string;
      side: HotseatSide;
      nation: string;
      location: string;
      unit_type: string;
      current_toe_points: number;
      maximum_toe_points: number;
    }>;
    fixed_units?: Array<{
      requirement_id: string;
      unit_id: string;
      location_kind?: "holding-box";
      location: string;
      source_pointer: string;
      recorded_value: string | null;
    }>;
  initial_supplies?: Array<{
    inventory_id: string;
    kind: "regular-supply-unit";
    location: string;
    location_kind?: "holding-box";
    ammo_points: number;
    fuel_points: number;
  }>;
  conditional_opening_reserve_candidates?: Array<{
    candidate_id: string;
    owner: HotseatSide;
    state: "conditional";
    allocation_status: "unresolved" | "choice-recorded-unspent";
    unresolved_reason: string;
    selected_alternative: null | "tobruk-replacement-reserve";
    rule_reference: string;
    source_pointer: string;
    replacement_class: string;
    equipment_model: string;
    equipment_id_code: string;
    points: number;
    location: { kind: "named-place"; place_id: string; hex_id: string; terrain: string };
    trained: true;
    fuelled: true;
    active: false;
    alternatives: Array<{
      kind: string;
      points: number;
      points_per_recipient?: number;
      recipient_count?: number;
      composition_limits_ignored?: boolean;
      replacement_class?: string;
      trained?: boolean;
      fuelled?: boolean;
    }>;
    recipient_identities?: Array<{
      unit_id: string;
      side: "axis";
      owner: "it";
      id_code: string;
      identity_status: "verified-opening-recipient-identity-only";
      opening_status: "deployed";
      assigned_parent: null;
      current_strength_status: "not-derived";
      location_id: string;
      source_pointer: string;
      oa_formation_id: string;
    }>;
    source: {
      scenario_path: string;
      scenario_sha256: string;
      rule_path?: string;
      rule_sha256?: string;
      oa_path?: string;
      oa_sha256?: string;
      places_path: string;
      places_sha256: string;
      map_path: string;
      map_sha256: string;
    };
  }>;
  first_line_truck_splits?: Array<{
    requirement_id: string;
    group_id: string;
    location: string;
    truck_counts: Partial<Record<"light" | "medium" | "heavy", number>>;
    motorisation_points: number;
    recipients: Array<{
      unit_id: string;
      current_toe_points: number;
      current_toe_basis: "oa-n-mark-equals-maximum" | "oa-explicit-toe-lines";
      transport_basis: "foot-infantry-not-meharisti" | "gun-with-cpa-0-plus";
    }>;
    choices: Array<{
      value: string;
      allocations: Array<{ unit_id: string; motorisation_points: number }>;
    }>;
    recorded_value: string | null;
  }>;
    setup_coverage?: {
      single_unit_deployment_rows: number;
      single_unit_supported_rows: number;
      single_unit_uninterpreted_rows: number;
      verified_fixed_groups: number;
      complete: false;
      start_eligible: false;
    };
    readiness_reasons?: Array<{
      code: "modeled_opening_choice_pending" | "known_source_choice_unresolved" | "setup_coverage_unverified";
      reference_id: string | null;
    }>;
    opening_headquarters?: Array<{
      unit_id: string;
      side: "axis";
      nation: "it";
      location: string;
      source_pointer: string;
      scenario_scope: "headquarters-counter-only";
      characteristics: {
        id_code: string;
        reference: string;
        unit_type: "Headquarters";
        equivalent: "hq";
        echelon: string;
        cpa: PrintedChartCell;
        combat_ratings: Record<string, PrintedChartCell>;
        maximum_toe: PrintedChartCell;
        assignment_note: string;
      };
      organization: {
        assigned_parent: null;
        formation_id: string;
        included_unit_ids: string[];
        included_subordinate_unit_ids: string[];
      };
      strength: {
        status: "explicit-current";
        basis: "oa-explicit-toe-lines";
        current_toe_points: number;
        weapon_system_points: Array<{ weapon_id: string; points: number }>;
      };
      source: {
        scenario_path: string;
        scenario_sha256: string;
        oa_path: string;
        oa_sha256: string;
        characteristics_path: string;
        characteristics_sha256: string;
        map_path: string;
        map_sha256: string;
        places_path: string;
        places_sha256: string;
        rules: Array<{ reference: string; path: string; sha256: string }>;
      };
    }>;
    scheduled_opening_arrivals?: Array<{
      event_id: string;
      unit_id: string;
      game_turn: number;
      opstage: number;
      opening_location: string;
      opening_status: "opening_not_confirmed" | "confirmed_on_map_no_repeat_arrival";
      schedule_status: "not_applied";
      ruling_reference: "R-096";
    }>;
    player_supply_groups?: Array<{
      requirement_id: string;
      owner: HotseatSide;
      count: number;
      ammo_points: number;
      fuel_points: number;
      location_options: string[];
      distribution_options: string[];
      recorded_value: string | null;
    }>;
    opening_dummy_supply_groups?: Array<{
      requirement_id: string;
      owner: HotseatSide;
      count: number;
      kind: "dummy-supply-unit";
      non_spendable: true;
      location_options: string[];
      recorded_value: string | null;
      marker_ids: string[];
    }>;
  };
  opponent_readiness: { required: number; recorded: number; complete: boolean };
};

type HotseatSessionBinding = {
  scenario_id: string;
  mode: string;
  contract_sha256: string;
  bundle_id: string;
  content_sha256: string;
  source_commit: string;
  source_tree: string;
  policy_fingerprint: string;
  snapshot_digest: string;
  store_version: number;
};

export type HotseatSideView =
  | (HotseatSideViewBase & {
      schema: "cna-local-hotseat-view/v1";
      own: HotseatSideViewBase["own"];
    })
  | (HotseatSideViewBase & {
      schema: "cna-local-hotseat-view/v2";
      own: HotseatSideViewBase["own"] & {
        initial_supplies: Array<{
          inventory_id: string;
          kind: "regular-supply-unit";
          location: string;
          location_kind?: "holding-box";
          ammo_points: number;
          fuel_points: number;
        }>;
      };
    })
  | (HotseatSideViewBase & {
      schema: "cna-local-hotseat-view/v3";
      own: HotseatSideViewBase["own"] & {
        initial_supplies: NonNullable<HotseatSideViewBase["own"]["initial_supplies"]>;
        conditional_opening_reserve_candidates: NonNullable<HotseatSideViewBase["own"]["conditional_opening_reserve_candidates"]>;
      };
    })
  | (HotseatSideViewBase & {
      schema: "cna-local-hotseat-view/v4";
      own: HotseatSideViewBase["own"] & {
        initial_supplies: NonNullable<HotseatSideViewBase["own"]["initial_supplies"]>;
        conditional_opening_reserve_candidates: NonNullable<HotseatSideViewBase["own"]["conditional_opening_reserve_candidates"]>;
        first_line_truck_splits: NonNullable<HotseatSideViewBase["own"]["first_line_truck_splits"]>;
      };
    })
  | (HotseatSideViewBase & {
      schema: "cna-local-hotseat-view/v5";
      session_binding: HotseatSessionBinding;
      own: HotseatSideViewBase["own"] & {
        initial_supplies: NonNullable<HotseatSideViewBase["own"]["initial_supplies"]>;
        conditional_opening_reserve_candidates: NonNullable<HotseatSideViewBase["own"]["conditional_opening_reserve_candidates"]>;
        first_line_truck_splits: NonNullable<HotseatSideViewBase["own"]["first_line_truck_splits"]>;
      };
    })
  | (HotseatSideViewBase & {
      schema: "cna-local-hotseat-view/v6";
      session_binding: HotseatSessionBinding;
      own: HotseatSideViewBase["own"] & {
        initial_supplies: NonNullable<HotseatSideViewBase["own"]["initial_supplies"]>;
        conditional_opening_reserve_candidates: NonNullable<HotseatSideViewBase["own"]["conditional_opening_reserve_candidates"]>;
        first_line_truck_splits: NonNullable<HotseatSideViewBase["own"]["first_line_truck_splits"]>;
        setup_coverage: NonNullable<HotseatSideViewBase["own"]["setup_coverage"]>;
        readiness_reasons: NonNullable<HotseatSideViewBase["own"]["readiness_reasons"]>;
      };
    })
  | (HotseatSideViewBase & {
      schema: "cna-local-hotseat-view/v7";
      session_binding: HotseatSessionBinding;
      own: HotseatSideViewBase["own"] & {
        initial_supplies: NonNullable<HotseatSideViewBase["own"]["initial_supplies"]>;
        conditional_opening_reserve_candidates: NonNullable<HotseatSideViewBase["own"]["conditional_opening_reserve_candidates"]>;
        first_line_truck_splits: NonNullable<HotseatSideViewBase["own"]["first_line_truck_splits"]>;
        setup_coverage: NonNullable<HotseatSideViewBase["own"]["setup_coverage"]>;
        readiness_reasons: NonNullable<HotseatSideViewBase["own"]["readiness_reasons"]>;
        opening_headquarters: NonNullable<HotseatSideViewBase["own"]["opening_headquarters"]>;
      };
    })
  | (HotseatSideViewBase & {
      schema: "cna-local-hotseat-view/v8";
      session_binding: HotseatSessionBinding;
      own: HotseatSideViewBase["own"] & {
        fixed_groups: Array<{
          id: string;
          location: string;
          location_kind?: "fixed-hex" | "holding-box";
          oa_members?: HotseatSideViewBase["own"]["fixed_groups"][number]["oa_members"];
          unit_ids: string[];
          attachments: Array<{ unit_id: string; attached_to: string; assigned_parent: string }>;
        }>;
        initial_supplies: NonNullable<HotseatSideViewBase["own"]["initial_supplies"]>;
        conditional_opening_reserve_candidates: NonNullable<HotseatSideViewBase["own"]["conditional_opening_reserve_candidates"]>;
        first_line_truck_splits: NonNullable<HotseatSideViewBase["own"]["first_line_truck_splits"]>;
        setup_coverage: NonNullable<HotseatSideViewBase["own"]["setup_coverage"]>;
        readiness_reasons: NonNullable<HotseatSideViewBase["own"]["readiness_reasons"]>;
        opening_headquarters: NonNullable<HotseatSideViewBase["own"]["opening_headquarters"]>;
      };
    })
  | (HotseatSideViewBase & {
      schema: "cna-local-hotseat-view/v9";
      session_binding: HotseatSessionBinding;
      own: HotseatSideViewBase["own"] & {
        fixed_groups: Array<{
          id: string;
          location: string;
          location_kind?: "fixed-hex" | "holding-box";
          oa_members?: HotseatSideViewBase["own"]["fixed_groups"][number]["oa_members"];
          unit_ids: string[];
          attachments: Array<{ unit_id: string; attached_to: string; assigned_parent: string }>;
        }>;
        initial_supplies: NonNullable<HotseatSideViewBase["own"]["initial_supplies"]>;
        conditional_opening_reserve_candidates: NonNullable<HotseatSideViewBase["own"]["conditional_opening_reserve_candidates"]>;
        first_line_truck_splits: NonNullable<HotseatSideViewBase["own"]["first_line_truck_splits"]>;
        setup_coverage: NonNullable<HotseatSideViewBase["own"]["setup_coverage"]>;
        readiness_reasons: NonNullable<HotseatSideViewBase["own"]["readiness_reasons"]>;
        opening_headquarters: NonNullable<HotseatSideViewBase["own"]["opening_headquarters"]>;
        scheduled_opening_arrivals: NonNullable<HotseatSideViewBase["own"]["scheduled_opening_arrivals"]>;
      };
    })
  | (HotseatSideViewBase & {
      schema: "cna-local-hotseat-view/v10";
      session_binding: HotseatSessionBinding;
      own: HotseatSideViewBase["own"] & {
        fixed_groups: NonNullable<HotseatSideViewBase["own"]["fixed_groups"]>;
        initial_supplies: NonNullable<HotseatSideViewBase["own"]["initial_supplies"]>;
        conditional_opening_reserve_candidates: NonNullable<HotseatSideViewBase["own"]["conditional_opening_reserve_candidates"]>;
        first_line_truck_splits: NonNullable<HotseatSideViewBase["own"]["first_line_truck_splits"]>;
        setup_coverage: NonNullable<HotseatSideViewBase["own"]["setup_coverage"]>;
        readiness_reasons: NonNullable<HotseatSideViewBase["own"]["readiness_reasons"]>;
        opening_headquarters: NonNullable<HotseatSideViewBase["own"]["opening_headquarters"]>;
        scheduled_opening_arrivals: NonNullable<HotseatSideViewBase["own"]["scheduled_opening_arrivals"]>;
        player_supply_groups: NonNullable<HotseatSideViewBase["own"]["player_supply_groups"]>;
      };
    })
  | (HotseatSideViewBase & {
      schema: "cna-local-hotseat-view/v11";
      session_binding: HotseatSessionBinding;
      own: HotseatSideViewBase["own"] & {
        fixed_groups: NonNullable<HotseatSideViewBase["own"]["fixed_groups"]>;
        initial_supplies: NonNullable<HotseatSideViewBase["own"]["initial_supplies"]>;
        conditional_opening_reserve_candidates: NonNullable<HotseatSideViewBase["own"]["conditional_opening_reserve_candidates"]>;
        first_line_truck_splits: NonNullable<HotseatSideViewBase["own"]["first_line_truck_splits"]>;
        setup_coverage: NonNullable<HotseatSideViewBase["own"]["setup_coverage"]>;
        readiness_reasons: NonNullable<HotseatSideViewBase["own"]["readiness_reasons"]>;
        opening_headquarters: NonNullable<HotseatSideViewBase["own"]["opening_headquarters"]>;
        scheduled_opening_arrivals: NonNullable<HotseatSideViewBase["own"]["scheduled_opening_arrivals"]>;
        player_supply_groups: NonNullable<HotseatSideViewBase["own"]["player_supply_groups"]>;
        opening_dummy_supply_groups: NonNullable<HotseatSideViewBase["own"]["opening_dummy_supply_groups"]>;
      };
    })
  | (HotseatSideViewBase & {
      schema: "cna-local-hotseat-view/v12";
      session_binding: HotseatSessionBinding;
      own: HotseatSideViewBase["own"] & {
        fixed_groups: NonNullable<HotseatSideViewBase["own"]["fixed_groups"]>;
        initial_supplies: NonNullable<HotseatSideViewBase["own"]["initial_supplies"]>;
        conditional_opening_reserve_candidates: NonNullable<HotseatSideViewBase["own"]["conditional_opening_reserve_candidates"]>;
        first_line_truck_splits: NonNullable<HotseatSideViewBase["own"]["first_line_truck_splits"]>;
        setup_coverage: NonNullable<HotseatSideViewBase["own"]["setup_coverage"]>;
        readiness_reasons: NonNullable<HotseatSideViewBase["own"]["readiness_reasons"]>;
        opening_headquarters: NonNullable<HotseatSideViewBase["own"]["opening_headquarters"]>;
        scheduled_opening_arrivals: NonNullable<HotseatSideViewBase["own"]["scheduled_opening_arrivals"]>;
        player_supply_groups: NonNullable<HotseatSideViewBase["own"]["player_supply_groups"]>;
        opening_dummy_supply_groups: NonNullable<HotseatSideViewBase["own"]["opening_dummy_supply_groups"]>;
        opening_rail_terminal: {
          schema_version: 1;
          kind: "source-defined-operational-rail-terminal";
          status: "operational";
          place_id: "mersa-matruh";
          place_name: "Mersa Matruh";
          hex_id: "D3714";
          source_pointer: "/construction/railroad_ends";
          rule_reference: "CNA1979:60.7";
          source: {
            scenario_path: string;
            scenario_sha256: string;
            rule_path: string;
            rule_sha256: string;
            map_path: string;
            map_sha256: string;
            places_path: string;
            places_sha256: string;
          };
        };
      };
    })
  | (HotseatSideViewBase & {
      schema: "cna-local-hotseat-view/v13";
      session_binding: HotseatSessionBinding;
      own: HotseatSideViewBase["own"] & {
        fixed_groups: Array<{
          id: string;
          location: string;
          location_kind?: "fixed-hex" | "holding-box";
          oa_members?: HotseatSideViewBase["own"]["fixed_groups"][number]["oa_members"];
          unit_ids: string[];
          attachments: Array<{ unit_id: string; attached_to: string; assigned_parent: string }>;
          opening_relationships: NonNullable<HotseatSideViewBase["own"]["fixed_groups"][number]["opening_relationships"]>;
          starting_attachment_rule: NonNullable<HotseatSideViewBase["own"]["fixed_groups"][number]["starting_attachment_rule"]> | null;
        }>;
        initial_supplies: NonNullable<HotseatSideViewBase["own"]["initial_supplies"]>;
        conditional_opening_reserve_candidates: NonNullable<HotseatSideViewBase["own"]["conditional_opening_reserve_candidates"]>;
        first_line_truck_splits: NonNullable<HotseatSideViewBase["own"]["first_line_truck_splits"]>;
        setup_coverage: NonNullable<HotseatSideViewBase["own"]["setup_coverage"]>;
        readiness_reasons: NonNullable<HotseatSideViewBase["own"]["readiness_reasons"]>;
        opening_headquarters: NonNullable<HotseatSideViewBase["own"]["opening_headquarters"]>;
        scheduled_opening_arrivals: NonNullable<HotseatSideViewBase["own"]["scheduled_opening_arrivals"]>;
        player_supply_groups: NonNullable<HotseatSideViewBase["own"]["player_supply_groups"]>;
        opening_dummy_supply_groups: NonNullable<HotseatSideViewBase["own"]["opening_dummy_supply_groups"]>;
        opening_rail_terminal: NonNullable<HotseatSideViewBase["own"]["opening_rail_terminal"]> | null;
      };
    })
  | (HotseatSideViewBase & {
      schema: "cna-local-hotseat-view/v14" | "cna-local-hotseat-view/v15" | "cna-local-hotseat-view/v16" | "cna-local-hotseat-view/v17" | "cna-local-hotseat-view/v18" | "cna-local-hotseat-view/v19" | "cna-local-hotseat-view/v20" | "cna-local-hotseat-view/v21" | "cna-local-hotseat-view/v22" | "cna-local-hotseat-view/v23" | "cna-local-hotseat-view/v24" | "cna-local-hotseat-view/v25" | "cna-local-hotseat-view/v26" | "cna-local-hotseat-view/v27" | "cna-local-hotseat-view/v28" | "cna-local-hotseat-view/v29" | "cna-local-hotseat-view/v30" | "cna-local-hotseat-view/v31" | "cna-local-hotseat-view/v32" | "cna-local-hotseat-view/v33" | "cna-local-hotseat-view/v34" | "cna-local-hotseat-view/v35" | "cna-local-hotseat-view/v36" | "cna-local-hotseat-view/v37" | "cna-local-hotseat-view/v38" | "cna-local-hotseat-view/v39" | "cna-local-hotseat-view/v40";
      session_binding: HotseatSessionBinding;
      own: HotseatSideViewBase["own"] & {
        fixed_groups: Array<{
          id: string;
          location: string;
          location_kind?: "fixed-hex" | "holding-box";
          oa_members?: HotseatSideViewBase["own"]["fixed_groups"][number]["oa_members"];
          unit_ids: string[];
          attachments: Array<{ unit_id: string; attached_to: string; assigned_parent: string }>;
          opening_relationships: NonNullable<HotseatSideViewBase["own"]["fixed_groups"][number]["opening_relationships"]>;
          starting_attachment_rule: NonNullable<HotseatSideViewBase["own"]["fixed_groups"][number]["starting_attachment_rule"]> | null;
        }>;
        fixed_units: NonNullable<HotseatSideViewBase["own"]["fixed_units"]>;
        initial_supplies: NonNullable<HotseatSideViewBase["own"]["initial_supplies"]>;
        conditional_opening_reserve_candidates: NonNullable<HotseatSideViewBase["own"]["conditional_opening_reserve_candidates"]>;
        first_line_truck_splits: NonNullable<HotseatSideViewBase["own"]["first_line_truck_splits"]>;
        setup_coverage: NonNullable<HotseatSideViewBase["own"]["setup_coverage"]>;
        readiness_reasons: NonNullable<HotseatSideViewBase["own"]["readiness_reasons"]>;
        opening_headquarters: NonNullable<HotseatSideViewBase["own"]["opening_headquarters"]>;
        scheduled_opening_arrivals: NonNullable<HotseatSideViewBase["own"]["scheduled_opening_arrivals"]>;
        player_supply_groups: NonNullable<HotseatSideViewBase["own"]["player_supply_groups"]>;
        opening_dummy_supply_groups: NonNullable<HotseatSideViewBase["own"]["opening_dummy_supply_groups"]>;
        opening_rail_terminal: NonNullable<HotseatSideViewBase["own"]["opening_rail_terminal"]>;
      };
    });

export function parseHotseatSideView(value: unknown, requestedSide: HotseatSide): HotseatSideView;
export type RecordedFixedGroupExcerpt = {
  group_id: string;
  location: string;
  unit_ids: string[];
  truck_split:
    | { recorded: false }
    | {
        recorded: true;
        value: string;
        truck_counts: Partial<Record<"light" | "medium" | "heavy", number>>;
        motorisation_points: number;
        allocations: Array<{ unit_id: string; motorisation_points: number }>;
      }
    | null;
};
export function recordedFixedGroupExcerpts(snapshot: HotseatSideView): RecordedFixedGroupExcerpt[];
export function prepareFirstLineTruckCommand(
  snapshot: HotseatSideView,
  selectedSide: HotseatSide,
  requirementId: string,
  value: string,
  requestId: string,
): {
  schema: "cna-local-hotseat-command/v1";
  operation: "first-line-truck-split";
  session: HotseatSessionBinding;
  actor: HotseatSide;
  requirement_id: string;
  request_id: string;
  value: string;
};
export function preparePlayerSupplyGroupCommand(
  snapshot: HotseatSideView,
  selectedSide: HotseatSide,
  requirementId: string,
  placement: string,
  requestId: string,
): {
  schema: "cna-local-hotseat-command/v3";
  operation: "player-supply-group-location" | "player-supply-group-distribution";
  session: HotseatSessionBinding;
  actor: HotseatSide;
  requirement_id: string;
  request_id: string;
  location?: string;
  distribution?: string;
};
export function prepareOpeningDummySupplyGroupCommand(
  snapshot: HotseatSideView,
  selectedSide: HotseatSide,
  requirementId: string,
  location: string,
  requestId: string,
): {
  schema: "cna-local-hotseat-command/v1";
  operation: "opening-dummy-supply-group-location";
  session: HotseatSessionBinding;
  actor: HotseatSide;
  requirement_id: string;
  request_id: string;
  value: string;
};
export function prepareConditionalOpeningReserveCommand(
  snapshot: HotseatSideView,
  selectedSide: HotseatSide,
  candidateId: string,
  requestId: string,
): {
  schema: "cna-local-hotseat-command/v1";
  operation: "conditional-opening-reserve-choice";
  session: HotseatSessionBinding;
  actor: HotseatSide;
  requirement_id: string;
  request_id: string;
  value: "tobruk-replacement-reserve";
};
export function prepareFirstLineTruckBatchCommand(
  snapshot: HotseatSideView,
  selectedSide: HotseatSide,
  selectedValues: Record<string, string>,
  requestId: string,
): {
  schema: "cna-local-hotseat-command/v2";
  operation: "first-line-truck-splits";
  session: HotseatSessionBinding;
  actor: HotseatSide;
  request_id: string;
  splits: Array<{ requirement_id: string; value: string }>;
};
export function prepareFixedOpeningGroupCommand(
  snapshot: HotseatSideView,
  selectedSide: HotseatSide,
  requirementId: string,
  location: string,
  requestId: string,
): {
  schema: "cna-local-hotseat-command/v4" | "cna-local-hotseat-command/v6";
  location_kind?: "holding-box";
  operation: "fixed-opening-group-confirmation";
  session: HotseatSessionBinding;
  actor: HotseatSide;
  requirement_id: string;
  request_id: string;
  location: string;
  unit_ids: string[];
};
export function prepareFixedOpeningUnitCommand(
  snapshot: HotseatSideView,
  selectedSide: HotseatSide,
  requirementId: string,
  requestId: string,
): {
  schema: "cna-local-hotseat-command/v4" | "cna-local-hotseat-command/v5";
  operation: "fixed-opening-unit-confirmation";
  session: HotseatSessionBinding;
  actor: HotseatSide;
  requirement_id: string;
  request_id: string;
  location_kind?: "fixed-hex" | "holding-box";
  location: string;
  unit_ids: [string];
};
export function createHotseatReadGate(): {
  selectSide(side: HotseatSide | ""): void;
  beginRead(side: HotseatSide): { generation: number; side: HotseatSide };
  isCurrent(ticket: { generation: number; side: HotseatSide }): boolean;
};
export const MAX_HOTSEAT_VIEW_BYTES: number;

export function prepareAxisFreePlacementCommand(snapshot: HotseatSideView, side: HotseatSide, requirementId:string, value:string, requestId:string): Omit<ReturnType<typeof prepareFirstLineTruckCommand>,"operation"> & {operation:"axis-free-opening-placement" | "cw-free-opening-placement"};

export function prepareSaharanOpeningPlacementCommand(snapshot: HotseatSideView, value:string, requestId:string): Omit<ReturnType<typeof prepareFirstLineTruckCommand>,"operation"> & {operation:"saharan-opening-placement"};

export function prepareCairoOpeningPlacementCommand(snapshot: HotseatSideView, requirementId:string, value:string, requestId:string): Omit<ReturnType<typeof prepareFirstLineTruckCommand>,"operation"> & {operation:"cairo-opening-placement"};

export function prepareAlexandriaOpeningPlacementCommand(snapshot: HotseatSideView, requirementId:string, value:string, requestId:string): Omit<ReturnType<typeof prepareFirstLineTruckCommand>,"operation"> & {operation:"alexandria-opening-placement"};

export function prepareSupplementalFixedRosterCommand(snapshot: HotseatSideView, side:HotseatSide, requirementId:string, requestId:string): Omit<ReturnType<typeof prepareFirstLineTruckCommand>,"operation"> & {operation:"supplemental-fixed-roster-confirmation"};

export function prepareOpeningMotorisationCommand(snapshot:HotseatSideView, requirementId:string, requestId:string): Omit<ReturnType<typeof prepareFirstLineTruckCommand>,"operation"> & {operation:"opening-motorisation-confirmation"};

export function prepareMotorisationDistributionCommand(snapshot:HotseatSideView,side:HotseatSide,id:string,points:number[],requestId:string): Omit<ReturnType<typeof prepareFirstLineTruckCommand>,"operation"> & {operation:"opening-motorisation-distribution"};

export function prepareUnattachedMotorisationCommand(snapshot:HotseatSideView,side:HotseatSide,id:string,points:number[],requestId:string): Omit<ReturnType<typeof prepareFirstLineTruckCommand>,"operation"> & {operation:"unattached-motorisation-placement"};

export function prepareOpeningCompletionCommand(snapshot:HotseatSideView,side:HotseatSide,choice:"cargo"|"repair",requestId:string): Omit<ReturnType<typeof prepareFirstLineTruckCommand>,"operation"> & {operation:"opening-completion-confirmation"};

export function prepareOpeningOrganisationCommand(snapshot:HotseatSideView,side:HotseatSide,requestId:string): Omit<ReturnType<typeof prepareFirstLineTruckCommand>,"operation"> & {operation:"opening-completion-confirmation"};

export function prepareOpeningFleetCommand(snapshot:HotseatSideView,side:HotseatSide,value:string,requestId:string):ReturnType<typeof prepareOpeningCompletionCommand>;
