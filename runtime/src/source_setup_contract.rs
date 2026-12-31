//! Run the fixed setup-contract verifier and retain only its validated result.
//!
//! This adapter deliberately uses the Python verifier already responsible for
//! source, catalog, ledger, and contract validation. It passes typed arguments
//! directly to a fixed interpreter and script path without a shell. The
//! returned value is not deserialized into a trusted policy until its shape,
//! selection, source binding, content-bundle identity, and contract digest are
//! checked again here.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use cna_clock::entities::{
    HexId, LocationNode, LocationNodeId, LocationNodeRegistry, NationId, RuntimeUnitId, SideId,
    UnitDefinitionId, UnitLocation, UnitRegistry, UnitState,
};
use cna_clock::event_log::{BundleIdentity, canonical_state_hash};
use serde::{Deserialize, Serialize};
use serde_json::Value;

const CONTRACT_VERSION: u64 = 1;
const CONTRACT_KIND: &str = "cna.setup.fixed-single-unit.v1";
const SELECTION_CONTRACT_VERSION: u64 = 2;
const SELECTION_CONTRACT_KIND: &str = "cna.setup.direct-fixed-single-unit-selection.v2";
const HOTSEAT_CONTRACT_VERSION: u64 = 10;
const HOTSEAT_CONTRACT_KIND: &str = "cna.setup.two-side-fixed-selection-groups-initial-units-supply-reserves-truck-splits-opening-hq-and-attachments.v10";
const LEGACY_HOTSEAT_V9_VERSION: u64 = 9;
const LEGACY_HOTSEAT_V9_KIND: &str = "cna.setup.two-side-fixed-selection-groups-initial-units-supply-reserves-truck-splits-and-opening-hq.v9";
const LEGACY_HOTSEAT_V8_VERSION: u64 = 8;
const LEGACY_HOTSEAT_V8_KIND: &str =
    "cna.setup.two-side-fixed-selection-groups-initial-units-supply-reserves-and-truck-splits.v8";
const LEGACY_HOTSEAT_V7_VERSION: u64 = 7;
const LEGACY_HOTSEAT_V7_KIND: &str =
    "cna.setup.two-side-fixed-selection-groups-initial-units-supply-and-conditional-reserves.v7";
const HOTSEAT_INITIAL_UNIT_STATE_SCHEMA_VERSION: u64 = 1;
const LEGACY_HOTSEAT_INITIAL_SUPPLY_STATE_SCHEMA_VERSION: u64 = 1;
const LEGACY_HOTSEAT_V10_INITIAL_SUPPLY_STATE_SCHEMA_VERSION: u64 = 2;
const LEGACY_HOTSEAT_V10_NAMED_SUPPLY_STATE_SCHEMA_VERSION: u64 = 3;
const LEGACY_HOTSEAT_V10_TRIPOLI_SUPPLY_STATE_SCHEMA_VERSION: u64 = 4;
const HOTSEAT_INITIAL_SUPPLY_STATE_SCHEMA_VERSION: u64 = 5;
const HOTSEAT_OPENING_HEADQUARTERS_SCHEMA_VERSION: u64 = 1;
const HOTSEAT_CONDITIONAL_RESERVE_SCHEMA_VERSION: u64 = 2;
const LEGACY_HOTSEAT_PLAYER_SUPPLY_GROUP_SCHEMA_VERSION: u64 = 1;
const HOTSEAT_PLAYER_SUPPLY_GROUP_SCHEMA_VERSION: u64 = 2;
const LEGACY_HOTSEAT_CONDITIONAL_RESERVE_SCHEMA_VERSION: u64 = 1;
const LEGACY_HOTSEAT_V6_VERSION: u64 = 6;
const LEGACY_HOTSEAT_V6_KIND: &str =
    "cna.setup.two-side-fixed-selection-groups-initial-units-and-supply.v6";
const LEGACY_HOTSEAT_V5_VERSION: u64 = 5;
const LEGACY_HOTSEAT_V5_KIND: &str =
    "cna.setup.two-side-fixed-selection-groups-and-initial-units.v5";
const LEGACY_HOTSEAT_V4_VERSION: u64 = 4;
const LEGACY_HOTSEAT_V4_KIND: &str = "cna.setup.two-side-fixed-selection-and-groups.v4";
const LEGACY_HOTSEAT_V3_VERSION: u64 = 3;
const LEGACY_HOTSEAT_V3_KIND: &str = "cna.setup.two-side-fixed-selection.v3";
const MODE_MATRIX_PATH: &str = "docs/planning/Product_Scope_Matrix.md";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SetupSide {
    Axis,
    Commonwealth,
}

impl SetupSide {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Axis => "axis",
            Self::Commonwealth => "cw",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedSetupContract {
    document: Value,
    scenario_id: String,
    side: SetupSide,
    deployment_index: usize,
    requirement_id: String,
    unit_id: String,
    location_id: String,
    contract_sha256: String,
    bundle_identity: BundleIdentity,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedSetupRequirement {
    id: String,
    unit_id: String,
    location_kind: String,
    location_id: String,
    source_pointer: String,
}

impl VerifiedSetupRequirement {
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn unit_id(&self) -> &str {
        &self.unit_id
    }

    pub fn location_id(&self) -> &str {
        &self.location_id
    }

    pub fn location_kind(&self) -> &str {
        &self.location_kind
    }

    pub fn source_pointer(&self) -> &str {
        &self.source_pointer
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedSetupSelection {
    document: Value,
    scenario_id: String,
    side: SetupSide,
    requirements: Vec<VerifiedSetupRequirement>,
    contract_sha256: String,
    bundle_identity: BundleIdentity,
    deployment_row_count: usize,
    uninterpreted_row_count: usize,
    ignored_fields: Vec<String>,
    coverage_kind: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedSetupHotseat {
    document: Value,
    scenario_id: String,
    mode: String,
    fixed_group_schema_version: Option<u64>,
    coverage_complete: bool,
    start_eligible: bool,
    selections: Vec<VerifiedSetupSelection>,
    groups: Vec<VerifiedSetupAtomicGroup>,
    contract_sha256: String,
    bundle_identity: BundleIdentity,
    map_cells: Vec<VerifiedMapCell>,
    initial_unit_state_schema_version: Option<u64>,
    initial_supply_state_schema_version: Option<u64>,
    initial_units: Vec<VerifiedInitialUnit>,
    initial_supplies: Vec<VerifiedInitialSupply>,
    conditional_opening_reserve_candidates: Vec<VerifiedConditionalOpeningReserveCandidate>,
    first_line_truck_splits: Vec<VerifiedFirstLineTruckSplit>,
    player_supply_groups: Vec<VerifiedPlayerSupplyGroup>,
    opening_dummy_supply_groups: Vec<VerifiedOpeningDummySupplyGroup>,
    opening_rail_terminal: Option<VerifiedOpeningRailTerminal>,
    opening_harbor: Option<VerifiedOpeningHarbor>,
    opening_headquarters: Vec<VerifiedOpeningHeadquarters>,
    scheduled_opening_arrivals: Vec<VerifiedScheduledOpeningArrival>,
    opening_initiative: Option<VerifiedOpeningInitiative>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct VerifiedScheduledOpeningArrival {
    pub(crate) event_id: String,
    pub(crate) side: String,
    pub(crate) unit_id: String,
    pub(crate) game_turn: u32,
    pub(crate) opstage: u8,
    pub(crate) setup_requirement_id: String,
    pub(crate) opening_location: String,
    pub(crate) ruling_reference: String,
}

/// Source-derived authority for the initial stage's first/second declaration.
/// It identifies the initiative holder but never preselects the declaration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VerifiedOpeningInitiative {
    pub scenario_id: String,
    pub mode: String,
    pub holder_side: String,
    pub opening_stage: OpeningInitiativePosition,
    pub fixed_through: OpeningInitiativePosition,
    pub source_path: String,
    pub source_sha256: String,
    pub source_pointer: String,
    pub contract_sha256: String,
    pub bundle_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpeningInitiativePosition {
    pub game_turn: u32,
    pub opstage: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VerifiedFirstLineTruckSplit {
    pub requirement_id: String,
    pub group_id: String,
    pub side: String,
    pub location: String,
    pub source_pointer: String,
    pub truck_counts: BTreeMap<String, u32>,
    pub motorisation_points: u32,
    pub recipients: Vec<VerifiedFirstLineTruckRecipient>,
    pub choices: Vec<VerifiedFirstLineTruckChoice>,
    pub rule_references: Vec<String>,
    pub source: VerifiedFirstLineTruckSource,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VerifiedFirstLineTruckRecipient {
    pub unit_id: String,
    pub current_toe_points: u32,
    pub current_toe_basis: String,
    pub transport_basis: String,
    pub historical_motorized_priority: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VerifiedFirstLineTruckChoice {
    pub value: String,
    pub allocations: Vec<VerifiedFirstLineTruckChoiceEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VerifiedFirstLineTruckChoiceEntry {
    pub unit_id: String,
    pub motorisation_points: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VerifiedFirstLineTruckSource {
    pub scenario_path: String,
    pub scenario_sha256: String,
    pub oa_path: String,
    pub oa_sha256: String,
    pub characteristics_path: String,
    pub characteristics_sha256: String,
    pub rules: Vec<VerifiedFirstLineTruckSourcePin>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VerifiedFirstLineTruckSourcePin {
    pub path: String,
    pub sha256: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HotseatFirstLineTruckSplits {
    schema_version: u64,
    kind: String,
    allocations: Vec<VerifiedFirstLineTruckSplit>,
    complete: bool,
    start_eligible: bool,
}

/// Source-verified but unselected opening reserve state. It remains conditional
/// until both legal branches can be checked against their actual recipients.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct VerifiedConditionalOpeningReserveCandidate {
    pub(crate) schema_version: u64,
    pub(crate) candidate_id: String,
    pub(crate) owner: String,
    pub(crate) state: String,
    pub(crate) allocation_status: String,
    pub(crate) unresolved_reason: String,
    pub(crate) selected_alternative: Option<String>,
    pub(crate) rule_reference: String,
    pub(crate) source_pointer: String,
    pub(crate) replacement_class: String,
    pub(crate) equipment_model: String,
    pub(crate) equipment_id_code: String,
    pub(crate) points: u32,
    pub(crate) location: VerifiedConditionalReserveLocation,
    pub(crate) trained: bool,
    pub(crate) fuelled: bool,
    pub(crate) active: bool,
    pub(crate) alternatives: Vec<VerifiedConditionalReserveAlternative>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) recipient_identities: Vec<VerifiedConditionalReserveRecipientIdentity>,
    pub(crate) source: VerifiedConditionalReserveSource,
}

/// A verified opening-unit identity eligible under §60.31's broad recipient
/// wording. This deliberately carries no current or maximum TOE values.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct VerifiedConditionalReserveRecipientIdentity {
    pub(crate) unit_id: String,
    pub(crate) side: String,
    pub(crate) owner: String,
    pub(crate) id_code: String,
    pub(crate) identity_status: String,
    pub(crate) opening_status: String,
    pub(crate) assigned_parent: Option<String>,
    pub(crate) current_strength_status: String,
    pub(crate) location_id: String,
    pub(crate) source_pointer: String,
    pub(crate) oa_formation_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct VerifiedConditionalReserveLocation {
    pub(crate) kind: String,
    pub(crate) place_id: String,
    pub(crate) hex_id: String,
    pub(crate) terrain: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct VerifiedConditionalReserveAlternative {
    pub(crate) kind: String,
    pub(crate) points: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) points_per_recipient: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) recipient_count: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) composition_limits_ignored: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) replacement_class: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) trained: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) fuelled: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct VerifiedConditionalReserveSource {
    pub(crate) scenario_path: String,
    pub(crate) scenario_sha256: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) rule_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) rule_sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) oa_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) oa_sha256: Option<String>,
    pub(crate) places_path: String,
    pub(crate) places_sha256: String,
    pub(crate) map_path: String,
    pub(crate) map_sha256: String,
}

/// A typed map cell resolved from the same verified content bundle as a
/// hotseat setup contract. This records authored map facts only; it does not
/// establish terrain legality, stacking, or unit readiness.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedMapCell {
    id: HexId,
    terrain: String,
    settlement: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct VerifiedPlayerSupplyGroup {
    pub(crate) requirement_id: String,
    pub(crate) owner: String,
    pub(crate) source_pointer: String,
    pub(crate) count: u32,
    pub(crate) ammo_points: u32,
    pub(crate) fuel_points: u32,
    pub(crate) location_options: Vec<String>,
    pub(crate) distribution_options: Vec<String>,
    pub(crate) source: VerifiedPlayerSupplyGroupSource,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct VerifiedPlayerSupplyGroupSource {
    pub(crate) scenario_path: String,
    pub(crate) scenario_sha256: String,
    pub(crate) map_path: String,
    pub(crate) map_sha256: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HotseatOpeningDummySupplyGroups {
    schema_version: u64,
    kind: String,
    groups: Vec<HotseatOpeningDummySupplyGroupDocument>,
    complete: bool,
    start_eligible: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HotseatOpeningDummySupplyGroupDocument {
    requirement_id: String,
    owner: String,
    source_pointer: String,
    count: u32,
    placement: Value,
    location_options: Vec<String>,
    source: HotseatOpeningDummySupplyGroupSourceDocument,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HotseatOpeningDummySupplyGroupSourceDocument {
    scenario_path: String,
    scenario_sha256: String,
    map_path: String,
    map_sha256: String,
    rule_references: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct VerifiedOpeningDummySupplyGroup {
    pub(crate) requirement_id: String,
    pub(crate) owner: String,
    pub(crate) source_pointer: String,
    pub(crate) count: u32,
    pub(crate) location_options: Vec<String>,
    pub(crate) scenario_sha256: String,
    pub(crate) map_sha256: String,
}

/// A source-derived typed starting unit. The current TOE count is distinct
/// from the characteristic chart's maximum, and this projection does not
/// establish terrain legality, stacking, or combat effects.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct VerifiedInitialUnit {
    state: UnitState,
    source_pointer: String,
    characteristics: VerifiedInitialCharacteristics,
    organization: VerifiedInitialOrganization,
    strength: VerifiedInitialStrength,
    weapon_system_points_status: VerifiedWeaponSystemPointsStatus,
    weapon_system_points: Vec<VerifiedInitialWeaponPoints>,
    source: VerifiedInitialUnitSource,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct VerifiedInitialCharacteristics {
    id_code: String,
    reference: String,
    unit_type: String,
    equivalent: String,
    maximum_toe_points: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct VerifiedInitialOrganization {
    chart_slots_filled: Vec<String>,
    infantry_type: String,
    assigned_parent: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct VerifiedInitialStrength {
    basis: VerifiedInitialStrengthBasis,
    current_toe_points: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum VerifiedInitialStrengthBasis {
    OaUnderstrengthMark,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum VerifiedWeaponSystemPointsStatus {
    NotDerived,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct VerifiedInitialWeaponPoints {
    pub(crate) weapon_id: String,
    pub(crate) points: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct VerifiedInitialUnitSource {
    oa_path: String,
    oa_sha256: String,
    characteristics_path: String,
    characteristics_sha256: String,
}

/// One source-derived opening regular-supply counter. It remains separate
/// from combat-unit state and holds only its authored starting stock/location.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct VerifiedInitialSupply {
    inventory_id: String,
    owner: String,
    kind: String,
    location: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    location_kind: Option<String>,
    place_id: String,
    place_kind: String,
    terrain: String,
    ammo_points: u32,
    fuel_points: u32,
    supply_limit: u32,
    source_pointer: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    source_group_count: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    source_group_index: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    forced_setup_rule: Option<String>,
    source: VerifiedInitialSupplySource,
}

/// A directly authored HQ-counter-only opening row. It is deliberately not a
/// `UnitState`: chart maximums can be printed conditional marks and the
/// explicit opening TOE is retained independently from those chart cells.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct VerifiedOpeningHeadquarters {
    pub(crate) unit_id: RuntimeUnitId,
    pub(crate) side: SideId,
    pub(crate) nation: NationId,
    pub(crate) location: HexId,
    pub(crate) source_pointer: String,
    pub(crate) id_code: String,
    pub(crate) characteristics_reference: String,
    pub(crate) echelon: String,
    pub(crate) cpa: PrintedCell,
    pub(crate) combat_ratings: BTreeMap<String, PrintedCell>,
    pub(crate) maximum_toe: PrintedCell,
    pub(crate) assignment_note: String,
    pub(crate) formation_id: String,
    pub(crate) current_toe_points: u32,
    pub(crate) weapon_system_points: Vec<VerifiedInitialWeaponPoints>,
    pub(crate) source: OpeningHeadquartersSource,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum PrintedCell {
    Numeric(i64),
    Printed(String),
    Blank,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OpeningHeadquartersSource {
    pub(crate) scenario_path: String,
    pub(crate) scenario_sha256: String,
    pub(crate) oa_path: String,
    pub(crate) oa_sha256: String,
    pub(crate) characteristics_path: String,
    pub(crate) characteristics_sha256: String,
    pub(crate) map_path: String,
    pub(crate) map_sha256: String,
    pub(crate) places_path: String,
    pub(crate) places_sha256: String,
    pub(crate) rules: Vec<(String, String, String)>,
}

impl VerifiedInitialSupply {
    pub(crate) fn inventory_id(&self) -> &str {
        &self.inventory_id
    }

    pub(crate) fn owner(&self) -> &str {
        &self.owner
    }

    pub(crate) fn kind(&self) -> &str {
        &self.kind
    }

    pub(crate) fn location(&self) -> &str {
        &self.location
    }

    pub(crate) fn location_kind(&self) -> &str {
        self.location_kind.as_deref().unwrap_or("hex")
    }

    pub(crate) fn place_kind(&self) -> &str {
        &self.place_kind
    }

    pub(crate) fn ammo_points(&self) -> u32 {
        self.ammo_points
    }

    pub(crate) fn fuel_points(&self) -> u32 {
        self.fuel_points
    }

    pub(crate) fn supply_limit(&self) -> u32 {
        self.supply_limit
    }

    pub(crate) fn source_pointer(&self) -> &str {
        &self.source_pointer
    }

    pub(crate) fn source_group_count(&self) -> Option<u32> {
        self.source_group_count
    }

    pub(crate) fn source_group_index(&self) -> Option<u32> {
        self.source_group_index
    }

    pub(crate) fn forced_setup_rule(&self) -> Option<&str> {
        self.forced_setup_rule.as_deref()
    }

    pub(crate) fn is_bound_to_contract(&self, contract: &serde_json::Map<String, Value>) -> bool {
        let Some(source) = contract.get("source") else {
            return false;
        };
        let Some(scenario_path) = source.get("path").and_then(Value::as_str) else {
            return false;
        };
        let Some(scenario_sha256) = source.get("sha256").and_then(Value::as_str) else {
            return false;
        };
        let selected_scenario = contract
            .get("selection")
            .and_then(|selection| selection.get("scenario_id"))
            .and_then(Value::as_str);
        let selected_mode = contract
            .get("selection")
            .and_then(|selection| selection.get("mode"))
            .and_then(Value::as_str);
        let Some(index_text) = self.source_pointer.strip_prefix(&format!(
            "/abstractions/air_and_logistics/replaces/{}/supply/",
            self.owner
        )) else {
            return false;
        };
        let Ok(index) = index_text.parse::<usize>() else {
            return false;
        };
        let group_count = self.source_group_count.unwrap_or(1);
        let group_index = self.source_group_index.unwrap_or(1);
        let group_metadata_is_valid =
            if self.source_group_count.is_none() && self.source_group_index.is_none() {
                self.forced_setup_rule.is_none()
            } else if self.location_kind() == "holding-box" {
                self.owner == "axis"
                    && selected_scenario == Some("scenario:grazianis-offensive")
                    && selected_mode == Some("land-only")
                    && self.location == "tripoli"
                    && self.place_id == "tripoli"
                    && self.place_kind == "holding-box"
                    && self.terrain == "off-map"
                    && self.supply_limit == 0
                    && self.source_group_count == Some(8)
                    && self
                        .source_group_index
                        .is_some_and(|index| (1..=8).contains(&index))
                    && self.forced_setup_rule.is_none()
            } else {
                self.source_group_count.is_some()
                    && self.source_group_index.is_some()
                    && (2..=5).contains(&group_count)
                    && group_index >= 1
                    && group_index <= group_count
                    && self.forced_setup_rule.as_deref()
                        == (group_count > self.supply_limit).then_some("CNA1979:59.65")
            };
        group_metadata_is_valid
            && self.inventory_id
                == format!(
                    "starting-supply-{}-replaces-{index}-{group_index}",
                    self.owner
                )
            && self.source.scenario_path == scenario_path
            && self.source.scenario_sha256 == scenario_sha256
            && self.source.places_path == "data/map/places.json"
            && is_lower_hex(&self.source.places_sha256, 64)
            && self.source.map_path == "data/map/hexes.json"
            && is_lower_hex(&self.source.map_sha256, 64)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct VerifiedInitialSupplySource {
    scenario_path: String,
    scenario_sha256: String,
    places_path: String,
    places_sha256: String,
    map_path: String,
    map_sha256: String,
}

impl VerifiedInitialUnit {
    pub(crate) fn state(&self) -> &UnitState {
        &self.state
    }

    pub(crate) fn maximum_toe_points(&self) -> u32 {
        self.characteristics.maximum_toe_points
    }

    pub(crate) fn unit_type(&self) -> &str {
        &self.characteristics.unit_type
    }

    pub(crate) fn current_toe_points(&self) -> u32 {
        self.strength.current_toe_points
    }

    pub(crate) fn source_pointer(&self) -> &str {
        &self.source_pointer
    }
}

impl VerifiedMapCell {
    pub fn id(&self) -> &HexId {
        &self.id
    }

    pub fn terrain(&self) -> &str {
        &self.terrain
    }
}

impl VerifiedSetupHotseat {
    pub fn scenario_id(&self) -> &str {
        &self.scenario_id
    }

    pub fn mode(&self) -> &str {
        &self.mode
    }

    /// Whether the verified source contract says all setup rows are covered.
    pub fn coverage_complete(&self) -> bool {
        self.coverage_complete
    }

    /// Whether the verified source contract permits Start.
    pub fn start_eligible(&self) -> bool {
        self.start_eligible
    }

    pub fn selections(&self) -> &[VerifiedSetupSelection] {
        &self.selections
    }

    pub fn groups(&self) -> &[VerifiedSetupAtomicGroup] {
        &self.groups
    }

    /// Schema version of the source-verified fixed-group extension, when present.
    pub fn fixed_group_schema_version(&self) -> Option<u64> {
        self.fixed_group_schema_version
    }

    pub fn contract_sha256(&self) -> &str {
        &self.contract_sha256
    }

    pub fn bundle_identity(&self) -> &BundleIdentity {
        &self.bundle_identity
    }

    pub fn map_cells(&self) -> &[VerifiedMapCell] {
        &self.map_cells
    }

    pub fn initial_unit_state_schema_version(&self) -> Option<u64> {
        self.initial_unit_state_schema_version
    }

    pub fn initial_supply_state_schema_version(&self) -> Option<u64> {
        self.initial_supply_state_schema_version
    }

    pub(crate) fn initial_units(&self) -> &[VerifiedInitialUnit] {
        &self.initial_units
    }

    pub(crate) fn initial_supplies(&self) -> &[VerifiedInitialSupply] {
        &self.initial_supplies
    }

    pub(crate) fn conditional_opening_reserve_candidates(
        &self,
    ) -> &[VerifiedConditionalOpeningReserveCandidate] {
        &self.conditional_opening_reserve_candidates
    }

    /// Whether this verified selection offers the explicit Tobruk reserve branch
    /// for the named owner and candidate. This does not activate the points.
    pub fn allows_tobruk_replacement_reserve(&self, candidate_id: &str, owner: &str) -> bool {
        self.conditional_opening_reserve_candidates
            .iter()
            .any(|candidate| {
                candidate.candidate_id == candidate_id
                    && candidate.owner == owner
                    && candidate.state == "conditional"
                    && candidate.allocation_status == "unresolved"
                    && candidate.selected_alternative.is_none()
                    && !candidate.active
                    && candidate.points == 2
                    && candidate.equipment_model == "Autoblinda 40"
                    && candidate.equipment_id_code == "WW"
                    && candidate.location.place_id == "tobruk"
                    && candidate.location.hex_id == "C4807"
                    && candidate.trained
                    && candidate.fuelled
                    && candidate
                        .alternatives
                        .iter()
                        .any(|alternative| alternative.kind == "tobruk-replacement-reserve")
            })
    }

    pub fn first_line_truck_splits(&self) -> &[VerifiedFirstLineTruckSplit] {
        &self.first_line_truck_splits
    }

    pub(crate) fn player_supply_groups(&self) -> &[VerifiedPlayerSupplyGroup] {
        &self.player_supply_groups
    }

    pub(crate) fn opening_dummy_supply_groups(&self) -> &[VerifiedOpeningDummySupplyGroup] {
        &self.opening_dummy_supply_groups
    }

    pub fn opening_harbor(&self) -> Option<&VerifiedOpeningHarbor> {
        self.opening_harbor.as_ref()
    }

    pub fn opening_rail_terminal(&self) -> Option<&VerifiedOpeningRailTerminal> {
        self.opening_rail_terminal.as_ref()
    }

    pub fn has_opening_dummy_supply_group_requirement(&self, requirement_id: &str) -> bool {
        self.opening_dummy_supply_groups
            .iter()
            .any(|group| group.requirement_id == requirement_id)
    }

    pub fn allows_opening_dummy_supply_group_location(
        &self,
        requirement_id: &str,
        side: &str,
        location: &str,
    ) -> bool {
        self.opening_dummy_supply_groups.iter().any(|group| {
            group.requirement_id == requirement_id
                && group.owner == side
                && group
                    .location_options
                    .iter()
                    .any(|option| option == location)
        })
    }

    pub fn has_player_supply_group_requirement(&self, requirement_id: &str) -> bool {
        self.player_supply_groups
            .iter()
            .any(|group| group.requirement_id == requirement_id)
    }

    /// Whether a typed whole-group opening supply choice is explicitly offered to its owner.
    pub fn allows_player_supply_group_location(
        &self,
        requirement_id: &str,
        owner: &str,
        location_id: &str,
    ) -> bool {
        self.player_supply_groups.iter().any(|group| {
            group.requirement_id == requirement_id
                && group.owner == owner
                && group
                    .location_options
                    .iter()
                    .any(|option| option == location_id)
                && group.distribution_options.is_empty()
        })
    }

    /// Whether one source-verified aggregate allocation is offered to its owner.
    pub fn allows_player_supply_group_distribution(
        &self,
        requirement_id: &str,
        owner: &str,
        distribution: &str,
    ) -> bool {
        self.player_supply_groups.iter().any(|group| {
            group.requirement_id == requirement_id
                && group.owner == owner
                && group
                    .distribution_options
                    .iter()
                    .any(|option| option == distribution)
        })
    }

    pub(crate) fn opening_headquarters(&self) -> &[VerifiedOpeningHeadquarters] {
        &self.opening_headquarters
    }

    pub(crate) fn scheduled_opening_arrivals(&self) -> &[VerifiedScheduledOpeningArrival] {
        &self.scheduled_opening_arrivals
    }

    pub fn opening_initiative(&self) -> Option<&VerifiedOpeningInitiative> {
        self.opening_initiative.as_ref()
    }

    pub fn has_axis_free_requirement(&self, id: &str) -> bool {
        self.document
            .get("axis_free_placements")
            .and_then(|p| p["requirements"].as_array())
            .is_some_and(|rs| rs.iter().any(|r| r["id"] == id))
    }

    pub fn has_cw_free_requirement(&self, id: &str) -> bool {
        self.document
            .get("cw_free_placements")
            .and_then(|p| p["requirements"].as_array())
            .is_some_and(|rs| rs.iter().any(|r| r["id"] == id))
    }

    pub fn has_saharan_requirement(&self, id: &str) -> bool {
        self.document
            .get("saharan_opening_placement")
            .is_some_and(|g| g["id"] == id)
    }

    pub fn has_cairo_requirement(&self, id: &str) -> bool {
        self.document
            .get("cairo_opening_placements")
            .and_then(|g| g["groups"].as_array())
            .is_some_and(|gs| gs.iter().any(|g| g["id"] == id))
    }

    pub fn has_alexandria_requirement(&self, id: &str) -> bool {
        self.document
            .get("alexandria_opening_placements")
            .is_some_and(|p| ["group", "marker"].iter().any(|k| p[*k]["id"] == id))
    }

    pub fn has_opening_completion_requirement(&self, id: &str) -> bool {
        self.document
            .get("opening_fleet")
            .is_some_and(|p| p["id"] == id)
            || self.document.get("opening_organisation").is_some_and(|p| {
                ["axis", "cw"]
                    .iter()
                    .any(|side| p["by_side"][*side]["id"] == id)
            })
            || self.document.get("opening_completion").is_some_and(|p| {
                ["axis", "cw"].iter().any(|side| {
                    ["cargo", "repair"]
                        .iter()
                        .any(|key| p["by_side"][*side][*key]["id"] == id)
                })
            })
    }
    pub fn has_unattached_motorisation(&self, id: &str) -> bool {
        self.document
            .get("unattached_motorisation_pools")
            .is_some_and(|p| {
                ["axis", "cw"].iter().any(|side| {
                    p["by_side"][*side]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|r| r["id"] == id)
                })
            })
    }
    pub fn has_motorisation_distribution(&self, id: &str) -> bool {
        [
            "opening_motorisation_distributions",
            "remaining_motorisation_distributions",
        ]
        .into_iter()
        .filter_map(|key| self.document.get(key))
        .any(|p| {
            ["axis", "cw"].iter().any(|side| {
                p["by_side"][*side]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|r| r["id"] == id)
            })
        })
    }
    pub fn has_motorisation_requirement(&self, id: &str) -> bool {
        self.document.get("opening_motorisation").is_some_and(|p| {
            p["by_side"]["cw"]
                .as_array()
                .unwrap()
                .iter()
                .any(|r| r["id"] == id)
        })
    }

    pub fn has_supplemental_roster_requirement(&self, id: &str) -> bool {
        self.document
            .get("supplemental_fixed_rosters")
            .is_some_and(|p| {
                ["axis", "cw"].iter().any(|side| {
                    p["by_side"][*side]
                        .as_array()
                        .is_some_and(|gs| gs.iter().any(|g| g["id"] == id))
                })
            })
    }

    pub(crate) fn document(&self) -> &Value {
        &self.document
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedSetupAtomicGroup {
    id: String,
    side: SetupSide,
    unit_ids: Vec<String>,
    location_id: String,
    location_kind: String,
    oa_members: Option<serde_json::Value>,
    ignored_fields: Vec<String>,
    attachments: Vec<VerifiedSetupAttachment>,
    opening_relationships: Vec<VerifiedSetupOpeningRelationship>,
    starting_attachment_rule: Option<VerifiedStartingAttachmentRule>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct VerifiedSetupAttachment {
    pub(crate) unit_id: String,
    pub(crate) attached_to: String,
    pub(crate) assigned_parent: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct VerifiedSetupOpeningRelationship {
    pub(crate) unit_id: String,
    pub(crate) active_parent: String,
    pub(crate) scenario_relation: String,
    pub(crate) scenario_source_pointer: String,
    pub(crate) oa_assigned_parent: Option<String>,
    pub(crate) oa_source: VerifiedSetupSourcePointer,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct VerifiedSetupSourcePointer {
    pub(crate) path: String,
    pub(crate) sha256: String,
    pub(crate) pointer: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct VerifiedStartingAttachmentRule {
    pub(crate) reference: String,
    pub(crate) path: String,
    pub(crate) sha256: String,
}

pub(crate) fn is_retained_hq_row(scenario_id: &str, mode: &str, side: &str, row: u64) -> bool {
    scenario_id == "scenario:grazianis-offensive"
        && mode == "land-only"
        && matches!(
            (side, row),
            ("axis", 4 | 9 | 10 | 20) | ("cw", 8) | ("cw", 9)
        )
}

pub(crate) fn valid_retained_hq_members(
    id: &str,
    location: &str,
    unit_ids: &[String],
    members: &serde_json::Value,
    effective: bool,
) -> bool {
    const EXPECTED: &str = r#"{"setup.axis.deployment.4.group.location":{"location":"C3919","side":"axis","members":[{"unit_id":"unit:it:aresca-1st-regt-hq","assigned_parent":"unit:it:libyan-tank-command-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/4/units/1"}},{"unit_id":"unit:it:xxil-tank-bn","assigned_parent":"unit:it:aresca-1st-regt-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/4/units/2"}}]},"setup.cw.deployment.8.group.location":{"location":"D3612","side":"cw","members":[{"unit_id":"unit:cw:7th-armored-div-hq","assigned_parent":null,"oa_source":{"path":"data/oa/cw.json","sha256":"456fce8a1e2917cb3ad2488ba8cde5f5f418a8bd08190fdf0e25c70202fdebe2","pointer":"/formations/0/units/0"}},{"unit_id":"unit:cw:4th-armored-bde-hq","assigned_parent":"unit:cw:7th-armored-div-hq","oa_source":{"path":"data/oa/cw.json","sha256":"456fce8a1e2917cb3ad2488ba8cde5f5f418a8bd08190fdf0e25c70202fdebe2","pointer":"/formations/0/units/1"}},{"unit_id":"unit:cw:6-rtr","assigned_parent":"unit:cw:4th-armored-bde-hq","oa_source":{"path":"data/oa/cw.json","sha256":"456fce8a1e2917cb3ad2488ba8cde5f5f418a8bd08190fdf0e25c70202fdebe2","pointer":"/formations/0/units/2"}},{"unit_id":"unit:cw:7-hus","assigned_parent":"unit:cw:4th-armored-bde-hq","oa_source":{"path":"data/oa/cw.json","sha256":"456fce8a1e2917cb3ad2488ba8cde5f5f418a8bd08190fdf0e25c70202fdebe2","pointer":"/formations/0/units/3"}},{"unit_id":"unit:cw:7th-armored-bde-hq","assigned_parent":"unit:cw:7th-armored-div-hq","oa_source":{"path":"data/oa/cw.json","sha256":"456fce8a1e2917cb3ad2488ba8cde5f5f418a8bd08190fdf0e25c70202fdebe2","pointer":"/formations/0/units/4"}},{"unit_id":"unit:cw:8-hus","assigned_parent":"unit:cw:7th-armored-bde-hq","oa_source":{"path":"data/oa/cw.json","sha256":"456fce8a1e2917cb3ad2488ba8cde5f5f418a8bd08190fdf0e25c70202fdebe2","pointer":"/formations/0/units/6"}},{"unit_id":"unit:cw:7-spt-hq","assigned_parent":"unit:cw:7th-armored-div-hq","oa_source":{"path":"data/oa/cw.json","sha256":"456fce8a1e2917cb3ad2488ba8cde5f5f418a8bd08190fdf0e25c70202fdebe2","pointer":"/formations/0/units/7"}}]},"setup.cw.deployment.9.group.location":{"location":"D3615","side":"cw","members":[{"unit_id":"unit:cw:4-in-hq","assigned_parent":null,"oa_source":{"path":"data/oa/cw.json","sha256":"456fce8a1e2917cb3ad2488ba8cde5f5f418a8bd08190fdf0e25c70202fdebe2","pointer":"/formations/1/units/0"}},{"unit_id":"unit:cw:5-in-hq","assigned_parent":"unit:cw:4-in-hq","oa_source":{"path":"data/oa/cw.json","sha256":"456fce8a1e2917cb3ad2488ba8cde5f5f418a8bd08190fdf0e25c70202fdebe2","pointer":"/formations/1/units/1"}},{"unit_id":"unit:cw:1-rfslr","assigned_parent":"unit:cw:5-in-hq","oa_source":{"path":"data/oa/cw.json","sha256":"456fce8a1e2917cb3ad2488ba8cde5f5f418a8bd08190fdf0e25c70202fdebe2","pointer":"/formations/1/units/2"}},{"unit_id":"unit:cw:3-1-pjb","assigned_parent":"unit:cw:5-in-hq","oa_source":{"path":"data/oa/cw.json","sha256":"456fce8a1e2917cb3ad2488ba8cde5f5f418a8bd08190fdf0e25c70202fdebe2","pointer":"/formations/1/units/3"}},{"unit_id":"unit:cw:4-6-rajrf","assigned_parent":"unit:cw:5-in-hq","oa_source":{"path":"data/oa/cw.json","sha256":"456fce8a1e2917cb3ad2488ba8cde5f5f418a8bd08190fdf0e25c70202fdebe2","pointer":"/formations/1/units/4"}},{"unit_id":"unit:cw:11-in-hq","assigned_parent":"unit:cw:4-in-hq","oa_source":{"path":"data/oa/cw.json","sha256":"456fce8a1e2917cb3ad2488ba8cde5f5f418a8bd08190fdf0e25c70202fdebe2","pointer":"/formations/1/units/9"}},{"unit_id":"unit:cw:2-cmrn","assigned_parent":"unit:cw:11-in-hq","oa_source":{"path":"data/oa/cw.json","sha256":"456fce8a1e2917cb3ad2488ba8cde5f5f418a8bd08190fdf0e25c70202fdebe2","pointer":"/formations/1/units/10"}},{"unit_id":"unit:cw:1-6-rajrf","assigned_parent":"unit:cw:11-in-hq","oa_source":{"path":"data/oa/cw.json","sha256":"456fce8a1e2917cb3ad2488ba8cde5f5f418a8bd08190fdf0e25c70202fdebe2","pointer":"/formations/1/units/11"}},{"unit_id":"unit:cw:4-7-rajpt","assigned_parent":"unit:cw:11-in-hq","oa_source":{"path":"data/oa/cw.json","sha256":"456fce8a1e2917cb3ad2488ba8cde5f5f418a8bd08190fdf0e25c70202fdebe2","pointer":"/formations/1/units/12"}},{"unit_id":"unit:cw:1-cih","assigned_parent":"unit:cw:4-in-hq","oa_source":{"path":"data/oa/cw.json","sha256":"456fce8a1e2917cb3ad2488ba8cde5f5f418a8bd08190fdf0e25c70202fdebe2","pointer":"/formations/1/units/13"}},{"unit_id":"unit:cw:25-fld","assigned_parent":"unit:cw:4-in-hq","oa_source":{"path":"data/oa/cw.json","sha256":"456fce8a1e2917cb3ad2488ba8cde5f5f418a8bd08190fdf0e25c70202fdebe2","pointer":"/formations/1/units/15"}}]},"setup.axis.deployment.9.group.location":{"location":"C4321","side":"axis","members":[{"unit_id":"unit:it:trivioli-2nd-regt-hq","assigned_parent":"unit:it:libyan-tank-command-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/4/units/6"}},{"unit_id":"unit:it:xxl-tank-bn","assigned_parent":"unit:it:trivioli-2nd-regt-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/4/units/8"}},{"unit_id":"unit:it:lxl-tank-bn","assigned_parent":"unit:it:trivioli-2nd-regt-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/4/units/9"}},{"unit_id":"unit:it:lxil-tank-bn","assigned_parent":"unit:it:trivioli-2nd-regt-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/4/units/10"}},{"unit_id":"unit:it:30th-gaf-s-di-c-hq","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/21/units/0"}},{"unit_id":"unit:it:i-30-gaf-s-di-c-bn","assigned_parent":"unit:it:30th-gaf-s-di-c-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/21/units/1"}},{"unit_id":"unit:it:ii-30-gaf-s-di-c-bn","assigned_parent":"unit:it:30th-gaf-s-di-c-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/21/units/2"}},{"unit_id":"unit:it:iii-30-gaf-s-di-c-bn","assigned_parent":"unit:it:30th-gaf-s-di-c-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/21/units/3"}},{"unit_id":"unit:it:vec-machinegun-bn","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/21/units/4"}},{"unit_id":"unit:it:30-gaf-antitank-bn","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/21/units/5"}},{"unit_id":"unit:it:8th-gaf-s-di-c-arty-regt","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/21/units/6"}},{"unit_id":"unit:it:9th-gaf-s-di-c-arty-regt","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/21/units/7"}},{"unit_id":"unit:it:10th-gaf-s-di-c-arty-regt","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/21/units/8"}},{"unit_id":"unit:it:v-coastal-defense-arty-group","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/21/units/9"}},{"unit_id":"unit:it:xvii-anti-air-group","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/21/units/10"}}]},"setup.axis.deployment.10.group.location":{"location":"C4807","side":"axis","members":[{"unit_id":"unit:it:libyan-tank-command-hq","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/4/units/0"}},{"unit_id":"unit:it:31st-gaf-s-di-c-hq","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/20/units/0"}},{"unit_id":"unit:it:i-31-gaf-s-di-c-bn","assigned_parent":"unit:it:31st-gaf-s-di-c-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/20/units/1"}},{"unit_id":"unit:it:ii-31-gaf-s-di-c-bn","assigned_parent":"unit:it:31st-gaf-s-di-c-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/20/units/2"}},{"unit_id":"unit:it:iii-31-gaf-s-di-c-bn","assigned_parent":"unit:it:31st-gaf-s-di-c-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/20/units/3"}},{"unit_id":"unit:it:32nd-gaf-s-di-c-hq","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/20/units/4"}},{"unit_id":"unit:it:i-32-gaf-s-di-c-bn","assigned_parent":"unit:it:32nd-gaf-s-di-c-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/20/units/5"}},{"unit_id":"unit:it:ii-32-gaf-s-di-c-bn","assigned_parent":"unit:it:32nd-gaf-s-di-c-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/20/units/6"}},{"unit_id":"unit:it:iii-32-gaf-s-di-c-bn","assigned_parent":"unit:it:32nd-gaf-s-di-c-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/20/units/7"}},{"unit_id":"unit:it:marine-regimental-hq","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/20/units/8"}},{"unit_id":"unit:it:1st-marine-bn","assigned_parent":"unit:it:marine-regimental-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/20/units/9"}},{"unit_id":"unit:it:2nd-marine-bn","assigned_parent":"unit:it:marine-regimental-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/20/units/10"}},{"unit_id":"unit:it:3rd-marine-bn","assigned_parent":"unit:it:marine-regimental-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/20/units/11"}},{"unit_id":"unit:it:xxxi-libyan-coast-def-bn","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/20/units/12"}},{"unit_id":"unit:it:5th-artiglieri-regt","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/20/units/13"}},{"unit_id":"unit:it:6th-artiglieri-regt","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/20/units/14"}},{"unit_id":"unit:it:7th-artiglieri-regt","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/20/units/15"}},{"unit_id":"unit:it:1st-tobruk-cd-arty-group","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/20/units/16"}},{"unit_id":"unit:it:2nd-tobruk-cd-arty-group","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/20/units/17"}},{"unit_id":"unit:it:3rd-tobruk-cd-arty-group","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/20/units/18"}},{"unit_id":"unit:it:4th-tobruk-cd-arty-group","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/20/units/19"}},{"unit_id":"unit:it:5th-tobruk-cd-arty-group","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/20/units/20"}},{"unit_id":"unit:it:tobruk-light-aa-bn","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/20/units/21"}}]},"setup.axis.deployment.20.group.location":{"location":"A4130","side":"axis","members":[{"unit_id":"unit:it:soluch-garrison-at-coy","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/24/units/5"}},{"unit_id":"unit:it:soluch-garrison-arty-regt","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/24/units/6"}},{"unit_id":"unit:it:x-corps-artillery-regt","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/28/units/21"}}]}}"#;
    let mut expected: serde_json::Value =
        serde_json::from_str(EXPECTED).expect("static retained OA roster");
    if effective {
        for id in [
            "setup.axis.deployment.9.group.location",
            "setup.axis.deployment.10.group.location",
        ] {
            expected[id]["members"]
                .as_array_mut()
                .unwrap()
                .retain(|row| {
                    !matches!(
                        row["unit_id"].as_str(),
                        Some("unit:it:xvii-anti-air-group" | "unit:it:tobruk-light-aa-bn")
                    )
                });
        }
    }
    let Some(entry) = expected.get(id) else {
        return false;
    };
    entry["location"] == location
        && &entry["members"] == members
        && members.as_array().is_some_and(|rows| {
            rows.iter()
                .map(|row| row["unit_id"].as_str().unwrap())
                .eq(unit_ids.iter().map(String::as_str))
        })
}

pub(crate) fn valid_tripoli_group_members(
    unit_ids: &[String],
    members: &serde_json::Value,
) -> bool {
    const EXPECTED: &str = r#"[{"unit_id":"unit:it:2nd-ccnn-div-hq","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/29/units/0"}},{"unit_id":"unit:it:238th-legion-hq","assigned_parent":"unit:it:2nd-ccnn-div-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/29/units/1"}},{"unit_id":"unit:it:138th-infantry-bn","assigned_parent":"unit:it:238th-legion-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/29/units/2"}},{"unit_id":"unit:it:140th-infantry-bn","assigned_parent":"unit:it:238th-legion-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/29/units/3"}},{"unit_id":"unit:it:145th-infantry-bn","assigned_parent":"unit:it:238th-legion-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/29/units/4"}},{"unit_id":"unit:it:231st-legion-hq","assigned_parent":"unit:it:2nd-ccnn-div-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/29/units/5"}},{"unit_id":"unit:it:131st-infantry-bn","assigned_parent":"unit:it:231st-legion-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/29/units/6"}},{"unit_id":"unit:it:132nd-infantry-bn","assigned_parent":"unit:it:231st-legion-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/29/units/7"}},{"unit_id":"unit:it:135th-infantry-bn","assigned_parent":"unit:it:231st-legion-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/29/units/8"}},{"unit_id":"unit:it:202nd-machinegun-bn","assigned_parent":"unit:it:2nd-ccnn-div-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/29/units/9"}},{"unit_id":"unit:it:202nd-artillery-regt","assigned_parent":"unit:it:2nd-ccnn-div-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/29/units/10"}},{"unit_id":"unit:it:202nd-engineer-bn","assigned_parent":"unit:it:2nd-ccnn-div-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/29/units/11"}},{"unit_id":"unit:it:202nd-bersaglieri-mitrg-coy","assigned_parent":"unit:it:2nd-ccnn-div-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/29/units/12"}},{"unit_id":"unit:it:250th-legion-hq","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/31/units/0"}},{"unit_id":"unit:it:81st-infantry-bn","assigned_parent":"unit:it:250th-legion-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/31/units/1"}},{"unit_id":"unit:it:156th-infantry-bn","assigned_parent":"unit:it:250th-legion-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/31/units/2"}},{"unit_id":"unit:it:158th-infantry-bn","assigned_parent":"unit:it:250th-legion-hq","oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/31/units/3"}},{"unit_id":"unit:it:203rd-machinegun-bn","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/31/units/4"}},{"unit_id":"unit:it:214th-artillery-regt","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/31/units/5"}},{"unit_id":"unit:it:203rd-engineer-bn","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/31/units/6"}},{"unit_id":"unit:it:xxii-corps-artillery-regt","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/28/units/23"}},{"unit_id":"unit:it:xxiii-corps-artillery-regt","assigned_parent":null,"oa_source":{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c","pointer":"/formations/28/units/24"}}]"#;
    let expected: serde_json::Value =
        serde_json::from_str(EXPECTED).expect("static Tripoli roster");
    members == &expected
        && expected.as_array().is_some_and(|rows| {
            rows.iter()
                .map(|row| row["unit_id"].as_str().unwrap())
                .eq(unit_ids.iter().map(String::as_str))
        })
}

impl VerifiedSetupAtomicGroup {
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn side(&self) -> SetupSide {
        self.side
    }

    pub fn unit_ids(&self) -> &[String] {
        &self.unit_ids
    }

    pub fn location_id(&self) -> &str {
        &self.location_id
    }

    pub fn location_kind(&self) -> &str {
        &self.location_kind
    }
    pub(crate) fn oa_members(&self) -> Option<&serde_json::Value> {
        self.oa_members.as_ref()
    }

    pub fn ignored_fields(&self) -> &[String] {
        &self.ignored_fields
    }

    pub(crate) fn attachments(&self) -> &[VerifiedSetupAttachment] {
        &self.attachments
    }

    pub(crate) fn opening_relationships(&self) -> &[VerifiedSetupOpeningRelationship] {
        &self.opening_relationships
    }

    pub(crate) fn starting_attachment_rule(&self) -> Option<&VerifiedStartingAttachmentRule> {
        self.starting_attachment_rule.as_ref()
    }
}

impl VerifiedSetupSelection {
    pub fn scenario_id(&self) -> &str {
        &self.scenario_id
    }

    pub fn side(&self) -> SetupSide {
        self.side
    }

    pub fn requirements(&self) -> &[VerifiedSetupRequirement] {
        &self.requirements
    }

    pub fn contract_sha256(&self) -> &str {
        &self.contract_sha256
    }

    pub fn bundle_identity(&self) -> &BundleIdentity {
        &self.bundle_identity
    }

    pub fn deployment_row_count(&self) -> usize {
        self.deployment_row_count
    }

    pub fn uninterpreted_row_count(&self) -> usize {
        self.uninterpreted_row_count
    }

    pub fn ignored_fields(&self) -> &[String] {
        &self.ignored_fields
    }

    pub fn coverage_kind(&self) -> &str {
        &self.coverage_kind
    }

    pub(crate) fn document(&self) -> &Value {
        &self.document
    }
}

impl VerifiedSetupContract {
    pub fn scenario_id(&self) -> &str {
        &self.scenario_id
    }

    pub fn side(&self) -> SetupSide {
        self.side
    }

    pub fn deployment_index(&self) -> usize {
        self.deployment_index
    }

    pub fn requirement_id(&self) -> &str {
        &self.requirement_id
    }

    pub fn unit_id(&self) -> &str {
        &self.unit_id
    }

    pub fn location_id(&self) -> &str {
        &self.location_id
    }

    pub fn contract_sha256(&self) -> &str {
        &self.contract_sha256
    }

    pub fn bundle_identity(&self) -> &BundleIdentity {
        &self.bundle_identity
    }

    pub(crate) fn document(&self) -> &Value {
        &self.document
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ContractDocument {
    schema_version: u64,
    contract_kind: String,
    selection: ContractSelection,
    content_bundle: ContractBundle,
    source: ContractSource,
    requirements: Vec<ContractRequirement>,
    coverage: ContractCoverage,
    contract_sha256: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ContractSelection {
    scenario_id: String,
    side: String,
    deployment_index: u64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ContractBundle {
    bundle_id: String,
    content_sha256: String,
    source_pin: ContractSourcePin,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ContractSourcePin {
    commit: String,
    tree: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ContractSource {
    path: String,
    sha256: String,
    size_bytes: u64,
    block_provenance: String,
    row_pointer: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ContractRequirement {
    id: String,
    side: String,
    unit_id: String,
    location: ContractLocation,
    source_pointer: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ContractLocation {
    kind: String,
    id: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ContractCoverage {
    kind: String,
    complete: bool,
    start_eligible: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SelectionContractDocument {
    schema_version: u64,
    contract_kind: String,
    selection: SelectionContractSelection,
    content_bundle: ContractBundle,
    source: SelectionContractSource,
    requirements: Vec<ContractRequirement>,
    coverage: SelectionContractCoverage,
    contract_sha256: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SelectionContractSelection {
    scenario_id: String,
    side: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SelectionContractSource {
    path: String,
    sha256: String,
    size_bytes: u64,
    block_provenance: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SelectionContractCoverage {
    kind: String,
    deployment_row_count: usize,
    supported_requirement_count: usize,
    uninterpreted_row_indexes: Vec<usize>,
    ignored_fields: Vec<String>,
    #[serde(default)]
    inherited_block: Option<InheritedBlockProvenance>,
    complete: bool,
    start_eligible: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct InheritedBlockProvenance {
    scenario_id: String,
    path: String,
    sha256: String,
    size_bytes: u64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HotseatContractDocument {
    schema_version: u64,
    contract_kind: String,
    selection: HotseatContractSelection,
    mode_authority: HotseatModeAuthority,
    content_bundle: ContractBundle,
    source: SelectionContractSource,
    side_inputs: BTreeMap<String, Value>,
    #[serde(default)]
    fixed_groups: Option<HotseatFixedGroups>,
    #[serde(default)]
    initial_unit_state_schema_version: Option<u64>,
    #[serde(default)]
    initial_supply_state_schema_version: Option<u64>,
    #[serde(default)]
    conditional_opening_reserve_candidates: Option<Vec<VerifiedConditionalOpeningReserveCandidate>>,
    #[serde(default)]
    first_line_truck_splits: Option<HotseatFirstLineTruckSplits>,
    #[serde(default)]
    opening_headquarters: Option<HotseatOpeningHeadquarters>,
    #[serde(default)]
    player_supply_groups: Option<HotseatPlayerSupplyGroups>,
    #[serde(default)]
    opening_dummy_supply_groups: Option<HotseatOpeningDummySupplyGroups>,
    #[serde(default)]
    opening_rail_terminal: Option<HotseatOpeningRailTerminalDocument>,
    #[serde(default)]
    opening_harbor: Option<VerifiedOpeningHarbor>,
    #[serde(default)]
    axis_free_placements: Option<Value>,
    #[serde(default)]
    cw_free_placements: Option<Value>,
    #[serde(default)]
    saharan_opening_placement: Option<Value>,
    #[serde(default)]
    cairo_opening_placements: Option<Value>,
    #[serde(default)]
    alexandria_opening_placements: Option<Value>,
    #[serde(default)]
    supplemental_fixed_rosters: Option<Value>,
    #[serde(default)]
    opening_toe: Option<Value>,
    #[serde(default)]
    opening_toe_refinements: Option<Value>,
    #[serde(default)]
    opening_motorisation: Option<Value>,
    #[serde(default)]
    opening_motorisation_distributions: Option<Value>,
    #[serde(default)]
    remaining_motorisation_distributions: Option<Value>,
    #[serde(default)]
    unattached_motorisation_pools: Option<Value>,
    #[serde(default)]
    opening_completion: Option<Value>,
    #[serde(default)]
    opening_unit_registry: Option<Value>,
    #[serde(default)]
    opening_organisation: Option<Value>,
    #[serde(default)]
    opening_logistics: Option<Value>,
    #[serde(default)]
    opening_capabilities: Option<Value>,
    #[serde(default)]
    opening_fleet: Option<Value>,
    #[serde(default)]
    opening_unit_materialization: Option<Value>,
    coverage: HotseatContractCoverage,
    contract_sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VerifiedOpeningHarbor {
    schema_version: u64,
    kind: String,
    hex_id: String,
    place_id: String,
    port_efficiency_level: u32,
    blockship: VerifiedOpeningBlockship,
    source_pointer: String,
    oa_source_pointer: String,
    sources: Vec<VerifiedOpeningHarborSource>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct VerifiedOpeningBlockship {
    id: String,
    present: bool,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct VerifiedOpeningHarborSource {
    path: String,
    sha256: String,
}

pub(crate) fn valid_opening_harbor(value: &Value, scenario_id: &str, mode: &str) -> bool {
    const EXPECTED: &str = r#"{"schema_version":1,"kind":"source-defined-opening-harbor","hex_id":"C4807","place_id":"tobruk","port_efficiency_level":2,"blockship":{"id":"unit:it:the-san-giorgio","present":true},"source_pointer":"/construction/ports/0","oa_source_pointer":"/formations/20/units/22/blockship","sources":[{"path":"data/scenarios/grazianis-offensive.json","sha256":"2058f8b5bb6aa007439648704dce54737519ccf6e2f1ece2613ef762835271b7"},{"path":"data/oa/it.json","sha256":"04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c"},{"path":"data/map/places.json","sha256":"87b000f6c57d276698ce31ea8346c674333a330df50d9c7496ab8b73eff0ce95"},{"path":"data/map/hexes.json","sha256":"ea99a78ccbee220bf318c9fd6ccab631fa96c118df7d9d0b9e94904e0978a568"},{"path":"rulings/R-027.md","sha256":"1eb6eb2e3516ec3c9dc72394cc9438028f06ed2e3176553a3f3e37fe31a0010a"},{"path":"rulings/R-151.md","sha256":"9fbdc40dc5d82571d0208b4d7cf0aca99ed37b5492596ff35a769f6a08f9f9c5"}]}"#;
    scenario_id == "scenario:grazianis-offensive"
        && mode == "land-only"
        && *value == serde_json::from_str::<Value>(EXPECTED).expect("static source harbor")
}

pub(crate) fn valid_axis_free_placements(document: &Value, scenario: &str, mode: &str) -> bool {
    match document.get("axis_free_placements") {
        None => true,
        Some(pool) => {
            scenario == "scenario:grazianis-offensive"
                && mode == "land-only"
                && document.get("opening_harbor").is_some()
                && canonical_state_hash(pool).ok().as_deref()
                    == Some(
                        "sha256:456ba01c84621a9fb86aec8aac2fb1295b548f7e65e641b06f691f59e2800274",
                    )
        }
    }
}

pub(crate) fn effective_land_mode(document: &Value) -> bool {
    matches!(
        document["opening_unit_materialization"]["schema_version"].as_u64(),
        Some(3..=5)
    )
}

fn valid_effective_land_mode(document: &Value) -> bool {
    if !effective_land_mode(document) {
        return false;
    }
    let mut body = document.clone();
    let Some(fields) = body.as_object_mut() else {
        return false;
    };
    fields.remove("contract_sha256");
    // The product scope matrix is a checked source authority, not a vendored
    // byte-pinned file. Git's CRLF checkout changes its exact digest and size,
    // while every effective roster, strength and allocation field is identical.
    // Accept both complete, source-produced bodies; never normalize untrusted
    // authority fields or accept a submitted digest without recomputing it.
    matches!(
        canonical_state_hash(&body).ok().as_deref(),
        Some(
            "sha256:580fc707417868896dde6c8ddd7207bfd1e1343a72b62a97eea2d8c94ea79bc0"
                | "sha256:30196e868c4e225379befe56037b7fac64f6de25223aeeb13748c037b415b635"
                | "sha256:27d3a6e1b2d481b2edb6d809f5cf7c7631d9c8dfc4291f71e80a8b9ebf56dd7d"
                | "sha256:886f20804d2a6c160a54a20fcda714038c73a6a113fd1332d51eb38869c561da"
                | "sha256:a763cc2a9360d8b421264307af3d034702ac32c0405b18eeb3abb6f622272d2a"
                | "sha256:e25b996ec23fd0078f0ff4bed679a169d35c3ccb091af30933ef3422c3c620f9"
        )
    )
}

pub(crate) fn valid_cw_free_placements(document: &Value, scenario: &str, mode: &str) -> bool {
    match document.get("cw_free_placements") {
        None => true,
        Some(pool) => {
            scenario == "scenario:grazianis-offensive"
                && mode == "land-only"
                && document.get("axis_free_placements").is_some()
                && (canonical_state_hash(pool).ok().as_deref()
                    == Some(
                        "sha256:db908406bd6870fcd95264be2e94a3d81b8eeaa4dcd357a3e25ac8a499f3d363",
                    )
                    || (effective_land_mode(document)
                        && canonical_state_hash(pool).ok().as_deref()
                            == Some(
                                "sha256:8da160c08dae39eed78307365e05cd5008da73b02843cffd4f9c6ba58e5eb8b4",
                            )))
        }
    }
}

pub(crate) fn valid_saharan_opening_placement(
    document: &Value,
    scenario: &str,
    mode: &str,
) -> bool {
    match document.get("saharan_opening_placement") {
        None => true,
        Some(group) => {
            scenario == "scenario:grazianis-offensive"
                && mode == "land-only"
                && document.get("cw_free_placements").is_some()
                && canonical_state_hash(group).ok().as_deref()
                    == Some(
                        "sha256:ddefc390612591ae1aa224eada4ccb281c0cfe0d16b494909178998fb7c8ddb7",
                    )
        }
    }
}

pub(crate) fn valid_cairo_opening_placements(document: &Value, scenario: &str, mode: &str) -> bool {
    match document.get("cairo_opening_placements") {
        None => true,
        Some(groups) => {
            scenario == "scenario:grazianis-offensive"
                && mode == "land-only"
                && document.get("saharan_opening_placement").is_some()
                && canonical_state_hash(groups).ok().as_deref()
                    == Some(
                        "sha256:20538e7eca0f53ee61ca0d0085e3b165b84b3ecc42ab895cee4feedc4c53a54b",
                    )
        }
    }
}

pub(crate) fn valid_alexandria_opening_placements(
    document: &Value,
    scenario: &str,
    mode: &str,
) -> bool {
    match document.get("alexandria_opening_placements") {
        None => true,
        Some(groups) => {
            scenario == "scenario:grazianis-offensive"
                && mode == "land-only"
                && document.get("cairo_opening_placements").is_some()
                && canonical_state_hash(groups).ok().as_deref()
                    == Some(
                        "sha256:75cd0cffa84cbcf09c2b053355002a912665f54193ef386ee60b2ba0a1082634",
                    )
        }
    }
}

pub(crate) fn valid_supplemental_fixed_rosters(
    document: &Value,
    scenario: &str,
    mode: &str,
) -> bool {
    match document.get("supplemental_fixed_rosters") {
        None => true,
        Some(groups) => {
            scenario == "scenario:grazianis-offensive"
                && mode == "land-only"
                && document.get("alexandria_opening_placements").is_some()
                && canonical_state_hash(groups).ok().as_deref()
                    == Some(
                        "sha256:66420ab382ca9558a82d225977bbd328cf31a4b35ddc0262048941759ac79dbc",
                    )
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum OpeningToeBasis {
    OaNMarkEqualsMaximum,
    OaUnderstrengthMark,
    OaExplicitToeLines,
    Unresolved,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum OpeningToeUnresolvedReason {
    SpecialUnit,
    OaArrivalNotDeployed,
    HeadquartersStrengthSeparate,
    NonnumericOrNonpositiveMaximum,
    SourceUncertain,
    MarkExceedsMaximum,
    UnsupportedOrConflictingMark,
    NoCurrentStrengthEvidence,
    UnverifiedWeaponLines,
    WeaponTotalExceedsMaximum,
    DuplicateWeaponLines,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum OpeningToeWeaponStatus {
    Verified,
    NotDerived,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpeningToeWeaponPoints {
    pub weapon_id: String,
    pub points: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpeningToeEvidence {
    pub unit_id: String,
    pub requirement_id: String,
    pub oa_pointer: String,
    pub id_code: Option<String>,
    pub printed_maximum_toe: Value,
    pub printed_toe_mark: Option<String>,
    pub current_toe_points: Option<u64>,
    pub basis: OpeningToeBasis,
    pub unresolved_reason: Option<OpeningToeUnresolvedReason>,
    pub weapon_system_points: Vec<OpeningToeWeaponPoints>,
    pub weapon_system_points_status: OpeningToeWeaponStatus,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct OpeningToePool {
    schema_version: u64,
    kind: String,
    by_side: BTreeMap<String, Vec<OpeningToeEvidence>>,
    sources: Vec<OpeningToeSource>,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct OpeningToeSource {
    path: String,
    sha256: String,
}

pub(crate) fn valid_opening_toe(document: &Value, scenario: &str, mode: &str) -> bool {
    match document.get("opening_toe") {
        None => true,
        Some(pool) => {
            scenario == "scenario:grazianis-offensive"
                && mode == "land-only"
                && document.get("supplemental_fixed_rosters").is_some()
                && (canonical_state_hash(pool).ok().as_deref()
                    == Some(
                        "sha256:bf97f4fd76c38c7f54145a1ccda1724d16656f2cd21a230add1f3382135c6cbd",
                    )
                    || (effective_land_mode(document)
                        && canonical_state_hash(pool).ok().as_deref()
                            == Some(
                                "sha256:27b0fcf06756fb0a98d2124b9aa8bc3f0990f9d6efea9ca0f00515800f0f569c",
                            )))
                && serde_json::from_value::<OpeningToePool>(pool.clone()).is_ok_and(|p| {
                    p.schema_version == 1
                        && p.kind == "source-verified-opening-toe-by-placement"
                        && p.by_side.len() == 2
                        && p.by_side.get("axis").is_some_and(|v| {
                            v.len()
                                == if effective_land_mode(document) {
                                    211
                                } else {
                                    217
                                }
                        })
                        && p.by_side.get("cw").is_some_and(|v| {
                            v.len()
                                == if effective_land_mode(document) {
                                    65
                                } else {
                                    68
                                }
                        })
                        && p.sources.len() == 7
                        && p.sources
                            .iter()
                            .all(|s| !s.path.is_empty() && s.sha256.len() == 64)
                })
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum OpeningToeRefinementBasis {
    R096NormalMark,
    HqOwnExplicitLines,
    HqOwnNumericNormalMark,
    CwTankFootnotedMaximum,
    ItalianArtilleryAaCompound,
    ItalianCoastalArtilleryAa,
    ExplicitDeployedToeException,
    ScenarioDeploymentNormalMark,
    ReviewedHqOwnNormalMark,
    ReviewedArtilleryExplicitLines,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum OpeningToeRefinementScope {
    CounterStrength,
    HeadquartersOwnComponent,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum OpeningToeComponentRole {
    CounterToe,
    HqOwnToe,
    TankToe,
    ArtilleryToe,
    AaToe,
    DeploymentToe,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpeningToeComponentLimit {
    pub role: OpeningToeComponentRole,
    pub current: u64,
    pub maximum: Option<u64>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpeningToeRefinement {
    pub unit_id: String,
    pub requirement_id: String,
    pub scope: OpeningToeRefinementScope,
    pub basis: OpeningToeRefinementBasis,
    pub current_toe_points: u64,
    pub printed_maximum_toe: Value,
    pub component_limits: Vec<OpeningToeComponentLimit>,
    pub weapon_system_points: Vec<OpeningToeWeaponPoints>,
    pub weapon_system_points_status: OpeningToeWeaponStatus,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct OpeningToeRefinementPool {
    schema_version: u64,
    kind: String,
    by_side: BTreeMap<String, Vec<OpeningToeRefinement>>,
    sources: Vec<OpeningToeSource>,
}
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum OpeningRegistryLocationKind {
    Hex,
    HoldingBox,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ExplicitOpeningRelationKind {
    Attached,
    Assigned,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExplicitOpeningRelation {
    pub parent: String,
    pub relation: ExplicitOpeningRelationKind,
    pub source_pointer: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OpeningUnitRosterRow {
    pub unit_id: String,
    pub requirement_id: String,
    pub nation: String,
    pub location_kind: OpeningRegistryLocationKind,
    pub headquarters: bool,
    pub nominal_parent: Option<String>,
    pub explicit_active_relation: Option<ExplicitOpeningRelation>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OpeningOrganisationRow {
    pub unit_id: String,
    pub assigned_to: Option<String>,
    pub paper_unresolved: bool,
    pub source_detached: bool,
    pub alone_parent: bool,
    pub formation_in_training: bool,
    pub explicit_attachment: Option<String>,
}

pub(crate) fn valid_opening_unit_materialization(
    document: &Value,
    scenario: &str,
    mode: &str,
) -> bool {
    document.get("opening_unit_materialization").is_none_or(|pool|{
        if scenario!="scenario:grazianis-offensive"||mode!="land-only"||document.get("opening_fleet").is_none(){return false}
        let mut pins=BTreeMap::new();
        for field in ["opening_unit_registry","opening_toe","opening_toe_refinements"]{
            let Some(hash)=document.get(field).and_then(|v|canonical_state_hash(v).ok()) else{return false};
            let Some(hash)=hash.strip_prefix("sha256:") else{return false};
            pins.insert(field,hash.to_owned());
        }
        let legacy=serde_json::json!({"schema_version":1,"kind":"source-bound-durable-opening-units","source_pool_sha256":pins});
        let mut current=legacy.clone();
        current["schema_version"]=serde_json::json!(2);
        current["headquarters_own_component_not_applicable"]=serde_json::json!(["unit:cw:11-in-hq","unit:cw:2-nz-hq","unit:cw:4-in-hq","unit:cw:4-nz-hq","unit:cw:5-in-hq","unit:cw:6-aus-hq","unit:cw:7-spt-hq","unit:cw:selby-force-the-matruh-garrison"]);
        *pool==legacy || *pool==current || valid_effective_land_mode(document)
    })
}
pub(crate) fn valid_opening_fleet(document: &Value, scenario: &str, mode: &str) -> bool {
    document.get("opening_fleet").is_none_or(|pool| {
        scenario == "scenario:grazianis-offensive"
            && mode == "land-only"
            && document.get("opening_capabilities").is_some()
            && canonical_state_hash(pool).ok().as_deref()
                == Some("sha256:a891c1c40e3638443e1d10c41f372b795147a1b955253535b62fd7d7fa7dbdb4")
    })
}
pub(crate) fn valid_opening_capabilities(document: &Value, scenario: &str, mode: &str) -> bool {
    document.get("opening_capabilities").is_none_or(|pool| {
        scenario == "scenario:grazianis-offensive"
            && mode == "land-only"
            && document.get("opening_logistics").is_some()
            && (canonical_state_hash(pool).ok().as_deref()==Some("sha256:e9e65fb030d39452f398f47d3ef11f3b21fecb9844eaf2df84fa670903fe2ef1") || (effective_land_mode(document) && canonical_state_hash(pool).ok().as_deref()==Some("sha256:00b7b20834233d2b047da10ed3e27002567235cfed9726c7b43609a1d24a31f2")))
    })
}

pub(crate) fn valid_opening_logistics(document: &Value, scenario: &str, mode: &str) -> bool {
    document.get("opening_logistics").is_none_or(|pool| {
        scenario == "scenario:grazianis-offensive"
            && mode == "land-only"
            && document.get("opening_organisation").is_some()
            && canonical_state_hash(pool).ok().as_deref()
                == Some("sha256:e08563bd0c6bfd93c29c5531895626141bc9bbd35ca177dd4a33445104c42be7")
    })
}

pub(crate) fn valid_opening_organisation(document: &Value, scenario: &str, mode: &str) -> bool {
    document.get("opening_organisation").is_none_or(|pool| {
        scenario == "scenario:grazianis-offensive"
            && mode == "land-only"
            && document.get("opening_unit_registry").is_some()
            && (canonical_state_hash(pool).ok().as_deref()==Some("sha256:9a402323fc55fbefe7cd75e3626ef9442d1f6f5cb148aa700634df2846a18c0a") || (effective_land_mode(document) && canonical_state_hash(pool).ok().as_deref()==Some("sha256:8ab86c861253e53d175d008a8a8ff4cc9e7404a8a7d712a15af5903e2b398b46")))
            && ["axis", "cw"].iter().all(|side| {
                serde_json::from_value::<Vec<OpeningOrganisationRow>>(
                    pool["by_side"][*side]["rows"].clone(),
                )
                .is_ok()
            })
    })
}

pub(crate) fn valid_opening_unit_registry(document: &Value, scenario: &str, mode: &str) -> bool {
    document.get("opening_unit_registry").is_none_or(|pool| {
        scenario == "scenario:grazianis-offensive"
            && mode == "land-only"
            && document.get("opening_completion").is_some()
            && (canonical_state_hash(pool).ok().as_deref()==Some("sha256:8c65607ea80071c254fbe8bf0cea23ba44b796f2295542d148a679d2a09a0e90") || (effective_land_mode(document) && canonical_state_hash(pool).ok().as_deref()==Some("sha256:1b01f94c8287838da05b0c529d04a0b3f63d8eb69e2992c320d45639bb98797a")))
            && ["axis", "cw"].iter().all(|side| {
                serde_json::from_value::<Vec<OpeningUnitRosterRow>>(pool["by_side"][*side].clone())
                    .is_ok()
            })
    })
}

pub(crate) fn valid_opening_completion(document: &Value, scenario: &str, mode: &str) -> bool {
    document.get("opening_completion").is_none_or(|pool| {
        scenario == "scenario:grazianis-offensive"
            && mode == "land-only"
            && document.get("unattached_motorisation_pools").is_some()
            && (canonical_state_hash(pool).ok().as_deref()==Some("sha256:143dd50419df7444a08ca52b924790391f720d1d129a3ec6ac59c094ff6b9c27") || (effective_land_mode(document) && canonical_state_hash(pool).ok().as_deref()==Some("sha256:b0e5a7385a4ed62c1a4cab36bec6aef7d714bc1ca546c6a92b668cd8b45fc793")) || (document["opening_unit_materialization"]["schema_version"]==4 && canonical_state_hash(pool).ok().as_deref()==Some("sha256:e7fa6c9d69dfd628dea91b1f0ea01a3ab923eab125f069fee43211ac057154a0")) || (document["opening_unit_materialization"]["schema_version"]==5 && canonical_state_hash(pool).ok().as_deref()==Some("sha256:6e05ad1946a160e83ecf419c48c711954afb82ee69fe5a9f77eccdc156770dea")))
    })
}

pub(crate) fn valid_unattached_motorisation(document: &Value, scenario: &str, mode: &str) -> bool {
    document
        .get("unattached_motorisation_pools")
        .is_none_or(|pool| {
            scenario == "scenario:grazianis-offensive"
                && mode == "land-only"
                && document
                    .get("remaining_motorisation_distributions")
                    .is_some()
                && canonical_state_hash(pool).ok().as_deref()
                    == Some(
                        "sha256:61f6ca2b6de6fbebd6fa32bfa1703f68f4314168ea7f31d0feb9141a82e353f6",
                    )
        })
}

pub(crate) fn valid_remaining_motorisation_distributions(
    document: &Value,
    scenario: &str,
    mode: &str,
) -> bool {
    document
        .get("remaining_motorisation_distributions")
        .is_none_or(|pool| {
            scenario == "scenario:grazianis-offensive"
                && mode == "land-only"
                && document.get("opening_motorisation_distributions").is_some()
                && (canonical_state_hash(pool).ok().as_deref()==Some("sha256:8ddb3740b21b85199572da18a8614b4444150db05722e90f9e9d54f8e4a0580d") || (effective_land_mode(document) && canonical_state_hash(pool).ok().as_deref()==Some("sha256:9d7abcfeafedebd9d638eaeb1c4ad9623d8aeb0bb3229f0e44739307ece6fdb4")) || (matches!(document["opening_unit_materialization"]["schema_version"].as_u64(), Some(4|5)) && canonical_state_hash(pool).ok().as_deref()==Some("sha256:d004b6ad66c51980a39c1163dbc8298e00e8a15891db3901e54b8ab6bb764ada")))
        })
}

pub(crate) fn valid_motorisation_distributions(
    document: &Value,
    scenario: &str,
    mode: &str,
) -> bool {
    document
        .get("opening_motorisation_distributions")
        .is_none_or(|pool| {
            scenario == "scenario:grazianis-offensive"
                && mode == "land-only"
                && document.get("opening_motorisation").is_some()
                && canonical_state_hash(pool).ok().as_deref()
                    == Some(
                        "sha256:ba7d7af1805977fff579363d850fb27e14d773b5cf1ea5a4173bb1d738395312",
                    )
        })
}

pub(crate) fn valid_opening_motorisation(document: &Value, scenario: &str, mode: &str) -> bool {
    document.get("opening_motorisation").is_none_or(|pool| {
        scenario == "scenario:grazianis-offensive"
            && mode == "land-only"
            && document.get("opening_toe_refinements").is_some()
            && canonical_state_hash(pool).ok().as_deref()
                == Some("sha256:fe5755e0ba2cc24764e8c9213ac595f2da15d087330723ec97e2fc0391f80620")
    })
}

pub(crate) fn valid_opening_toe_refinements(document: &Value, scenario: &str, mode: &str) -> bool {
    match document.get("opening_toe_refinements") {
        None => true,
        Some(pool) => {
            scenario == "scenario:grazianis-offensive"
                && mode == "land-only"
                && document.get("opening_toe").is_some()
                && (canonical_state_hash(pool).ok().as_deref()
                    == Some(
                        "sha256:20ef7a851f61e3fd186490d5461c0bcea7fe70f64304e633a3b40ddb77786951",
                    )
                    || (effective_land_mode(document)
                        && canonical_state_hash(pool).ok().as_deref()
                            == Some(
                                "sha256:ef791666fca964a30dbd9ddb34681a17d7337d6e7d46496096e15ccfd8f015a9",
                            ))
                    || (matches!(
                        document["opening_unit_materialization"]["schema_version"].as_u64(),
                        Some(4 | 5)
                    ) && canonical_state_hash(pool).ok().as_deref()
                        == Some(
                            "sha256:6d2a1545a45ce87c2a90f129b084f6924748a1b04aa57464f56bbc516357ae72",
                        )))
                && serde_json::from_value::<OpeningToeRefinementPool>(pool.clone()).is_ok_and(|p| {
                    p.schema_version == 1
                        && p.kind == "source-verified-opening-toe-refinements"
                        && p.by_side.len() == 2
                        && p.by_side.get("axis").is_some_and(|v| {
                            v.len()
                                == if matches!(
                                    document["opening_unit_materialization"]["schema_version"]
                                        .as_u64(),
                                    Some(4 | 5)
                                ) {
                                    46
                                } else {
                                    43
                                }
                        })
                        && p.by_side.get("cw").is_some_and(|v| {
                            v.len()
                                == if matches!(
                                    document["opening_unit_materialization"]["schema_version"]
                                        .as_u64(),
                                    Some(4 | 5)
                                ) {
                                    12
                                } else {
                                    10
                                }
                        })
                        && p.sources.len() == 8
                        && p.sources
                            .iter()
                            .all(|s| !s.path.is_empty() && s.sha256.len() == 64)
                })
        }
    }
}

pub(crate) fn valid_opening_harbor_extension(
    document: &Value,
    scenario_id: &str,
    mode: &str,
) -> bool {
    let matches: Vec<&Value> = document
        .pointer("/side_inputs/axis/requirements")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|r| {
            r["id"] == "setup.axis.deployment.18.unit.0.location"
                || r["unit_id"] == "unit:it:egug-garrison-bn"
        })
        .collect();
    if scenario_id != "scenario:grazianis-offensive" || mode != "land-only" {
        return document.get("opening_harbor").is_none();
    }
    match document.get("opening_harbor") {
        None => matches.is_empty(),
        Some(harbor) => {
            valid_opening_harbor(harbor, scenario_id, mode)
                && matches.len() == 1
                && **matches.first().unwrap()
                    == serde_json::json!({
                        "id":"setup.axis.deployment.18.unit.0.location", "side":"axis",
                        "unit_id":"unit:it:egug-garrison-bn","location":{"kind":"fixed-hex","id":"C1715"},
                        "source_pointer":"/sides/axis/deployments/18"
                    })
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HotseatOpeningRailTerminalDocument {
    schema_version: u64,
    kind: String,
    status: String,
    place_id: String,
    place_name: String,
    hex_id: String,
    source_pointer: String,
    rule_reference: String,
    source: HotseatOpeningRailTerminalSourceDocument,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HotseatOpeningRailTerminalSourceDocument {
    scenario_path: String,
    scenario_sha256: String,
    rule_path: String,
    rule_sha256: String,
    map_path: String,
    map_sha256: String,
    places_path: String,
    places_sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VerifiedOpeningRailTerminal {
    pub schema_version: u64,
    pub kind: String,
    pub status: String,
    pub place_id: String,
    pub place_name: String,
    pub hex_id: String,
    pub source_pointer: String,
    pub rule_reference: String,
    pub source: VerifiedOpeningRailTerminalSource,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VerifiedOpeningRailTerminalSource {
    pub scenario_path: String,
    pub scenario_sha256: String,
    pub rule_path: String,
    pub rule_sha256: String,
    pub map_path: String,
    pub map_sha256: String,
    pub places_path: String,
    pub places_sha256: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HotseatOpeningHeadquarters {
    schema_version: u64,
    kind: String,
    units: Vec<HotseatOpeningHeadquartersDocument>,
    complete: bool,
    start_eligible: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HotseatOpeningHeadquartersDocument {
    unit_id: String,
    side: String,
    nation: String,
    location_id: String,
    source_pointer: String,
    scenario_scope: String,
    characteristics: HotseatOpeningHeadquartersCharacteristics,
    organization: HotseatOpeningHeadquartersOrganization,
    strength: HotseatOpeningHeadquartersStrength,
    source: HotseatOpeningHeadquartersSourceDocument,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HotseatOpeningHeadquartersCharacteristics {
    id_code: String,
    reference: String,
    unit_type: String,
    equivalent: String,
    echelon: String,
    cpa: PrintedCellDocument,
    combat_ratings: BTreeMap<String, PrintedCellDocument>,
    maximum_toe: PrintedCellDocument,
    assignment_note: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PrintedCellDocument {
    kind: String,
    #[serde(default)]
    value: Option<Value>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HotseatOpeningHeadquartersOrganization {
    assigned_parent: Option<String>,
    formation_id: String,
    included_unit_ids: Vec<String>,
    included_subordinate_unit_ids: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HotseatOpeningHeadquartersStrength {
    status: String,
    basis: String,
    current_toe_points: u32,
    weapon_system_points: Vec<HotseatOpeningHeadquartersWeaponPoints>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HotseatOpeningHeadquartersWeaponPoints {
    weapon_id: String,
    points: u32,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HotseatOpeningHeadquartersSourceDocument {
    scenario_path: String,
    scenario_sha256: String,
    oa_path: String,
    oa_sha256: String,
    characteristics_path: String,
    characteristics_sha256: String,
    map_path: String,
    map_sha256: String,
    places_path: String,
    places_sha256: String,
    rules: Vec<HotseatOpeningHeadquartersRuleSource>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HotseatOpeningHeadquartersRuleSource {
    reference: String,
    path: String,
    sha256: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HotseatPlayerSupplyGroups {
    schema_version: u64,
    kind: String,
    groups: Vec<HotseatPlayerSupplyGroupDocument>,
    complete: bool,
    start_eligible: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HotseatPlayerSupplyGroupDocument {
    requirement_id: String,
    owner: String,
    source_pointer: String,
    count: u32,
    ammo_points: u32,
    fuel_points: u32,
    placement: Value,
    location_options: Vec<String>,
    #[serde(default)]
    distribution_options: Vec<String>,
    source: HotseatPlayerSupplyGroupSourceDocument,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HotseatPlayerSupplyGroupSourceDocument {
    scenario_path: String,
    scenario_sha256: String,
    map_path: String,
    map_sha256: String,
    rule_references: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HotseatVerificationEnvelope {
    contract: Value,
    map: HotseatMapResolution,
    initial_units: HotseatInitialUnitsResolution,
    initial_supplies: HotseatInitialSuppliesResolution,
    scheduled_opening_arrivals: HotseatScheduledOpeningArrivalsResolution,
    opening_initiative: HotseatOpeningInitiativeResolution,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HotseatOpeningInitiativeResolution {
    schema_version: u64,
    scenario_id: String,
    mode: String,
    contract_sha256: String,
    bundle_id: String,
    supported: bool,
    holder_side: Option<String>,
    opening_stage: Option<HotseatScheduleTime>,
    fixed_through: Option<HotseatScheduleTime>,
    source: Option<HotseatOpeningInitiativeSource>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HotseatOpeningInitiativeSource {
    path: String,
    sha256: String,
    pointer: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HotseatScheduledOpeningArrivalsResolution {
    schema_version: u64,
    scenario_id: String,
    mode: String,
    contract_sha256: String,
    bundle_id: String,
    source_pin: HotseatScheduleSourcePin,
    supported: bool,
    scenario_start: Option<HotseatScheduleTime>,
    events: Vec<HotseatScheduledOpeningArrivalDocument>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HotseatScheduleSourcePin {
    commit: String,
    tree: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HotseatScheduleTime {
    game_turn: u32,
    opstage: u8,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HotseatScheduledOpeningArrivalDocument {
    event_id: String,
    side: String,
    unit_id: String,
    game_turn: u32,
    opstage: u8,
    setup_requirement_id: String,
    opening_location: String,
    setup_source_pointer: String,
    setup_source: HotseatScheduleInputSource,
    schedule_source: HotseatScheduleInputSource,
    oa_source: HotseatScheduleInputSource,
    ruling: HotseatScheduleRulingSource,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HotseatScheduleInputSource {
    path: String,
    sha256: String,
    pointer: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HotseatScheduleRulingSource {
    reference: String,
    path: String,
    sha256: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HotseatInitialUnitsResolution {
    schema_version: u64,
    scenario_id: String,
    mode: String,
    contract_sha256: String,
    bundle_id: String,
    units: Vec<HotseatInitialUnitDocument>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HotseatInitialUnitDocument {
    unit_id: String,
    side: String,
    nation: String,
    location_id: String,
    source_pointer: String,
    characteristics: HotseatInitialCharacteristicsDocument,
    organization: HotseatInitialOrganizationDocument,
    strength: HotseatInitialStrengthDocument,
    weapon_system_points_status: String,
    weapon_system_points: Vec<HotseatInitialWeaponPointsDocument>,
    source: HotseatInitialUnitSourceDocument,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HotseatInitialCharacteristicsDocument {
    id_code: String,
    reference: String,
    unit_type: String,
    equivalent: String,
    maximum_toe_points: u32,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HotseatInitialOrganizationDocument {
    chart_slots_filled: Vec<String>,
    infantry_type: String,
    assigned_parent: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HotseatInitialStrengthDocument {
    basis: String,
    current_toe_points: u32,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HotseatInitialWeaponPointsDocument {
    weapon_id: String,
    points: u32,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HotseatInitialUnitSourceDocument {
    oa_path: String,
    oa_sha256: String,
    characteristics_path: String,
    characteristics_sha256: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HotseatInitialSuppliesResolution {
    schema_version: u64,
    scenario_id: String,
    mode: String,
    contract_sha256: String,
    bundle_id: String,
    complete: bool,
    units: Vec<HotseatInitialSupplyDocument>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HotseatInitialSupplyDocument {
    inventory_id: String,
    owner: String,
    kind: String,
    #[serde(default)]
    location_kind: Option<String>,
    location_id: String,
    place_id: String,
    place_kind: String,
    terrain: String,
    ammo_points: u32,
    fuel_points: u32,
    supply_limit: u32,
    source_pointer: String,
    #[serde(default)]
    source_group_count: Option<u32>,
    #[serde(default)]
    source_group_index: Option<u32>,
    #[serde(default)]
    forced_setup_rule: Option<String>,
    source: VerifiedInitialSupplySource,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HotseatMapResolution {
    scenario_id: String,
    mode: String,
    contract_sha256: String,
    bundle_id: String,
    path: String,
    sha256: String,
    cells: Vec<HotseatMapCellDocument>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HotseatMapCellDocument {
    id: String,
    terrain: String,
    #[serde(default)]
    settlement: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HotseatFixedGroups {
    #[serde(default)]
    schema_version: Option<u64>,
    kind: String,
    by_side: BTreeMap<String, Vec<HotseatFixedGroup>>,
    complete: bool,
    start_eligible: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HotseatFixedGroup {
    id: String,
    side: String,
    unit_ids: Vec<String>,
    location: ContractLocation,
    source_pointer: String,
    ignored_fields: Vec<String>,
    #[serde(default)]
    attachments: Option<Vec<HotseatFixedGroupAttachment>>,
    #[serde(default)]
    opening_relationships: Option<Vec<HotseatFixedGroupOpeningRelationship>>,
    #[serde(default)]
    starting_attachment_rule: Option<HotseatStartingAttachmentRule>,
    #[serde(default)]
    oa_members: Option<serde_json::Value>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HotseatFixedGroupOpeningRelationship {
    unit_id: String,
    active_parent: String,
    scenario_relation: String,
    scenario_source_pointer: String,
    oa_assigned_parent: Option<String>,
    oa_source: HotseatFixedGroupAttachmentSource,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HotseatStartingAttachmentRule {
    reference: String,
    path: String,
    sha256: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HotseatFixedGroupAttachment {
    unit_id: String,
    attached_to: String,
    assigned_parent: String,
    scenario_source_pointer: String,
    oa_source: HotseatFixedGroupAttachmentSource,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HotseatFixedGroupAttachmentSource {
    path: String,
    sha256: String,
    pointer: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HotseatContractSelection {
    scenario_id: String,
    mode: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HotseatModeAuthority {
    path: String,
    sha256: String,
    size_bytes: u64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HotseatContractCoverage {
    kind: String,
    by_side: BTreeMap<String, HotseatSideCoverage>,
    complete: bool,
    start_eligible: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HotseatSideCoverage {
    deployment_rows: usize,
    supported_rows: usize,
    uninterpreted_rows: usize,
}

/// Recompute and verify a contract using the repository's fixed Python
/// verifier. The scenario and contract path are arguments to that process;
/// neither can change the executable or verifier script path.
pub fn verify_setup_contract(
    contract_path: &Path,
    scenario_id: &str,
    side: SetupSide,
    deployment_index: usize,
) -> Result<VerifiedSetupContract, String> {
    validate_scenario_id(scenario_id)?;
    let contract_path = absolute_input_file(contract_path)?;
    let (upstream_root, verifier, python) = fixed_checkout_paths()?;

    let index = deployment_index.to_string();
    let output = Command::new(&python)
        .current_dir(&upstream_root)
        .env_remove("PYTHONPATH")
        .env_remove("PYTHONHOME")
        .arg(&verifier)
        .arg("verify")
        .arg("--scenario")
        .arg(scenario_id)
        .arg("--side")
        .arg(side.as_str())
        .arg("--deployment-index")
        .arg(index)
        .arg("--contract")
        .arg(&contract_path)
        .arg("--json")
        .output()
        .map_err(|error| {
            format!(
                "could not run the pinned setup-contract verifier at {}: {error}",
                verifier.display()
            )
        })?;
    if !output.status.success() {
        let detail = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        return Err(if detail.is_empty() {
            format!(
                "source-bound contract verification failed with {}",
                output.status
            )
        } else {
            format!("source-bound contract verification failed: {detail}")
        });
    }

    let document: Value = serde_json::from_slice(&output.stdout)
        .map_err(|error| format!("verified contract output was not JSON: {error}"))?;
    let parsed: ContractDocument = serde_json::from_value(document.clone())
        .map_err(|error| format!("verified contract output has an invalid shape: {error}"))?;
    validate_contract_document(parsed, document, scenario_id, side, deployment_index)
}

/// Recompute a v2 multi-row contract for one directly-authored side selection.
/// No caller-supplied requirement list or deployment index is trusted.
pub fn verify_setup_selection_contract(
    contract_path: &Path,
    scenario_id: &str,
    side: SetupSide,
) -> Result<VerifiedSetupSelection, String> {
    validate_scenario_id(scenario_id)?;
    let contract_path = absolute_input_file(contract_path)?;
    let (upstream_root, verifier, python) = fixed_checkout_paths()?;
    let output = Command::new(&python)
        .current_dir(&upstream_root)
        .env_remove("PYTHONPATH")
        .env_remove("PYTHONHOME")
        .arg(&verifier)
        .arg("verify-selection")
        .arg("--scenario")
        .arg(scenario_id)
        .arg("--side")
        .arg(side.as_str())
        .arg("--contract")
        .arg(&contract_path)
        .arg("--json")
        .output()
        .map_err(|error| format!("could not run the pinned setup-selection verifier: {error}"))?;
    if !output.status.success() {
        let detail = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        return Err(if detail.is_empty() {
            format!(
                "source-bound selection verification failed with {}",
                output.status
            )
        } else {
            format!("source-bound selection verification failed: {detail}")
        });
    }
    let document: Value = serde_json::from_slice(&output.stdout)
        .map_err(|error| format!("verified selection output was not JSON: {error}"))?;
    let parsed: SelectionContractDocument = serde_json::from_value(document.clone())
        .map_err(|error| format!("verified selection output has an invalid shape: {error}"))?;
    validate_selection_contract_document(parsed, document, scenario_id, side, None)
}

/// Recompute both side contracts and their shared scenario/mode selection.
/// The caller does not supply the rows, side identities, bundle pins, or mode authority.
pub fn verify_setup_hotseat_contract(
    contract_path: &Path,
    scenario_id: &str,
    mode: &str,
) -> Result<VerifiedSetupHotseat, String> {
    validate_scenario_id(scenario_id)?;
    if !matches!(
        mode,
        "land-only" | "land-air" | "land-logistics" | "land-air-logistics"
    ) {
        return Err("module mode is unsupported".to_owned());
    }
    let contract_path = absolute_input_file(contract_path)?;
    let (upstream_root, verifier, python) = fixed_checkout_paths()?;
    let output = Command::new(&python)
        .current_dir(&upstream_root)
        .env_remove("PYTHONPATH")
        .env_remove("PYTHONHOME")
        .arg(&verifier)
        .arg("verify-hotseat")
        .arg("--scenario")
        .arg(scenario_id)
        .arg("--mode")
        .arg(mode)
        .arg("--contract")
        .arg(&contract_path)
        .arg("--json")
        .arg("--resolve-map-cells")
        .output()
        .map_err(|error| format!("could not run the pinned hotseat setup verifier: {error}"))?;
    if !output.status.success() {
        let detail = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        return Err(if detail.is_empty() {
            format!(
                "source-bound hotseat verification failed with {}",
                output.status
            )
        } else {
            format!("source-bound hotseat verification failed: {detail}")
        });
    }
    let envelope: HotseatVerificationEnvelope = serde_json::from_slice(&output.stdout)
        .map_err(|error| format!("verified hotseat map output was not JSON: {error}"))?;
    let document = envelope.contract;
    let resolved_map_sha256 = envelope.map.sha256.clone();
    let parsed: HotseatContractDocument = serde_json::from_value(document.clone())
        .map_err(|error| format!("verified hotseat output has an invalid shape: {error}"))?;
    let mut verified = validate_hotseat_contract_document(parsed, document, scenario_id, mode)?;
    let scheduled_opening_arrivals = validate_hotseat_scheduled_opening_arrivals(
        envelope.scheduled_opening_arrivals,
        &verified,
    )?;
    verified.map_cells =
        validate_hotseat_map_resolution(envelope.map, &verified, &envelope.initial_supplies)?;
    for headquarters in &verified.opening_headquarters {
        if !verified
            .map_cells
            .iter()
            .any(|cell| cell.id == headquarters.location)
        {
            return Err("opening headquarters location is absent from the verified map".to_owned());
        }
    }
    for candidate in &verified.conditional_opening_reserve_candidates {
        let cell = verified
            .map_cells
            .iter()
            .find(|cell| cell.id.as_str() == candidate.location.hex_id)
            .ok_or_else(|| {
                "conditional opening reserve is absent from the verified map".to_owned()
            })?;
        if cell.terrain != candidate.location.terrain {
            return Err(
                "conditional opening reserve terrain differs from the verified map".to_owned(),
            );
        }
        if candidate.source.map_sha256 != resolved_map_sha256 {
            return Err(
                "conditional opening reserve map provenance differs from the verified map"
                    .to_owned(),
            );
        }
    }
    verified.initial_units =
        validate_hotseat_initial_units(envelope.initial_units, &verified, &verified.map_cells)?;
    verified.initial_supplies = validate_hotseat_initial_supplies(
        envelope.initial_supplies,
        &verified,
        &verified.map_cells,
    )?;
    for group in &verified.player_supply_groups {
        if group.source.map_sha256 != resolved_map_sha256 {
            return Err(
                "player supply group map provenance differs from the verified map".to_owned(),
            );
        }
        for location in &group.location_options {
            let cell = verified
                .map_cells
                .iter()
                .find(|cell| cell.id.as_str() == location)
                .ok_or_else(|| "player supply option is absent from the verified map".to_owned())?;
            let fixed_count = verified
                .initial_supplies
                .iter()
                .filter(|supply| supply.location.as_str() == location)
                .count();
            let limit = if cell.settlement.as_deref() == Some("major-city") {
                5
            } else {
                3
            };
            if fixed_count + group.count as usize > limit {
                return Err("player supply option exceeds its verified hex capacity".to_owned());
            }
        }
    }
    for group in &verified.opening_dummy_supply_groups {
        if group.map_sha256 != resolved_map_sha256 {
            return Err(
                "opening dummy supply map provenance differs from the verified map".to_owned(),
            );
        }
        for location in &group.location_options {
            let cell = verified
                .map_cells
                .iter()
                .find(|cell| cell.id.as_str() == location)
                .ok_or_else(|| "opening dummy option is absent from the verified map".to_owned())?;
            let eligible_cell = match group.owner.as_str() {
                "cw" => cell.id.as_str() == "D3613" && cell.terrain == "clear",
                "axis" => matches!(cell.id.as_str(), "C0103" | "C0104") && cell.terrain == "desert",
                _ => false,
            };
            if !eligible_cell
                || cell.settlement.is_some()
                || verified
                    .initial_supplies
                    .iter()
                    .any(|supply| supply.location.as_str() == location)
                || verified.initial_units.iter().any(|unit| {
                    matches!(unit.state.location(), UnitLocation::At(LocationNode::Hex(hex)) if hex.as_str() == location)
                })
            {
                return Err("opening dummy option is not an empty verified supply cell".to_owned());
            }
        }
    }
    verified.scheduled_opening_arrivals = scheduled_opening_arrivals;
    verified.opening_initiative =
        validate_hotseat_opening_initiative(envelope.opening_initiative, &verified)?;
    Ok(verified)
}

fn validate_hotseat_opening_initiative(
    resolution: HotseatOpeningInitiativeResolution,
    contract: &VerifiedSetupHotseat,
) -> Result<Option<VerifiedOpeningInitiative>, String> {
    if resolution.schema_version != 1
        || resolution.scenario_id != contract.scenario_id
        || resolution.mode != contract.mode
        || resolution.contract_sha256 != contract.contract_sha256
        || resolution.bundle_id != contract.bundle_identity.bundle_id()
    {
        return Err(
            "opening initiative is bound to a different scenario, mode, or bundle".to_owned(),
        );
    }
    if !resolution.supported {
        if resolution.holder_side.is_some()
            || resolution.opening_stage.is_some()
            || resolution.fixed_through.is_some()
            || resolution.source.is_some()
        {
            return Err("unsupported opening initiative carries an authority".to_owned());
        }
        return Ok(None);
    }

    let holder_side = resolution
        .holder_side
        .ok_or_else(|| "opening initiative has no holder side".to_owned())?;
    if !matches!(holder_side.as_str(), "axis" | "cw") {
        return Err("opening initiative holder side is unsupported".to_owned());
    }
    let opening_stage = resolution
        .opening_stage
        .ok_or_else(|| "opening initiative has no scenario start stage".to_owned())?;
    let fixed_through = resolution
        .fixed_through
        .ok_or_else(|| "opening initiative has no fixed-through stage".to_owned())?;
    if opening_stage.game_turn == 0
        || !(1..=3).contains(&opening_stage.opstage)
        || fixed_through.game_turn == 0
        || !(1..=3).contains(&fixed_through.opstage)
        || (fixed_through.game_turn, fixed_through.opstage)
            < (opening_stage.game_turn, opening_stage.opstage)
    {
        return Err("opening initiative stage interval is invalid".to_owned());
    }
    let source = resolution
        .source
        .ok_or_else(|| "opening initiative has no source pointer".to_owned())?;
    let contract_source = contract
        .document
        .get("source")
        .and_then(Value::as_object)
        .ok_or_else(|| "opening initiative contract has no scenario source".to_owned())?;
    let source_path = contract_source
        .get("path")
        .and_then(Value::as_str)
        .ok_or_else(|| "opening initiative contract source path is absent".to_owned())?;
    let source_sha256 = contract_source
        .get("sha256")
        .and_then(Value::as_str)
        .ok_or_else(|| "opening initiative contract source digest is absent".to_owned())?;
    if source.path != source_path
        || source.sha256 != source_sha256
        || !is_lower_hex(&source.sha256, 64)
        || source.pointer != "/initiative"
    {
        return Err("opening initiative source binding is inconsistent".to_owned());
    }

    Ok(Some(VerifiedOpeningInitiative {
        scenario_id: resolution.scenario_id,
        mode: resolution.mode,
        holder_side,
        opening_stage: OpeningInitiativePosition {
            game_turn: opening_stage.game_turn,
            opstage: opening_stage.opstage,
        },
        fixed_through: OpeningInitiativePosition {
            game_turn: fixed_through.game_turn,
            opstage: fixed_through.opstage,
        },
        source_path: source.path,
        source_sha256: source.sha256,
        source_pointer: source.pointer,
        contract_sha256: contract.contract_sha256.clone(),
        bundle_id: contract.bundle_identity.bundle_id().to_owned(),
    }))
}

fn validate_hotseat_scheduled_opening_arrivals(
    resolution: HotseatScheduledOpeningArrivalsResolution,
    contract: &VerifiedSetupHotseat,
) -> Result<Vec<VerifiedScheduledOpeningArrival>, String> {
    let source_pin = contract
        .document
        .get("content_bundle")
        .and_then(|bundle| bundle.get("source_pin"))
        .ok_or_else(|| "scheduled-arrival contract source pin is absent".to_owned())?;
    let expected_commit = source_pin
        .get("commit")
        .and_then(Value::as_str)
        .ok_or_else(|| "scheduled-arrival contract source commit is absent".to_owned())?;
    let expected_tree = source_pin
        .get("tree")
        .and_then(Value::as_str)
        .ok_or_else(|| "scheduled-arrival contract source tree is absent".to_owned())?;
    let supported = contract.mode == "land-only";
    if resolution.schema_version != 1
        || resolution.scenario_id != contract.scenario_id
        || resolution.mode != contract.mode
        || resolution.contract_sha256 != contract.contract_sha256
        || resolution.bundle_id != contract.bundle_identity.bundle_id()
        || resolution.source_pin.commit != expected_commit
        || resolution.source_pin.tree != expected_tree
        || resolution.supported != supported
        || resolution.events.len() > 128
        || (supported != resolution.scenario_start.is_some())
        || (!supported && !resolution.events.is_empty())
    {
        return Err("scheduled-arrival projection binding or scope is invalid".to_owned());
    }
    let scenario_source = contract
        .document
        .get("source")
        .ok_or_else(|| "scheduled-arrival scenario source binding is absent".to_owned())?;
    let expected_scenario_path = scenario_source
        .get("path")
        .and_then(Value::as_str)
        .ok_or_else(|| "scheduled-arrival scenario path is absent".to_owned())?;
    let expected_scenario_sha = scenario_source
        .get("sha256")
        .and_then(Value::as_str)
        .ok_or_else(|| "scheduled-arrival scenario digest is absent".to_owned())?;
    let scenario_start = resolution
        .scenario_start
        .as_ref()
        .map(|time| (time.game_turn, time.opstage));
    if scenario_start.is_some_and(|(turn, stage)| turn == 0 || !(1..=3).contains(&stage)) {
        return Err("scheduled-arrival scenario start is invalid".to_owned());
    }

    let mut event_ids = BTreeSet::new();
    let mut unit_ids = BTreeSet::new();
    let mut requirement_ids = BTreeSet::new();
    let mut arrivals = Vec::with_capacity(resolution.events.len());
    for event in resolution.events {
        let expected_oa_path = match event.unit_id.split(':').nth(1) {
            Some("cw") => "data/oa/cw.json",
            Some("de") => "data/oa/de.json",
            Some("it") => "data/oa/it.json",
            _ => return Err("scheduled-arrival unit nation is invalid".to_owned()),
        };
        let expected_side = if expected_oa_path == "data/oa/cw.json" {
            "cw"
        } else {
            "axis"
        };
        let event_row = event
            .event_id
            .strip_prefix("reinforcement-schedule:row-")
            .and_then(|value| value.parse::<u32>().ok())
            .ok_or_else(|| "scheduled-arrival event ID is malformed".to_owned())?;
        let setup_requirement = contract
            .selections
            .iter()
            .find(|selection| selection.side.as_str() == event.side)
            .and_then(|selection| {
                selection
                    .requirements
                    .iter()
                    .find(|requirement| requirement.id == event.setup_requirement_id)
            })
            .ok_or_else(|| {
                "scheduled-arrival setup requirement is not source-verified".to_owned()
            })?;
        let (start_turn, start_stage) = scenario_start
            .ok_or_else(|| "scheduled-arrival scope has no verified start time".to_owned())?;
        if !is_lower_hex(&event.schedule_source.sha256, 64)
            || !is_lower_hex(&event.oa_source.sha256, 64)
            || !is_lower_hex(&event.ruling.sha256, 64)
            || event.event_id != format!("reinforcement-schedule:row-{event_row:04}")
            || event_row == 0
            || event.schedule_source.path != "data/tables/reinforcement-schedule.json"
            || event.schedule_source.pointer != format!("/rows/{}", event_row - 1)
            || event.setup_source.path != expected_scenario_path
            || event.setup_source.sha256 != expected_scenario_sha
            || event.setup_source.pointer != setup_requirement.source_pointer
            || event.oa_source.path != expected_oa_path
            || !is_oa_unit_pointer(&event.oa_source.pointer)
            || event.ruling.reference != "R-096"
            || event.ruling.path != "rulings/R-096.md"
            || event.side != expected_side
            || !(1..=111).contains(&event.game_turn)
            || !(1..=3).contains(&event.opstage)
            || (event.game_turn, event.opstage) <= (start_turn, start_stage)
            || event.setup_source_pointer != setup_requirement.source_pointer
            || setup_requirement.unit_id != event.unit_id
            || setup_requirement.location_id != event.opening_location
            || !is_valid_hex_id(&event.opening_location)
            || !event_ids.insert(event.event_id.clone())
            || !unit_ids.insert(event.unit_id.clone())
            || !requirement_ids.insert(event.setup_requirement_id.clone())
            || event.setup_requirement_id.is_empty()
            || event.setup_requirement_id.len() > 192
            || expected_scenario_path.is_empty()
            || !is_lower_hex(expected_scenario_sha, 64)
        {
            return Err("scheduled-arrival source identity or event shape is invalid".to_owned());
        }
        arrivals.push(VerifiedScheduledOpeningArrival {
            event_id: event.event_id,
            side: event.side,
            unit_id: event.unit_id,
            game_turn: event.game_turn,
            opstage: event.opstage,
            setup_requirement_id: event.setup_requirement_id,
            opening_location: event.opening_location,
            ruling_reference: event.ruling.reference,
        });
    }
    Ok(arrivals)
}

fn is_oa_unit_pointer(pointer: &str) -> bool {
    let mut parts = pointer.split('/');
    matches!(parts.next(), Some(""))
        && matches!(parts.next(), Some("formations"))
        && parts
            .next()
            .is_some_and(|value| value.parse::<usize>().is_ok())
        && matches!(parts.next(), Some("units"))
        && parts
            .next()
            .is_some_and(|value| value.parse::<usize>().is_ok())
        && parts.next().is_none()
}

fn validate_hotseat_initial_units(
    resolution: HotseatInitialUnitsResolution,
    contract: &VerifiedSetupHotseat,
    map_cells: &[VerifiedMapCell],
) -> Result<Vec<VerifiedInitialUnit>, String> {
    if resolution.scenario_id != contract.scenario_id
        || resolution.mode != contract.mode
        || resolution.contract_sha256 != contract.contract_sha256
        || resolution.bundle_id != contract.bundle_identity.bundle_id()
    {
        return Err("hotseat initial-unit binding mismatch".to_owned());
    }

    match contract.initial_unit_state_schema_version {
        None if resolution.schema_version == 0 && resolution.units.is_empty() => {
            return Ok(Vec::new());
        }
        Some(HOTSEAT_INITIAL_UNIT_STATE_SCHEMA_VERSION)
            if resolution.schema_version == HOTSEAT_INITIAL_UNIT_STATE_SCHEMA_VERSION => {}
        _ => return Err("hotseat initial-unit state schema is unsupported".to_owned()),
    }

    let mut verified_units = Vec::with_capacity(resolution.units.len());
    let mut registry = UnitRegistry::default();
    let location_registry = LocationNodeRegistry::new(
        map_cells
            .iter()
            .map(|cell| LocationNode::Hex(cell.id.clone())),
    )
    .map_err(|error| format!("cannot build initial-unit map registry: {error}"))?;
    let mut seen = BTreeSet::new();

    for unit in resolution.units {
        let requirement = contract
            .selections
            .iter()
            .flat_map(|selection| selection.requirements.iter())
            .find(|requirement| requirement.unit_id == unit.unit_id)
            .ok_or_else(|| "initial unit is not a verified fixed requirement".to_owned())?;
        let nation = unit
            .unit_id
            .strip_prefix("unit:")
            .and_then(|value| value.split_once(':'))
            .map(|(nation, _)| nation)
            .ok_or_else(|| "initial unit identity is malformed".to_owned())?;
        let expected_side = match nation {
            "cw" => "cw",
            "de" | "it" => "axis",
            _ => return Err("initial unit has an unsupported nation".to_owned()),
        };
        let expected_oa_path = format!("data/oa/{nation}.json");
        let expected_characteristics_reference = format!(
            "unit-characteristics:{nation}:{}",
            unit.characteristics.id_code
        );
        let expected_location = HexId::new(unit.location_id.clone())
            .map_err(|error| format!("initial unit has an invalid hex: {error}"))?;
        let node = LocationNode::Hex(expected_location.clone());
        if !seen.insert(unit.unit_id.clone())
            || unit.side != expected_side
            || unit.side != requirement_side(contract, requirement)
            || unit.location_id != requirement.location_id
            || unit.source_pointer != requirement.source_pointer
            || unit.nation != nation
            || unit.characteristics.reference != expected_characteristics_reference
            || unit.characteristics.id_code.is_empty()
            || unit.characteristics.unit_type.is_empty()
            || unit.characteristics.equivalent.is_empty()
            || unit.characteristics.maximum_toe_points == 0
            || unit.strength.current_toe_points == 0
            || unit.strength.current_toe_points > unit.characteristics.maximum_toe_points
            || unit.strength.basis != "oa-understrength-mark"
            || unit.organization.chart_slots_filled.len() != 1
            || unit.organization.chart_slots_filled[0].is_empty()
            || !matches!(
                unit.organization.infantry_type.as_str(),
                "machine-gun" | "heavy-weapons"
            )
            || unit.organization.assigned_parent.is_some()
            || unit.weapon_system_points_status != "not-derived"
            || !unit.weapon_system_points.is_empty()
            || unit.source.oa_path != expected_oa_path
            || !is_lower_hex(&unit.source.oa_sha256, 64)
            || unit.source.characteristics_path != "data/tables/unit-characteristics.json"
            || !is_lower_hex(&unit.source.characteristics_sha256, 64)
        {
            return Err("initial unit does not match its verified source row".to_owned());
        }
        location_registry
            .validate(&UnitLocation::at(node.clone()))
            .map_err(|error| {
                format!("initial unit location is not in the verified map: {error}")
            })?;

        let runtime_id = RuntimeUnitId::new(unit.unit_id.clone())
            .map_err(|error| format!("invalid initial runtime unit ID: {error}"))?;
        let definition_id = UnitDefinitionId::new(unit.unit_id.clone())
            .map_err(|error| format!("invalid initial unit definition ID: {error}"))?;
        let side = SideId::new(unit.side.clone())
            .map_err(|error| format!("invalid initial unit side: {error}"))?;
        let nation = NationId::new(unit.nation.clone())
            .map_err(|error| format!("invalid initial unit nation: {error}"))?;
        let state = UnitState::new(
            runtime_id,
            definition_id,
            side,
            nation,
            UnitLocation::at(node),
        );
        registry
            .insert(state.clone())
            .map_err(|error| format!("cannot register initial unit: {error}"))?;
        verified_units.push(VerifiedInitialUnit {
            state,
            source_pointer: unit.source_pointer,
            characteristics: VerifiedInitialCharacteristics {
                id_code: unit.characteristics.id_code,
                reference: unit.characteristics.reference,
                unit_type: unit.characteristics.unit_type,
                equivalent: unit.characteristics.equivalent,
                maximum_toe_points: unit.characteristics.maximum_toe_points,
            },
            organization: VerifiedInitialOrganization {
                chart_slots_filled: unit.organization.chart_slots_filled,
                infantry_type: unit.organization.infantry_type,
                assigned_parent: unit.organization.assigned_parent,
            },
            strength: VerifiedInitialStrength {
                basis: VerifiedInitialStrengthBasis::OaUnderstrengthMark,
                current_toe_points: unit.strength.current_toe_points,
            },
            weapon_system_points_status: VerifiedWeaponSystemPointsStatus::NotDerived,
            weapon_system_points: unit
                .weapon_system_points
                .into_iter()
                .map(|weapon| VerifiedInitialWeaponPoints {
                    weapon_id: weapon.weapon_id,
                    points: weapon.points,
                })
                .collect(),
            source: VerifiedInitialUnitSource {
                oa_path: unit.source.oa_path,
                oa_sha256: unit.source.oa_sha256,
                characteristics_path: unit.source.characteristics_path,
                characteristics_sha256: unit.source.characteristics_sha256,
            },
        });
    }
    Ok(verified_units)
}

fn validate_hotseat_initial_supplies(
    resolution: HotseatInitialSuppliesResolution,
    contract: &VerifiedSetupHotseat,
    map_cells: &[VerifiedMapCell],
) -> Result<Vec<VerifiedInitialSupply>, String> {
    if resolution.scenario_id != contract.scenario_id
        || resolution.mode != contract.mode
        || resolution.contract_sha256 != contract.contract_sha256
        || resolution.bundle_id != contract.bundle_identity.bundle_id()
        || resolution.complete
    {
        return Err("hotseat starting-supply binding or coverage mismatch".to_owned());
    }
    match contract.initial_supply_state_schema_version {
        None if resolution.schema_version == 0 && resolution.units.is_empty() => {
            return Ok(Vec::new());
        }
        Some(LEGACY_HOTSEAT_INITIAL_SUPPLY_STATE_SCHEMA_VERSION)
            if resolution.schema_version == LEGACY_HOTSEAT_INITIAL_SUPPLY_STATE_SCHEMA_VERSION => {}
        Some(LEGACY_HOTSEAT_V10_INITIAL_SUPPLY_STATE_SCHEMA_VERSION)
            if resolution.schema_version
                == LEGACY_HOTSEAT_V10_INITIAL_SUPPLY_STATE_SCHEMA_VERSION => {}
        Some(LEGACY_HOTSEAT_V10_NAMED_SUPPLY_STATE_SCHEMA_VERSION)
            if resolution.schema_version
                == LEGACY_HOTSEAT_V10_NAMED_SUPPLY_STATE_SCHEMA_VERSION => {}
        Some(LEGACY_HOTSEAT_V10_TRIPOLI_SUPPLY_STATE_SCHEMA_VERSION)
            if resolution.schema_version
                == LEGACY_HOTSEAT_V10_TRIPOLI_SUPPLY_STATE_SCHEMA_VERSION => {}
        Some(HOTSEAT_INITIAL_SUPPLY_STATE_SCHEMA_VERSION)
            if resolution.schema_version == HOTSEAT_INITIAL_SUPPLY_STATE_SCHEMA_VERSION => {}
        _ => return Err("hotseat starting-supply schema is unsupported".to_owned()),
    }

    let source = contract
        .document
        .get("source")
        .ok_or_else(|| "hotseat starting-supply source binding is absent".to_owned())?;
    let expected_source_path = scenario_source_path(&contract.scenario_id)?;
    let expected_source_sha = source
        .get("sha256")
        .and_then(Value::as_str)
        .ok_or_else(|| "hotseat starting-supply source digest is absent".to_owned())?;
    let mut ids = BTreeSet::new();
    let legacy_supply_schema = contract.initial_supply_state_schema_version
        == Some(LEGACY_HOTSEAT_INITIAL_SUPPLY_STATE_SCHEMA_VERSION);
    let mut source_group_indices: BTreeMap<String, (u32, BTreeSet<u32>)> = BTreeMap::new();
    let mut source_group_samples: BTreeMap<String, VerifiedInitialSupply> = BTreeMap::new();
    let mut supplies = Vec::with_capacity(resolution.units.len());

    for unit in resolution.units {
        let pointer_prefix = format!(
            "/abstractions/air_and_logistics/replaces/{}/supply/",
            unit.owner
        );
        let index_text = unit
            .source_pointer
            .strip_prefix(&pointer_prefix)
            .ok_or_else(|| "starting-supply source pointer is malformed".to_owned())?;
        let index = index_text
            .parse::<usize>()
            .map_err(|_| "starting-supply source pointer is malformed".to_owned())?;
        let group_count = unit.source_group_count.unwrap_or(1);
        let group_index = unit.source_group_index.unwrap_or(1);
        let location_kind = unit.location_kind.as_deref().unwrap_or("hex");
        let is_box = location_kind == "holding-box";
        let is_current_location_schema = contract.initial_supply_state_schema_version
            == Some(LEGACY_HOTSEAT_V10_TRIPOLI_SUPPLY_STATE_SCHEMA_VERSION)
            || contract.initial_supply_state_schema_version
                == Some(HOTSEAT_INITIAL_SUPPLY_STATE_SCHEMA_VERSION);
        let location_is_valid = match location_kind {
            "hex" => {
                let Ok(location) = HexId::new(unit.location_id.clone()) else {
                    return Err("starting-supply location is invalid".to_owned());
                };
                map_cells
                    .iter()
                    .find(|cell| cell.id == location)
                    .is_some_and(|cell| cell.terrain == unit.terrain)
            }
            "holding-box" => {
                LocationNodeId::new(unit.location_id.clone()).is_ok()
                    && is_current_location_schema
                    && unit.location_id == "tripoli"
                    && contract.scenario_id == "scenario:grazianis-offensive"
                    && contract.mode == "land-only"
                    && unit.owner == "axis"
                    && unit.place_id == "tripoli"
                    && unit.place_kind == "holding-box"
                    && unit.terrain == "off-map"
                    && unit.supply_limit == 0
                    && unit.ammo_points == 5
                    && unit.fuel_points == 60
                    && unit.source_group_count == Some(8)
                    && unit
                        .source_group_index
                        .is_some_and(|index| (1..=8).contains(&index))
                    && unit.forced_setup_rule.is_none()
            }
            _ => false,
        };
        let group_count_is_valid = if is_box {
            group_count == 8 && (1..=8).contains(&group_index)
        } else {
            (2..=5).contains(&group_count) && (1..=group_count).contains(&group_index)
        };
        let group_metadata_is_valid = match (unit.source_group_count, unit.source_group_index) {
            (None, None) => unit.forced_setup_rule.is_none() && !is_box,
            (Some(count), Some(ordinal)) => {
                count == group_count
                    && ordinal == group_index
                    && group_count_is_valid
                    && if is_box {
                        unit.forced_setup_rule.is_none()
                    } else {
                        unit.forced_setup_rule.as_deref()
                            == (count
                                > if unit.place_kind == "major-city" {
                                    5
                                } else {
                                    3
                                })
                            .then_some("CNA1979:59.65")
                    }
            }
            _ => false,
        };
        let expected_id = format!(
            "starting-supply-{}-replaces-{index}-{group_index}",
            unit.owner
        );
        let side_is_verified = contract
            .selections
            .iter()
            .any(|selection| selection.side.as_str() == unit.owner);
        let expected_limit = match location_kind {
            "holding-box" => 0,
            "hex" if unit.place_kind == "major-city" => 5,
            "hex" => 3,
            _ => u32::MAX,
        };
        let location_kind_is_valid = if is_current_location_schema {
            unit.location_kind
                .as_deref()
                .is_some_and(|kind| matches!(kind, "hex" | "holding-box"))
        } else {
            unit.location_kind.is_none()
        };
        if !matches!(unit.owner.as_str(), "axis" | "cw")
            || !side_is_verified
            || !ids.insert(unit.inventory_id.clone())
            || !location_kind_is_valid
            || !location_is_valid
            || !group_metadata_is_valid
            || legacy_supply_schema && unit.source_group_count.is_some()
            || unit.inventory_id != expected_id
            || unit.kind != "regular-supply-unit"
            || !is_valid_place_id(&unit.place_id)
            || if is_box {
                unit.place_kind != "holding-box"
            } else {
                !matches!(
                    unit.place_kind.as_str(),
                    "major-city" | "village" | "bir" | "oasis" | "feature"
                )
            }
            || unit.ammo_points > 40
            || unit.fuel_points > 60
            || unit.ammo_points == 0 && unit.fuel_points == 0
            || unit.supply_limit != expected_limit
            || unit.source.scenario_path != expected_source_path
            || unit.source.scenario_sha256 != expected_source_sha
            || unit.source.places_path != "data/map/places.json"
            || !is_lower_hex(&unit.source.places_sha256, 64)
            || unit.source.map_path != "data/map/hexes.json"
            || !is_lower_hex(&unit.source.map_sha256, 64)
        {
            return Err("starting-supply entry does not match its verified source row".to_owned());
        }
        let supply = VerifiedInitialSupply {
            inventory_id: unit.inventory_id,
            owner: unit.owner,
            kind: unit.kind,
            location: unit.location_id,
            location_kind: unit.location_kind,
            place_id: unit.place_id,
            place_kind: unit.place_kind,
            terrain: unit.terrain,
            ammo_points: unit.ammo_points,
            fuel_points: unit.fuel_points,
            supply_limit: unit.supply_limit,
            source_pointer: unit.source_pointer,
            source_group_count: unit.source_group_count,
            source_group_index: unit.source_group_index,
            forced_setup_rule: unit.forced_setup_rule,
            source: unit.source,
        };
        let group_entry = source_group_indices
            .entry(supply.source_pointer.clone())
            .or_insert_with(|| (group_count, BTreeSet::new()));
        if group_entry.0 != group_count || !group_entry.1.insert(group_index) {
            return Err(
                "starting-supply source group has conflicting or duplicate members".to_owned(),
            );
        }
        if let Some(sample) = source_group_samples.get(supply.source_pointer()) {
            if sample.owner != supply.owner
                || sample.kind != supply.kind
                || sample.location != supply.location
                || sample.location_kind != supply.location_kind
                || sample.place_id != supply.place_id
                || sample.place_kind != supply.place_kind
                || sample.terrain != supply.terrain
                || sample.ammo_points != supply.ammo_points
                || sample.fuel_points != supply.fuel_points
                || sample.supply_limit != supply.supply_limit
                || sample.source_group_count != supply.source_group_count
                || sample.forced_setup_rule != supply.forced_setup_rule
                || sample.source != supply.source
            {
                return Err("starting-supply source group members disagree".to_owned());
            }
        } else {
            source_group_samples.insert(supply.source_pointer.clone(), supply.clone());
        }
        supplies.push(supply);
    }
    for (pointer, (group_count, indexes)) in &source_group_indices {
        if indexes.len() != *group_count as usize
            || (1..=*group_count).any(|index| !indexes.contains(&index))
        {
            return Err(format!(
                "starting-supply source group {pointer} is incomplete"
            ));
        }
    }

    let mut location_groups: BTreeMap<
        (String, String),
        BTreeMap<String, Vec<&VerifiedInitialSupply>>,
    > = BTreeMap::new();
    for supply in &supplies {
        location_groups
            .entry((
                supply.location_kind().to_owned(),
                supply.location().to_owned(),
            ))
            .or_default()
            .entry(supply.source_pointer.clone())
            .or_default()
            .push(supply);
    }
    for groups in location_groups.into_values() {
        let first = groups
            .values()
            .next()
            .and_then(|group| group.first())
            .ok_or_else(|| "starting-supply location has no members".to_owned())?;
        let limit = first.supply_limit;
        if groups
            .values()
            .flat_map(|group| group.iter())
            .any(|supply| supply.supply_limit != limit)
        {
            return Err("starting-supply location has conflicting capacity facts".to_owned());
        }
        let count = groups.values().map(Vec::len).sum::<usize>();
        if first.location_kind() == "holding-box" {
            if groups.len() != 1
                || count != 8
                || groups.values().next().is_none_or(|group| group.len() != 8)
                || first.location() != "tripoli"
            {
                return Err(
                    "Tripoli opening supply must be one complete eight-counter group".to_owned(),
                );
            }
            continue;
        }
        if count > limit as usize {
            if groups.len() != 1 {
                return Err("starting-supply location exceeds its verified unit limit".to_owned());
            }
            let (pointer, group) = groups
                .iter()
                .next()
                .ok_or_else(|| "starting-supply location has no source group".to_owned())?;
            let forced = group.first().is_some_and(|supply| {
                supply.source_group_count.unwrap_or(1) as usize == group.len()
                    && supply.source_group_count.unwrap_or(1) > limit
                    && supply.forced_setup_rule.as_deref() == Some("CNA1979:59.65")
                    && source_group_samples
                        .get(pointer)
                        .is_some_and(|sample| sample.source_pointer.as_str() == pointer.as_str())
            });
            if !forced {
                return Err("starting-supply location exceeds its verified unit limit".to_owned());
            }
        } else if groups
            .values()
            .flat_map(|group| group.iter())
            .any(|supply| supply.forced_setup_rule.is_some())
        {
            return Err("starting-supply forced-setup rule is not required".to_owned());
        }
    }
    Ok(supplies)
}

fn is_valid_place_id(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

fn requirement_side<'a>(
    contract: &'a VerifiedSetupHotseat,
    requirement: &VerifiedSetupRequirement,
) -> &'a str {
    contract
        .selections
        .iter()
        .find(|selection| {
            selection
                .requirements
                .iter()
                .any(|candidate| candidate.id == requirement.id)
        })
        .map(|selection| selection.side.as_str())
        .unwrap_or("")
}

fn validate_hotseat_map_resolution(
    map: HotseatMapResolution,
    contract: &VerifiedSetupHotseat,
    supplies: &HotseatInitialSuppliesResolution,
) -> Result<Vec<VerifiedMapCell>, String> {
    if map.scenario_id != contract.scenario_id
        || map.mode != contract.mode
        || map.contract_sha256 != contract.contract_sha256
        || map.bundle_id != contract.bundle_identity.bundle_id()
        || map.path != "data/map/hexes.json"
        || !is_lower_hex(&map.sha256, 64)
    {
        return Err("hotseat map binding mismatch".to_owned());
    }
    if supplies.scenario_id != contract.scenario_id
        || supplies.mode != contract.mode
        || supplies.contract_sha256 != contract.contract_sha256
        || supplies.bundle_id != contract.bundle_identity.bundle_id()
        || supplies.complete
    {
        return Err("hotseat starting-supply binding or coverage mismatch".to_owned());
    }

    let mut expected_ids = BTreeSet::new();
    for selection in &contract.selections {
        for requirement in &selection.requirements {
            if requirement.location_kind == "fixed-hex" {
                expected_ids.insert(requirement.location_id.clone());
            }
        }
    }
    for group in &contract.groups {
        if group.location_kind == "fixed-hex" {
            expected_ids.insert(group.location_id.clone());
        }
    }
    for candidate in &contract.conditional_opening_reserve_candidates {
        expected_ids.insert(candidate.location.hex_id.clone());
    }
    for group in &contract.player_supply_groups {
        expected_ids.extend(group.location_options.iter().cloned());
    }
    for group in &contract.opening_dummy_supply_groups {
        expected_ids.extend(group.location_options.iter().cloned());
    }
    if let Some(terminal) = &contract.opening_rail_terminal {
        expected_ids.insert(terminal.hex_id.clone());
    }
    expected_ids.extend(
        supplies
            .units
            .iter()
            .filter(|supply| supply.location_kind.as_deref() != Some("holding-box"))
            .map(|supply| supply.location_id.clone()),
    );
    let mut cells = Vec::with_capacity(map.cells.len());
    let mut cell_ids = BTreeSet::new();
    for cell in map.cells {
        if !is_valid_hex_id(&cell.id)
            || !is_valid_terrain_id(&cell.terrain)
            || cell.settlement.as_deref().is_some_and(|settlement| {
                !matches!(settlement, "major-city" | "village" | "bir" | "oasis")
            })
            || !cell_ids.insert(cell.id.clone())
        {
            return Err("hotseat map resolution contains an invalid or duplicate cell".to_owned());
        }
        let id = HexId::new(cell.id.clone())
            .map_err(|error| format!("cannot construct verified hex identity: {error}"))?;
        cells.push(VerifiedMapCell {
            id,
            terrain: cell.terrain,
            settlement: cell.settlement,
        });
    }
    if cell_ids != expected_ids {
        return Err("hotseat map resolution has incomplete fixed-location coverage".to_owned());
    }
    let registry =
        LocationNodeRegistry::new(cells.iter().map(|cell| LocationNode::Hex(cell.id.clone())))
            .map_err(|error| format!("cannot build verified map location registry: {error}"))?;
    for location_id in expected_ids {
        let hex = HexId::new(location_id)
            .map_err(|error| format!("cannot construct expected hex identity: {error}"))?;
        registry
            .validate(&UnitLocation::at(LocationNode::Hex(hex)))
            .map_err(|_| "fixed setup location is absent from verified map".to_owned())?;
    }
    cells.sort_by(|left, right| left.id.cmp(&right.id));
    Ok(cells)
}

fn is_valid_terrain_id(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

fn fixed_checkout_paths() -> Result<(PathBuf, PathBuf, PathBuf), String> {
    let runtime_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let project_root = runtime_dir
        .parent()
        .ok_or_else(|| "runtime checkout has no project root".to_owned())?
        .to_path_buf();
    let upstream_root = project_root.join("vendor/cna");
    let verifier = project_root.join("scripts/setup_contract.py");
    let python = pinned_environment_python(&project_root);
    let upstream_project = upstream_root.join("pyproject.toml");

    for (path, label) in [
        (&verifier, "setup-contract verifier"),
        (&upstream_project, "pinned upstream project"),
    ] {
        let metadata = fs::symlink_metadata(path)
            .map_err(|error| format!("{label} is unavailable at {}: {error}", path.display()))?;
        if metadata.file_type().is_symlink() || !metadata.is_file() {
            return Err(format!("{label} is not a regular file: {}", path.display()));
        }
    }
    // Virtual environments commonly expose their interpreter as a symlink
    // to the pinned base Python. The path is fixed by this checkout and is
    // never supplied by the contract or command caller.
    let metadata = fs::metadata(&python).map_err(|error| {
        format!(
            "locked Python environment is unavailable at {}; run the repository's locked upstream environment setup first: {error}",
            python.display()
        )
    })?;
    if !metadata.is_file() {
        return Err(format!(
            "locked Python interpreter does not resolve to a regular file: {}",
            python.display()
        ));
    }
    Ok((upstream_root, verifier, python))
}

#[cfg(windows)]
fn pinned_environment_python(project_root: &Path) -> PathBuf {
    project_root.join(".venv/Scripts/python.exe")
}

#[cfg(not(windows))]
fn pinned_environment_python(project_root: &Path) -> PathBuf {
    project_root.join(".venv/bin/python")
}

fn absolute_input_file(path: &Path) -> Result<PathBuf, String> {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map_err(|error| format!("cannot resolve current directory: {error}"))?
            .join(path)
    };
    let metadata = fs::symlink_metadata(&absolute)
        .map_err(|error| format!("contract file is unavailable: {error}"))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err("contract path must name a regular, non-symlink file".to_owned());
    }
    Ok(absolute)
}

fn validate_contract_document(
    parsed: ContractDocument,
    document: Value,
    scenario_id: &str,
    side: SetupSide,
    deployment_index: usize,
) -> Result<VerifiedSetupContract, String> {
    if parsed.schema_version != CONTRACT_VERSION || parsed.contract_kind != CONTRACT_KIND {
        return Err("verified contract has an unsupported schema version or kind".to_owned());
    }
    if parsed.selection.scenario_id != scenario_id
        || parsed.selection.side != side.as_str()
        || parsed.selection.deployment_index != deployment_index as u64
    {
        return Err("verified contract selection does not match the command".to_owned());
    }
    if parsed.coverage.kind != "single-fixed-unit-row"
        || parsed.coverage.complete
        || parsed.coverage.start_eligible
    {
        return Err("contract v1 must remain incomplete and not Start-eligible".to_owned());
    }
    let row_pointer = format!("/sides/{}/deployments/{deployment_index}", side.as_str());
    if parsed.source.block_provenance != scenario_id
        || parsed.source.row_pointer != row_pointer
        || parsed.source.path != scenario_source_path(scenario_id)?
        || parsed.source.size_bytes == 0
        || !is_lower_hex(&parsed.source.sha256, 64)
    {
        return Err("verified contract has an invalid source binding".to_owned());
    }

    if parsed.requirements.len() != 1 {
        return Err("contract v1 must contain exactly one verified requirement".to_owned());
    }
    let requirement = &parsed.requirements[0];
    let expected_requirement = format!(
        "setup.{}.deployment.{deployment_index}.unit.0.location",
        side.as_str()
    );
    if requirement.id != expected_requirement
        || requirement.side != side.as_str()
        || requirement.source_pointer != row_pointer
        || !is_valid_unit_id(&requirement.unit_id)
        || requirement.location.kind != "fixed-hex"
        || !is_valid_hex_id(&requirement.location.id)
    {
        return Err("verified fixed-placement requirement is malformed".to_owned());
    }
    if !is_lower_hex(&parsed.content_bundle.content_sha256, 64)
        || !is_lower_hex(&parsed.content_bundle.source_pin.commit, 40)
        || !is_lower_hex(&parsed.content_bundle.source_pin.tree, 40)
        || !is_lower_hex(&parsed.contract_sha256, 64)
    {
        return Err("verified contract contains malformed content identity fields".to_owned());
    }

    let identity = BundleIdentity::from_components(
        1,
        parsed.content_bundle.content_sha256.clone(),
        parsed.content_bundle.source_pin.commit.clone(),
        parsed.content_bundle.source_pin.tree.clone(),
    )
    .map_err(|error| format!("cannot construct verified content identity: {error}"))?;
    if identity.bundle_id() != parsed.content_bundle.bundle_id {
        return Err("verified contract bundle ID does not match its content pins".to_owned());
    }

    let mut unsigned = document.clone();
    let object = unsigned
        .as_object_mut()
        .ok_or_else(|| "verified contract output must be an object".to_owned())?;
    object.remove("contract_sha256");
    let recomputed = canonical_state_hash(&unsigned)
        .map_err(|error| format!("cannot check verified contract digest: {error}"))?;
    if recomputed.strip_prefix("sha256:") != Some(parsed.contract_sha256.as_str()) {
        return Err("verified contract digest does not match its canonical content".to_owned());
    }

    Ok(VerifiedSetupContract {
        document,
        scenario_id: scenario_id.to_owned(),
        side,
        deployment_index,
        requirement_id: requirement.id.clone(),
        unit_id: requirement.unit_id.clone(),
        location_id: requirement.location.id.clone(),
        contract_sha256: parsed.contract_sha256,
        bundle_identity: identity,
    })
}

fn validate_selection_contract_document(
    parsed: SelectionContractDocument,
    document: Value,
    scenario_id: &str,
    side: SetupSide,
    mode: Option<&str>,
) -> Result<VerifiedSetupSelection, String> {
    if parsed.schema_version != SELECTION_CONTRACT_VERSION
        || parsed.contract_kind != SELECTION_CONTRACT_KIND
    {
        return Err("verified selection has an unsupported schema version or kind".to_owned());
    }
    if parsed.selection.scenario_id != scenario_id || parsed.selection.side != side.as_str() {
        return Err("verified selection does not match the command".to_owned());
    }
    if parsed.source.path != scenario_source_path(scenario_id)?
        || parsed.source.block_provenance != scenario_id
        || parsed.source.size_bytes == 0
        || !is_lower_hex(&parsed.source.sha256, 64)
    {
        return Err("verified selection source binding is malformed".to_owned());
    }

    let coverage = &parsed.coverage;
    let provenance_valid = match (coverage.kind.as_str(), coverage.inherited_block.as_ref()) {
        ("direct-fixed-single-unit-rows", None) => true,
        ("inherited-fixed-single-unit-rows", Some(inherited)) => {
            validate_scenario_id(&inherited.scenario_id).is_ok()
                && inherited.scenario_id != scenario_id
                && scenario_source_path(&inherited.scenario_id)? == inherited.path
                && inherited.size_bytes > 0
                && is_lower_hex(&inherited.sha256, 64)
        }
        _ => false,
    };
    if !provenance_valid
        || coverage.complete
        || coverage.start_eligible
        || coverage.deployment_row_count
            != coverage.supported_requirement_count + coverage.uninterpreted_row_indexes.len()
        || coverage.supported_requirement_count != parsed.requirements.len()
        || parsed.requirements.len() < 2
        || coverage
            .ignored_fields
            .iter()
            .any(|field| !matches!(field.as_str(), "notes" | "trucks"))
        || coverage
            .ignored_fields
            .windows(2)
            .any(|pair| pair[0] >= pair[1])
    {
        return Err(
            "selection contract must remain source-bound, partial, and not Start-eligible"
                .to_owned(),
        );
    }

    let mut uninterpreted = BTreeSet::new();
    for index in &coverage.uninterpreted_row_indexes {
        if *index >= coverage.deployment_row_count || !uninterpreted.insert(*index) {
            return Err("selection coverage has an invalid uninterpreted row index".to_owned());
        }
    }
    let mut requirement_ids = BTreeSet::new();
    let mut unit_ids = BTreeSet::new();
    let mut requirement_indexes = BTreeSet::new();
    let mut requirements = Vec::with_capacity(parsed.requirements.len());
    let mut previous_index = None;
    for requirement in &parsed.requirements {
        let pointer_prefix = format!("/sides/{}/deployments/", side.as_str());
        let index_text = requirement
            .source_pointer
            .strip_prefix(&pointer_prefix)
            .ok_or_else(|| "selection requirement source pointer is malformed".to_owned())?;
        let index = index_text
            .parse::<usize>()
            .map_err(|_| "selection requirement source pointer is malformed".to_owned())?;
        let expected_pointer = format!("{pointer_prefix}{index}");
        let expected_id = format!("setup.{}.deployment.{index}.unit.0.location", side.as_str());
        let fixed_hex =
            requirement.location.kind == "fixed-hex" && is_valid_hex_id(&requirement.location.id);
        let tripolitania_box = scenario_id == "scenario:grazianis-offensive"
            && side == SetupSide::Axis
            && mode == Some("land-only")
            && index == 25
            && requirement.unit_id == "unit:it:4th-fanterie-mtr-regt"
            && requirement.location.kind == "holding-box"
            && requirement.location.id == "tripolitania";
        if requirement.source_pointer != expected_pointer
            || requirement.id != expected_id
            || requirement.side != side.as_str()
            || !is_valid_unit_id(&requirement.unit_id)
            || !(fixed_hex || tripolitania_box)
            || index >= coverage.deployment_row_count
            || uninterpreted.contains(&index)
            || !requirement_indexes.insert(index)
            || !requirement_ids.insert(requirement.id.clone())
            || !unit_ids.insert(requirement.unit_id.clone())
            || previous_index.is_some_and(|previous| previous >= index)
        {
            return Err(
                "selection contract contains an invalid or duplicate requirement".to_owned(),
            );
        }
        previous_index = Some(index);
        requirements.push(VerifiedSetupRequirement {
            id: requirement.id.clone(),
            unit_id: requirement.unit_id.clone(),
            location_kind: requirement.location.kind.clone(),
            location_id: requirement.location.id.clone(),
            source_pointer: requirement.source_pointer.clone(),
        });
    }
    if requirement_indexes.len() + uninterpreted.len() != coverage.deployment_row_count {
        return Err("selection coverage does not partition its deployment rows".to_owned());
    }

    let content_sha256 = &parsed.content_bundle.content_sha256;
    let source_commit = &parsed.content_bundle.source_pin.commit;
    let source_tree = &parsed.content_bundle.source_pin.tree;
    if !is_lower_hex(content_sha256, 64)
        || !is_lower_hex(source_commit, 40)
        || !is_lower_hex(source_tree, 40)
        || !is_lower_hex(&parsed.contract_sha256, 64)
    {
        return Err("selection contains malformed content identity fields".to_owned());
    }
    let identity = BundleIdentity::from_components(
        1,
        content_sha256.clone(),
        source_commit.clone(),
        source_tree.clone(),
    )
    .map_err(|error| format!("cannot construct verified content identity: {error}"))?;
    if identity.bundle_id() != parsed.content_bundle.bundle_id {
        return Err("selection bundle ID does not match its content pins".to_owned());
    }
    let mut unsigned = document.clone();
    unsigned
        .as_object_mut()
        .ok_or_else(|| "verified selection output must be an object".to_owned())?
        .remove("contract_sha256");
    let recomputed = canonical_state_hash(&unsigned)
        .map_err(|error| format!("cannot check selection digest: {error}"))?;
    if recomputed.strip_prefix("sha256:") != Some(parsed.contract_sha256.as_str()) {
        return Err("selection digest does not match its canonical content".to_owned());
    }

    Ok(VerifiedSetupSelection {
        document,
        scenario_id: scenario_id.to_owned(),
        side,
        requirements,
        contract_sha256: parsed.contract_sha256,
        bundle_identity: identity,
        deployment_row_count: parsed.coverage.deployment_row_count,
        uninterpreted_row_count: parsed.coverage.uninterpreted_row_indexes.len(),
        ignored_fields: parsed.coverage.ignored_fields,
        coverage_kind: parsed.coverage.kind,
    })
}

fn validate_hotseat_contract_document(
    parsed: HotseatContractDocument,
    document: Value,
    scenario_id: &str,
    mode: &str,
) -> Result<VerifiedSetupHotseat, String> {
    let is_legacy_v3 = parsed.schema_version == LEGACY_HOTSEAT_V3_VERSION
        && parsed.contract_kind == LEGACY_HOTSEAT_V3_KIND
        && parsed.fixed_groups.is_none()
        && parsed.initial_unit_state_schema_version.is_none();
    let is_legacy_v4 = parsed.schema_version == LEGACY_HOTSEAT_V4_VERSION
        && parsed.contract_kind == LEGACY_HOTSEAT_V4_KIND
        && parsed.fixed_groups.is_some()
        && parsed.initial_unit_state_schema_version.is_none();
    let is_legacy_v5 = parsed.schema_version == LEGACY_HOTSEAT_V5_VERSION
        && parsed.contract_kind == LEGACY_HOTSEAT_V5_KIND
        && parsed.fixed_groups.is_some()
        && parsed.initial_unit_state_schema_version
            == Some(HOTSEAT_INITIAL_UNIT_STATE_SCHEMA_VERSION)
        && parsed.initial_supply_state_schema_version.is_none();
    let is_legacy_v6 = parsed.schema_version == LEGACY_HOTSEAT_V6_VERSION
        && parsed.contract_kind == LEGACY_HOTSEAT_V6_KIND
        && parsed.fixed_groups.is_some()
        && parsed.initial_unit_state_schema_version
            == Some(HOTSEAT_INITIAL_UNIT_STATE_SCHEMA_VERSION)
        && parsed.initial_supply_state_schema_version
            == Some(LEGACY_HOTSEAT_INITIAL_SUPPLY_STATE_SCHEMA_VERSION)
        && parsed.conditional_opening_reserve_candidates.is_none();
    let is_legacy_v7 = parsed.schema_version == LEGACY_HOTSEAT_V7_VERSION
        && parsed.contract_kind == LEGACY_HOTSEAT_V7_KIND
        && parsed.fixed_groups.is_some()
        && parsed.initial_unit_state_schema_version
            == Some(HOTSEAT_INITIAL_UNIT_STATE_SCHEMA_VERSION)
        && parsed.initial_supply_state_schema_version
            == Some(LEGACY_HOTSEAT_INITIAL_SUPPLY_STATE_SCHEMA_VERSION)
        && parsed.conditional_opening_reserve_candidates.is_some()
        && parsed.first_line_truck_splits.is_none();
    let is_legacy_v8 = parsed.schema_version == LEGACY_HOTSEAT_V8_VERSION
        && parsed.contract_kind == LEGACY_HOTSEAT_V8_KIND
        && parsed.fixed_groups.is_some()
        && parsed.initial_unit_state_schema_version
            == Some(HOTSEAT_INITIAL_UNIT_STATE_SCHEMA_VERSION)
        && parsed.initial_supply_state_schema_version
            == Some(LEGACY_HOTSEAT_INITIAL_SUPPLY_STATE_SCHEMA_VERSION)
        && parsed.conditional_opening_reserve_candidates.is_some()
        && parsed.first_line_truck_splits.is_some()
        && parsed.opening_headquarters.is_none();
    let is_legacy_v9 = parsed.schema_version == LEGACY_HOTSEAT_V9_VERSION
        && parsed.contract_kind == LEGACY_HOTSEAT_V9_KIND
        && parsed.fixed_groups.is_some()
        && parsed.initial_unit_state_schema_version
            == Some(HOTSEAT_INITIAL_UNIT_STATE_SCHEMA_VERSION)
        && parsed.initial_supply_state_schema_version
            == Some(LEGACY_HOTSEAT_INITIAL_SUPPLY_STATE_SCHEMA_VERSION)
        && parsed.conditional_opening_reserve_candidates.is_some()
        && parsed.first_line_truck_splits.is_some()
        && parsed.opening_headquarters.is_some();
    let is_legacy_v10_supply = parsed.schema_version == HOTSEAT_CONTRACT_VERSION
        && parsed.contract_kind == HOTSEAT_CONTRACT_KIND
        && parsed.fixed_groups.is_some()
        && parsed.initial_unit_state_schema_version
            == Some(HOTSEAT_INITIAL_UNIT_STATE_SCHEMA_VERSION)
        && parsed.initial_supply_state_schema_version
            == Some(LEGACY_HOTSEAT_INITIAL_SUPPLY_STATE_SCHEMA_VERSION)
        && parsed.conditional_opening_reserve_candidates.is_some()
        && parsed.first_line_truck_splits.is_some()
        && parsed.opening_headquarters.is_some()
        && parsed.player_supply_groups.is_none();
    let is_legacy_v10_player_supply = parsed.schema_version == HOTSEAT_CONTRACT_VERSION
        && parsed.contract_kind == HOTSEAT_CONTRACT_KIND
        && parsed.fixed_groups.is_some()
        && parsed.initial_unit_state_schema_version
            == Some(HOTSEAT_INITIAL_UNIT_STATE_SCHEMA_VERSION)
        && parsed.initial_supply_state_schema_version
            == Some(LEGACY_HOTSEAT_V10_INITIAL_SUPPLY_STATE_SCHEMA_VERSION)
        && parsed.conditional_opening_reserve_candidates.is_some()
        && parsed.first_line_truck_splits.is_some()
        && parsed.opening_headquarters.is_some()
        && parsed.player_supply_groups.is_none();
    let is_legacy_v10_player_supply_schema_v2 = parsed.schema_version == HOTSEAT_CONTRACT_VERSION
        && parsed.contract_kind == HOTSEAT_CONTRACT_KIND
        && parsed.fixed_groups.is_some()
        && parsed.initial_unit_state_schema_version
            == Some(HOTSEAT_INITIAL_UNIT_STATE_SCHEMA_VERSION)
        && parsed.initial_supply_state_schema_version
            == Some(LEGACY_HOTSEAT_V10_INITIAL_SUPPLY_STATE_SCHEMA_VERSION)
        && parsed.conditional_opening_reserve_candidates.is_some()
        && parsed.first_line_truck_splits.is_some()
        && parsed.opening_headquarters.is_some()
        && parsed.player_supply_groups.is_some();
    let is_legacy_v10 = is_legacy_v10_supply
        || is_legacy_v10_player_supply
        || is_legacy_v10_player_supply_schema_v2;
    let is_current = parsed.schema_version == HOTSEAT_CONTRACT_VERSION
        && parsed.contract_kind == HOTSEAT_CONTRACT_KIND
        && parsed.fixed_groups.is_some()
        && parsed.initial_unit_state_schema_version
            == Some(HOTSEAT_INITIAL_UNIT_STATE_SCHEMA_VERSION)
        && parsed
            .initial_supply_state_schema_version
            .is_some_and(|version| {
                version == LEGACY_HOTSEAT_V10_NAMED_SUPPLY_STATE_SCHEMA_VERSION
                    || version == LEGACY_HOTSEAT_V10_TRIPOLI_SUPPLY_STATE_SCHEMA_VERSION
                    || version == HOTSEAT_INITIAL_SUPPLY_STATE_SCHEMA_VERSION
            })
        && parsed.conditional_opening_reserve_candidates.is_some()
        && parsed.first_line_truck_splits.is_some()
        && parsed.opening_headquarters.is_some()
        && parsed.player_supply_groups.is_some();
    if !(is_legacy_v3
        || is_legacy_v4
        || is_legacy_v5
        || is_legacy_v6
        || is_legacy_v7
        || is_legacy_v8
        || is_legacy_v9
        || is_legacy_v10
        || is_current)
        || parsed.selection.scenario_id != scenario_id
        || parsed.selection.mode != mode
    {
        return Err("verified hotseat selection does not match the command".to_owned());
    }
    let reserve_candidates = parsed
        .conditional_opening_reserve_candidates
        .clone()
        .unwrap_or_default();
    if is_current || is_legacy_v10 || is_legacy_v7 || is_legacy_v8 || is_legacy_v9 {
        validate_conditional_opening_reserve_candidates(
            &reserve_candidates,
            scenario_id,
            mode,
            &parsed.source,
        )?;
    } else if !reserve_candidates.is_empty() {
        return Err("legacy setup contract cannot carry new conditional reserves".to_owned());
    }
    if !matches!(
        mode,
        "land-only" | "land-air" | "land-logistics" | "land-air-logistics"
    ) {
        return Err("verified hotseat module mode is unsupported".to_owned());
    }
    let slug = scenario_id
        .strip_prefix("scenario:")
        .filter(|slug| {
            !slug.is_empty()
                && slug
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
        })
        .ok_or_else(|| "verified hotseat scenario ID is malformed".to_owned())?;
    if parsed.mode_authority.path != MODE_MATRIX_PATH
        || parsed.mode_authority.size_bytes == 0
        || !is_lower_hex(&parsed.mode_authority.sha256, 64)
        || parsed.source.path != scenario_source_path(scenario_id)?
        || parsed.source.block_provenance != scenario_id
        || parsed.source.size_bytes == 0
        || !is_lower_hex(&parsed.source.sha256, 64)
        || parsed.source.path != format!("data/scenarios/{slug}.json")
    {
        return Err("hotseat source or mode authority is malformed".to_owned());
    }
    let content_sha256 = &parsed.content_bundle.content_sha256;
    let source_commit = &parsed.content_bundle.source_pin.commit;
    let source_tree = &parsed.content_bundle.source_pin.tree;
    if !is_lower_hex(content_sha256, 64)
        || !is_lower_hex(source_commit, 40)
        || !is_lower_hex(source_tree, 40)
    {
        return Err("hotseat content identity fields are malformed".to_owned());
    }
    let bundle_identity = BundleIdentity::from_components(
        1,
        content_sha256.clone(),
        source_commit.clone(),
        source_tree.clone(),
    )
    .map_err(|error| format!("cannot construct hotseat content identity: {error}"))?;
    if bundle_identity.bundle_id() != parsed.content_bundle.bundle_id {
        return Err("hotseat bundle ID does not match its content pins".to_owned());
    }

    if parsed.coverage.kind != "paired-side-fixed-single-unit-rows"
        || parsed.coverage.complete
        || parsed.coverage.start_eligible
        || parsed.coverage.by_side.len() != 2
        || parsed.side_inputs.len() != 2
        || !parsed.side_inputs.contains_key("axis")
        || !parsed.side_inputs.contains_key("cw")
        || !parsed.coverage.by_side.contains_key("axis")
        || !parsed.coverage.by_side.contains_key("cw")
    {
        return Err("hotseat coverage must contain both sides and remain partial".to_owned());
    }

    let root_object = document
        .as_object()
        .ok_or_else(|| "verified hotseat contract must be an object".to_owned())?;
    let root_source = root_object
        .get("source")
        .ok_or_else(|| "hotseat source binding is absent".to_owned())?;
    let root_bundle = root_object
        .get("content_bundle")
        .ok_or_else(|| "hotseat content bundle is absent".to_owned())?;
    let mut selections = Vec::with_capacity(2);
    let mut requirement_ids = BTreeSet::new();
    let mut unit_ids = BTreeSet::new();
    for (side_name, side) in [("axis", SetupSide::Axis), ("cw", SetupSide::Commonwealth)] {
        let side_document = parsed
            .side_inputs
            .get(side_name)
            .ok_or_else(|| "hotseat side contract is absent".to_owned())?;
        if side_document.get("source") != Some(root_source)
            || side_document.get("content_bundle") != Some(root_bundle)
        {
            return Err("hotseat side contracts do not share source and bundle pins".to_owned());
        }
        let side_parsed: SelectionContractDocument = serde_json::from_value(side_document.clone())
            .map_err(|error| format!("hotseat side contract has an invalid shape: {error}"))?;
        let side_verified = validate_selection_contract_document(
            side_parsed,
            side_document.clone(),
            scenario_id,
            side,
            Some(parsed.selection.mode.as_str()),
        )?;
        if side_verified.bundle_identity != bundle_identity {
            return Err("hotseat side contract has a different content bundle".to_owned());
        }
        let side_coverage = parsed
            .coverage
            .by_side
            .get(side_name)
            .ok_or_else(|| "hotseat per-side coverage is absent".to_owned())?;
        if side_coverage.deployment_rows != side_verified.deployment_row_count
            || side_coverage.supported_rows != side_verified.requirements.len()
            || side_coverage.uninterpreted_rows != side_verified.uninterpreted_row_count
        {
            return Err("hotseat per-side coverage does not match its verified rows".to_owned());
        }
        for requirement in &side_verified.requirements {
            if !requirement_ids.insert(requirement.id.clone())
                || !unit_ids.insert(requirement.unit_id.clone())
            {
                return Err(
                    "hotseat contains a duplicated cross-side requirement or unit".to_owned(),
                );
            }
        }
        selections.push(side_verified);
    }

    let fixed_group_schema_version = parsed
        .fixed_groups
        .as_ref()
        .and_then(|fixed_groups| fixed_groups.schema_version);
    let groups = if let Some(fixed_groups) = parsed.fixed_groups {
        let fixed_groups_schema_v2 = fixed_groups.schema_version == Some(2);
        if fixed_groups
            .schema_version
            .is_some_and(|version| version != 2)
            || fixed_groups_schema_v2
                && (scenario_id != "scenario:grazianis-offensive" || mode != "land-only")
        {
            return Err("hotseat fixed-group schema is unsupported for this selection".to_owned());
        }
        if fixed_groups.kind != "direct-fixed-multi-unit-row-groups"
            || fixed_groups.complete
            || fixed_groups.start_eligible
            || fixed_groups.by_side.len() != 2
            || !fixed_groups.by_side.contains_key("axis")
            || !fixed_groups.by_side.contains_key("cw")
        {
            return Err("hotseat fixed-group coverage is malformed or Start-eligible".to_owned());
        }
        let mut verified = Vec::new();
        let mut matruh_garrison_count = 0;
        for (side_name, side) in [("axis", SetupSide::Axis), ("cw", SetupSide::Commonwealth)] {
            let side_groups = fixed_groups
                .by_side
                .get(side_name)
                .ok_or_else(|| "hotseat fixed groups omit a side".to_owned())?;
            let deployment_rows = parsed
                .coverage
                .by_side
                .get(side_name)
                .ok_or_else(|| "hotseat side coverage is absent".to_owned())?
                .deployment_rows;
            let mut row_indexes = BTreeSet::new();
            let mut previous_index = None;
            for group in side_groups {
                let prefix = format!("/sides/{side_name}/deployments/");
                let index_text = group
                    .source_pointer
                    .strip_prefix(&prefix)
                    .ok_or_else(|| "hotseat fixed-group source pointer is malformed".to_owned())?;
                let index = index_text
                    .parse::<usize>()
                    .map_err(|_| "hotseat fixed-group source pointer is malformed".to_owned())?;
                let expected_pointer = format!("{prefix}{index}");
                let expected_id = format!("setup.{side_name}.deployment.{index}.group.location");
                let tripoli = fixed_groups_schema_v2
                    && scenario_id == "scenario:grazianis-offensive"
                    && mode == "land-only"
                    && side_name == "axis"
                    && index == 24
                    && group.location.kind == "holding-box"
                    && group.location.id == "tripoli"
                    && group.oa_members.as_ref().is_some_and(|members| {
                        valid_tripoli_group_members(&group.unit_ids, members)
                    })
                    && group.ignored_fields.is_empty()
                    && group.attachments.as_ref().is_some_and(Vec::is_empty);
                let retained_hq = fixed_groups_schema_v2
                    && scenario_id == "scenario:grazianis-offensive"
                    && mode == "land-only"
                    && group.location.kind == "fixed-hex"
                    && (if side_name == "axis" && index == 20 {
                        group.ignored_fields.is_empty()
                    } else {
                        group.ignored_fields == ["trucks"]
                    })
                    && group.attachments.as_ref().is_some_and(Vec::is_empty)
                    && group.oa_members.as_ref().is_some_and(|members| {
                        valid_retained_hq_members(
                            &group.id,
                            &group.location.id,
                            &group.unit_ids,
                            members,
                            effective_land_mode(&document),
                        )
                    });
                if group.id != expected_id
                    || group.side != side_name
                    || group.source_pointer != expected_pointer
                    || index >= deployment_rows
                    || !row_indexes.insert(index)
                    || previous_index.is_some_and(|previous| previous >= index)
                    || group.unit_ids.len() < 2
                    || !(tripoli
                        || retained_hq
                        || (group.location.kind == "fixed-hex"
                            && is_valid_hex_id(&group.location.id)
                            && group.oa_members.is_none()
                            && !is_retained_hq_row(scenario_id, mode, side_name, index as u64)))
                    || !group.ignored_fields.is_empty()
                        && group.ignored_fields != ["trucks".to_owned()]
                    || !requirement_ids.insert(group.id.clone())
                {
                    return Err("hotseat contains an invalid fixed-group requirement".to_owned());
                }
                let verified_attachments = match group.attachments.as_ref() {
                    Some(attachments) if is_current || is_legacy_v10 => {
                        if attachments.len() > 1 {
                            return Err(
                                "hotseat fixed group has too many opening attachments".to_owned()
                            );
                        }
                        let mut seen_children = BTreeSet::new();
                        let mut verified = Vec::with_capacity(attachments.len());
                        for attachment in attachments {
                            let nation = attachment
                                .unit_id
                                .strip_prefix("unit:")
                                .and_then(|value| value.split_once(':'))
                                .map(|(nation, _)| nation)
                                .ok_or_else(|| {
                                    "hotseat attachment unit identity is malformed".to_owned()
                                })?;
                            let expected_oa_path = format!("data/oa/{nation}.json");
                            let expected_attachment_pointer =
                                format!("{expected_pointer}/units/0/attached/0");
                            if group.unit_ids.len() != 2
                                || attachment.unit_id == attachment.attached_to
                                || group.unit_ids[0] != attachment.attached_to
                                || group.unit_ids[1] != attachment.unit_id
                                || !is_valid_unit_id(&attachment.unit_id)
                                || !is_valid_unit_id(&attachment.attached_to)
                                || !is_valid_unit_id(&attachment.assigned_parent)
                                || attachment.assigned_parent == attachment.attached_to
                                || attachment.assigned_parent == attachment.unit_id
                                || !seen_children.insert(attachment.unit_id.clone())
                                || attachment.scenario_source_pointer != expected_attachment_pointer
                                || attachment.oa_source.path != expected_oa_path
                                || !is_lower_hex(&attachment.oa_source.sha256, 64)
                                || !is_oa_attachment_pointer(&attachment.oa_source.pointer)
                            {
                                return Err(
                                    "hotseat fixed-group attachment is invalid or ambiguous"
                                        .to_owned(),
                                );
                            }
                            verified.push(VerifiedSetupAttachment {
                                unit_id: attachment.unit_id.clone(),
                                attached_to: attachment.attached_to.clone(),
                                assigned_parent: attachment.assigned_parent.clone(),
                            });
                        }
                        verified
                    }
                    None if !is_current && !is_legacy_v10 => Vec::new(),
                    _ => {
                        return Err(
                            "hotseat fixed-group attachment schema is unsupported".to_owned()
                        );
                    }
                };
                let is_matruh_garrison = group.source_pointer == "/sides/cw/deployments/7";
                let verified_opening_relationships = if is_matruh_garrison {
                    matruh_garrison_count += 1;
                    if !fixed_groups_schema_v2 {
                        return Err("Matruh garrison relationship schema is unsupported".to_owned());
                    }
                    let expected_units = [
                        "unit:cw:1-essex",
                        "unit:cw:1-dur-lt",
                        "unit:cw:1-sostff",
                        "unit:cw:1-buffs",
                        "unit:cw:1-hamp",
                    ];
                    let expected_oa_pointers = [
                        "/formations/3/units/12",
                        "/formations/3/units/13",
                        "/formations/7/units/4",
                        "/formations/7/units/0",
                        "/formations/7/units/2",
                    ];
                    let expected_scenario_relations =
                        ["attached", "attached", "attached", "assigned", "assigned"];
                    let expected_scenario_pointers = [
                        "/sides/cw/deployments/7/units/0/attached/0",
                        "/sides/cw/deployments/7/units/0/attached/1",
                        "/sides/cw/deployments/7/units/0/attached/2",
                        "/sides/cw/deployments/7/units/0/assigned/0",
                        "/sides/cw/deployments/7/units/0/assigned/1",
                    ];
                    let garrison_id = "unit:cw:selby-force-the-matruh-garrison";
                    let relationships = group.opening_relationships.as_ref().ok_or_else(|| {
                        "Matruh garrison opening relationships are absent".to_owned()
                    })?;
                    let rule = group.starting_attachment_rule.as_ref().ok_or_else(|| {
                        "Matruh garrison starting attachment rule is absent".to_owned()
                    })?;
                    if group.unit_ids
                        != [
                            garrison_id.to_owned(),
                            expected_units[0].to_owned(),
                            expected_units[1].to_owned(),
                            expected_units[2].to_owned(),
                            expected_units[3].to_owned(),
                            expected_units[4].to_owned(),
                        ]
                        || group.location.id != "D3714"
                        || group.ignored_fields != ["trucks".to_owned()]
                        || relationships.len() != expected_units.len()
                        || rule.reference != "CNA1979:4.25"
                        || rule.path != "rules/70-organisation.md"
                        || !is_lower_hex(&rule.sha256, 64)
                    {
                        return Err(
                            "Matruh garrison opening relationship projection is invalid".to_owned()
                        );
                    }
                    let mut result = Vec::with_capacity(relationships.len());
                    for (index, relationship) in relationships.iter().enumerate() {
                        let expected_parent = if index < 2 {
                            Some("unit:cw:23rd-infantry-bde-hq")
                        } else {
                            None
                        };
                        if relationship.unit_id != expected_units[index]
                            || relationship.active_parent != garrison_id
                            || relationship.scenario_relation != expected_scenario_relations[index]
                            || relationship.scenario_source_pointer
                                != expected_scenario_pointers[index]
                            || relationship.oa_assigned_parent.as_deref() != expected_parent
                            || relationship.oa_source.path != "data/oa/cw.json"
                            || !is_lower_hex(&relationship.oa_source.sha256, 64)
                            || relationship.oa_source.pointer != expected_oa_pointers[index]
                        {
                            return Err(
                                "Matruh garrison opening relationship is invalid or ambiguous"
                                    .to_owned(),
                            );
                        }
                        result.push(VerifiedSetupOpeningRelationship {
                            unit_id: relationship.unit_id.clone(),
                            active_parent: relationship.active_parent.clone(),
                            scenario_relation: relationship.scenario_relation.clone(),
                            scenario_source_pointer: relationship.scenario_source_pointer.clone(),
                            oa_assigned_parent: relationship.oa_assigned_parent.clone(),
                            oa_source: VerifiedSetupSourcePointer {
                                path: relationship.oa_source.path.clone(),
                                sha256: relationship.oa_source.sha256.clone(),
                                pointer: relationship.oa_source.pointer.clone(),
                            },
                        });
                    }
                    Some((
                        result,
                        VerifiedStartingAttachmentRule {
                            reference: rule.reference.clone(),
                            path: rule.path.clone(),
                            sha256: rule.sha256.clone(),
                        },
                    ))
                } else {
                    if group.opening_relationships.is_some()
                        || group.starting_attachment_rule.is_some()
                    {
                        return Err(
                            "non-garrison group has an unsupported opening relationship".to_owned()
                        );
                    }
                    None
                };
                previous_index = Some(index);
                for unit_id in &group.unit_ids {
                    if !is_valid_unit_id(unit_id) || !unit_ids.insert(unit_id.clone()) {
                        return Err(
                            "hotseat fixed group has an invalid or duplicate unit".to_owned()
                        );
                    }
                }
                verified.push(VerifiedSetupAtomicGroup {
                    id: group.id.clone(),
                    side,
                    unit_ids: group.unit_ids.clone(),
                    location_id: group.location.id.clone(),
                    location_kind: group.location.kind.clone(),
                    oa_members: group.oa_members.clone(),
                    ignored_fields: group.ignored_fields.clone(),
                    attachments: verified_attachments,
                    opening_relationships: verified_opening_relationships
                        .as_ref()
                        .map(|(relationships, _)| relationships.clone())
                        .unwrap_or_default(),
                    starting_attachment_rule: verified_opening_relationships.map(|(_, rule)| rule),
                });
            }
        }
        if fixed_groups_schema_v2 && matruh_garrison_count != 1 {
            return Err("Matruh garrison fixed-group schema is incomplete".to_owned());
        }
        verified
    } else {
        Vec::new()
    };

    let first_line_truck_splits = match parsed.first_line_truck_splits {
        Some(splits) if is_current || is_legacy_v10 || is_legacy_v8 || is_legacy_v9 => {
            validate_first_line_truck_splits(splits, &groups, scenario_id, mode, &parsed.source)?
        }
        None if !is_current && !is_legacy_v10 && !is_legacy_v8 && !is_legacy_v9 => Vec::new(),
        _ => return Err("first-line truck splits do not match the hotseat schema".to_owned()),
    };

    let opening_headquarters = match parsed.opening_headquarters {
        Some(document) if is_current || is_legacy_v10 || is_legacy_v9 => {
            validate_opening_headquarters(document, scenario_id, mode, &parsed.source)?
        }
        None if !is_current && !is_legacy_v10 && !is_legacy_v9 => Vec::new(),
        _ => return Err("opening headquarters do not match the hotseat schema".to_owned()),
    };

    let player_supply_groups = match parsed.player_supply_groups {
        Some(document) if is_current || is_legacy_v10 => {
            validate_player_supply_groups(document, scenario_id, mode, &parsed.source)?
        }
        None if !is_current => Vec::new(),
        _ => return Err("player supply groups do not match the hotseat schema".to_owned()),
    };
    let opening_dummy_supply_groups = match parsed.opening_dummy_supply_groups {
        Some(document) if is_current => {
            validate_opening_dummy_supply_groups(document, scenario_id, mode, &parsed.source)?
        }
        None => Vec::new(),
        _ => return Err("opening dummy supply groups do not match the hotseat schema".to_owned()),
    };
    let opening_rail_terminal = match parsed.opening_rail_terminal {
        Some(terminal) if is_current => Some(validate_opening_rail_terminal(
            terminal,
            scenario_id,
            mode,
            &parsed.source,
        )?),
        None => None,
        _ => return Err("opening rail terminal does not match the hotseat schema".to_owned()),
    };

    if !valid_axis_free_placements(&document, scenario_id, mode)
        || !valid_cw_free_placements(&document, scenario_id, mode)
        || !valid_saharan_opening_placement(&document, scenario_id, mode)
        || !valid_cairo_opening_placements(&document, scenario_id, mode)
        || !valid_alexandria_opening_placements(&document, scenario_id, mode)
        || !valid_supplemental_fixed_rosters(&document, scenario_id, mode)
        || !valid_opening_toe(&document, scenario_id, mode)
        || !valid_opening_toe_refinements(&document, scenario_id, mode)
        || !valid_opening_motorisation(&document, scenario_id, mode)
        || !valid_motorisation_distributions(&document, scenario_id, mode)
        || !valid_remaining_motorisation_distributions(&document, scenario_id, mode)
        || !valid_unattached_motorisation(&document, scenario_id, mode)
        || !valid_opening_completion(&document, scenario_id, mode)
        || !valid_opening_unit_registry(&document, scenario_id, mode)
        || !valid_opening_organisation(&document, scenario_id, mode)
        || !valid_opening_logistics(&document, scenario_id, mode)
        || !valid_opening_capabilities(&document, scenario_id, mode)
        || !valid_opening_fleet(&document, scenario_id, mode)
        || !valid_opening_unit_materialization(&document, scenario_id, mode)
    {
        return Err("invalid source-bound free placement pool".to_owned());
    }
    let _free_pool = parsed.axis_free_placements;
    let _cw_free_pool = parsed.cw_free_placements;
    let _saharan = parsed.saharan_opening_placement;
    let _cairo = parsed.cairo_opening_placements;
    let _alexandria = parsed.alexandria_opening_placements;
    let _rosters = parsed.supplemental_fixed_rosters;
    let _toe = parsed.opening_toe;
    let _refinements = parsed.opening_toe_refinements;
    let _motorisation = parsed.opening_motorisation;
    let _distributions = parsed.opening_motorisation_distributions;
    let _remaining_distributions = parsed.remaining_motorisation_distributions;
    let _unattached = parsed.unattached_motorisation_pools;
    let _completion = parsed.opening_completion;
    let _unit_registry = parsed.opening_unit_registry;
    let _organisation = parsed.opening_organisation;
    let _logistics = parsed.opening_logistics;
    let _capabilities = parsed.opening_capabilities;
    let _fleet = parsed.opening_fleet;
    let _materialization = parsed.opening_unit_materialization;
    if !valid_opening_harbor_extension(&document, scenario_id, mode) {
        return Err(
            "opening harbor and el Grein do not match the source-bound extension".to_owned(),
        );
    }
    let opening_harbor = match parsed.opening_harbor {
        Some(harbor)
            if is_current
                && valid_opening_harbor(
                    &serde_json::to_value(&harbor).map_err(|e| e.to_string())?,
                    scenario_id,
                    mode,
                ) =>
        {
            Some(harbor)
        }
        None => None,
        _ => return Err("opening harbor differs from its pinned source identity".to_owned()),
    };
    let digest = &parsed.contract_sha256;
    if !is_lower_hex(digest, 64) {
        return Err("hotseat contract digest is malformed".to_owned());
    }
    let mut unsigned = document.clone();
    unsigned
        .as_object_mut()
        .ok_or_else(|| "hotseat contract must be an object".to_owned())?
        .remove("contract_sha256");
    let recomputed = canonical_state_hash(&unsigned)
        .map_err(|error| format!("cannot check hotseat digest: {error}"))?;
    if recomputed.strip_prefix("sha256:") != Some(digest.as_str()) {
        return Err("hotseat digest does not match its content".to_owned());
    }

    Ok(VerifiedSetupHotseat {
        document,
        scenario_id: scenario_id.to_owned(),
        mode: mode.to_owned(),
        fixed_group_schema_version,
        coverage_complete: parsed.coverage.complete,
        start_eligible: parsed.coverage.start_eligible,
        selections,
        groups,
        contract_sha256: parsed.contract_sha256,
        bundle_identity,
        map_cells: Vec::new(),
        initial_unit_state_schema_version: parsed.initial_unit_state_schema_version,
        initial_supply_state_schema_version: parsed.initial_supply_state_schema_version,
        initial_units: Vec::new(),
        initial_supplies: Vec::new(),
        conditional_opening_reserve_candidates: reserve_candidates,
        first_line_truck_splits,
        player_supply_groups,
        opening_dummy_supply_groups,
        opening_rail_terminal,
        opening_harbor,
        opening_headquarters,
        scheduled_opening_arrivals: Vec::new(),
        opening_initiative: None,
    })
}

fn validate_opening_headquarters(
    document: HotseatOpeningHeadquarters,
    scenario_id: &str,
    mode: &str,
    scenario_source: &SelectionContractSource,
) -> Result<Vec<VerifiedOpeningHeadquarters>, String> {
    if document.schema_version != HOTSEAT_OPENING_HEADQUARTERS_SCHEMA_VERSION
        || document.kind != "direct-fixed-hq-counter-only-opening-state"
        || document.complete
        || document.start_eligible
        || document.units.len() > 128
        || (scenario_id != "scenario:grazianis-offensive" || mode != "land-only")
            && !document.units.is_empty()
    {
        return Err("opening headquarters coverage is malformed or Start-eligible".to_owned());
    }

    let rating_fields = [
        "anti_air",
        "barrage",
        "anti_armour",
        "vulnerability",
        "armour_protection",
        "close_assault_offence",
        "close_assault_defence",
    ];
    let rule_pins = [
        ("CNA1979:59.2", "rules/scenarios/00-reading-scenarios.md"),
        ("CNA1979:3.3", "rules/10-units-and-state.md"),
        ("CNA1979:3.31", "rules/10-units-and-state.md"),
        ("CNA1979:3.34", "rules/10-units-and-state.md"),
        ("CNA1979:3.5", "rules/10-units-and-state.md"),
    ];
    let mut seen = BTreeSet::new();
    let mut verified = Vec::with_capacity(document.units.len());
    for unit in document.units {
        let expected_pointer_prefix = "/sides/axis/deployments/";
        let pointer_suffix = unit
            .source_pointer
            .strip_prefix(expected_pointer_prefix)
            .ok_or_else(|| "opening headquarters source pointer is malformed".to_owned())?;
        let mut pointer_parts = pointer_suffix.split("/units/");
        let row_index = pointer_parts.next().unwrap_or_default();
        let unit_index = pointer_parts.next().unwrap_or_default();
        if pointer_parts.next().is_some()
            || row_index.parse::<usize>().is_err()
            || unit_index.parse::<usize>().is_err()
        {
            return Err("opening headquarters source pointer is malformed".to_owned());
        }

        if unit.side != "axis"
            || unit.nation != "it"
            || unit.scenario_scope != "headquarters-counter-only"
            || !unit.unit_id.starts_with("unit:it:")
            || !seen.insert(unit.unit_id.clone())
            || !is_valid_hex_id(&unit.location_id)
            || unit.characteristics.unit_type != "Headquarters"
            || unit.characteristics.equivalent != "hq"
            || unit.characteristics.reference
                != format!("unit-characteristics:it:{}", unit.characteristics.id_code)
            || unit.characteristics.id_code.is_empty()
            || unit.characteristics.echelon.is_empty()
            || unit.characteristics.assignment_note.is_empty()
            || unit.characteristics.combat_ratings.len() != rating_fields.len()
            || rating_fields
                .iter()
                .any(|field| !unit.characteristics.combat_ratings.contains_key(*field))
            || unit.organization.assigned_parent.is_some()
            || unit.organization.formation_id.is_empty()
            || unit.organization.included_unit_ids != [unit.unit_id.clone()]
            || !unit.organization.included_subordinate_unit_ids.is_empty()
            || unit.strength.status != "explicit-current"
            || unit.strength.basis != "oa-explicit-toe-lines"
            || unit.strength.current_toe_points == 0
            || unit.strength.weapon_system_points.is_empty()
        {
            return Err(
                "opening headquarters does not match its typed counter-only source row".to_owned(),
            );
        }

        let cpa = validate_printed_cell(unit.characteristics.cpa)?;
        let maximum_toe = validate_printed_cell(unit.characteristics.maximum_toe)?;
        let mut combat_ratings = BTreeMap::new();
        for (field, value) in unit.characteristics.combat_ratings {
            combat_ratings.insert(field, validate_printed_cell(value)?);
        }

        let mut current_toe_points = 0_u32;
        let mut weapon_ids = BTreeSet::new();
        let mut weapon_system_points = Vec::with_capacity(unit.strength.weapon_system_points.len());
        for weapon in unit.strength.weapon_system_points {
            if !weapon.weapon_id.starts_with("weapon:it:")
                || weapon.points == 0
                || !weapon_ids.insert(weapon.weapon_id.clone())
            {
                return Err("opening headquarters contains an invalid OA weapon line".to_owned());
            }
            current_toe_points = current_toe_points
                .checked_add(weapon.points)
                .ok_or_else(|| "opening headquarters TOE total overflows".to_owned())?;
            weapon_system_points.push(VerifiedInitialWeaponPoints {
                weapon_id: weapon.weapon_id,
                points: weapon.points,
            });
        }
        if current_toe_points != unit.strength.current_toe_points {
            return Err("opening headquarters TOE does not equal its explicit OA lines".to_owned());
        }

        let expected_oa_path = "data/oa/it.json";
        let expected_characteristics_path = "data/tables/unit-characteristics.json";
        if unit.source.scenario_path != scenario_source.path
            || unit.source.scenario_sha256 != scenario_source.sha256
            || unit.source.oa_path != expected_oa_path
            || unit.source.characteristics_path != expected_characteristics_path
            || unit.source.map_path != "data/map/hexes.json"
            || unit.source.places_path != "data/map/places.json"
            || !is_lower_hex(&unit.source.scenario_sha256, 64)
            || !is_lower_hex(&unit.source.oa_sha256, 64)
            || !is_lower_hex(&unit.source.characteristics_sha256, 64)
            || !is_lower_hex(&unit.source.map_sha256, 64)
            || !is_lower_hex(&unit.source.places_sha256, 64)
            || unit.source.rules.len() != rule_pins.len()
        {
            return Err(
                "opening headquarters source pins do not match the verified scenario".to_owned(),
            );
        }
        let mut verified_rules = Vec::with_capacity(rule_pins.len());
        for (rule, expected) in unit.source.rules.into_iter().zip(rule_pins) {
            if rule.reference != expected.0
                || rule.path != expected.1
                || !is_lower_hex(&rule.sha256, 64)
            {
                return Err("opening headquarters rule-source pins are malformed".to_owned());
            }
            verified_rules.push((rule.reference, rule.path, rule.sha256));
        }

        let unit_id = RuntimeUnitId::new(unit.unit_id)
            .map_err(|error| format!("invalid opening HQ runtime ID: {error}"))?;
        let side =
            SideId::new(unit.side).map_err(|error| format!("invalid opening HQ side: {error}"))?;
        let nation = NationId::new(unit.nation)
            .map_err(|error| format!("invalid opening HQ nation: {error}"))?;
        let location = HexId::new(unit.location_id)
            .map_err(|error| format!("invalid opening HQ location: {error}"))?;
        verified.push(VerifiedOpeningHeadquarters {
            unit_id,
            side,
            nation,
            location,
            source_pointer: unit.source_pointer,
            id_code: unit.characteristics.id_code,
            characteristics_reference: unit.characteristics.reference,
            echelon: unit.characteristics.echelon,
            cpa,
            combat_ratings,
            maximum_toe,
            assignment_note: unit.characteristics.assignment_note,
            formation_id: unit.organization.formation_id,
            current_toe_points,
            weapon_system_points,
            source: OpeningHeadquartersSource {
                scenario_path: unit.source.scenario_path,
                scenario_sha256: unit.source.scenario_sha256,
                oa_path: unit.source.oa_path,
                oa_sha256: unit.source.oa_sha256,
                characteristics_path: unit.source.characteristics_path,
                characteristics_sha256: unit.source.characteristics_sha256,
                map_path: unit.source.map_path,
                map_sha256: unit.source.map_sha256,
                places_path: unit.source.places_path,
                places_sha256: unit.source.places_sha256,
                rules: verified_rules,
            },
        });
    }
    Ok(verified)
}

fn validate_player_supply_groups(
    document: HotseatPlayerSupplyGroups,
    scenario_id: &str,
    mode: &str,
    scenario_source: &SelectionContractSource,
) -> Result<Vec<VerifiedPlayerSupplyGroup>, String> {
    let legacy_together = document.schema_version
        == LEGACY_HOTSEAT_PLAYER_SUPPLY_GROUP_SCHEMA_VERSION
        && document.kind == "direct-together-player-supply-group-placements";
    let current_groups = document.schema_version == HOTSEAT_PLAYER_SUPPLY_GROUP_SCHEMA_VERSION
        && document.kind == "direct-player-supply-group-placements";
    if (!legacy_together && !current_groups) || document.complete || document.start_eligible {
        return Err("player supply group coverage is malformed or Start-eligible".to_owned());
    }
    let is_target = scenario_id == "scenario:grazianis-offensive" && mode == "land-only";
    let previous_city_groups = current_groups && document.groups.len() == 2;
    let complete_current_groups = current_groups && matches!(document.groups.len(), 3..=5);
    let includes_axis_dump1 = current_groups && document.groups.len() >= 4;
    let includes_axis_dump2 = current_groups && document.groups.len() == 5;
    let expected_count = if !is_target {
        0
    } else if legacy_together {
        1
    } else if current_groups && matches!(document.groups.len(), 2..=5) {
        document.groups.len()
    } else {
        usize::MAX
    };
    if document.groups.len() != expected_count {
        return Err("player supply groups do not match the verified selection".to_owned());
    }
    let mut result = Vec::with_capacity(document.groups.len());
    let mut requirement_ids = BTreeSet::new();
    for (index, group) in document.groups.into_iter().enumerate() {
        let (expected_id, expected_pointer, expected_owner, expected_rules, options_valid) =
            if group.source_pointer == "/abstractions/air_and_logistics/replaces/cw/supply/2" {
                let mut previous = None;
                let valid = group.location_options.len() >= 2
                    && group.location_options.iter().all(|location| {
                        if !is_valid_hex_id(location)
                            || location.as_bytes()[0] != b'D'
                            || location[3..5]
                                .parse::<u8>()
                                .map_or(true, |column| column >= 14)
                            || previous.is_some_and(|prior| prior >= location.as_str())
                        {
                            return false;
                        }
                        previous = Some(location.as_str());
                        true
                    });
                (
                    "setup.cw.supply.replaces.2.together-location",
                    "/abstractions/air_and_logistics/replaces/cw/supply/2",
                    "cw",
                    vec!["CNA1979:59.2", "CNA1979:32.11", "R-189"],
                    valid
                        && group.distribution_options.is_empty()
                        && group.placement
                            == serde_json::json!({
                                "sheets": ["D"],
                                "west_of": "D3714",
                                "together": true
                            }),
                )
            } else if group.source_pointer == "/abstractions/air_and_logistics/adds/cw/supply/1" {
                let cairo_cells = ["E1730", "E1829", "E1830", "E1930", "E1931"];
                (
                    "setup.cw.supply.adds.1.cairo-distribution",
                    "/abstractions/air_and_logistics/adds/cw/supply/1",
                    "cw",
                    vec!["CNA1979:60.92", "CNA1979:59.2", "CNA1979:32.11", "R-189"],
                    (previous_city_groups || complete_current_groups)
                        && index == if previous_city_groups { 1 } else { 2 }
                        && group.placement == serde_json::json!({"place": "cairo"})
                        && group.location_options == cairo_cells.map(str::to_owned).to_vec()
                        && group.distribution_options == cairo_supply_distribution_options(),
                )
            } else if group.source_pointer == "/abstractions/air_and_logistics/adds/cw/supply/0" {
                let alexandria_cells = ["E3613", "E3714"];
                (
                    "setup.cw.supply.adds.0.alexandria-distribution",
                    "/abstractions/air_and_logistics/adds/cw/supply/0",
                    "cw",
                    vec!["CNA1979:60.92", "CNA1979:59.2", "CNA1979:32.11", "R-189"],
                    complete_current_groups
                        && index == 1
                        && group.placement == serde_json::json!({"hexes": ["E3613", "E3714"]})
                        && group.location_options == alexandria_cells.map(str::to_owned).to_vec()
                        && group.distribution_options == alexandria_supply_distribution_options(),
                )
            } else if group.source_pointer
                == "/abstractions/air_and_logistics/replaces/axis/supply/5"
            {
                (
                    "setup.axis.supply.replaces.5.dump1-location",
                    "/abstractions/air_and_logistics/replaces/axis/supply/5",
                    "axis",
                    vec!["CNA1979:60.92", "CNA1979:59.2", "CNA1979:32.11", "R-189"],
                    includes_axis_dump1
                        && index == 3
                        && group.placement
                            == serde_json::json!({
                                "sheets": ["C"],
                                "not_within": {"of": "enemy-unit", "hexes": 4},
                                "region": "libya",
                                "together": true
                            })
                        && group.location_options == ["C0101".to_owned()]
                        && group.distribution_options.is_empty(),
                )
            } else if group.source_pointer
                == "/abstractions/air_and_logistics/replaces/axis/supply/6"
            {
                (
                    "setup.axis.supply.replaces.6.dump2-location",
                    "/abstractions/air_and_logistics/replaces/axis/supply/6",
                    "axis",
                    vec!["CNA1979:60.92", "CNA1979:59.2", "CNA1979:32.11", "R-189"],
                    includes_axis_dump2
                        && index == 4
                        && group.placement
                            == serde_json::json!({
                                "sheets": ["C"],
                                "not_within": {"of": "enemy-unit", "hexes": 4},
                                "region": "libya",
                                "together": true
                            })
                        && group.location_options == ["C0102".to_owned()]
                        && group.distribution_options.is_empty(),
                )
            } else {
                return Err("player supply group has an unsupported source pointer".to_owned());
            };
        if group.requirement_id != expected_id
            || group.owner != expected_owner
            || group.source_pointer != expected_pointer
            || group.count != 3
            || group.ammo_points != 40
            || group.fuel_points
                != if expected_pointer
                    .starts_with("/abstractions/air_and_logistics/replaces/axis/supply/")
                {
                    50
                } else if expected_pointer
                    .starts_with("/abstractions/air_and_logistics/adds/cw/supply/")
                {
                    60
                } else {
                    30
                }
            || !options_valid
            || group.source.scenario_path != scenario_source.path
            || group.source.scenario_sha256 != scenario_source.sha256
            || group.source.map_path != "data/map/hexes.json"
            || !is_lower_hex(&group.source.map_sha256, 64)
            || group.source.rule_references
                != expected_rules
                    .iter()
                    .map(|reference| (*reference).to_owned())
                    .collect::<Vec<_>>()
            || !requirement_ids.insert(group.requirement_id.clone())
        {
            return Err("player supply group differs from its verified source row".to_owned());
        }
        result.push(VerifiedPlayerSupplyGroup {
            requirement_id: group.requirement_id,
            owner: group.owner,
            source_pointer: group.source_pointer,
            count: group.count,
            ammo_points: group.ammo_points,
            fuel_points: group.fuel_points,
            location_options: group.location_options,
            distribution_options: group.distribution_options,
            source: VerifiedPlayerSupplyGroupSource {
                scenario_path: group.source.scenario_path,
                scenario_sha256: group.source.scenario_sha256,
                map_path: group.source.map_path,
                map_sha256: group.source.map_sha256,
            },
        });
    }
    Ok(result)
}

fn validate_opening_dummy_supply_groups(
    document: HotseatOpeningDummySupplyGroups,
    scenario_id: &str,
    mode: &str,
    scenario_source: &SelectionContractSource,
) -> Result<Vec<VerifiedOpeningDummySupplyGroup>, String> {
    let is_target = scenario_id == "scenario:grazianis-offensive" && mode == "land-only";
    if document.schema_version != 1
        || document.kind != "direct-player-opening-dummy-supply-groups"
        || document.complete
        || document.start_eligible
        || (is_target && !matches!(document.groups.len(), 1 | 3))
        || (!is_target && !document.groups.is_empty())
    {
        return Err("opening dummy supply projection is malformed or Start-eligible".to_owned());
    }
    let mut result = Vec::with_capacity(document.groups.len());
    let mut requirements = BTreeSet::new();
    let mut locations = BTreeSet::new();
    let legacy_commonwealth_only = document.groups.len() == 1;
    for group in document.groups {
        if legacy_commonwealth_only && group.owner != "cw" {
            return Err(
                "legacy opening dummy projection is not the prior Commonwealth row".to_owned(),
            );
        }
        let expected = match group.source_pointer.as_str() {
            "/abstractions/air_and_logistics/replaces/cw/supply/3" => (
                "setup.cw.supply.replaces.3.dummy-location",
                "cw",
                serde_json::json!({"sheets": ["D"], "west_of": "D3714", "together": true}),
                vec!["D3613".to_owned()],
            ),
            "/abstractions/air_and_logistics/replaces/axis/supply/8" => (
                "setup.axis.supply.replaces.8.dummy-location",
                "axis",
                serde_json::json!({"sheets": ["C"], "not_within": {"of": "enemy-unit", "hexes": 4}, "region": "libya", "together": true}),
                vec!["C0103".to_owned()],
            ),
            "/abstractions/air_and_logistics/replaces/axis/supply/9" => (
                "setup.axis.supply.replaces.9.dummy-location",
                "axis",
                serde_json::json!({"sheets": ["C"], "not_within": {"of": "enemy-unit", "hexes": 4}, "region": "libya", "together": true}),
                vec!["C0104".to_owned()],
            ),
            _ => return Err("opening dummy supply source pointer is unsupported".to_owned()),
        };
        if group.requirement_id != expected.0
            || group.owner != expected.1
            || group.count != 3
            || group.placement != expected.2
            || group.location_options != expected.3
            || group.source.scenario_path != scenario_source.path
            || group.source.scenario_sha256 != scenario_source.sha256
            || group.source.map_path != "data/map/hexes.json"
            || !is_lower_hex(&group.source.map_sha256, 64)
            || group.source.rule_references
                != [
                    "CNA1979:60.92",
                    "CNA1979:32.11",
                    "CNA1979:32.14",
                    "CNA1979:32.18",
                    "R-128",
                ]
                .map(str::to_owned)
                .to_vec()
            || !requirements.insert(group.requirement_id.clone())
            || !locations.insert(group.location_options[0].clone())
        {
            return Err("opening dummy supply differs from its verified source row".to_owned());
        }
        result.push(VerifiedOpeningDummySupplyGroup {
            requirement_id: group.requirement_id,
            owner: group.owner,
            source_pointer: group.source_pointer,
            count: group.count,
            location_options: group.location_options,
            scenario_sha256: group.source.scenario_sha256,
            map_sha256: group.source.map_sha256,
        });
    }
    Ok(result)
}

fn validate_opening_rail_terminal(
    document: HotseatOpeningRailTerminalDocument,
    scenario_id: &str,
    mode: &str,
    scenario_source: &SelectionContractSource,
) -> Result<VerifiedOpeningRailTerminal, String> {
    if scenario_id != "scenario:grazianis-offensive"
        || mode != "land-only"
        || document.schema_version != 1
        || document.kind != "source-defined-operational-rail-terminal"
        || document.status != "operational"
        || document.place_id != "mersa-matruh"
        || document.place_name != "Mersa Matruh"
        || document.hex_id != "D3714"
        || document.source_pointer != "/construction/railroad_ends"
        || document.rule_reference != "CNA1979:60.7"
        || document.source.scenario_path != scenario_source.path
        || document.source.scenario_sha256 != scenario_source.sha256
        || document.source.rule_path != "rules/scenarios/10-the-italians.md"
        || document.source.map_path != "data/map/hexes.json"
        || document.source.places_path != "data/map/places.json"
        || !is_lower_hex(&document.source.rule_sha256, 64)
        || !is_lower_hex(&document.source.map_sha256, 64)
        || !is_lower_hex(&document.source.places_sha256, 64)
    {
        return Err("opening rail terminal differs from its pinned source identity".to_owned());
    }
    Ok(VerifiedOpeningRailTerminal {
        schema_version: document.schema_version,
        kind: document.kind,
        status: document.status,
        place_id: document.place_id,
        place_name: document.place_name,
        hex_id: document.hex_id,
        source_pointer: document.source_pointer,
        rule_reference: document.rule_reference,
        source: VerifiedOpeningRailTerminalSource {
            scenario_path: document.source.scenario_path,
            scenario_sha256: document.source.scenario_sha256,
            rule_path: document.source.rule_path,
            rule_sha256: document.source.rule_sha256,
            map_path: document.source.map_path,
            map_sha256: document.source.map_sha256,
            places_path: document.source.places_path,
            places_sha256: document.source.places_sha256,
        },
    })
}

pub(crate) fn cairo_supply_distribution_options() -> Vec<String> {
    city_supply_distribution_options(&["E1730", "E1829", "E1830", "E1930", "E1931"], 3)
}

pub(crate) fn alexandria_supply_distribution_options() -> Vec<String> {
    city_supply_distribution_options(&["E3613", "E3714"], 3)
}

fn city_supply_distribution_options(cells: &[&str], count: u32) -> Vec<String> {
    fn append(
        cells: &[&str],
        index: usize,
        remaining: u32,
        counts: &mut Vec<u32>,
        output: &mut Vec<String>,
    ) {
        if index == cells.len() {
            if remaining == 0 {
                output.push(
                    cells
                        .iter()
                        .zip(counts.iter())
                        .filter(|(_, count)| **count > 0)
                        .map(|(cell, count)| format!("{cell}x{count}"))
                        .collect::<Vec<_>>()
                        .join("."),
                );
            }
            return;
        }
        for count in 0..=remaining.min(5) {
            counts.push(count);
            append(cells, index + 1, remaining - count, counts, output);
            counts.pop();
        }
    }

    let mut options = Vec::new();
    append(cells, 0, count, &mut Vec::new(), &mut options);
    options.sort();
    options
}

fn validate_printed_cell(document: PrintedCellDocument) -> Result<PrintedCell, String> {
    match (document.kind.as_str(), document.value) {
        ("numeric", Some(value)) => value
            .as_i64()
            .map(PrintedCell::Numeric)
            .ok_or_else(|| "printed numeric chart cell is malformed".to_owned()),
        ("printed", Some(Value::String(value))) if !value.is_empty() && value.trim() == value => {
            Ok(PrintedCell::Printed(value))
        }
        ("blank", None) => Ok(PrintedCell::Blank),
        _ => Err("printed chart cell has an invalid tagged value".to_owned()),
    }
}

fn validate_first_line_truck_splits(
    document: HotseatFirstLineTruckSplits,
    groups: &[VerifiedSetupAtomicGroup],
    scenario_id: &str,
    mode: &str,
    scenario_source: &SelectionContractSource,
) -> Result<Vec<VerifiedFirstLineTruckSplit>, String> {
    if document.schema_version != 1
        || document.kind != "direct-fixed-first-line-truck-motorisation-splits"
        || document.complete
        || document.start_eligible
        || document.allocations.len() > groups.len()
        || (!document.allocations.is_empty() && mode != "land-only")
    {
        return Err("first-line truck split coverage is malformed or Start-eligible".to_owned());
    }
    let rule_paths = [
        "rules/scenarios/00-reading-scenarios.md",
        "rules/95-abstract-logistics-and-air.md",
        "rules/40-movement.md",
    ];
    let expected_rule_references = [
        "CNA1979:59.4",
        "CNA1979:59.63",
        "CNA1979:32.51",
        "CNA1979:8.91",
        "R-123",
    ];
    let mut requirements = BTreeSet::new();
    let mut covered_groups = BTreeSet::new();
    for allocation in &document.allocations {
        let group = groups
            .iter()
            .find(|group| group.id == allocation.group_id)
            .ok_or_else(|| "truck split does not reference a verified fixed group".to_owned())?;
        let expected_requirement = format!("{}.first-line-truck-motorisation", group.id);
        let unit_nations = group
            .unit_ids
            .iter()
            .map(|unit| {
                unit.strip_prefix("unit:")
                    .and_then(|value| value.split_once(':'))
                    .map(|(nation, _)| nation)
                    .ok_or_else(|| "truck split recipient identity is malformed".to_owned())
            })
            .collect::<Result<Vec<_>, _>>()?;
        let group_prefix = format!("setup.{}.deployment.", group.side.as_str());
        let row_index = group
            .id
            .strip_prefix(&group_prefix)
            .and_then(|value| value.strip_suffix(".group.location"))
            .ok_or_else(|| "truck split fixed-group ID is malformed".to_owned())?;
        let expected_pointer = format!("/sides/{}/deployments/{row_index}", group.side.as_str());
        if allocation.requirement_id != expected_requirement
            || allocation.side != group.side.as_str()
            || allocation.location != group.location_id
            || allocation.source_pointer != expected_pointer
            || group.unit_ids.len() != 2
            || allocation.recipients.len() != 2
            || allocation
                .recipients
                .iter()
                .map(|unit| unit.unit_id.as_str())
                .collect::<Vec<_>>()
                != group
                    .unit_ids
                    .iter()
                    .map(String::as_str)
                    .collect::<Vec<_>>()
            || allocation.recipients.iter().any(|recipient| {
                recipient.current_toe_points == 0
                    || !matches!(
                        recipient.current_toe_basis.as_str(),
                        "oa-n-mark-equals-maximum" | "oa-explicit-toe-lines"
                    )
                    || !matches!(
                        recipient.transport_basis.as_str(),
                        "foot-infantry-not-meharisti" | "gun-with-cpa-0-plus"
                    )
                    || recipient.historical_motorized_priority
            })
            || unit_nations.len() != 2
            || unit_nations[0] != unit_nations[1]
            || allocation.source.scenario_path != scenario_source.path
            || allocation.source.scenario_sha256 != scenario_source.sha256
            || allocation.source.oa_path != format!("data/oa/{}.json", unit_nations[0])
            || allocation.source.characteristics_path != "data/tables/unit-characteristics.json"
            || !is_lower_hex(&allocation.source.oa_sha256, 64)
            || !is_lower_hex(&allocation.source.characteristics_sha256, 64)
            || allocation.source.rules.len() != rule_paths.len()
            || allocation
                .source
                .rules
                .iter()
                .zip(rule_paths)
                .any(|(pin, path)| pin.path != path || !is_lower_hex(&pin.sha256, 64))
            || allocation.rule_references
                != expected_rule_references
                    .iter()
                    .map(|value| (*value).to_owned())
                    .collect::<Vec<_>>()
            || allocation.truck_counts.is_empty()
            || allocation
                .truck_counts
                .iter()
                .any(|(kind, _)| !matches!(kind.as_str(), "light" | "medium" | "heavy"))
            || allocation.truck_counts.values().all(|count| *count == 0)
            || !requirements.insert(allocation.requirement_id.clone())
            || !covered_groups.insert(allocation.group_id.clone())
        {
            return Err("source-derived truck split does not match its fixed group".to_owned());
        }
        let points = allocation
            .truck_counts
            .get("medium")
            .copied()
            .unwrap_or_default()
            .checked_add(
                allocation
                    .truck_counts
                    .get("heavy")
                    .copied()
                    .unwrap_or_default(),
            )
            .ok_or_else(|| "truck split point count overflows".to_owned())?;
        if points == 0 || points != allocation.motorisation_points {
            return Err("truck split does not match Land-only point conversion".to_owned());
        }

        let current = [
            allocation.recipients[0].current_toe_points,
            allocation.recipients[1].current_toe_points,
        ];
        let mut expected_choices = Vec::new();
        for first in 0..=points.min(current[0]) {
            let second = points - first;
            if second <= current[1] {
                let value = format!("split-{first}-{second}");
                expected_choices.push(VerifiedFirstLineTruckChoice {
                    value,
                    allocations: vec![
                        VerifiedFirstLineTruckChoiceEntry {
                            unit_id: allocation.recipients[0].unit_id.clone(),
                            motorisation_points: first,
                        },
                        VerifiedFirstLineTruckChoiceEntry {
                            unit_id: allocation.recipients[1].unit_id.clone(),
                            motorisation_points: second,
                        },
                    ],
                });
            }
        }
        if expected_choices.len() < 2 || allocation.choices != expected_choices {
            return Err("truck split choices exceed current TOE or omit a legal split".to_owned());
        }
    }
    if !document.allocations.is_empty()
        && (scenario_source.path != scenario_source_path(scenario_id)?
            || document
                .allocations
                .iter()
                .any(|allocation| !requirements.contains(&allocation.requirement_id)))
    {
        return Err("truck split source does not match the selected scenario".to_owned());
    }
    Ok(document.allocations)
}

fn validate_conditional_opening_reserve_candidates(
    candidates: &[VerifiedConditionalOpeningReserveCandidate],
    scenario_id: &str,
    mode: &str,
    scenario_source: &SelectionContractSource,
) -> Result<(), String> {
    let is_target = scenario_id == "scenario:grazianis-offensive" && mode == "land-only";
    if !is_target && candidates.is_empty() {
        return Ok(());
    }
    if !is_target || candidates.len() != 1 {
        return Err(
            "conditional reserve candidates do not match the verified selection".to_owned(),
        );
    }
    let candidate = &candidates[0];
    let [attach, reserve] = candidate.alternatives.as_slice() else {
        return Err("conditional reserve alternatives are incomplete".to_owned());
    };
    let source_pointer_valid = candidate
        .source_pointer
        .strip_prefix("/sides/axis/special/")
        .is_some_and(|index| !index.is_empty() && index.bytes().all(|byte| byte.is_ascii_digit()));
    let expected_source_sha = &scenario_source.sha256;
    let location = HexId::new(candidate.location.hex_id.clone())
        .map_err(|error| format!("conditional reserve map location is invalid: {error}"))?;
    let _ = location;
    let recipient_identities_valid = match candidate.schema_version {
        LEGACY_HOTSEAT_CONDITIONAL_RESERVE_SCHEMA_VERSION => {
            candidate.recipient_identities.is_empty()
                && candidate.source.rule_path.is_none()
                && candidate.source.rule_sha256.is_none()
                && candidate.source.oa_path.is_none()
                && candidate.source.oa_sha256.is_none()
        }
        HOTSEAT_CONDITIONAL_RESERVE_SCHEMA_VERSION => {
            let mut identities = BTreeSet::new();
            let mut pointers = BTreeSet::new();
            candidate.recipient_identities.len() >= 2
                && candidate.recipient_identities.iter().all(|identity| {
                    let pointer_index = identity
                        .source_pointer
                        .strip_prefix("/sides/axis/deployments/")
                        .and_then(|rest| rest.strip_suffix("/units/0"));
                    let pointer_valid = pointer_index.is_some_and(|index| {
                        !index.is_empty() && index.bytes().all(|byte| byte.is_ascii_digit())
                    });
                    let location_valid = HexId::new(identity.location_id.clone()).is_ok();
                    let formation_valid = !identity.oa_formation_id.is_empty()
                        && identity.oa_formation_id.bytes().all(|byte| {
                            byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-'
                        });
                    let code_valid = !identity.id_code.is_empty()
                        && identity
                            .id_code
                            .bytes()
                            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit());
                    pointer_valid
                        && location_valid
                        && formation_valid
                        && code_valid
                        && is_valid_unit_id(&identity.unit_id)
                        && identity.side == "axis"
                        && identity.owner == "it"
                        && identity.identity_status == "verified-opening-recipient-identity-only"
                        && identity.opening_status == "deployed"
                        && identity.assigned_parent.is_none()
                        && identity.current_strength_status == "not-derived"
                        && identity.id_code != "ss"
                        && identity.id_code != "tt"
                        && identity.id_code != "uu"
                        && identities.insert(identity.unit_id.clone())
                        && pointers.insert(identity.source_pointer.clone())
                })
        }
        _ => false,
    };
    if !recipient_identities_valid {
        return Err("conditional reserve recipient identity projection is invalid".to_owned());
    }
    if candidate.schema_version != HOTSEAT_CONDITIONAL_RESERVE_SCHEMA_VERSION
        && candidate.schema_version != LEGACY_HOTSEAT_CONDITIONAL_RESERVE_SCHEMA_VERSION
    {
        return Err("conditional reserve candidate schema is unsupported".to_owned());
    }
    if candidate.candidate_id != "setup.axis.rule.60.31.autoblinda-40.reserve-candidate"
        || candidate.owner != "axis"
        || candidate.state != "conditional"
        || candidate.allocation_status != "unresolved"
        || (candidate.schema_version == LEGACY_HOTSEAT_CONDITIONAL_RESERVE_SCHEMA_VERSION
            && candidate.unresolved_reason != "attachment-recipient-branch-not-yet-verifiable")
        || (candidate.schema_version == HOTSEAT_CONDITIONAL_RESERVE_SCHEMA_VERSION
            && candidate.unresolved_reason
                != "recipient-identities-verified; attachment-not-selected-and-current-state-unresolved")
        || candidate.selected_alternative.is_some()
        || candidate.rule_reference != "CNA1979:60.31"
        || !source_pointer_valid
        || candidate.replacement_class != "recce"
        || candidate.equipment_model != "Autoblinda 40"
        || candidate.equipment_id_code != "WW"
        || candidate.points != 2
        || candidate.location.kind != "named-place"
        || candidate.location.place_id != "tobruk"
        || candidate.location.hex_id != "C4807"
        || candidate.location.terrain != "major-city"
        || !candidate.trained
        || !candidate.fuelled
        || candidate.active
        || candidate.alternatives.len() != 2
    {
        return Err(
            "conditional reserve candidate is not a valid inactive §60.31 projection".to_owned(),
        );
    }
    if attach.kind != "attach-to-distinct-units"
        || attach.points != 2
        || attach.points_per_recipient != Some(1)
        || attach.recipient_count != Some(2)
        || attach.composition_limits_ignored != Some(true)
        || attach.replacement_class.is_some()
        || attach.trained.is_some()
        || attach.fuelled.is_some()
        || reserve.kind != "tobruk-replacement-reserve"
        || reserve.points != 2
        || reserve.points_per_recipient.is_some()
        || reserve.recipient_count.is_some()
        || reserve.composition_limits_ignored.is_some()
        || reserve.replacement_class.as_deref() != Some("recce")
        || reserve.trained != Some(true)
        || reserve.fuelled != Some(true)
    {
        return Err("conditional reserve alternatives do not match §60.31".to_owned());
    }
    if candidate.source.scenario_path != scenario_source.path
        || candidate.source.scenario_sha256 != *expected_source_sha
        || (candidate.schema_version == HOTSEAT_CONDITIONAL_RESERVE_SCHEMA_VERSION
            && (candidate.source.rule_path.as_deref()
                != Some("rules/scenarios/10-the-italians.md")
                || !candidate
                    .source
                    .rule_sha256
                    .as_deref()
                    .is_some_and(|digest| is_lower_hex(digest, 64))
                || candidate.source.oa_path.as_deref() != Some("data/oa/it.json")
                || !candidate
                    .source
                    .oa_sha256
                    .as_deref()
                    .is_some_and(|digest| is_lower_hex(digest, 64))))
        || (candidate.schema_version == LEGACY_HOTSEAT_CONDITIONAL_RESERVE_SCHEMA_VERSION
            && (candidate.source.rule_path.is_some()
                || candidate.source.rule_sha256.is_some()
                || candidate.source.oa_path.is_some()
                || candidate.source.oa_sha256.is_some()))
        || candidate.source.places_path != "data/map/places.json"
        || !is_lower_hex(&candidate.source.places_sha256, 64)
        || candidate.source.map_path != "data/map/hexes.json"
        || !is_lower_hex(&candidate.source.map_sha256, 64)
    {
        return Err("conditional reserve source provenance is invalid".to_owned());
    }
    Ok(())
}

fn validate_scenario_id(scenario_id: &str) -> Result<(), String> {
    let slug = scenario_id
        .strip_prefix("scenario:")
        .ok_or_else(|| "scenario ID must use the scenario:<slug> form".to_owned())?;
    if slug.is_empty()
        || !slug.as_bytes()[0].is_ascii_lowercase() && !slug.as_bytes()[0].is_ascii_digit()
        || !slug
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
    {
        return Err("scenario ID must use the scenario:<slug> form".to_owned());
    }
    Ok(())
}

fn scenario_source_path(scenario_id: &str) -> Result<String, String> {
    validate_scenario_id(scenario_id)?;
    Ok(format!(
        "data/scenarios/{}.json",
        scenario_id.trim_start_matches("scenario:")
    ))
}

fn is_valid_unit_id(value: &str) -> bool {
    let Some((nation, slug)) = value.strip_prefix("unit:").and_then(|s| s.split_once(':')) else {
        return false;
    };
    matches!(nation, "cw" | "de" | "it")
        && !slug.is_empty()
        && (slug.as_bytes()[0].is_ascii_lowercase() || slug.as_bytes()[0].is_ascii_digit())
        && slug
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

fn is_oa_attachment_pointer(value: &str) -> bool {
    let Some(rest) = value.strip_prefix("/formations/") else {
        return false;
    };
    let Some((formation, attachment)) = rest.split_once("/attached/") else {
        return false;
    };
    !formation.is_empty()
        && formation.bytes().all(|byte| byte.is_ascii_digit())
        && !attachment.is_empty()
        && attachment.bytes().all(|byte| byte.is_ascii_digit())
}

fn is_valid_hex_id(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 5
        && (matches!(bytes[0], b'A'..=b'E') || bytes[0] == b'M')
        && bytes[1..].iter().all(|byte| byte.is_ascii_digit())
}

fn is_lower_hex(value: &str, length: usize) -> bool {
    value.len() == length
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}
