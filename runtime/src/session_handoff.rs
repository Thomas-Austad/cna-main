//! Source-neutral setup, Start, and first-order choice handoff.
//!
//! The caller supplies an immutable, fingerprinted setup policy and the two
//! sides for a synthetic session. Start is accepted only when every declared
//! requirement has a validated, durable record. The designated side then
//! chooses whether it or the other side acts first. No game-specific setup
//! rules, phase sequence, or source values are defined here.

pub use crate::opening_conditional_defense::ConditionalDefenseStatus;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt::{Display, Formatter};

use cna_clock::entities::{
    HexId, LocationNode, LocationNodeId, NationId, RuntimeUnitId, SideId, UnitDefinitionId,
    UnitLocation, UnitRegistry, UnitState,
};
use cna_clock::event_log::{
    BundleIdentity, EventLogError, EventStore, GameEvent, LoggedEvent, MigrationRegistry,
    canonical_state_hash,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::phase_command::{
    OpaquePhaseId, PhaseCommand, PhaseState, PhaseTransitionMachine, build_phase_transition_event,
    reduce_phase_transition_event,
};
use crate::source_setup_contract::{
    ExplicitOpeningRelation, OpeningOrganisationRow, OpeningRegistryLocationKind,
    OpeningToeEvidence, OpeningToeRefinement, OpeningToeRefinementScope, OpeningUnitRosterRow,
    PrintedCell, VerifiedConditionalOpeningReserveCandidate, VerifiedInitialSupply,
    VerifiedInitialUnit, VerifiedOpeningHarbor, VerifiedOpeningRailTerminal, VerifiedSetupContract,
    VerifiedSetupHotseat, VerifiedSetupSelection, alexandria_supply_distribution_options,
    cairo_supply_distribution_options,
};
use crate::{DurableCommandError, DurableEventStore, DurableTransactionReceipt};

const SETUP_PHASE: &str = "session.setup";
const FIRST_CHOICE_PHASE: &str = "session.first-choice";
const ACTIVE_PHASE: &str = "session.active";

const SETUP_RECORDED_EVENT: &str = "session.setup-recorded";
const PLAYER_SUPPLY_GROUP_PROMOTED_EVENT: &str = "session.player-supply-group-promoted";
const TOBRUK_RESERVE_ALTERNATIVE: &str = "tobruk-replacement-reserve";
const TOBRUK_RESERVE_SELECTED_STATUS: &str = "choice-recorded-unspent";
const TOBRUK_RESERVE_SELECTED_REASON: &str =
    "Tobruk reserve alternative recorded; replacement points remain unspent and inactive";
const SESSION_STARTED_EVENT: &str = "session.started";
const FIRST_ORDER_CHOSEN_EVENT: &str = "session.first-order-chosen";
const MODE_MATRIX_PATH: &str = "docs/planning/Product_Scope_Matrix.md";

/// An opaque ID for a side, setup requirement, or caller-defined setup value.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SessionToken(String);

impl SessionToken {
    pub fn new(value: impl Into<String>) -> Result<Self, EventLogError> {
        let value = value.into();
        validate_token(&value).map_err(EventLogError::InvariantRejected)?;
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Display for SessionToken {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// One required setup record, owned by a side and constrained to listed values.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetupRequirement {
    id: SessionToken,
    owner: SessionToken,
    allowed_values: Vec<SessionToken>,
}

impl SetupRequirement {
    pub fn new(id: SessionToken, owner: SessionToken, allowed_values: Vec<SessionToken>) -> Self {
        Self {
            id,
            owner,
            allowed_values,
        }
    }
}

/// Immutable session policy, serialized in the initial state and bound to the
/// save's bundle identity. It is repeated by the caller when reopening.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SessionPolicy {
    sides: [SessionToken; 2],
    first_choice_side: SessionToken,
    requirements: Vec<SetupRequirement>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    setup_contract: Option<Value>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    initial_units: Vec<VerifiedInitialUnit>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    initial_supplies: Vec<VerifiedInitialSupply>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    conditional_opening_reserve_candidates: Vec<VerifiedConditionalOpeningReserveCandidate>,
}

impl SessionPolicy {
    pub fn new(
        sides: [SessionToken; 2],
        first_choice_side: SessionToken,
        mut requirements: Vec<SetupRequirement>,
    ) -> Result<Self, EventLogError> {
        for requirement in &mut requirements {
            requirement.allowed_values.sort();
        }
        requirements.sort_by(|left, right| left.id.cmp(&right.id));
        let policy = Self {
            sides,
            first_choice_side,
            requirements,
            setup_contract: None,
            initial_units: Vec::new(),
            initial_supplies: Vec::new(),
            conditional_opening_reserve_candidates: Vec::new(),
        };
        policy
            .validate()
            .map_err(EventLogError::InvariantRejected)?;
        Ok(policy)
    }

    /// Create a policy from a contract that was re-derived by the fixed source
    /// verifier, never from caller-authored requirement fields.
    pub fn from_verified_setup_contract(
        contract: &VerifiedSetupContract,
    ) -> Result<Self, EventLogError> {
        let side = SessionToken::new(contract.side().as_str().to_owned())?;
        let axis = SessionToken::new("axis")?;
        let cw = SessionToken::new("cw")?;
        let requirement = SetupRequirement::new(
            SessionToken::new(contract.requirement_id().to_owned())?,
            side,
            vec![SessionToken::new(contract.location_id().to_owned())?],
        );
        let mut policy = Self::new([axis.clone(), cw], axis, vec![requirement])?;
        policy.setup_contract = Some(contract.document().clone());
        policy
            .validate()
            .map_err(EventLogError::InvariantRejected)?;
        Ok(policy)
    }

    /// Build a partial policy from all rows recomputed by the fixed selection
    /// verifier. The caller cannot provide or omit the requirement list.
    pub fn from_verified_setup_selection(
        contract: &VerifiedSetupSelection,
    ) -> Result<Self, EventLogError> {
        let side = SessionToken::new(contract.side().as_str().to_owned())?;
        let axis = SessionToken::new("axis")?;
        let cw = SessionToken::new("cw")?;
        let requirements = contract
            .requirements()
            .iter()
            .map(|requirement| {
                Ok(SetupRequirement::new(
                    SessionToken::new(requirement.id().to_owned())?,
                    side.clone(),
                    vec![SessionToken::new(requirement.location_id().to_owned())?],
                ))
            })
            .collect::<Result<Vec<_>, EventLogError>>()?;
        let mut policy = Self::new([axis.clone(), cw], axis, requirements)?;
        policy.setup_contract = Some(contract.document().clone());
        policy
            .validate()
            .map_err(EventLogError::InvariantRejected)?;
        Ok(policy)
    }

    /// Build a partial hotseat policy from both recomputed side inputs. Each
    /// requirement keeps its source side as owner; the caller cannot provide
    /// or omit either side's rows.
    pub fn from_verified_setup_hotseat(
        contract: &VerifiedSetupHotseat,
    ) -> Result<Self, EventLogError> {
        let axis = SessionToken::new("axis")?;
        let cw = SessionToken::new("cw")?;
        let mut requirements = contract
            .selections()
            .iter()
            .flat_map(|selection| {
                selection.requirements().iter().map(|requirement| {
                    Ok(SetupRequirement::new(
                        SessionToken::new(requirement.id().to_owned())?,
                        SessionToken::new(selection.side().as_str().to_owned())?,
                        vec![SessionToken::new(requirement.location_id().to_owned())?],
                    ))
                })
            })
            .collect::<Result<Vec<_>, EventLogError>>()?;
        requirements.extend(
            contract
                .groups()
                .iter()
                .map(|group| {
                    Ok(SetupRequirement::new(
                        SessionToken::new(group.id().to_owned())?,
                        SessionToken::new(group.side().as_str().to_owned())?,
                        vec![SessionToken::new(group.location_id().to_owned())?],
                    ))
                })
                .collect::<Result<Vec<_>, EventLogError>>()?,
        );
        requirements.extend(
            contract
                .first_line_truck_splits()
                .iter()
                .map(|split| {
                    Ok(SetupRequirement::new(
                        SessionToken::new(split.requirement_id.clone())?,
                        SessionToken::new(split.side.clone())?,
                        split
                            .choices
                            .iter()
                            .map(|choice| SessionToken::new(choice.value.clone()))
                            .collect::<Result<Vec<_>, EventLogError>>()?,
                    ))
                })
                .collect::<Result<Vec<_>, EventLogError>>()?,
        );
        requirements.extend(
            contract
                .player_supply_groups()
                .iter()
                .map(|group| {
                    let choices = if group.distribution_options.is_empty() {
                        &group.location_options
                    } else {
                        &group.distribution_options
                    };
                    Ok(SetupRequirement::new(
                        SessionToken::new(group.requirement_id.clone())?,
                        SessionToken::new(group.owner.clone())?,
                        choices
                            .iter()
                            .map(|location| SessionToken::new(location.clone()))
                            .collect::<Result<Vec<_>, EventLogError>>()?,
                    ))
                })
                .collect::<Result<Vec<_>, EventLogError>>()?,
        );
        requirements.extend(
            contract
                .opening_dummy_supply_groups()
                .iter()
                .map(|group| {
                    Ok(SetupRequirement::new(
                        SessionToken::new(group.requirement_id.clone())?,
                        SessionToken::new(group.owner.clone())?,
                        group
                            .location_options
                            .iter()
                            .map(|location| SessionToken::new(location.clone()))
                            .collect::<Result<Vec<_>, EventLogError>>()?,
                    ))
                })
                .collect::<Result<Vec<_>, EventLogError>>()?,
        );
        if let Some(pool) = contract.document().get("axis_free_placements") {
            for r in pool["requirements"].as_array().expect("verified roster") {
                requirements.push(SetupRequirement::new(
                    SessionToken::new(r["id"].as_str().unwrap())?,
                    axis.clone(),
                    vec![SessionToken::new("source-free-pool")?],
                ));
            }
        }
        if let Some(pool) = contract.document().get("cw_free_placements") {
            for r in pool["requirements"].as_array().expect("verified roster") {
                requirements.push(SetupRequirement::new(
                    SessionToken::new(r["id"].as_str().unwrap())?,
                    cw.clone(),
                    vec![SessionToken::new("source-free-pool")?],
                ));
            }
        }
        if let Some(group) = contract.document().get("saharan_opening_placement") {
            requirements.push(SetupRequirement::new(
                SessionToken::new(group["id"].as_str().unwrap())?,
                axis.clone(),
                group["locations"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|cell| SessionToken::new(cell.as_str().unwrap()))
                    .collect::<Result<Vec<_>, _>>()?,
            ));
        }
        if let Some(pool) = contract.document().get("cairo_opening_placements") {
            for group in pool["groups"].as_array().unwrap() {
                requirements.push(SetupRequirement::new(
                    SessionToken::new(group["id"].as_str().unwrap())?,
                    cw.clone(),
                    group["locations"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|cell| SessionToken::new(cell.as_str().unwrap()))
                        .collect::<Result<Vec<_>, _>>()?,
                ));
            }
        }
        if let Some(pool) = contract.document().get("alexandria_opening_placements") {
            for key in ["group", "marker"] {
                let item = &pool[key];
                requirements.push(SetupRequirement::new(
                    SessionToken::new(item["id"].as_str().unwrap())?,
                    cw.clone(),
                    item["locations"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|cell| SessionToken::new(cell.as_str().unwrap()))
                        .collect::<Result<Vec<_>, _>>()?,
                ));
            }
        }
        if let Some(pool) = contract.document().get("supplemental_fixed_rosters") {
            for side in ["axis", "cw"] {
                for group in pool["by_side"][side].as_array().unwrap() {
                    requirements.push(SetupRequirement::new(
                        SessionToken::new(group["id"].as_str().unwrap())?,
                        SessionToken::new(side)?,
                        vec![SessionToken::new(group["location"].as_str().unwrap())?],
                    ));
                }
            }
        }
        if let Some(pool) = contract.document().get("opening_motorisation") {
            for row in pool["by_side"]["cw"].as_array().unwrap() {
                requirements.push(SetupRequirement::new(
                    SessionToken::new(row["id"].as_str().unwrap())?,
                    cw.clone(),
                    vec![SessionToken::new(row["location"].as_str().unwrap())?],
                ));
            }
        }
        for pool in [
            "opening_motorisation_distributions",
            "remaining_motorisation_distributions",
        ]
        .into_iter()
        .filter_map(|key| contract.document().get(key))
        {
            for side in ["axis", "cw"] {
                for row in pool["by_side"][side].as_array().unwrap() {
                    requirements.push(SetupRequirement::new(
                        SessionToken::new(row["id"].as_str().unwrap())?,
                        SessionToken::new(side)?,
                        vec![SessionToken::new("source-allocation-pool")?],
                    ));
                }
            }
        }
        if let Some(pool) = contract.document().get("unattached_motorisation_pools") {
            for side in ["axis", "cw"] {
                for row in pool["by_side"][side].as_array().unwrap() {
                    requirements.push(SetupRequirement::new(
                        SessionToken::new(row["id"].as_str().unwrap())?,
                        SessionToken::new(side)?,
                        vec![SessionToken::new("source-unattached-pool")?],
                    ));
                }
            }
        }
        if let Some(pool) = contract.document().get("opening_completion") {
            for side in ["axis", "cw"] {
                for key in ["cargo", "repair"] {
                    let r = &pool["by_side"][side][key];
                    requirements.push(SetupRequirement::new(
                        SessionToken::new(r["id"].as_str().unwrap())?,
                        SessionToken::new(side)?,
                        vec![SessionToken::new(r["value"].as_str().unwrap())?],
                    ));
                }
            }
        }
        if let Some(pool) = contract.document().get("opening_organisation") {
            for side in ["axis", "cw"] {
                let r = &pool["by_side"][side];
                requirements.push(SetupRequirement::new(
                    SessionToken::new(r["id"].as_str().unwrap())?,
                    SessionToken::new(side)?,
                    vec![SessionToken::new(r["value"].as_str().unwrap())?],
                ));
            }
        }
        if let Some(pool) = contract.document().get("opening_fleet") {
            requirements.push(SetupRequirement::new(
                SessionToken::new(pool["id"].as_str().unwrap())?,
                cw.clone(),
                pool["choices"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| SessionToken::new(v.as_str().unwrap()))
                    .collect::<Result<Vec<_>, _>>()?,
            ));
        }
        let first_choice_side = contract
            .opening_initiative()
            .map(|initiative| SessionToken::new(initiative.holder_side.clone()))
            .transpose()?
            .unwrap_or(axis.clone());
        let mut policy = Self::new([axis.clone(), cw], first_choice_side, requirements)?;
        policy.setup_contract = Some(contract.document().clone());
        policy.initial_units = contract.initial_units().to_vec();
        policy.initial_supplies = contract.initial_supplies().to_vec();
        policy.conditional_opening_reserve_candidates =
            contract.conditional_opening_reserve_candidates().to_vec();
        policy
            .validate()
            .map_err(EventLogError::InvariantRejected)?;
        Ok(policy)
    }

    pub fn sides(&self) -> &[SessionToken; 2] {
        &self.sides
    }

    pub fn first_choice_side(&self) -> &SessionToken {
        &self.first_choice_side
    }

    pub fn first_choice_side_label(&self) -> &str {
        if self.setup_contract.is_some() {
            "not-applicable"
        } else {
            self.first_choice_side.as_str()
        }
    }

    pub fn requirements(&self) -> &[SetupRequirement] {
        &self.requirements
    }

    pub fn fingerprint(&self) -> Result<String, EventLogError> {
        canonical_state_hash(self)
    }

    pub fn has_source_setup_contract(&self) -> bool {
        self.setup_contract.is_some()
    }

    /// Source-bound contract versions in this adapter are explicitly partial,
    /// so they can never enable Start even after their recorded placements exist.
    pub fn is_start_eligible(&self) -> bool {
        self.setup_contract.is_none()
    }

    /// The synthetic identity deliberately uses zero source pins. It must not
    /// be mistaken for a validated CNA content bundle.
    pub fn bundle_identity(&self) -> Result<BundleIdentity, EventLogError> {
        if let Some(contract) = &self.setup_contract {
            let content_bundle = contract
                .get("content_bundle")
                .and_then(Value::as_object)
                .ok_or_else(|| {
                    EventLogError::InvariantRejected(
                        "source setup contract has no content-bundle identity".to_owned(),
                    )
                })?;
            let source_pin = content_bundle
                .get("source_pin")
                .and_then(Value::as_object)
                .ok_or_else(|| {
                    EventLogError::InvariantRejected(
                        "source setup contract has no source pin".to_owned(),
                    )
                })?;
            let content_sha256 = content_bundle
                .get("content_sha256")
                .and_then(Value::as_str)
                .ok_or_else(|| {
                    EventLogError::InvariantRejected(
                        "source setup contract has no content digest".to_owned(),
                    )
                })?;
            let source_commit = source_pin
                .get("commit")
                .and_then(Value::as_str)
                .ok_or_else(|| {
                    EventLogError::InvariantRejected(
                        "source setup contract has no source commit".to_owned(),
                    )
                })?;
            let source_tree = source_pin
                .get("tree")
                .and_then(Value::as_str)
                .ok_or_else(|| {
                    EventLogError::InvariantRejected(
                        "source setup contract has no source tree".to_owned(),
                    )
                })?;
            let identity = BundleIdentity::from_components(
                1,
                content_sha256.to_owned(),
                source_commit.to_owned(),
                source_tree.to_owned(),
            )?;
            let expected = content_bundle
                .get("bundle_id")
                .and_then(Value::as_str)
                .ok_or_else(|| {
                    EventLogError::InvariantRejected(
                        "source setup contract has no bundle ID".to_owned(),
                    )
                })?;
            if identity.bundle_id() != expected {
                return Err(EventLogError::InvariantRejected(
                    "source setup contract bundle identity is inconsistent".to_owned(),
                ));
            }
            return Ok(identity);
        }
        let fingerprint = self.fingerprint()?;
        let content_digest = fingerprint.strip_prefix("sha256:").ok_or_else(|| {
            EventLogError::InvariantRejected("policy hash lacks SHA-256 prefix".to_owned())
        })?;
        BundleIdentity::from_components(1, content_digest, "0".repeat(40), "0".repeat(40))
    }

    fn validate(&self) -> Result<(), String> {
        for side in &self.sides {
            validate_token(side.as_str())?;
        }
        if self.sides[0] == self.sides[1] {
            return Err("session policy must declare two distinct sides".to_owned());
        }
        if !self.sides.contains(&self.first_choice_side) {
            return Err("first-choice side must be one of the declared sides".to_owned());
        }
        if self.requirements.is_empty() {
            return Err("session policy must declare at least one setup requirement".to_owned());
        }

        if let Some(contract) = &self.setup_contract {
            validate_partial_setup_contract(contract, &self.requirements)?;
        }

        validate_initial_units(
            &self.initial_units,
            self.setup_contract.as_ref(),
            &self.requirements,
        )?;
        validate_initial_supplies(
            &self.initial_supplies,
            self.setup_contract.as_ref(),
            &self.requirements,
        )?;
        validate_conditional_opening_reserve_candidates(
            &self.conditional_opening_reserve_candidates,
            self.setup_contract.as_ref(),
        )?;

        let mut requirement_ids = BTreeSet::new();
        for requirement in &self.requirements {
            validate_token(requirement.id.as_str())?;
            validate_token(requirement.owner.as_str())?;
            if !self.sides.contains(&requirement.owner) {
                return Err(format!(
                    "setup requirement {} has an undeclared owner",
                    requirement.id
                ));
            }
            if !requirement_ids.insert(requirement.id.clone()) {
                return Err(format!("duplicate setup requirement {}", requirement.id));
            }
            if requirement.allowed_values.is_empty() {
                return Err(format!(
                    "setup requirement {} has no allowed values",
                    requirement.id
                ));
            }
            let mut values = BTreeSet::new();
            for value in &requirement.allowed_values {
                validate_token(value.as_str())?;
                if !values.insert(value.clone()) {
                    return Err(format!(
                        "setup requirement {} has duplicate allowed value {}",
                        requirement.id, value
                    ));
                }
            }
        }
        Ok(())
    }
}

fn validate_initial_units(
    units: &[VerifiedInitialUnit],
    contract: Option<&Value>,
    requirements: &[SetupRequirement],
) -> Result<(), String> {
    if units.is_empty() {
        return Ok(());
    }
    let contract = contract
        .ok_or_else(|| "initial units require a source-verified setup contract".to_owned())?;
    let object = contract
        .as_object()
        .ok_or_else(|| "source setup contract must be an object".to_owned())?;
    if !matches!(
        object.get("schema_version").and_then(Value::as_u64),
        Some(5..=10)
    ) || object
        .get("initial_unit_state_schema_version")
        .and_then(Value::as_u64)
        != Some(1)
    {
        return Err("initial units require the verified source-unit schema".to_owned());
    }

    let side_inputs = object
        .get("side_inputs")
        .and_then(Value::as_object)
        .ok_or_else(|| "source hotseat side inputs are absent".to_owned())?;
    let mut ids = BTreeSet::new();
    for unit in units {
        let unit_id = unit.state().runtime_id().as_str();
        let definition_id = unit.state().definition_id().as_str();
        let side = unit.state().side().as_str();
        let UnitLocation::At(LocationNode::Hex(hex)) = unit.state().location() else {
            return Err("source initial unit must have a validated map hex".to_owned());
        };
        if unit_id != definition_id || !ids.insert(unit_id.to_owned()) {
            return Err("source initial unit identity is duplicated or inconsistent".to_owned());
        }
        let side_contract = side_inputs
            .get(side)
            .and_then(Value::as_object)
            .ok_or_else(|| "source initial unit side contract is absent".to_owned())?;
        let source_requirements = side_contract
            .get("requirements")
            .and_then(Value::as_array)
            .ok_or_else(|| "source initial unit requirements are absent".to_owned())?;
        let matches: Vec<_> = source_requirements
            .iter()
            .filter(|requirement| {
                requirement.get("unit_id").and_then(Value::as_str) == Some(unit_id)
            })
            .collect();
        if matches.len() != 1 {
            return Err("source initial unit has no unique verified setup requirement".to_owned());
        }
        let source_requirement = matches[0];
        let requirement_id = source_requirement
            .get("id")
            .and_then(Value::as_str)
            .ok_or_else(|| "source initial unit requirement ID is malformed".to_owned())?;
        let source_pointer = source_requirement
            .get("source_pointer")
            .and_then(Value::as_str)
            .ok_or_else(|| "source initial unit pointer is malformed".to_owned())?;
        let source_location = source_requirement
            .get("location")
            .and_then(Value::as_object)
            .and_then(|location| location.get("id"))
            .and_then(Value::as_str)
            .ok_or_else(|| "source initial unit location is malformed".to_owned())?;
        let requirement = requirements
            .iter()
            .find(|requirement| requirement.id.as_str() == requirement_id)
            .ok_or_else(|| "source initial unit requirement is not in policy".to_owned())?;
        let nation = unit.state().nation().as_str();
        let (identity_nation, identity_slug) = unit_id
            .strip_prefix("unit:")
            .and_then(|value| value.split_once(':'))
            .ok_or_else(|| "source initial unit identity is malformed".to_owned())?;
        let expected_side = match nation {
            "cw" => "cw",
            "de" | "it" => "axis",
            _ => return Err("source initial unit has an unsupported nation".to_owned()),
        };
        if requirement.owner.as_str() != side
            || source_pointer != unit.source_pointer()
            || source_location != hex.as_str()
            || identity_nation != nation
            || identity_slug.is_empty()
            || side != expected_side
            || requirement.allowed_values.len() != 1
            || requirement.allowed_values[0].as_str() != hex.as_str()
            || unit.current_toe_points() > unit.maximum_toe_points()
            || unit.maximum_toe_points() == 0
            || unit.current_toe_points() == 0
        {
            return Err(
                "source initial unit differs from its verified setup requirement".to_owned(),
            );
        }
    }
    Ok(())
}

fn validate_conditional_opening_reserve_candidates(
    candidates: &[VerifiedConditionalOpeningReserveCandidate],
    contract: Option<&Value>,
) -> Result<(), String> {
    let expected =
        match contract {
            Some(contract) => match contract.get("conditional_opening_reserve_candidates") {
                Some(value) => serde_json::from_value::<
                    Vec<VerifiedConditionalOpeningReserveCandidate>,
                >(value.clone())
                .map_err(|error| {
                    format!("conditional reserve candidate shape is invalid: {error}")
                })?,
                None => Vec::new(),
            },
            None => Vec::new(),
        };
    if candidates != expected {
        return Err(
            "typed conditional reserves differ from the source-bound setup contract".to_owned(),
        );
    }
    if candidates.iter().any(|candidate| {
        !valid_reserve_recipient_identity_projection(candidate)
            || !matches!(candidate.schema_version, 1 | 2)
            || candidate.candidate_id != "setup.axis.rule.60.31.autoblinda-40.reserve-candidate"
            || candidate.owner != "axis"
            || candidate.state != "conditional"
            || candidate.allocation_status != "unresolved"
            || (candidate.schema_version == 1
                && candidate.unresolved_reason
                    != "attachment-recipient-branch-not-yet-verifiable")
            || (candidate.schema_version == 2
                && candidate.unresolved_reason
                    != "recipient-identities-verified; attachment-not-selected-and-current-state-unresolved")
            || candidate.selected_alternative.is_some()
            || candidate.rule_reference != "CNA1979:60.31"
            || candidate.replacement_class != "recce"
            || candidate.equipment_model != "Autoblinda 40"
            || candidate.equipment_id_code != "WW"
            || candidate.points != 2
            || candidate.location.kind != "named-place"
            || candidate.location.place_id != "tobruk"
            || candidate.location.hex_id != "C4807"
            || candidate.location.terrain != "major-city"
            || candidate.active
            || !candidate.trained
            || !candidate.fuelled
            || candidate.alternatives.len() != 2
            || candidate.source.scenario_path != "data/scenarios/grazianis-offensive.json"
            || (candidate.schema_version == 2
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
            || (candidate.schema_version == 1
                && (candidate.source.rule_path.is_some()
                    || candidate.source.rule_sha256.is_some()
                    || candidate.source.oa_path.is_some()
                    || candidate.source.oa_sha256.is_some()))
            || candidate.source.places_path != "data/map/places.json"
            || !candidate
                .source
                .places_sha256
                .chars()
                .all(|value| value.is_ascii_hexdigit())
            || candidate.source.places_sha256.len() != 64
            || candidate.source.map_path != "data/map/hexes.json"
            || !candidate
                .source
                .map_sha256
                .chars()
                .all(|value| value.is_ascii_hexdigit())
            || candidate.source.map_sha256.len() != 64
    }) {
        return Err("conditional reserve is active or has an invalid state".to_owned());
    }
    if let Some(candidate) = candidates.first() {
        let contract_object = contract
            .and_then(Value::as_object)
            .ok_or_else(|| "conditional reserve requires its source contract".to_owned())?;
        let selection = contract_object
            .get("selection")
            .ok_or_else(|| "conditional reserve selection is absent".to_owned())?;
        let source = contract_object
            .get("source")
            .ok_or_else(|| "conditional reserve source binding is absent".to_owned())?;
        let [attach, reserve] = candidate.alternatives.as_slice() else {
            return Err("conditional reserve alternatives are incomplete".to_owned());
        };
        let pointer_valid = candidate
            .source_pointer
            .strip_prefix("/sides/axis/special/")
            .is_some_and(|index| {
                !index.is_empty() && index.bytes().all(|byte| byte.is_ascii_digit())
            });
        if selection.get("scenario_id").and_then(Value::as_str)
            != Some("scenario:grazianis-offensive")
            || selection.get("mode").and_then(Value::as_str) != Some("land-only")
            || source.get("path").and_then(Value::as_str)
                != Some(candidate.source.scenario_path.as_str())
            || source.get("sha256").and_then(Value::as_str)
                != Some(candidate.source.scenario_sha256.as_str())
            || candidate.source.scenario_sha256.len() != 64
            || !candidate
                .source
                .scenario_sha256
                .chars()
                .all(|value| value.is_ascii_hexdigit())
            || !pointer_valid
            || attach.kind != "attach-to-distinct-units"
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
            return Err(
                "conditional reserve differs from its source-bound alternatives".to_owned(),
            );
        }
    }
    Ok(())
}

fn valid_reserve_recipient_identity_projection(
    candidate: &VerifiedConditionalOpeningReserveCandidate,
) -> bool {
    match candidate.schema_version {
        1 => candidate.recipient_identities.is_empty(),
        2 => {
            let mut unit_ids = BTreeSet::new();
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
                        && is_valid_unit_id(&identity.unit_id)
                        && is_valid_hex_id(&identity.location_id)
                        && formation_valid
                        && code_valid
                        && identity.side == "axis"
                        && identity.owner == "it"
                        && identity.identity_status == "verified-opening-recipient-identity-only"
                        && identity.opening_status == "deployed"
                        && identity.assigned_parent.is_none()
                        && identity.current_strength_status == "not-derived"
                        && !matches!(identity.id_code.as_str(), "ss" | "tt" | "uu")
                        && unit_ids.insert(identity.unit_id.clone())
                        && pointers.insert(identity.source_pointer.clone())
                })
        }
        _ => false,
    }
}

fn validate_initial_supplies(
    supplies: &[VerifiedInitialSupply],
    contract: Option<&Value>,
    requirements: &[SetupRequirement],
) -> Result<(), String> {
    if supplies.is_empty() {
        return Ok(());
    }
    let contract = contract
        .and_then(Value::as_object)
        .ok_or_else(|| "initial supply requires a source-verified setup contract".to_owned())?;
    let Some(supply_schema_version) = contract
        .get("initial_supply_state_schema_version")
        .and_then(Value::as_u64)
    else {
        return Err("initial supply requires the verified starting-stock schema".to_owned());
    };
    if !matches!(
        contract.get("schema_version").and_then(Value::as_u64),
        Some(6..=10)
    ) || !matches!(supply_schema_version, 1..=5)
    {
        return Err("initial supply requires the verified starting-stock schema".to_owned());
    }
    let mut ids = BTreeSet::new();
    let mut source_groups: BTreeMap<String, (u32, BTreeSet<u32>)> = BTreeMap::new();
    for supply in supplies {
        let expected_limit = match supply.location_kind() {
            "holding-box" => 0,
            "hex" if supply.place_kind() == "major-city" => 5,
            "hex" => 3,
            _ => u32::MAX,
        };
        if !ids.insert(supply.inventory_id().to_owned())
            || !matches!(supply.owner(), "axis" | "cw")
            || supply.kind() != "regular-supply-unit"
            || supply.ammo_points() > 40
            || supply.fuel_points() > 60
            || supply.ammo_points() == 0 && supply.fuel_points() == 0
            || supply.supply_limit() != expected_limit
            || supply_schema_version == 1 && supply.source_group_count().is_some()
            || !supply.is_bound_to_contract(contract)
            || !requirements
                .iter()
                .any(|requirement| requirement.owner.as_str() == supply.owner())
        {
            return Err(
                "initial supply does not match a verified owner and map location".to_owned(),
            );
        }
        if supply.location_kind() == "holding-box"
            && (!matches!(supply_schema_version, 4 | 5)
                || supply.owner() != "axis"
                || supply.location() != "tripoli"
                || supply.place_kind() != "holding-box"
                || supply.supply_limit() != 0
                || supply.source_group_count() != Some(8))
        {
            return Err("initial supply holding box is not source verified".to_owned());
        }
        let group_count = supply.source_group_count().unwrap_or(1);
        let group_index = supply.source_group_index().unwrap_or(1);
        let source_group = source_groups
            .entry(supply.source_pointer().to_owned())
            .or_insert_with(|| (group_count, BTreeSet::new()));
        if source_group.0 != group_count || !source_group.1.insert(group_index) {
            return Err("initial supply source group is duplicated or inconsistent".to_owned());
        }
    }
    for (pointer, (group_count, indexes)) in &source_groups {
        if indexes.len() != *group_count as usize
            || (1..=*group_count).any(|index| !indexes.contains(&index))
        {
            return Err(format!(
                "initial supply source group {pointer} is incomplete"
            ));
        }
    }

    let mut location_groups: BTreeMap<
        (String, String),
        BTreeMap<String, Vec<&VerifiedInitialSupply>>,
    > = BTreeMap::new();
    for supply in supplies {
        location_groups
            .entry((
                supply.location_kind().to_owned(),
                supply.location().to_owned(),
            ))
            .or_default()
            .entry(supply.source_pointer().to_owned())
            .or_default()
            .push(supply);
    }
    for groups in location_groups.into_values() {
        let first = groups
            .values()
            .next()
            .and_then(|group| group.first())
            .ok_or_else(|| "initial supply location has no source group".to_owned())?;
        let limit = first.supply_limit();
        if groups
            .values()
            .flat_map(|group| group.iter())
            .any(|supply| supply.supply_limit() != limit)
        {
            return Err("initial supply has conflicting location limits".to_owned());
        }
        let count = groups.values().map(Vec::len).sum::<usize>();
        if first.location_kind() == "holding-box" {
            if groups.len() != 1
                || count != 8
                || groups.values().next().is_none_or(|group| group.len() != 8)
            {
                return Err("Tripoli opening supply must remain one complete group".to_owned());
            }
            continue;
        }
        if count > limit as usize {
            if groups.len() != 1 {
                return Err("initial supply exceeds the source-verified location limit".to_owned());
            }
            let group = groups
                .values()
                .next()
                .ok_or_else(|| "initial supply location has no source group".to_owned())?;
            let allowed_forced_setup = group.first().is_some_and(|supply| {
                supply.source_group_count().unwrap_or(1) as usize == group.len()
                    && supply.source_group_count().unwrap_or(1) > limit
                    && supply.forced_setup_rule() == Some("CNA1979:59.65")
            });
            if !allowed_forced_setup {
                return Err("initial supply exceeds the source-verified location limit".to_owned());
            }
        } else if groups
            .values()
            .flat_map(|group| group.iter())
            .any(|supply| supply.forced_setup_rule().is_some())
        {
            return Err("initial supply forced-setup rule is not required".to_owned());
        }
    }
    Ok(())
}

#[derive(Debug, Clone)]
struct SessionMachine {
    identity: String,
}

impl SessionMachine {
    fn new(policy: &SessionPolicy) -> Result<Self, EventLogError> {
        policy
            .validate()
            .map_err(EventLogError::InvariantRejected)?;
        Ok(Self {
            identity: format!("session-handoff/v1/{}", policy.fingerprint()?),
        })
    }
}

impl PhaseTransitionMachine for SessionMachine {
    fn identity(&self) -> &str {
        &self.identity
    }

    fn contains_phase(&self, phase: &OpaquePhaseId) -> bool {
        matches!(
            phase.as_str(),
            SETUP_PHASE | FIRST_CHOICE_PHASE | ACTIVE_PHASE
        )
    }

    fn allows_transition(&self, from: &OpaquePhaseId, to: &OpaquePhaseId) -> bool {
        matches!(
            (from.as_str(), to.as_str()),
            (SETUP_PHASE, FIRST_CHOICE_PHASE) | (FIRST_CHOICE_PHASE, ACTIVE_PHASE)
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FirstOrderChoice {
    First,
    Second,
}

impl FirstOrderChoice {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::First => "first",
            Self::Second => "second",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RecordedSetupChoice {
    actor: SessionToken,
    value: SessionToken,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FirstOrderResult {
    actor: SessionToken,
    choice: FirstOrderChoice,
    acting_order: [SessionToken; 2],
}

/// Persisted setup requirements/records and the Start/first-choice state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SessionState {
    policy: SessionPolicy,
    phase: PhaseState,
    records: BTreeMap<SessionToken, RecordedSetupChoice>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    promoted_player_supply_groups: BTreeMap<SessionToken, PlayerSupplyGroupPromotion>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    materialized_opening_units: BTreeMap<RuntimeUnitId, MaterializedOpeningUnit>,
    started: bool,
    first_order: Option<FirstOrderResult>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PlayerSupplyGroupPromotion {
    actor: SessionToken,
    location: SessionToken,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    allocations: Vec<PlayerSupplyGroupAllocation>,
    source_pointer: String,
    scenario_sha256: String,
    map_sha256: String,
    count: u32,
    ammo_points: u32,
    fuel_points: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PlayerSupplyGroupAllocation {
    location: String,
    count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PlayerSupplyGroupPromotionPayload {
    requirement: SessionToken,
    promotion: PlayerSupplyGroupPromotion,
}

/// A read-only local hotseat view. The caller explicitly selects the side;
/// this filters the returned data but is not player authentication.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LocalHotseatSideView {
    pub schema: &'static str,
    pub viewer_side: String,
    pub phase: String,
    pub started: bool,
    pub start_eligible: bool,
    pub own: LocalHotseatOwnState,
    pub opponent_readiness: CoarseSetupReadiness,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LocalHotseatOwnState {
    pub required: usize,
    pub recorded: usize,
    pub setup_coverage: LocalHotseatSetupCoverage,
    pub readiness_reasons: Vec<LocalHotseatReadinessReason>,
    pub requirements: Vec<LocalHotseatRequirement>,
    pub fixed_groups: Vec<LocalHotseatFixedGroup>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fixed_units: Option<Vec<LocalHotseatFixedUnit>>,
    pub initial_units: Vec<LocalHotseatInitialUnit>,
    pub initial_supplies: Vec<LocalHotseatInitialSupply>,
    pub conditional_opening_reserve_candidates: Vec<LocalHotseatConditionalReserveCandidate>,
    pub first_line_truck_splits: Vec<LocalHotseatFirstLineTruckSplit>,
    pub player_supply_groups: Vec<LocalHotseatPlayerSupplyGroup>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opening_dummy_supply_groups: Option<Vec<LocalHotseatOpeningDummySupplyGroup>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opening_rail_terminal: Option<VerifiedOpeningRailTerminal>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opening_harbor: Option<VerifiedOpeningHarbor>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub axis_free_placements: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cw_free_placements: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub saharan_opening_placement: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cairo_opening_placements: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alexandria_opening_placements: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub supplemental_fixed_rosters: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opening_toe: Option<Vec<LocalHotseatOpeningToe>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opening_toe_refinements: Option<Vec<LocalHotseatOpeningToeRefinement>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opening_motorisation: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opening_motorisation_distributions: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remaining_motorisation_distributions: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unattached_motorisation_pools: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opening_completion: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opening_unit_registry: Option<OpeningUnitRegistrySummary>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opening_organisation: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opening_logistics: Option<OpeningLogisticsSummary>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opening_capabilities: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opening_fleet: Option<Value>,
    pub opening_headquarters: Vec<LocalHotseatOpeningHeadquarters>,
    pub scheduled_opening_arrivals: Vec<LocalHotseatScheduledOpeningArrival>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LocalHotseatOpeningToe {
    #[serde(flatten)]
    pub evidence: OpeningToeEvidence,
    pub recorded_location: Option<String>,
    pub confirmed_current_toe_points: Option<u64>,
}

/// The strength of a promoted counter is never silently inferred from its maximum.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "scope",
    content = "evidence",
    rename_all = "kebab-case",
    deny_unknown_fields
)]
pub enum PromotedOpeningStrength {
    Counter(OpeningToeEvidence),
    RefinedCounter(OpeningToeRefinement),
    HeadquartersOwnComponent(OpeningToeRefinement),
    HeadquartersOwnComponentNotApplicable(OpeningToeEvidence),
    ConditionalHeadquartersNormalOne(OpeningToeEvidence),
    ConditionalEngineerNormalOne(OpeningToeEvidence),
    Unknown(OpeningToeEvidence),
}

impl PromotedOpeningStrength {
    /// Only a verified whole-counter strength is usable by a strength-dependent action.
    /// In particular a headquarters' own component is not a formation's aggregate.
    pub fn counter_points(&self) -> Option<u64> {
        match self {
            Self::Counter(e) => e.current_toe_points,
            Self::RefinedCounter(e) => Some(e.current_toe_points),
            Self::HeadquartersOwnComponent(_)
            | Self::HeadquartersOwnComponentNotApplicable(_)
            | Self::ConditionalHeadquartersNormalOne(_)
            | Self::ConditionalEngineerNormalOne(_)
            | Self::Unknown(_) => None,
        }
    }
}

/// Durable identity/location and own source strength. This is not an
/// operational readiness, shell, morale, or formation-aggregate claim.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MaterializedOpeningUnit {
    pub state: UnitState,
    pub strength: PromotedOpeningStrength,
    pub requirement_id: String,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PromotedOpeningActiveParent {
    Explicit(ExplicitOpeningRelation),
    Unresolved,
}

/// Current paper assignment and physical attachment are distinct relations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpeningPaperAssignment {
    Independent,
    Assigned(UnitDefinitionId),
    Unresolved,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum OpeningPhysicalBasis {
    Explicit,
    AssignedSameHex,
    SourceDetached,
    AloneHq,
    SeparateLocation,
    AbsentParent,
    Independent,
    BoxUnresolved,
    PaperUnresolved,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CurrentOpeningOrganisation {
    pub assigned_to: OpeningPaperAssignment,
    pub attached_to: Option<RuntimeUnitId>,
    pub physical_basis: OpeningPhysicalBasis,
    pub formation_in_training: bool,
}
impl CurrentOpeningOrganisation {
    pub fn physical_attachment_resolved(&self) -> bool {
        !matches!(
            self.physical_basis,
            OpeningPhysicalBasis::BoxUnresolved | OpeningPhysicalBasis::PaperUnresolved
        )
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PromotedOpeningUnitMetadata {
    pub requirement_id: String,
    pub nominal_parent: Option<UnitDefinitionId>,
    pub active_parent: PromotedOpeningActiveParent,
    pub strength: PromotedOpeningStrength,
    pub organisation: Option<CurrentOpeningOrganisation>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OpeningUnitRegistry {
    units: UnitRegistry,
    metadata: BTreeMap<RuntimeUnitId, PromotedOpeningUnitMetadata>,
}

impl OpeningUnitRegistry {
    pub fn units(&self) -> &UnitRegistry {
        &self.units
    }
    pub fn get(&self, id: &RuntimeUnitId) -> Option<(&UnitState, &PromotedOpeningUnitMetadata)> {
        Some((self.units.get(id)?, self.metadata.get(id)?))
    }
    pub fn counter_strength_for_action(&self, id: &RuntimeUnitId) -> Option<u64> {
        self.get(id)?.1.strength.counter_points()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct OpeningUnitRegistrySummary {
    pub expected_units: usize,
    pub confirmed_units: usize,
    pub counter_strength: usize,
    pub headquarters_own_component: usize,
    pub unknown_strength: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub headquarters_own_component_not_applicable: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub headquarters_own_component_not_applicable_ids: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conditional_normal_one: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conditional_headquarters_ids: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conditional_engineer_ids: Option<Vec<String>>,
    pub explicit_active_relations: usize,
    pub unresolved_active_relations: usize,
    pub holding_box_units: usize,
    pub legacy_seed_overlap: usize,
}
/// Opening allowance, not a legality or readiness guarantee.  CP above the
/// allowance earn DP; they are not in themselves forbidden (§6.21).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpeningCapability {
    pub printed_cpa: Value,
    pub movement_cpa: Option<u64>,
    pub nonmovement_cpa: Option<u64>,
    pub formation_movement_cpa: Option<u64>,
    pub formation_nonmovement_cpa: Option<u64>,
    pub flags: u16,
}
impl OpeningCapability {
    pub const UNKNOWN_STRENGTH: u16 = 1;
    pub const ORGANISATION_UNRESOLVED: u16 = 2;
    pub const ATTACHED: u16 = 4;
    pub const HOLDING_BOX: u16 = 8;
    pub const TRAINING: u16 = 16;
    pub const CPA_UNRESOLVED: u16 = 32;
    pub const IMMOBILE: u16 = 64;
    pub const MOTORISED: u16 = 128;
    pub const FORMATION_UNRESOLVED: u16 = 256;
    pub fn readiness_flags(&self) -> u16 {
        self.flags
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpeningCapabilityPreview {
    pub allowance: u64,
    pub hypothetical_cp: u64,
    pub disorganisation_points: u64,
    /// Opening projection is never permission to execute an action.
    pub execution_permitted: bool,
    pub interrupts_training: bool,
}

/// Operational opening stock, not a claim that the scenario can Start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpeningAttachedMotorisation {
    pub source: String,
    pub unit: RuntimeUnitId,
    pub location: LocationNode,
    pub attached_points: u64,
    pub transport_points: u64,
    pub nontransport_points: u64,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpeningUnattachedMotorisation {
    pub source: String,
    pub location: LocationNode,
    pub points: u64,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpeningRegularSupply {
    pub inventory_id: String,
    pub location: LocationNode,
    pub fuel_points: u32,
    /// Unknown is not zero and must never authorize an ammunition expenditure.
    pub ammo_points: Option<u32>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpeningRepairKind {
    Major,
    Temporary,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpeningRepairFacility {
    pub location: LocationNode,
    pub kind: OpeningRepairKind,
}
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OpeningLogisticsLedger {
    pub attached: Vec<OpeningAttachedMotorisation>,
    pub unattached: Vec<OpeningUnattachedMotorisation>,
    pub regular_supplies: BTreeMap<String, OpeningRegularSupply>,
    pub dummy_supplies: BTreeMap<String, LocationNode>,
    pub repairs: Vec<OpeningRepairFacility>,
    pub no_extra_cargo_confirmed: bool,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OpeningLogisticsSummary {
    pub first_line_points: u64,
    pub transport_points: u64,
    pub nontransport_points: u64,
    pub unattached_points: u64,
    pub regular_supply_count: usize,
    pub known_fuel_points: u64,
    pub known_ammo_points: u64,
    pub unknown_ammo_supply_count: usize,
    pub dummy_supply_count: usize,
    pub repair_count: usize,
    pub no_extra_cargo_confirmed: bool,
}
impl OpeningLogisticsLedger {
    pub fn summary(&self) -> OpeningLogisticsSummary {
        OpeningLogisticsSummary {
            first_line_points: self.attached.iter().map(|r| r.attached_points).sum(),
            transport_points: self.attached.iter().map(|r| r.transport_points).sum(),
            nontransport_points: self.attached.iter().map(|r| r.nontransport_points).sum(),
            unattached_points: self.unattached.iter().map(|r| r.points).sum(),
            regular_supply_count: self.regular_supplies.len(),
            known_fuel_points: self
                .regular_supplies
                .values()
                .map(|r| u64::from(r.fuel_points))
                .sum(),
            known_ammo_points: self
                .regular_supplies
                .values()
                .filter_map(|r| r.ammo_points.map(u64::from))
                .sum(),
            unknown_ammo_supply_count: self
                .regular_supplies
                .values()
                .filter(|r| r.ammo_points.is_none())
                .count(),
            dummy_supply_count: self.dummy_supplies.len(),
            repair_count: self.repairs.len(),
            no_extra_cargo_confirmed: self.no_extra_cargo_confirmed,
        }
    }
}

/// Verified opening strength bound to a confirmed saved placement.
/// No active formation, weapon types for abstract N/U counts, or readiness
/// is implied. Unresolved and unconfirmed records are never returned.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfirmedOpeningToe {
    pub side: String,
    pub location_id: String,
    pub current_toe_points: u64,
    pub evidence: OpeningToeEvidence,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LocalHotseatOpeningToeRefinement {
    #[serde(flatten)]
    pub evidence: OpeningToeRefinement,
    pub recorded_location: Option<String>,
    pub confirmed_current_toe_points: Option<u64>,
}

/// A separate source refinement, never aggregate HQ formation strength.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfirmedOpeningToeRefinement {
    pub side: String,
    pub location_id: String,
    pub evidence: OpeningToeRefinement,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LocalHotseatScheduledOpeningArrival {
    pub event_id: String,
    pub unit_id: String,
    pub game_turn: u32,
    pub opstage: u8,
    pub opening_location: String,
    pub opening_status: &'static str,
    pub schedule_status: &'static str,
    pub ruling_reference: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LocalHotseatOpeningHeadquarters {
    pub unit_id: String,
    pub side: String,
    pub nation: String,
    pub location: String,
    pub source_pointer: String,
    pub scenario_scope: &'static str,
    pub characteristics: LocalHotseatOpeningHeadquartersCharacteristics,
    pub organization: LocalHotseatOpeningHeadquartersOrganization,
    pub strength: LocalHotseatOpeningHeadquartersStrength,
    pub source: LocalHotseatOpeningHeadquartersSource,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LocalHotseatOpeningHeadquartersCharacteristics {
    pub id_code: String,
    pub reference: String,
    pub unit_type: String,
    pub equivalent: String,
    pub echelon: String,
    pub cpa: PrintedCell,
    pub combat_ratings: BTreeMap<String, PrintedCell>,
    pub maximum_toe: PrintedCell,
    pub assignment_note: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LocalHotseatOpeningHeadquartersOrganization {
    pub assigned_parent: Option<String>,
    pub formation_id: String,
    pub included_unit_ids: Vec<String>,
    pub included_subordinate_unit_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LocalHotseatOpeningHeadquartersStrength {
    pub status: &'static str,
    pub basis: &'static str,
    pub current_toe_points: u32,
    pub weapon_system_points: Vec<LocalHotseatOpeningHeadquartersWeaponPoints>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LocalHotseatOpeningHeadquartersWeaponPoints {
    pub weapon_id: String,
    pub points: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LocalHotseatOpeningHeadquartersSource {
    pub scenario_path: String,
    pub scenario_sha256: String,
    pub oa_path: String,
    pub oa_sha256: String,
    pub characteristics_path: String,
    pub characteristics_sha256: String,
    pub map_path: String,
    pub map_sha256: String,
    pub places_path: String,
    pub places_sha256: String,
    pub rules: Vec<LocalHotseatOpeningHeadquartersRuleSource>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LocalHotseatOpeningHeadquartersRuleSource {
    pub reference: String,
    pub path: String,
    pub sha256: String,
}

/// Source-derived coverage for the selected side. The row counts describe the
/// limited single-unit selector; fixed groups are counted separately so that
/// unhandled rows are never represented as verified placements.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LocalHotseatSetupCoverage {
    pub single_unit_deployment_rows: usize,
    pub single_unit_supported_rows: usize,
    pub single_unit_uninterpreted_rows: usize,
    pub verified_fixed_groups: usize,
    pub complete: bool,
    pub start_eligible: bool,
}

/// A typed reason why the currently verified setup cannot be treated as ready.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LocalHotseatReadinessCode {
    ModeledOpeningChoicePending,
    KnownSourceChoiceUnresolved,
    SetupCoverageUnverified,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LocalHotseatReadinessReason {
    pub code: LocalHotseatReadinessCode,
    pub reference_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LocalHotseatFirstLineTruckSplit {
    pub requirement_id: String,
    pub group_id: String,
    pub location: String,
    pub truck_counts: BTreeMap<String, u32>,
    pub motorisation_points: u32,
    pub recipients: Vec<LocalHotseatFirstLineTruckRecipient>,
    pub choices: Vec<LocalHotseatFirstLineTruckChoice>,
    pub recorded_value: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LocalHotseatPlayerSupplyGroup {
    pub requirement_id: String,
    pub owner: String,
    pub count: u32,
    pub ammo_points: u32,
    pub fuel_points: u32,
    pub location_options: Vec<String>,
    pub distribution_options: Vec<String>,
    pub recorded_value: Option<String>,
}

/// A source-authored dummy marker choice. These markers are deliberately not
/// emitted as regular supply inventory and have no ammo/fuel fields.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LocalHotseatOpeningDummySupplyGroup {
    pub requirement_id: String,
    pub owner: String,
    pub count: u32,
    pub kind: String,
    pub non_spendable: bool,
    pub location_options: Vec<String>,
    pub recorded_value: Option<String>,
    pub marker_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LocalHotseatFirstLineTruckRecipient {
    pub unit_id: String,
    pub current_toe_points: u32,
    pub current_toe_basis: String,
    pub transport_basis: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LocalHotseatFirstLineTruckChoice {
    pub value: String,
    pub allocations: Vec<LocalHotseatFirstLineTruckChoiceEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LocalHotseatFirstLineTruckChoiceEntry {
    pub unit_id: String,
    pub motorisation_points: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LocalHotseatRequirement {
    pub id: String,
    pub allowed_values: Vec<String>,
    pub recorded_value: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LocalHotseatFixedGroup {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location_kind: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub oa_members: Option<serde_json::Value>,
    pub location: String,
    pub unit_ids: Vec<String>,
    pub attachments: Vec<LocalHotseatFixedGroupAttachment>,
    pub opening_relationships: Vec<LocalHotseatFixedGroupOpeningRelationship>,
    pub starting_attachment_rule: Option<LocalHotseatStartingAttachmentRule>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LocalHotseatFixedUnit {
    pub requirement_id: String,
    pub unit_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location_kind: Option<String>,
    pub location: String,
    pub source_pointer: String,
    pub recorded_value: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LocalHotseatFixedGroupAttachment {
    pub unit_id: String,
    pub attached_to: String,
    pub assigned_parent: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LocalHotseatFixedGroupOpeningRelationship {
    pub unit_id: String,
    pub active_parent: String,
    pub scenario_relation: String,
    pub scenario_source_pointer: String,
    pub oa_assigned_parent: Option<String>,
    pub oa_source: LocalHotseatFixedGroupSourcePointer,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LocalHotseatFixedGroupSourcePointer {
    pub path: String,
    pub sha256: String,
    pub pointer: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LocalHotseatStartingAttachmentRule {
    pub reference: String,
    pub path: String,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LocalHotseatInitialUnit {
    pub unit_id: String,
    pub side: String,
    pub nation: String,
    pub location: String,
    pub unit_type: String,
    pub current_toe_points: u32,
    pub maximum_toe_points: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LocalHotseatInitialSupply {
    pub inventory_id: String,
    pub kind: String,
    pub location: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location_kind: Option<String>,
    pub ammo_points: u32,
    pub fuel_points: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LocalHotseatConditionalReserveCandidate {
    pub candidate_id: String,
    pub owner: String,
    pub state: String,
    pub allocation_status: String,
    pub unresolved_reason: String,
    pub selected_alternative: Option<String>,
    pub rule_reference: String,
    pub source_pointer: String,
    pub replacement_class: String,
    pub equipment_model: String,
    pub equipment_id_code: String,
    pub points: u32,
    pub location: LocalHotseatReserveLocation,
    pub trained: bool,
    pub fuelled: bool,
    pub active: bool,
    pub alternatives: Vec<LocalHotseatReserveAlternative>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub recipient_identities: Vec<LocalHotseatReserveRecipientIdentity>,
    pub source: LocalHotseatReserveSource,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LocalHotseatReserveRecipientIdentity {
    pub unit_id: String,
    pub side: String,
    pub owner: String,
    pub id_code: String,
    pub identity_status: String,
    pub opening_status: String,
    pub assigned_parent: Option<String>,
    pub current_strength_status: String,
    pub location_id: String,
    pub source_pointer: String,
    pub oa_formation_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LocalHotseatReserveLocation {
    pub kind: String,
    pub place_id: String,
    pub hex_id: String,
    pub terrain: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LocalHotseatReserveAlternative {
    pub kind: String,
    pub points: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub points_per_recipient: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recipient_count: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub composition_limits_ignored: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub replacement_class: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trained: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fuelled: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LocalHotseatReserveSource {
    pub scenario_path: String,
    pub scenario_sha256: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rule_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rule_sha256: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub oa_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub oa_sha256: Option<String>,
    pub places_path: String,
    pub places_sha256: String,
    pub map_path: String,
    pub map_sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CoarseSetupReadiness {
    pub required: usize,
    pub recorded: usize,
    pub complete: bool,
}

fn source_opening_unit_entry(
    row: OpeningUnitRosterRow,
    record: &RecordedSetupChoice,
    side: &str,
    base: &BTreeMap<&str, &Value>,
    refined: &BTreeMap<&str, &Value>,
    contract: &Value,
) -> Result<(RuntimeUnitId, UnitState, PromotedOpeningUnitMetadata), String> {
    if record.actor.as_str() != side {
        return Err("opening registry record owner differs".to_owned());
    }
    let id = RuntimeUnitId::new(row.unit_id.clone()).map_err(|e| e.to_string())?;
    let definition = UnitDefinitionId::new(row.unit_id.clone()).map_err(|e| e.to_string())?;
    let nation = NationId::new(row.nation).map_err(|e| e.to_string())?;
    let node = match row.location_kind {
        OpeningRegistryLocationKind::Hex => {
            LocationNode::Hex(HexId::new(record.value.as_str()).map_err(|e| e.to_string())?)
        }
        OpeningRegistryLocationKind::HoldingBox => LocationNode::HoldingBox(
            LocationNodeId::new(record.value.as_str()).map_err(|e| e.to_string())?,
        ),
    };
    let unit = UnitState::new(
        id.clone(),
        definition,
        SideId::new(side).map_err(|e| e.to_string())?,
        nation,
        UnitLocation::at(node),
    );
    let prior: OpeningToeEvidence = serde_json::from_value(
        (*base
            .get(row.unit_id.as_str())
            .ok_or("missing opening TOE evidence")?)
        .clone(),
    )
    .map_err(|e| e.to_string())?;
    if prior.requirement_id != row.requirement_id {
        return Err("opening strength placement differs".to_owned());
    }
    let strength = if let Some(e) = refined.get(row.unit_id.as_str()) {
        let e: OpeningToeRefinement =
            serde_json::from_value((*e).clone()).map_err(|e| e.to_string())?;
        if e.requirement_id != row.requirement_id
            || row.headquarters != (e.scope == OpeningToeRefinementScope::HeadquartersOwnComponent)
        {
            return Err("opening refinement scope differs".to_owned());
        }
        if row.headquarters {
            PromotedOpeningStrength::HeadquartersOwnComponent(e)
        } else {
            PromotedOpeningStrength::RefinedCounter(e)
        }
    } else if prior.current_toe_points.is_some() {
        if row.headquarters {
            return Err("headquarters counter strength is not verified".to_owned());
        }
        PromotedOpeningStrength::Counter(prior)
    } else if contract["opening_unit_materialization"]["headquarters_own_component_not_applicable"]
        .as_array()
        .is_some_and(|ids| {
            ids.iter()
                .any(|id| id.as_str() == Some(row.unit_id.as_str()))
        })
    {
        if !row.headquarters || !prior.printed_maximum_toe.is_null() {
            return Err("opening HQ non-applicable strength differs".into());
        }
        PromotedOpeningStrength::HeadquartersOwnComponentNotApplicable(prior)
    } else if let Some(classes) =
        contract["opening_unit_materialization"].get("conditional_normal_one")
    {
        let listed = |class: &str| {
            classes[class].as_array().is_some_and(|ids| {
                ids.iter()
                    .any(|id| id.as_str() == Some(row.unit_id.as_str()))
            })
        };
        if listed("headquarters") || listed("engineers") {
            if prior.printed_maximum_toe != "(1)"
                || prior.printed_toe_mark.as_deref() != Some("N")
                || !prior.weapon_system_points.is_empty()
                || row.headquarters != listed("headquarters")
            {
                return Err("conditional normal-one source scope differs".into());
            }
            if row.headquarters {
                PromotedOpeningStrength::ConditionalHeadquartersNormalOne(prior)
            } else {
                PromotedOpeningStrength::ConditionalEngineerNormalOne(prior)
            }
        } else {
            PromotedOpeningStrength::Unknown(prior)
        }
    } else {
        PromotedOpeningStrength::Unknown(prior)
    };
    let metadata = PromotedOpeningUnitMetadata {
        requirement_id: row.requirement_id,
        nominal_parent: row
            .nominal_parent
            .map(UnitDefinitionId::new)
            .transpose()
            .map_err(|e| e.to_string())?,
        active_parent: row.explicit_active_relation.map_or(
            PromotedOpeningActiveParent::Unresolved,
            PromotedOpeningActiveParent::Explicit,
        ),
        strength,
        organisation: None,
    };
    Ok((id, unit, metadata))
}
impl SessionState {
    pub fn new(policy: SessionPolicy) -> Result<Self, EventLogError> {
        let machine = SessionMachine::new(&policy)?;
        let state = Self {
            policy,
            phase: PhaseState::new(&machine, phase_id(SETUP_PHASE)?)?,
            records: BTreeMap::new(),
            promoted_player_supply_groups: BTreeMap::new(),
            materialized_opening_units: BTreeMap::new(),
            started: false,
            first_order: None,
        };
        validate_session_state(&state, &state.policy, &machine)
            .map_err(EventLogError::InvariantRejected)?;
        Ok(state)
    }

    pub fn policy(&self) -> &SessionPolicy {
        &self.policy
    }

    pub fn phase(&self) -> &OpaquePhaseId {
        self.phase.current()
    }

    pub fn is_started(&self) -> bool {
        self.started
    }

    pub fn missing_requirements(&self) -> Vec<SessionToken> {
        missing_requirements(self, &self.policy)
    }

    pub fn recorded_value(&self, requirement: &SessionToken) -> Option<&SessionToken> {
        self.records.get(requirement).map(|record| &record.value)
    }

    /// Durable host state, available only for the new source-bound contract.
    /// Caller must perform existing side and phase checks before any action.
    pub fn materialized_opening_unit(
        &self,
        id: &RuntimeUnitId,
    ) -> Option<&MaterializedOpeningUnit> {
        self.materialized_opening_units.get(id)
    }
    pub fn materialized_opening_unit_count(&self) -> usize {
        self.materialized_opening_units.len()
    }
    fn materialize_opening_record(&mut self, requirement: &SessionToken) -> Result<(), String> {
        let Some(contract) = self.policy.setup_contract.as_ref() else {
            return Ok(());
        };
        if contract.get("opening_unit_materialization").is_none() {
            return Ok(());
        }
        let record = self
            .records
            .get(requirement)
            .ok_or("missing placement record")?;
        let side = record.actor.as_str();
        let rows = contract["opening_unit_registry"]["by_side"][side]
            .as_array()
            .ok_or("missing source roster")?;
        let selected = rows
            .iter()
            .filter(|row| row["requirement_id"] == requirement.as_str())
            .collect::<Vec<_>>();
        if selected.is_empty() {
            return Ok(());
        }
        let base = contract["opening_toe"]["by_side"][side]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| (r["unit_id"].as_str().unwrap(), r))
            .collect::<BTreeMap<_, _>>();
        let refined = contract["opening_toe_refinements"]["by_side"][side]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| (r["unit_id"].as_str().unwrap(), r))
            .collect::<BTreeMap<_, _>>();
        for raw in selected {
            let row: OpeningUnitRosterRow =
                serde_json::from_value(raw.clone()).map_err(|e| e.to_string())?;
            let (id, state, metadata) =
                source_opening_unit_entry(row, record, side, &base, &refined, contract)?;
            let unit = MaterializedOpeningUnit {
                state,
                strength: metadata.strength,
                requirement_id: metadata.requirement_id,
            };
            if self.materialized_opening_units.insert(id, unit).is_some() {
                return Err("duplicate durable opening unit".into());
            }
        }
        Ok(())
    }
    /// Authoritative identity/location registry of confirmed source placements.
    /// Derived from the durable records on every replay; historical policies
    /// without the additive registry extension retain their original state.
    pub fn opening_unit_registry(&self) -> Result<Option<OpeningUnitRegistry>, String> {
        let Some(contract) = self.policy.setup_contract.as_ref() else {
            return Ok(None);
        };
        let Some(pool) = contract.get("opening_unit_registry") else {
            return Ok(None);
        };
        let mut registry = OpeningUnitRegistry::default();
        for side in ["axis", "cw"] {
            let rows: Vec<OpeningUnitRosterRow> =
                serde_json::from_value(pool["by_side"][side].clone()).map_err(|e| e.to_string())?;
            let base = contract["opening_toe"]["by_side"][side]
                .as_array()
                .unwrap()
                .iter()
                .map(|r| (r["unit_id"].as_str().unwrap(), r))
                .collect::<BTreeMap<_, _>>();
            let refined = contract["opening_toe_refinements"]["by_side"][side]
                .as_array()
                .unwrap()
                .iter()
                .map(|r| (r["unit_id"].as_str().unwrap(), r))
                .collect::<BTreeMap<_, _>>();
            for row in rows {
                let requirement =
                    SessionToken::new(row.requirement_id.clone()).map_err(|e| e.to_string())?;
                let Some(record) = self.records.get(&requirement) else {
                    continue;
                };
                let (id, mut unit, mut metadata) =
                    source_opening_unit_entry(row, record, side, &base, &refined, contract)?;
                if contract.get("opening_unit_materialization").is_some() {
                    let saved = self
                        .materialized_opening_units
                        .get(&id)
                        .ok_or("confirmed opening unit absent from durable roster")?;
                    if saved.state != unit
                        || saved.strength != metadata.strength
                        || saved.requirement_id != metadata.requirement_id
                    {
                        return Err("durable opening unit differs from source placement".into());
                    }
                    unit = saved.state.clone();
                    metadata.strength = saved.strength.clone();
                }
                registry.units.insert(unit).map_err(|e| e.to_string())?;
                if registry.metadata.insert(id, metadata).is_some() {
                    return Err("duplicate promoted opening identity".to_owned());
                }
            }
        }
        if contract.get("opening_unit_materialization").is_some() {
            if self.materialized_opening_units.len() != registry.metadata.len() {
                return Err("unexpected durable opening unit census".into());
            }
        } else if !self.materialized_opening_units.is_empty() {
            return Err("legacy contract cannot materialize opening units".into());
        }
        for (id, m) in &registry.metadata {
            if let PromotedOpeningActiveParent::Explicit(a) = &m.active_parent {
                let (child, _) = registry.get(id).ok_or("opening registry child absent")?;
                let parent_id = RuntimeUnitId::new(a.parent.clone()).map_err(|e| e.to_string())?;
                let (parent, _) = registry
                    .get(&parent_id)
                    .ok_or("source explicit active parent not registered")?;
                if child.side() != parent.side() || child.location() != parent.location() {
                    return Err("source explicit active relation not co-located".to_owned());
                }
            }
        }
        for seed in &self.policy.initial_units {
            if let Some((unit, m)) = registry.get(seed.state().runtime_id())
                && (unit != seed.state()
                    || m.strength.counter_points() != Some(u64::from(seed.current_toe_points())))
            {
                return Err("promoted unit differs from historical initial seed".to_owned());
            }
        }
        if let Some(pool) = contract.get("opening_organisation") {
            for side in ["axis", "cw"] {
                let choice = &pool["by_side"][side];
                let requirement =
                    SessionToken::new(choice["id"].as_str().unwrap()).map_err(|e| e.to_string())?;
                if !self.records.contains_key(&requirement) {
                    continue;
                }
                let rows: Vec<OpeningOrganisationRow> =
                    serde_json::from_value(choice["rows"].clone()).map_err(|e| e.to_string())?;
                for row in rows {
                    let id = RuntimeUnitId::new(row.unit_id).map_err(|e| e.to_string())?;
                    let unit = registry
                        .units
                        .get(&id)
                        .ok_or("organisation counter not registered")?;
                    let assigned_to = if row.paper_unresolved {
                        OpeningPaperAssignment::Unresolved
                    } else if let Some(parent) = &row.assigned_to {
                        OpeningPaperAssignment::Assigned(
                            UnitDefinitionId::new(parent.clone()).map_err(|e| e.to_string())?,
                        )
                    } else {
                        OpeningPaperAssignment::Independent
                    };
                    let (attached_to, physical_basis) = if let Some(parent) =
                        row.explicit_attachment
                    {
                        let active = RuntimeUnitId::new(parent).map_err(|e| e.to_string())?;
                        let parent = registry
                            .units
                            .get(&active)
                            .ok_or("explicit attachment parent absent")?;
                        if unit.side() != parent.side() || unit.location() != parent.location() {
                            return Err("explicit attachment not co-located".to_owned());
                        }
                        (Some(active), OpeningPhysicalBasis::Explicit)
                    } else if row.source_detached {
                        (None, OpeningPhysicalBasis::SourceDetached)
                    } else if row.alone_parent {
                        (None, OpeningPhysicalBasis::AloneHq)
                    } else if row.paper_unresolved {
                        (None, OpeningPhysicalBasis::PaperUnresolved)
                    } else if let Some(parent) = row.assigned_to {
                        let parent_id = RuntimeUnitId::new(parent).map_err(|e| e.to_string())?;
                        if let Some(parent) = registry.units.get(&parent_id) {
                            if unit.side() != parent.side() {
                                return Err("paper assignment crosses sides".to_owned());
                            }
                            if unit.location() != parent.location() {
                                (None, OpeningPhysicalBasis::SeparateLocation)
                            } else if matches!(
                                unit.location(),
                                UnitLocation::At(LocationNode::Hex(_))
                            ) {
                                (Some(parent_id), OpeningPhysicalBasis::AssignedSameHex)
                            } else {
                                (None, OpeningPhysicalBasis::BoxUnresolved)
                            }
                        } else {
                            (None, OpeningPhysicalBasis::AbsentParent)
                        }
                    } else {
                        (None, OpeningPhysicalBasis::Independent)
                    };
                    let metadata = registry
                        .metadata
                        .get_mut(&id)
                        .ok_or("organisation metadata absent")?;
                    metadata.organisation = Some(CurrentOpeningOrganisation {
                        assigned_to,
                        attached_to,
                        physical_basis,
                        formation_in_training: row.formation_in_training,
                    });
                }
            }
        }
        Ok(Some(registry))
    }

    pub fn opening_organisation_view(&self, side: &str) -> Result<Option<Value>, String> {
        let Some(contract) = self.policy.setup_contract.as_ref() else {
            return Ok(None);
        };
        let Some(pool) = contract.get("opening_organisation") else {
            return Ok(None);
        };
        let row = &pool["by_side"][side];
        let registry = self
            .opening_unit_registry()?
            .ok_or("opening registry absent")?;
        let source_rows = row["rows"]
            .as_array()
            .ok_or("opening organisation row absent")?;
        let indices = source_rows
            .iter()
            .enumerate()
            .map(|(i, r)| (r["unit_id"].as_str().unwrap(), i))
            .collect::<BTreeMap<_, _>>();
        let confirmed = self.records.contains_key(
            &SessionToken::new(row["id"].as_str().unwrap()).map_err(|e| e.to_string())?,
        );
        let dispositions = if confirmed {
            let mut out = Vec::new();
            for source in source_rows {
                let id = RuntimeUnitId::new(source["unit_id"].as_str().unwrap())
                    .map_err(|e| e.to_string())?;
                let meta = registry
                    .get(&id)
                    .ok_or("organisation unit not confirmed")?
                    .1;
                let current = meta
                    .organisation
                    .as_ref()
                    .ok_or("organisation not confirmed")?;
                let paper = match &current.assigned_to {
                    OpeningPaperAssignment::Independent => Value::Null,
                    OpeningPaperAssignment::Unresolved => serde_json::json!("unknown"),
                    OpeningPaperAssignment::Assigned(parent) => {
                        indices.get(parent.as_str()).map_or_else(
                            || serde_json::json!(parent.as_str()),
                            |i| serde_json::json!(i),
                        )
                    }
                };
                let physical = current.attached_to.as_ref().map(|id| indices[id.as_str()]);
                out.push(serde_json::json!([
                    paper,
                    physical,
                    current.physical_basis,
                    current.formation_in_training
                ]));
            }
            Some(out)
        } else {
            None
        };
        Ok(Some(
            serde_json::json!({"id":row["id"],"value":row["value"],"prerequisites":row["prerequisites"],"confirmed":confirmed,"dispositions":dispositions}),
        ))
    }

    /// Source classification is not an authenticated attack. No setup
    /// caller can request or activate the conditional defensive fallback.
    pub fn opening_conditional_defense_status(
        &self,
        side: &str,
        id: &RuntimeUnitId,
    ) -> Result<Option<ConditionalDefenseStatus>, String> {
        use crate::opening_conditional_defense::{
            self, AttackContext, ConditionalContext, ConditionalSubject, FriendlyPresence,
        };
        let Some(registry) = self.opening_unit_registry()? else {
            return Ok(None);
        };
        let Some((unit, metadata)) = registry.get(id) else {
            return Ok(None);
        };
        if unit.side().as_str() != side {
            return Err("conditional opening defense owner differs".into());
        }
        let subject = match &metadata.strength {
            PromotedOpeningStrength::ConditionalHeadquartersNormalOne(_) => {
                ConditionalSubject::Headquarters
            }
            PromotedOpeningStrength::ConditionalEngineerNormalOne(_) => {
                ConditionalSubject::Engineer
            }
            _ => return Ok(None),
        };
        let resolved = matches!(unit.location(), UnitLocation::At(LocationNode::Hex(_)))
            && metadata
                .organisation
                .as_ref()
                .is_some_and(|o| o.physical_attachment_resolved());
        let bare = resolved
            && !registry.metadata.values().any(|m| {
                m.organisation
                    .as_ref()
                    .is_some_and(|o| o.attached_to.as_ref() == Some(id))
            });
        Ok(Some(opening_conditional_defense::evaluate(
            subject,
            ConditionalContext {
                attack: AttackContext::NoAuthenticatedAttack,
                resolved_on_map: resolved,
                bare_hq: bare,
                friendly: FriendlyPresence::Unresolved,
            },
        )))
    }

    pub fn opening_unit_registry_summary(
        &self,
        side: &str,
    ) -> Result<Option<OpeningUnitRegistrySummary>, String> {
        let Some(registry) = self.opening_unit_registry()? else {
            return Ok(None);
        };
        let pool =
            &self.policy.setup_contract.as_ref().unwrap()["opening_unit_registry"]["by_side"][side];
        let classes = self.policy.setup_contract.as_ref().unwrap()["opening_unit_materialization"]
            .get("conditional_normal_one");
        let conditional_ids = |class: &str| {
            classes.map(|c| {
                if side == "axis" {
                    c[class]
                        .as_array()
                        .expect("verified conditional roster")
                        .iter()
                        .map(|id| id.as_str().expect("verified conditional ID").to_owned())
                        .collect()
                } else {
                    Vec::new()
                }
            })
        };
        let mut summary = OpeningUnitRegistrySummary {
            conditional_normal_one:classes.map(|_|0),
            conditional_headquarters_ids:conditional_ids("headquarters"),
            conditional_engineer_ids:conditional_ids("engineers"),
            expected_units: pool.as_array().ok_or("unknown side")?.len(),
            headquarters_own_component_not_applicable: (self
                .policy
                .setup_contract
                .as_ref()
                .unwrap()["opening_unit_materialization"]["schema_version"]
                .as_u64().is_some_and(|v| v >= 2))
                .then_some(0),
            headquarters_own_component_not_applicable_ids: self.policy.setup_contract.as_ref().unwrap()["opening_unit_materialization"]["headquarters_own_component_not_applicable"].as_array().map(|ids| if side=="cw" { ids.iter().map(|id| id.as_str().expect("verified N/A ID").to_owned()).collect() } else { Vec::new() }),
            ..Default::default()
        };
        for (id, m) in &registry.metadata {
            let unit = registry.units.get(id).expect("validated registry");
            if unit.side().as_str() != side {
                continue;
            }
            summary.confirmed_units += 1;
            match &m.strength {
                PromotedOpeningStrength::Counter(_)
                | PromotedOpeningStrength::RefinedCounter(_) => summary.counter_strength += 1,
                PromotedOpeningStrength::HeadquartersOwnComponent(_) => {
                    summary.headquarters_own_component += 1
                }
                PromotedOpeningStrength::HeadquartersOwnComponentNotApplicable(_) => {
                    *summary
                        .headquarters_own_component_not_applicable
                        .as_mut()
                        .expect("versioned N/A count") += 1
                }
                PromotedOpeningStrength::ConditionalHeadquartersNormalOne(_)
                | PromotedOpeningStrength::ConditionalEngineerNormalOne(_) => {
                    *summary
                        .conditional_normal_one
                        .as_mut()
                        .expect("versioned conditional count") += 1
                }
                PromotedOpeningStrength::Unknown(_) => summary.unknown_strength += 1,
            }
            match &m.active_parent {
                PromotedOpeningActiveParent::Explicit(_) => summary.explicit_active_relations += 1,
                PromotedOpeningActiveParent::Unresolved => summary.unresolved_active_relations += 1,
            }
            if matches!(
                unit.location(),
                UnitLocation::At(LocationNode::HoldingBox(_))
            ) {
                summary.holding_box_units += 1;
            }
        }
        summary.legacy_seed_overlap = self
            .policy
            .initial_units
            .iter()
            .filter(|u| {
                u.state().side().as_str() == side
                    && registry.units.get(u.state().runtime_id()).is_some()
            })
            .count();
        Ok(Some(summary))
    }

    /// Actual allowance for each confirmed counter.  Own and collective
    /// allowances are distinct; the latter follows the physical attachment
    /// tree, never the OA paper hierarchy.
    pub fn opening_capabilities(
        &self,
        side: &str,
    ) -> Result<Option<BTreeMap<RuntimeUnitId, OpeningCapability>>, String> {
        let Some(contract) = self.policy.setup_contract.as_ref() else {
            return Ok(None);
        };
        let Some(pool) = contract.get("opening_capabilities") else {
            return Ok(None);
        };
        if !matches!(side, "axis" | "cw") {
            return Err("invalid capability owner".to_owned());
        }
        let reg = self
            .opening_unit_registry()?
            .ok_or("opening capabilities require confirmed units")?;
        let ledger = self
            .opening_logistics_with_registry(side, &reg)?
            .ok_or("opening capabilities require typed logistics")?;
        let mut transport = BTreeMap::<RuntimeUnitId, u64>::new();
        for a in &ledger.attached {
            *transport.entry(a.unit.clone()).or_default() += a.transport_points;
        }
        let mut result = BTreeMap::new();
        let mut children = BTreeMap::<RuntimeUnitId, Vec<RuntimeUnitId>>::new();
        let mut uncertain_parents = BTreeSet::new();
        for row in pool["by_side"][side].as_array().unwrap() {
            let id =
                RuntimeUnitId::new(row["unit_id"].as_str().unwrap()).map_err(|e| e.to_string())?;
            let Some((unit, m)) = reg.get(&id) else {
                continue;
            };
            let mut flags = 0;
            if matches!(
                m.strength,
                PromotedOpeningStrength::Unknown(_)
                    | PromotedOpeningStrength::HeadquartersOwnComponentNotApplicable(_)
                    | PromotedOpeningStrength::ConditionalHeadquartersNormalOne(_)
                    | PromotedOpeningStrength::ConditionalEngineerNormalOne(_)
            ) {
                flags |= OpeningCapability::UNKNOWN_STRENGTH;
            }
            if !matches!(unit.location(), UnitLocation::At(LocationNode::Hex(_))) {
                flags |= OpeningCapability::HOLDING_BOX;
            }
            if let Some(o) = &m.organisation {
                if o.formation_in_training {
                    flags |= OpeningCapability::TRAINING;
                }
                if let Some(parent) = &o.attached_to {
                    children.entry(parent.clone()).or_default().push(id.clone());
                    flags |= OpeningCapability::ATTACHED;
                }
                if !o.physical_attachment_resolved() {
                    flags |= OpeningCapability::ORGANISATION_UNRESOLVED;
                    if let OpeningPaperAssignment::Assigned(parent) = &o.assigned_to {
                        uncertain_parents.insert(
                            RuntimeUnitId::new(parent.as_str()).map_err(|e| e.to_string())?,
                        );
                    }
                }
            } else {
                flags |= OpeningCapability::ORGANISATION_UNRESOLVED;
            }
            let base = row["base_cpa"].as_u64();
            let (movement, nonmovement) = if base == Some(0) {
                flags |= OpeningCapability::IMMOBILE;
                (None, Some(10))
            } else if let Some(base) = base {
                let points = transport.get(&id).copied().unwrap_or(0);
                let is_motorised = row["transport_kind"] == 1
                    && points > 0
                    && m.strength.counter_points() == Some(points);
                if is_motorised {
                    flags |= OpeningCapability::MOTORISED;
                    (Some(20), Some(20))
                } else {
                    (Some(base), Some(base))
                }
            } else {
                flags |= OpeningCapability::CPA_UNRESOLVED;
                (None, None)
            };
            result.insert(
                id,
                OpeningCapability {
                    printed_cpa: row["printed_cpa"].clone(),
                    movement_cpa: movement,
                    nonmovement_cpa: nonmovement,
                    formation_movement_cpa: None,
                    formation_nonmovement_cpa: None,
                    flags,
                },
            );
        }
        fn solve(
            id: &RuntimeUnitId,
            rows: &mut BTreeMap<RuntimeUnitId, OpeningCapability>,
            children: &BTreeMap<RuntimeUnitId, Vec<RuntimeUnitId>>,
            uncertain: &BTreeSet<RuntimeUnitId>,
            visiting: &mut BTreeSet<RuntimeUnitId>,
            done: &mut BTreeSet<RuntimeUnitId>,
        ) -> Result<(), String> {
            if done.contains(id) {
                return Ok(());
            }
            if !visiting.insert(id.clone()) {
                return Err("physical attachment cycle".to_owned());
            }
            let row = rows
                .get(id)
                .ok_or("physical attachment outside owner registry")?;
            let mut movement = row.movement_cpa;
            let mut nonmovement = row.nonmovement_cpa;
            let mut blocked = row.flags
                & (OpeningCapability::ORGANISATION_UNRESOLVED
                    | OpeningCapability::UNKNOWN_STRENGTH
                    | OpeningCapability::HOLDING_BOX
                    | OpeningCapability::CPA_UNRESOLVED)
                != 0
                || uncertain.contains(id);
            let mut training = row.flags & OpeningCapability::TRAINING != 0;
            if let Some(kids) = children.get(id) {
                for child in kids {
                    solve(child, rows, children, uncertain, visiting, done)?;
                    let c = &rows[child];
                    blocked |= c.flags & OpeningCapability::FORMATION_UNRESOLVED != 0;
                    training |= c.flags & OpeningCapability::TRAINING != 0;
                    movement = movement
                        .zip(c.formation_movement_cpa)
                        .map(|(a, b)| a.min(b));
                    nonmovement = nonmovement
                        .zip(c.formation_nonmovement_cpa)
                        .map(|(a, b)| a.min(b));
                }
            }
            let row = rows.get_mut(id).unwrap();
            if blocked {
                row.flags |= OpeningCapability::FORMATION_UNRESOLVED;
            } else {
                row.formation_movement_cpa = movement;
                row.formation_nonmovement_cpa = nonmovement;
            }
            if training {
                row.flags |= OpeningCapability::TRAINING;
            }
            visiting.remove(id);
            done.insert(id.clone());
            Ok(())
        }
        let mut visiting = BTreeSet::new();
        let mut done = BTreeSet::new();
        let ids = result.keys().cloned().collect::<Vec<_>>();
        for id in ids {
            solve(
                &id,
                &mut result,
                &children,
                &uncertain_parents,
                &mut visiting,
                &mut done,
            )?;
        }
        Ok(Some(result))
    }

    /// A conservative arithmetic preview of a caller-supplied CP expenditure.
    /// No action cost or legal target is invented. The opening phase has
    /// spent no CP and cannot execute this preview.
    /// Read-only source geography from one confirmed, physically independent
    /// on-map counter. No opponent state, total crossing cost or move authority.
    pub fn opening_stack_snapshot(
        &self,
        side: &str,
    ) -> Result<crate::opening_stacking::OpeningStackSnapshot, String> {
        if self.started || !matches!(side, "axis" | "cw") {
            return Err("opening owner required".to_owned());
        }
        let identity = self.policy.bundle_identity().map_err(|e| e.to_string())?;
        if identity.source_commit() != "c8769224721feb252cef530a2099cb44efbd6f28"
            || identity.source_tree() != "56bfb4f6a5a89e1452e89a640347029765749c4a"
        {
            return Err("unverified stacking source bundle".to_owned());
        }
        let reg = self
            .opening_unit_registry()?
            .ok_or("source registry absent")?;
        let ledger = self
            .opening_logistics_with_registry(side, &reg)?
            .ok_or("source ledger absent")?;
        let graph = crate::map_geometry::MapGraph::load_checkout()?;
        crate::opening_stacking::derive_opening_stacks(
            side,
            self.policy
                .setup_contract
                .as_ref()
                .ok_or("source setup absent")?,
            &reg,
            &ledger,
            &graph,
        )
    }

    pub fn opening_map_preview(
        &self,
        side: &str,
        id: &RuntimeUnitId,
        target: Option<&HexId>,
    ) -> Result<crate::map_geometry::OpeningMapPreview, String> {
        use crate::map_geometry::{MapGraph, OpeningMapPreview, PreviewMode};
        if self.started || !matches!(side, "axis" | "cw") {
            return Err("preview requires an opening owner".to_owned());
        }
        let identity = self.policy.bundle_identity().map_err(|e| e.to_string())?;
        if identity.source_commit() != "c8769224721feb252cef530a2099cb44efbd6f28"
            || identity.source_tree() != "56bfb4f6a5a89e1452e89a640347029765749c4a"
        {
            return Err("unverified map source bundle".to_owned());
        }
        let caps = self
            .opening_capabilities(side)?
            .ok_or("source capability registry unavailable")?;
        let cap = caps.get(id).ok_or("counter not confirmed by owner")?;
        let reg = self
            .opening_unit_registry()?
            .ok_or("source registry unavailable")?;
        let (unit, meta) = reg.get(id).ok_or("counter not confirmed by owner")?;
        if unit.side().as_str() != side
            || !meta
                .organisation
                .as_ref()
                .is_some_and(|o| o.physical_attachment_resolved() && o.attached_to.is_none())
        {
            return Err("counter not independently confirmed".to_owned());
        }
        let UnitLocation::At(LocationNode::Hex(origin)) = unit.location() else {
            return Err("counter is not on a source map hex".to_owned());
        };
        let has_children = caps.keys().any(|child| {
            reg.get(child)
                .and_then(|(_, m)| m.organisation.as_ref())
                .is_some_and(|o| o.attached_to.as_ref() == Some(id))
        });
        let source =
            self.policy.setup_contract.as_ref().unwrap()["opening_capabilities"]["by_side"][side]
                .as_array()
                .unwrap()
                .iter()
                .find(|r| r["unit_id"] == id.as_str())
                .ok_or("source capability metadata absent")?;
        let mode = if has_children
            || cap.flags
                & (OpeningCapability::FORMATION_UNRESOLVED
                    | OpeningCapability::UNKNOWN_STRENGTH
                    | OpeningCapability::IMMOBILE
                    | OpeningCapability::CPA_UNRESOLVED)
                != 0
        {
            PreviewMode::Unresolved
        } else if cap.flags & OpeningCapability::MOTORISED != 0 {
            PreviewMode::Motorised
        } else if source["transport_kind"] == 1 {
            PreviewMode::Foot
        } else {
            PreviewMode::Unresolved
        };
        let graph = MapGraph::load_checkout()?;
        let ledger = self
            .opening_logistics_ledger(side)?
            .ok_or("opening transport ledger unavailable")?;
        let partial = mode == PreviewMode::Foot
            && ledger
                .attached
                .iter()
                .any(|a| &a.unit == id && a.attached_points > 0);
        let immobile = cap.flags & OpeningCapability::IMMOBILE != 0;
        // §32.51: actual abstract motorisation points are medium trucks.
        // Reconfirm full source TOE transport independently of the flag.
        let verified_medium = mode == PreviewMode::Motorised
            && meta.strength.counter_points().is_some_and(|n| {
                n > 0
                    && ledger
                        .attached
                        .iter()
                        .filter(|a| &a.unit == id)
                        .map(|a| a.transport_points)
                        .sum::<u64>()
                        == n
            });
        let mut neighbors =
            graph.nearby_with_context(origin, target, mode, partial, immobile, verified_medium)?;
        let stacks = crate::opening_stacking::derive_opening_stacks(
            side,
            self.policy.setup_contract.as_ref().unwrap(),
            &reg,
            &ledger,
            &graph,
        )?;
        for n in &mut neighbors {
            n.own_stack = Some(stacks.report(&graph, &n.destination.id)?);
            n.own_supply = Some(crate::opening_supply::DirectOpeningSupply::at(
                &ledger,
                &n.destination.id,
            ));
        }
        let origin_stack = stacks.report(&graph, origin)?;
        let source_row = self.policy.setup_contract.as_ref().unwrap()["opening_toe"]["by_side"]
            [side]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["unit_id"] == id.as_str())
            .ok_or("source tariff row absent")?;
        let tariff = crate::opening_supply::derive_tariff(crate::opening_supply::TariffContext {
            registry: &reg,
            ledger: &ledger,
            id,
            side,
            id_code: source_row["id_code"]
                .as_str()
                .ok_or("tariff id code absent")?,
            shell: origin_stack
                .roots
                .iter()
                .find(|r| r.unit_id == id.as_str())
                .and_then(|r| r.shell),
            has_children,
            mode,
            immobile,
        })?;

        let route_mode = if immobile {
            "immobile"
        } else if partial {
            "unresolved-partial-attachment"
        } else {
            match mode {
                PreviewMode::Foot => "foot",
                PreviewMode::Motorised => "motorised",
                PreviewMode::Unresolved => "unresolved",
            }
        };
        let origin_supply = crate::opening_supply::DirectOpeningSupply::at(&ledger, origin);
        let origin_affordability =
            crate::opening_supply::DirectOpeningAffordability::inspect(&origin_supply, &tariff);
        let supply_trace = crate::opening_supply_trace::derive_supply_trace(
            crate::opening_supply_trace::SupplyTraceContext {
                graph: &graph,
                ledger: &ledger,
                origin,
                allowance: cap.formation_movement_cpa,
                tariff: &tariff,
                has_children,
                immobile,
                unknown_strength: cap.flags & OpeningCapability::UNKNOWN_STRENGTH != 0,
                foot_infantry_type: source["transport_kind"] == 1,
                current_points: meta.strength.counter_points(),
                actual_transport: ledger
                    .attached
                    .iter()
                    .filter(|a| &a.unit == id)
                    .map(|a| a.transport_points)
                    .sum(),
            },
        );
        Ok(OpeningMapPreview {
            schema: "cna-opening-map-preview/v6",
            viewer_side: side.to_owned(),
            unit_id: id.as_str().to_owned(),
            origin: graph.hex(origin).ok_or("source origin absent")?.clone(),
            mode,
            movement_allowance: cap.formation_movement_cpa,
            route_mode,
            origin_stack,
            origin_supply,
            origin_affordability,
            supply_trace,
            supply_tariff: tariff,
            holding_box_counters: stacks.holding_box_counters,
            capability_flags: cap.flags,
            neighbors,
            execution_permitted: false,
        })
    }

    pub fn preview_opening_capability(
        &self,
        side: &str,
        id: &RuntimeUnitId,
        movement: bool,
        hypothetical_cp: u64,
    ) -> Result<OpeningCapabilityPreview, String> {
        if self.started {
            return Err("opening preview is not an active stage budget".to_owned());
        }
        let rows = self
            .opening_capabilities(side)?
            .ok_or("opening capabilities not enabled")?;
        let c = rows.get(id).ok_or("counter not confirmed by owner")?;
        if c.flags & (OpeningCapability::ATTACHED | OpeningCapability::FORMATION_UNRESOLVED) != 0 {
            return Err("counter/formation capability not independently resolved".to_owned());
        }
        let allowance = if movement {
            c.formation_movement_cpa
        } else {
            c.formation_nonmovement_cpa
        }
        .ok_or("requested allowance unavailable")?;
        Ok(OpeningCapabilityPreview {
            allowance,
            hypothetical_cp,
            disorganisation_points: hypothetical_cp.saturating_sub(allowance),
            execution_permitted: false,
            interrupts_training: hypothetical_cp > 0 && c.flags & OpeningCapability::TRAINING != 0,
        })
    }

    fn opening_capability_view(&self, side: &str) -> Result<Option<Value>, String> {
        let Some(rows) = self.opening_capabilities(side)? else {
            return Ok(None);
        };
        let contract = self.policy.setup_contract.as_ref().unwrap();
        Ok(Some(Value::Array(
            contract["opening_capabilities"]["by_side"][side]
                .as_array()
                .unwrap()
                .iter()
                .map(|r| {
                    let id = RuntimeUnitId::new(r["unit_id"].as_str().unwrap()).unwrap();
                    rows.get(&id).map_or(Value::Null, |c| {
                        serde_json::json!([
                            c.printed_cpa,
                            c.movement_cpa,
                            c.nonmovement_cpa,
                            c.formation_movement_cpa,
                            c.formation_nonmovement_cpa,
                            c.flags
                        ])
                    })
                })
                .collect(),
        )))
    }

    /// Reconstruct the typed ledger from durable placement/allocation records.
    /// The historical setup state remains immutable, and no stock is duplicated.
    pub fn opening_logistics_ledger(
        &self,
        side: &str,
    ) -> Result<Option<OpeningLogisticsLedger>, String> {
        let Some(registry) = self.opening_unit_registry()? else {
            return Ok(None);
        };
        self.opening_logistics_with_registry(side, &registry)
    }

    fn opening_logistics_with_registry(
        &self,
        side: &str,
        registry: &OpeningUnitRegistry,
    ) -> Result<Option<OpeningLogisticsLedger>, String> {
        let Some(contract) = self.policy.setup_contract.as_ref() else {
            return Ok(None);
        };
        let Some(pool) = contract.get("opening_logistics") else {
            return Ok(None);
        };
        if !matches!(side, "axis" | "cw") {
            return Err("invalid opening logistics owner".to_owned());
        }
        let mut ledger = OpeningLogisticsLedger::default();
        let location = |id: &str| -> Result<LocationNode, String> {
            if matches!(id, "tripoli" | "tripolitania") {
                Ok(LocationNode::HoldingBox(
                    LocationNodeId::new(id).map_err(|e| e.to_string())?,
                ))
            } else {
                Ok(LocationNode::Hex(
                    HexId::new(id).map_err(|e| e.to_string())?,
                ))
            }
        };
        let mut attach = |source: &str,
                          uid: &str,
                          loc: &str,
                          points: u64,
                          transport: u64|
         -> Result<(), String> {
            let id = RuntimeUnitId::new(uid).map_err(|e| e.to_string())?;
            let (unit, _) = registry
                .get(&id)
                .ok_or("opening motorisation recipient is not confirmed")?;
            let node = location(loc)?;
            if unit.side().as_str() != side
                || unit.location() != &UnitLocation::at(node.clone())
                || transport > points
            {
                return Err("opening motorisation owner/location/transport differs".to_owned());
            }
            if points > 0 {
                ledger.attached.push(OpeningAttachedMotorisation {
                    source: source.to_owned(),
                    unit: id,
                    location: node,
                    attached_points: points,
                    transport_points: transport,
                    nontransport_points: points - transport,
                });
            }
            Ok(())
        };
        let priority = self
            .confirmed_opening_motorisation("unit:cw:1-krrc")
            .is_some()
            && self
                .confirmed_opening_motorisation("unit:cw:2-rflbde")
                .is_some();
        for row in contract["first_line_truck_splits"]["allocations"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r["side"] == side)
        {
            let id = row["requirement_id"].as_str().unwrap();
            let Some(record) = self
                .records
                .get(&SessionToken::new(id).map_err(|e| e.to_string())?)
            else {
                continue;
            };
            let choice = row["choices"]
                .as_array()
                .unwrap()
                .iter()
                .find(|c| c["value"] == record.value.as_str())
                .ok_or("invalid legacy split")?;
            for entry in choice["allocations"].as_array().unwrap() {
                let uid = entry["unit_id"].as_str().unwrap();
                let points = entry["motorisation_points"].as_u64().unwrap();
                let needed = pool["by_side"][side]["legacy_transport_toe_points"][uid]
                    .as_u64()
                    .ok_or("missing source-verified legacy transport evidence")?;
                // The two artillery recipients have built-in transport; the
                // legacy label alone cannot override source CPA or priorities.
                let transport = if priority && needed > 0 && points >= needed {
                    needed
                } else {
                    0
                };
                attach(
                    id,
                    uid,
                    row["location"].as_str().unwrap(),
                    points,
                    transport,
                )?;
            }
        }
        for row in contract["opening_motorisation"]["by_side"][side]
            .as_array()
            .unwrap()
        {
            let uid = row["unit_id"].as_str().unwrap();
            if self.confirmed_opening_motorisation(uid).is_some() {
                attach(
                    row["id"].as_str().unwrap(),
                    uid,
                    row["location"].as_str().unwrap(),
                    row["attached_points"].as_u64().unwrap(),
                    row["transport_points"].as_u64().unwrap(),
                )?;
            }
        }
        for key in [
            "opening_motorisation_distributions",
            "remaining_motorisation_distributions",
        ] {
            for row in contract[key]["by_side"][side].as_array().unwrap() {
                let id = row["id"].as_str().unwrap();
                let Some(allocations) = self.confirmed_opening_motorisation_distribution(id) else {
                    continue;
                };
                let loc = if let Some(req) = row["location_requirement_id"].as_str() {
                    self.records
                        .get(&SessionToken::new(req).map_err(|e| e.to_string())?)
                        .ok_or("missing motorisation location")?
                        .value
                        .as_str()
                } else {
                    row["location"].as_str().unwrap()
                };
                for entry in allocations.as_array().unwrap() {
                    attach(
                        id,
                        entry["unit_id"].as_str().unwrap(),
                        loc,
                        entry["attached_points"].as_u64().unwrap(),
                        entry["transport_points"].as_u64().unwrap(),
                    )?;
                }
            }
        }
        for row in contract["unattached_motorisation_pools"]["by_side"][side]
            .as_array()
            .unwrap()
        {
            let id = row["id"].as_str().unwrap();
            if let Some(allocations) = self.confirmed_unattached_motorisation(id) {
                for entry in allocations {
                    ledger.unattached.push(OpeningUnattachedMotorisation {
                        source: id.to_owned(),
                        location: location(entry["location"].as_str().unwrap())?,
                        points: entry["points"].as_u64().unwrap(),
                    });
                }
            }
        }
        let mut supply =
            |id: String, loc: &str, fuel: u32, ammo: Option<u32>| -> Result<(), String> {
                let entry = OpeningRegularSupply {
                    inventory_id: id.clone(),
                    location: location(loc)?,
                    fuel_points: fuel,
                    ammo_points: ammo,
                };
                if ledger.regular_supplies.insert(id, entry).is_some() {
                    return Err("duplicate opening supply inventory".to_owned());
                }
                Ok(())
            };
        for row in self
            .policy
            .initial_supplies
            .iter()
            .filter(|r| r.owner() == side)
        {
            if row.kind() != "regular-supply-unit" {
                return Err("unexpected opening inventory kind".to_owned());
            }
            supply(
                row.inventory_id().to_owned(),
                row.location(),
                row.fuel_points(),
                Some(row.ammo_points()),
            )?;
        }
        for (req, promotion) in &self.promoted_player_supply_groups {
            if promotion.actor.as_str() != side {
                continue;
            }
            let allocations = if promotion.allocations.is_empty() {
                vec![PlayerSupplyGroupAllocation {
                    location: promotion.location.as_str().to_owned(),
                    count: promotion.count,
                }]
            } else {
                promotion.allocations.clone()
            };
            let mut counter = 0;
            for allocation in allocations {
                for _ in 0..allocation.count {
                    counter += 1;
                    supply(
                        format!("{}:counter:{counter}", req.as_str()),
                        &allocation.location,
                        promotion.fuel_points,
                        Some(promotion.ammo_points),
                    )?;
                }
            }
        }
        for row in pool["by_side"][side]["partial_supply"].as_array().unwrap() {
            supply(
                row["inventory_id"].as_str().unwrap().to_owned(),
                row["location"].as_str().unwrap(),
                row["fuel_points"].as_u64().unwrap() as u32,
                None,
            )?;
        }
        for row in contract["opening_dummy_supply_groups"]["groups"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|r| r["owner"] == side)
        {
            let req = row["requirement_id"].as_str().unwrap();
            if let Some(record) = self
                .records
                .get(&SessionToken::new(req).map_err(|e| e.to_string())?)
            {
                for i in 1..=row["count"].as_u64().unwrap() {
                    ledger.dummy_supplies.insert(
                        format!("{req}:marker:{i}"),
                        location(record.value.as_str())?,
                    );
                }
            }
        }
        if let Some(facilities) = self.confirmed_opening_repair_facilities(side) {
            for row in facilities.as_array().unwrap() {
                ledger.repairs.push(OpeningRepairFacility {
                    location: location(row["location"].as_str().unwrap())?,
                    kind: match row["kind"].as_str().unwrap() {
                        "major" => OpeningRepairKind::Major,
                        "temporary" => OpeningRepairKind::Temporary,
                        _ => return Err("invalid repair facility kind".to_owned()),
                    },
                });
            }
        }
        ledger.no_extra_cargo_confirmed = self.confirmed_no_extra_opening_cargo(side);
        let summary = ledger.summary();
        let caps = &pool["by_side"][side];
        if summary.first_line_points > caps["first_line_points"].as_u64().unwrap()
            || summary.unattached_points > caps["unattached_points"].as_u64().unwrap()
            || (ledger.no_extra_cargo_confirmed
                && (summary.first_line_points != caps["first_line_points"].as_u64().unwrap()
                    || summary.unattached_points != caps["unattached_points"].as_u64().unwrap()))
        {
            return Err("opening logistics conservation differs".to_owned());
        }
        Ok(Some(ledger))
    }

    pub fn confirmed_opening_toe(&self, unit_id: &str) -> Option<ConfirmedOpeningToe> {
        let pool = self.policy.setup_contract.as_ref()?.get("opening_toe")?;
        for side in ["axis", "cw"] {
            if let Some(row) = pool["by_side"][side]
                .as_array()?
                .iter()
                .find(|r| r["unit_id"] == unit_id)
            {
                let evidence: OpeningToeEvidence = serde_json::from_value(row.clone()).ok()?;
                let current_toe_points = evidence.current_toe_points?;
                let requirement = SessionToken::new(evidence.requirement_id.clone()).ok()?;
                let record = self.records.get(&requirement)?;
                if record.actor.as_str() != side {
                    return None;
                }
                return Some(ConfirmedOpeningToe {
                    side: side.to_owned(),
                    location_id: record.value.as_str().to_owned(),
                    current_toe_points,
                    evidence,
                });
            }
        }
        None
    }

    /// Only returns a source-bound attachment after a durable confirmation.
    pub fn confirmed_no_extra_opening_cargo(&self, side: &str) -> bool {
        let id = format!("setup.{side}.opening.no-extra-cargo");
        completion_choice(&self.policy, &id).is_some()
            && self
                .records
                .get(&SessionToken::new(id).expect("source side"))
                .is_some_and(|r| r.actor.as_str() == side && r.value.as_str() == "no-extra-cargo")
    }

    /// Source-pinned fleet presence only after the explicit CW selection.
    pub fn confirmed_opening_fleet(&self) -> Option<Value> {
        let pool = self.policy.setup_contract.as_ref()?.get("opening_fleet")?;
        let id = SessionToken::new(pool["id"].as_str()?).ok()?;
        let record = self.records.get(&id)?;
        if record.actor.as_str() != "cw" {
            return None;
        }
        Some(fleet_view(pool, Some(record.value.as_str())))
    }
    pub fn confirmed_opening_repair_facilities(&self, side: &str) -> Option<&Value> {
        let id = format!("setup.{side}.opening.repair-facilities");
        let (_, _, row) = completion_choice(&self.policy, &id)?;
        let record = self.records.get(&SessionToken::new(id).ok()?)?;
        (record.actor.as_str() == side && record.value.as_str() == "confirm-source-facilities")
            .then_some(&row["facilities"])
    }

    pub fn confirmed_unattached_motorisation(&self, id: &str) -> Option<Vec<Value>> {
        let (_, row) = unattached_motorisation(&self.policy, id)?;
        unattached_allocation(
            row,
            self.records
                .get(&SessionToken::new(id).ok()?)?
                .value
                .as_str(),
        )
    }

    pub fn confirmed_opening_motorisation_distribution(&self, id: &str) -> Option<Value> {
        let (_, row) = motorisation_distribution(&self.policy, id)?;
        let record = self.records.get(&SessionToken::new(id).ok()?)?;
        let points = motorisation_points(row, record.value.as_str())?;
        Some(Value::Array(row["recipients"].as_array()?.iter().zip(points).map(|(r,n)|{
            let needed=r["transport_toe_points"].as_u64().unwrap();
            let transport=if needed>0 && n>=needed { needed } else {0};
            serde_json::json!({"unit_id":r["unit_id"],"attached_points":n,"transport_points":transport,"nontransport_attached_points":n-transport})
        }).collect()))
    }

    pub fn confirmed_opening_motorisation(&self, unit: &str) -> Option<&Value> {
        let pool = self
            .policy
            .setup_contract
            .as_ref()?
            .get("opening_motorisation")?;
        let row = pool["by_side"]["cw"]
            .as_array()?
            .iter()
            .find(|r| r["unit_id"] == unit)?;
        let id = SessionToken::new(row["id"].as_str()?).ok()?;
        let record = self.records.get(&id)?;
        (record.actor.as_str() == "cw" && row["location"] == record.value.as_str()).then_some(row)
    }

    pub fn confirmed_opening_toe_refinement(
        &self,
        unit_id: &str,
    ) -> Option<ConfirmedOpeningToeRefinement> {
        let pool = self
            .policy
            .setup_contract
            .as_ref()?
            .get("opening_toe_refinements")?;
        for side in ["axis", "cw"] {
            if let Some(row) = pool["by_side"][side]
                .as_array()?
                .iter()
                .find(|r| r["unit_id"] == unit_id)
            {
                let evidence: OpeningToeRefinement = serde_json::from_value(row.clone()).ok()?;
                let requirement = SessionToken::new(evidence.requirement_id.clone()).ok()?;
                let record = self.records.get(&requirement)?;
                if record.actor.as_str() != side {
                    return None;
                }
                return Some(ConfirmedOpeningToeRefinement {
                    side: side.to_owned(),
                    location_id: record.value.as_str().to_owned(),
                    evidence,
                });
            }
        }
        None
    }

    /// Confirm that a source-verified later-arrival row is already represented
    /// by its exact fixed opening placement in this persisted session.
    pub(crate) fn confirmed_scheduled_opening_arrival<'a>(
        &self,
        contract: &'a VerifiedSetupHotseat,
        event_id: &str,
    ) -> Result<&'a crate::source_setup_contract::VerifiedScheduledOpeningArrival, String> {
        if self.started {
            return Err("an opening no-repeat receipt cannot advance a started session".to_owned());
        }
        if self.policy.setup_contract.as_ref() != Some(contract.document())
            || self
                .policy
                .bundle_identity()
                .map_err(|error| error.to_string())?
                != *contract.bundle_identity()
        {
            return Err(
                "saved setup policy does not match the verified arrival contract".to_owned(),
            );
        }
        if event_id.trim().is_empty() || event_id.trim() != event_id {
            return Err("scheduled opening arrival identity is not canonical".to_owned());
        }

        let mut arrivals = contract
            .scheduled_opening_arrivals()
            .iter()
            .filter(|arrival| arrival.event_id == event_id);
        let arrival = arrivals
            .next()
            .ok_or_else(|| "event is not a verified scheduled opening arrival".to_owned())?;
        if arrivals.next().is_some() {
            return Err("verified scheduled opening arrival identity is ambiguous".to_owned());
        }

        let mut requirements = contract
            .selections()
            .iter()
            .filter(|selection| selection.side().as_str() == arrival.side)
            .flat_map(|selection| selection.requirements())
            .filter(|requirement| requirement.id() == arrival.setup_requirement_id);
        let source_requirement = requirements.next().ok_or_else(|| {
            "arrival has no matching source-verified setup requirement".to_owned()
        })?;
        if requirements.next().is_some()
            || source_requirement.unit_id() != arrival.unit_id
            || source_requirement.location_id() != arrival.opening_location
        {
            return Err("arrival and fixed opening requirement do not match".to_owned());
        }

        let policy_requirement = self
            .policy
            .requirements
            .iter()
            .find(|requirement| requirement.id.as_str() == arrival.setup_requirement_id)
            .ok_or_else(|| {
                "arrival requirement is absent from the saved session policy".to_owned()
            })?;
        if policy_requirement.owner.as_str() != arrival.side
            || policy_requirement.allowed_values.len() != 1
            || policy_requirement.allowed_values[0].as_str() != arrival.opening_location
        {
            return Err("saved policy does not authorize the exact opening placement".to_owned());
        }
        let requirement_id = SessionToken::new(arrival.setup_requirement_id.clone())
            .map_err(|error| error.to_string())?;
        if self
            .recorded_value(&requirement_id)
            .is_none_or(|value| value.as_str() != arrival.opening_location)
        {
            return Err("the exact source-verified opening placement is not recorded".to_owned());
        }

        Ok(arrival)
    }

    pub fn first_order_choice(&self) -> Option<&FirstOrderChoice> {
        self.first_order.as_ref().map(|result| &result.choice)
    }

    pub fn acting_order(&self) -> Option<&[SessionToken; 2]> {
        self.first_order.as_ref().map(|result| &result.acting_order)
    }

    /// Return one side's own validated setup details plus only coarse
    /// progress for the other side. `contract` must be the freshly verified
    /// contract used to reopen this state. The explicit viewer selection is
    /// a local hotseat handoff filter, not an authentication boundary.
    pub fn local_hotseat_side_view(
        &self,
        viewer_side: &SessionToken,
        contract: &VerifiedSetupHotseat,
    ) -> Result<LocalHotseatSideView, String> {
        if self.policy.setup_contract.as_ref() != Some(contract.document()) {
            return Err("side view contract does not match the saved hotseat policy".to_owned());
        }
        if !self.policy.sides.contains(viewer_side) {
            return Err("viewer side is not declared by the saved hotseat policy".to_owned());
        }
        let opponent_side = self
            .policy
            .sides
            .iter()
            .find(|side| *side != viewer_side)
            .ok_or_else(|| "saved hotseat policy has no opposing side".to_owned())?;

        let requirements_for = |side: &SessionToken| {
            self.policy
                .requirements
                .iter()
                .filter(|requirement| &requirement.owner == side)
                .collect::<Vec<_>>()
        };
        let own_requirements = requirements_for(viewer_side);
        let opponent_requirements = requirements_for(opponent_side);
        let dummy_group_ready = |requirement_id: &str, location: &str| {
            opening_dummy_supply_ready(&self.policy, self, requirement_id, location)
        };
        let recorded_count = |requirements: &[&SetupRequirement]| {
            requirements
                .iter()
                .filter(|requirement| self.records.contains_key(&requirement.id))
                .count()
        };
        let initial_units = self
            .policy
            .initial_units
            .iter()
            .filter(|unit| unit.state().side().as_str() == viewer_side.as_str())
            .map(|unit| {
                let state = unit.state();
                let UnitLocation::At(LocationNode::Hex(hex)) = state.location() else {
                    return Err(
                        "validated initial unit has an unsupported location in side view"
                            .to_owned(),
                    );
                };
                Ok(LocalHotseatInitialUnit {
                    unit_id: state.runtime_id().as_str().to_owned(),
                    side: state.side().as_str().to_owned(),
                    nation: state.nation().as_str().to_owned(),
                    location: hex.as_str().to_owned(),
                    unit_type: unit.unit_type().to_owned(),
                    current_toe_points: unit.current_toe_points(),
                    maximum_toe_points: unit.maximum_toe_points(),
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        let mut initial_supplies = self
            .policy
            .initial_supplies
            .iter()
            .filter(|supply| supply.owner() == viewer_side.as_str())
            .map(|supply| LocalHotseatInitialSupply {
                inventory_id: supply.inventory_id().to_owned(),
                kind: supply.kind().to_owned(),
                location: supply.location().to_owned(),
                location_kind: (supply.location_kind() != "hex")
                    .then(|| supply.location_kind().to_owned()),
                ammo_points: supply.ammo_points(),
                fuel_points: supply.fuel_points(),
            })
            .collect::<Vec<_>>();
        for (requirement, promotion) in &self.promoted_player_supply_groups {
            if &promotion.actor == viewer_side {
                let allocations = if promotion.allocations.is_empty() {
                    vec![PlayerSupplyGroupAllocation {
                        location: promotion.location.as_str().to_owned(),
                        count: promotion.count,
                    }]
                } else {
                    promotion.allocations.clone()
                };
                let mut counter = 0;
                for allocation in allocations {
                    for _ in 0..allocation.count {
                        counter += 1;
                        initial_supplies.push(LocalHotseatInitialSupply {
                            inventory_id: format!("{}:counter:{counter}", requirement.as_str()),
                            kind: "regular-supply-unit".to_owned(),
                            location: allocation.location.clone(),
                            location_kind: None,
                            ammo_points: promotion.ammo_points,
                            fuel_points: promotion.fuel_points,
                        });
                    }
                }
            }
        }
        let conditional_opening_reserve_candidates = self
            .policy
            .conditional_opening_reserve_candidates
            .iter()
            .filter(|candidate| candidate.owner == viewer_side.as_str())
            .map(|candidate| {
                let selected_reserve = SessionToken::new(candidate.candidate_id.clone())
                    .ok()
                    .and_then(|id| self.records.get(&id))
                    .is_some_and(|record| {
                        record.actor.as_str() == candidate.owner
                            && record.value.as_str() == TOBRUK_RESERVE_ALTERNATIVE
                    });
                LocalHotseatConditionalReserveCandidate {
                    candidate_id: candidate.candidate_id.clone(),
                    owner: candidate.owner.clone(),
                    state: candidate.state.clone(),
                    allocation_status: if selected_reserve {
                        TOBRUK_RESERVE_SELECTED_STATUS.to_owned()
                    } else {
                        candidate.allocation_status.clone()
                    },
                    unresolved_reason: if selected_reserve {
                        TOBRUK_RESERVE_SELECTED_REASON.to_owned()
                    } else {
                        candidate.unresolved_reason.clone()
                    },
                    selected_alternative: selected_reserve
                        .then(|| TOBRUK_RESERVE_ALTERNATIVE.to_owned()),
                    rule_reference: candidate.rule_reference.clone(),
                    source_pointer: candidate.source_pointer.clone(),
                    replacement_class: candidate.replacement_class.clone(),
                    equipment_model: candidate.equipment_model.clone(),
                    equipment_id_code: candidate.equipment_id_code.clone(),
                    points: candidate.points,
                    location: LocalHotseatReserveLocation {
                        kind: candidate.location.kind.clone(),
                        place_id: candidate.location.place_id.clone(),
                        hex_id: candidate.location.hex_id.clone(),
                        terrain: candidate.location.terrain.clone(),
                    },
                    trained: candidate.trained,
                    fuelled: candidate.fuelled,
                    active: candidate.active,
                    alternatives: candidate
                        .alternatives
                        .iter()
                        .map(|alternative| LocalHotseatReserveAlternative {
                            kind: alternative.kind.clone(),
                            points: alternative.points,
                            points_per_recipient: alternative.points_per_recipient,
                            recipient_count: alternative.recipient_count,
                            composition_limits_ignored: alternative.composition_limits_ignored,
                            replacement_class: alternative.replacement_class.clone(),
                            trained: alternative.trained,
                            fuelled: alternative.fuelled,
                        })
                        .collect(),
                    recipient_identities: candidate
                        .recipient_identities
                        .iter()
                        .map(|identity| LocalHotseatReserveRecipientIdentity {
                            unit_id: identity.unit_id.clone(),
                            side: identity.side.clone(),
                            owner: identity.owner.clone(),
                            id_code: identity.id_code.clone(),
                            identity_status: identity.identity_status.clone(),
                            opening_status: identity.opening_status.clone(),
                            assigned_parent: identity.assigned_parent.clone(),
                            current_strength_status: identity.current_strength_status.clone(),
                            location_id: identity.location_id.clone(),
                            source_pointer: identity.source_pointer.clone(),
                            oa_formation_id: identity.oa_formation_id.clone(),
                        })
                        .collect(),
                    source: LocalHotseatReserveSource {
                        scenario_path: candidate.source.scenario_path.clone(),
                        scenario_sha256: candidate.source.scenario_sha256.clone(),
                        rule_path: candidate.source.rule_path.clone(),
                        rule_sha256: candidate.source.rule_sha256.clone(),
                        oa_path: candidate.source.oa_path.clone(),
                        oa_sha256: candidate.source.oa_sha256.clone(),
                        places_path: candidate.source.places_path.clone(),
                        places_sha256: candidate.source.places_sha256.clone(),
                        map_path: candidate.source.map_path.clone(),
                        map_sha256: candidate.source.map_sha256.clone(),
                    },
                }
            })
            .collect();
        let readiness_reasons = contract
            .first_line_truck_splits()
            .iter()
            .filter(|split| {
                split.side == viewer_side.as_str()
                    && !self
                        .records
                        .keys()
                        .any(|requirement| requirement.as_str() == split.requirement_id)
            })
            .map(|split| LocalHotseatReadinessReason {
                code: LocalHotseatReadinessCode::ModeledOpeningChoicePending,
                reference_id: Some(split.requirement_id.clone()),
            })
            .chain(
                contract
                    .player_supply_groups()
                    .iter()
                    .filter(|group| {
                        group.owner == viewer_side.as_str()
                            && !self
                                .records
                                .keys()
                                .any(|requirement| requirement.as_str() == group.requirement_id)
                    })
                    .map(|group| LocalHotseatReadinessReason {
                        code: LocalHotseatReadinessCode::ModeledOpeningChoicePending,
                        reference_id: Some(group.requirement_id.clone()),
                    }),
            )
            .chain(
                contract
                    .opening_dummy_supply_groups()
                    .iter()
                    .filter(|group| {
                        group.owner == viewer_side.as_str()
                            && !self
                                .records
                                .keys()
                                .any(|requirement| requirement.as_str() == group.requirement_id)
                    })
                    .map(|group| LocalHotseatReadinessReason {
                        code: LocalHotseatReadinessCode::ModeledOpeningChoicePending,
                        reference_id: Some(group.requirement_id.clone()),
                    }),
            )
            .chain(
                contract
                    .conditional_opening_reserve_candidates()
                    .iter()
                    .filter(|candidate| {
                        candidate.owner == viewer_side.as_str()
                            && candidate.state == "conditional"
                            && candidate.allocation_status == "unresolved"
                            && !self
                                .records
                                .keys()
                                .any(|requirement| requirement.as_str() == candidate.candidate_id)
                    })
                    .map(|candidate| LocalHotseatReadinessReason {
                        code: LocalHotseatReadinessCode::KnownSourceChoiceUnresolved,
                        reference_id: Some(candidate.candidate_id.clone()),
                    }),
            )
            .chain(
                (!contract.coverage_complete() || !contract.start_eligible()).then_some({
                    LocalHotseatReadinessReason {
                        code: LocalHotseatReadinessCode::SetupCoverageUnverified,
                        reference_id: None,
                    }
                }),
            )
            .collect::<Vec<_>>();
        let scheduled_opening_arrivals = contract
            .scheduled_opening_arrivals()
            .iter()
            .filter(|arrival| arrival.side == viewer_side.as_str())
            .map(|arrival| {
                let recorded = self.records.iter().find(|(requirement, _record)| {
                    requirement.as_str() == arrival.setup_requirement_id
                });
                let opening_status = match recorded {
                    Some((_requirement, record))
                        if record.value.as_str() == arrival.opening_location =>
                    {
                        "confirmed_on_map_no_repeat_arrival"
                    }
                    Some(_) => {
                        return Err(
                            "saved opening placement conflicts with its scheduled arrival binding"
                                .to_owned(),
                        );
                    }
                    None => "opening_not_confirmed",
                };
                Ok(LocalHotseatScheduledOpeningArrival {
                    event_id: arrival.event_id.clone(),
                    unit_id: arrival.unit_id.clone(),
                    game_turn: arrival.game_turn,
                    opstage: arrival.opstage,
                    opening_location: arrival.opening_location.clone(),
                    opening_status,
                    schedule_status: "not_applied",
                    ruling_reference: arrival.ruling_reference.clone(),
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        let own_selections = contract
            .selections()
            .iter()
            .filter(|selection| selection.side().as_str() == viewer_side.as_str())
            .collect::<Vec<_>>();
        let has_fixed_confirmation_path = contract.fixed_group_schema_version() == Some(2);
        let has_fixed_box_unit = contract
            .selections()
            .iter()
            .flat_map(|selection| selection.requirements())
            .any(|requirement| requirement.location_kind() == "holding-box");
        let has_retained_hq = contract
            .groups()
            .iter()
            .any(|group| group.location_kind() == "fixed-hex" && group.oa_members().is_some());
        let has_tripoli_group = contract
            .groups()
            .iter()
            .any(|group| group.location_kind() == "holding-box");
        let opening_unit_registry = self.opening_unit_registry_summary(viewer_side.as_str())?;
        let authoritative_unit_count = opening_unit_registry
            .as_ref()
            .map_or(initial_units.len(), |s| s.confirmed_units);
        let regular_supply_count = initial_supplies
            .iter()
            .filter(|r| r.kind == "regular-supply-unit")
            .count();
        let confirmed_dummy_count: u32 = contract
            .opening_dummy_supply_groups()
            .iter()
            .filter(|r| {
                r.owner == viewer_side.as_str()
                    && self
                        .records
                        .keys()
                        .any(|id| id.as_str() == r.requirement_id)
            })
            .map(|r| r.count)
            .sum();
        let own = LocalHotseatOwnState {
            required: own_requirements.len(),
            recorded: recorded_count(&own_requirements),
            setup_coverage: LocalHotseatSetupCoverage {
                single_unit_deployment_rows: own_selections
                    .iter()
                    .map(|selection| selection.deployment_row_count())
                    .sum(),
                single_unit_supported_rows: own_selections
                    .iter()
                    .map(|selection| selection.requirements().len())
                    .sum(),
                single_unit_uninterpreted_rows: own_selections
                    .iter()
                    .map(|selection| selection.uninterpreted_row_count())
                    .sum(),
                verified_fixed_groups: contract
                    .groups()
                    .iter()
                    .filter(|group| group.side().as_str() == viewer_side.as_str())
                    .count(),
                complete: contract.coverage_complete(),
                start_eligible: contract.start_eligible(),
            },
            readiness_reasons,
            requirements: own_requirements
                .iter()
                .map(|requirement| {
                    let is_dummy = contract
                        .opening_dummy_supply_groups()
                        .iter()
                        .any(|group| group.requirement_id == requirement.id.as_str());
                    let is_free =
                        free_placement_limit(&self.policy, requirement.id.as_str(), "").is_some();
                    let allowed_values = if is_free
                        || unattached_motorisation(&self.policy,requirement.id.as_str()).is_some()
                        || motorisation_distribution(&self.policy, requirement.id.as_str())
                            .is_some()
                    {
                        self.records
                            .get(&requirement.id)
                            .map(|r| vec![r.value.as_str().to_owned()])
                            .unwrap_or_default()
                    } else if is_dummy && self.records.contains_key(&requirement.id) {
                        Vec::new()
                    } else if is_dummy {
                        let mut values = Vec::new();
                        for value in &requirement.allowed_values {
                            if dummy_group_ready(requirement.id.as_str(), value.as_str())? {
                                values.push(value.as_str().to_owned());
                            }
                        }
                        values
                    } else {
                        requirement
                            .allowed_values
                            .iter()
                            .map(|value| value.as_str().to_owned())
                            .collect()
                    };
                    Ok(LocalHotseatRequirement {
                        id: requirement.id.as_str().to_owned(),
                        allowed_values,
                        recorded_value: self
                            .records
                            .get(&requirement.id)
                            .map(|record| record.value.as_str().to_owned()),
                    })
                })
                .collect::<Result<Vec<_>, String>>()?,
            fixed_groups: contract
                .groups()
                .iter()
                .filter(|group| group.side().as_str() == viewer_side.as_str())
                .map(|group| LocalHotseatFixedGroup {
                    id: group.id().to_owned(),
                    location_kind: (has_tripoli_group || has_retained_hq)
                        .then(|| group.location_kind().to_owned()),
                    oa_members: group.oa_members().cloned(),
                    location: group.location_id().to_owned(),
                    unit_ids: group.unit_ids().to_vec(),
                    attachments: group
                        .attachments()
                        .iter()
                        .map(|attachment| LocalHotseatFixedGroupAttachment {
                            unit_id: attachment.unit_id.clone(),
                            attached_to: attachment.attached_to.clone(),
                            assigned_parent: attachment.assigned_parent.clone(),
                        })
                        .collect(),
                    opening_relationships: group
                        .opening_relationships()
                        .iter()
                        .map(|relationship| LocalHotseatFixedGroupOpeningRelationship {
                            unit_id: relationship.unit_id.clone(),
                            active_parent: relationship.active_parent.clone(),
                            scenario_relation: relationship.scenario_relation.clone(),
                            scenario_source_pointer: relationship.scenario_source_pointer.clone(),
                            oa_assigned_parent: relationship.oa_assigned_parent.clone(),
                            oa_source: LocalHotseatFixedGroupSourcePointer {
                                path: relationship.oa_source.path.clone(),
                                sha256: relationship.oa_source.sha256.clone(),
                                pointer: relationship.oa_source.pointer.clone(),
                            },
                        })
                        .collect(),
                    starting_attachment_rule: group.starting_attachment_rule().map(|rule| {
                        LocalHotseatStartingAttachmentRule {
                            reference: rule.reference.clone(),
                            path: rule.path.clone(),
                            sha256: rule.sha256.clone(),
                        }
                    }),
                })
                .collect(),
            fixed_units: has_fixed_confirmation_path.then(|| {
                own_selections
                    .iter()
                    .filter(|selection| {
                        selection.coverage_kind() == "direct-fixed-single-unit-rows"
                    })
                    .flat_map(|selection| selection.requirements())
                    .map(|requirement| LocalHotseatFixedUnit {
                        requirement_id: requirement.id().to_owned(),
                        unit_id: requirement.unit_id().to_owned(),
                        location_kind: (has_fixed_box_unit || has_retained_hq)
                            .then(|| requirement.location_kind().to_owned()),
                        location: requirement.location_id().to_owned(),
                        source_pointer: requirement.source_pointer().to_owned(),
                        recorded_value: own_requirements
                            .iter()
                            .find(|candidate| candidate.id.as_str() == requirement.id())
                            .and_then(|candidate| self.records.get(&candidate.id))
                            .map(|record| record.value.as_str().to_owned()),
                    })
                    .collect()
            }),
            initial_units,
            initial_supplies,
            conditional_opening_reserve_candidates,
            first_line_truck_splits: contract
                .first_line_truck_splits()
                .iter()
                .filter(|split| split.side == viewer_side.as_str())
                .map(|split| LocalHotseatFirstLineTruckSplit {
                    requirement_id: split.requirement_id.clone(),
                    group_id: split.group_id.clone(),
                    location: split.location.clone(),
                    truck_counts: split.truck_counts.clone(),
                    motorisation_points: split.motorisation_points,
                    recipients: split
                        .recipients
                        .iter()
                        .map(|recipient| LocalHotseatFirstLineTruckRecipient {
                            unit_id: recipient.unit_id.clone(),
                            current_toe_points: recipient.current_toe_points,
                            current_toe_basis: recipient.current_toe_basis.clone(),
                            transport_basis: recipient.transport_basis.clone(),
                        })
                        .collect(),
                    choices: split
                        .choices
                        .iter()
                        .map(|choice| LocalHotseatFirstLineTruckChoice {
                            value: choice.value.clone(),
                            allocations: choice
                                .allocations
                                .iter()
                                .map(|allocation| LocalHotseatFirstLineTruckChoiceEntry {
                                    unit_id: allocation.unit_id.clone(),
                                    motorisation_points: allocation.motorisation_points,
                                })
                                .collect(),
                        })
                        .collect(),
                    recorded_value: own_requirements
                        .iter()
                        .find(|requirement| requirement.id.as_str() == split.requirement_id)
                        .and_then(|requirement| self.records.get(&requirement.id))
                        .map(|record| record.value.as_str().to_owned()),
                })
                .collect(),
            player_supply_groups: contract
                .player_supply_groups()
                .iter()
                .filter(|group| group.owner == viewer_side.as_str())
                .map(|group| LocalHotseatPlayerSupplyGroup {
                    requirement_id: group.requirement_id.clone(),
                    owner: group.owner.clone(),
                    count: group.count,
                    ammo_points: group.ammo_points,
                    fuel_points: group.fuel_points,
                    location_options: group.location_options.clone(),
                    distribution_options: group.distribution_options.clone(),
                    recorded_value: own_requirements
                        .iter()
                        .find(|requirement| requirement.id.as_str() == group.requirement_id)
                        .and_then(|requirement| self.records.get(&requirement.id))
                        .map(|record| record.value.as_str().to_owned()),
                })
                .collect(),
            opening_dummy_supply_groups: if contract.opening_dummy_supply_groups().is_empty() {
                None
            } else {
                Some(
                    contract
                        .opening_dummy_supply_groups()
                        .iter()
                        .filter(|group| group.owner == viewer_side.as_str())
                        .map(|group| {
                            let recorded_value = own_requirements
                                .iter()
                                .find(|requirement| requirement.id.as_str() == group.requirement_id)
                                .and_then(|requirement| self.records.get(&requirement.id))
                                .map(|record| record.value.as_str().to_owned());
                            let options = if recorded_value.is_none() {
                                let mut options = Vec::new();
                                for location in &group.location_options {
                                    if dummy_group_ready(&group.requirement_id, location)? {
                                        options.push(location.clone());
                                    }
                                }
                                options
                            } else {
                                Vec::new()
                            };
                            let marker_ids = if recorded_value.is_some() {
                                (1..=group.count)
                                    .map(|index| format!("{}:marker:{index}", group.requirement_id))
                                    .collect()
                            } else {
                                Vec::new()
                            };
                            Ok(LocalHotseatOpeningDummySupplyGroup {
                                requirement_id: group.requirement_id.clone(),
                                owner: group.owner.clone(),
                                count: group.count,
                                kind: "dummy-supply-unit".to_owned(),
                                non_spendable: true,
                                location_options: options,
                                recorded_value,
                                marker_ids,
                            })
                        })
                        .collect::<Result<Vec<_>, String>>()?,
                )
            },
            opening_headquarters: contract
                .opening_headquarters()
                .iter()
                .filter(|headquarters| headquarters.side.as_str() == viewer_side.as_str())
                .map(|headquarters| LocalHotseatOpeningHeadquarters {
                    unit_id: headquarters.unit_id.as_str().to_owned(),
                    side: headquarters.side.as_str().to_owned(),
                    nation: headquarters.nation.as_str().to_owned(),
                    location: headquarters.location.as_str().to_owned(),
                    source_pointer: headquarters.source_pointer.clone(),
                    scenario_scope: "headquarters-counter-only",
                    characteristics: LocalHotseatOpeningHeadquartersCharacteristics {
                        id_code: headquarters.id_code.clone(),
                        reference: headquarters.characteristics_reference.clone(),
                        unit_type: "Headquarters".to_owned(),
                        equivalent: "hq".to_owned(),
                        echelon: headquarters.echelon.clone(),
                        cpa: headquarters.cpa.clone(),
                        combat_ratings: headquarters.combat_ratings.clone(),
                        maximum_toe: headquarters.maximum_toe.clone(),
                        assignment_note: headquarters.assignment_note.clone(),
                    },
                    organization: LocalHotseatOpeningHeadquartersOrganization {
                        assigned_parent: None,
                        formation_id: headquarters.formation_id.clone(),
                        included_unit_ids: vec![headquarters.unit_id.as_str().to_owned()],
                        included_subordinate_unit_ids: Vec::new(),
                    },
                    strength: LocalHotseatOpeningHeadquartersStrength {
                        status: "explicit-current",
                        basis: "oa-explicit-toe-lines",
                        current_toe_points: headquarters.current_toe_points,
                        weapon_system_points: headquarters
                            .weapon_system_points
                            .iter()
                            .map(|weapon| LocalHotseatOpeningHeadquartersWeaponPoints {
                                weapon_id: weapon.weapon_id.clone(),
                                points: weapon.points,
                            })
                            .collect(),
                    },
                    source: LocalHotseatOpeningHeadquartersSource {
                        scenario_path: headquarters.source.scenario_path.clone(),
                        scenario_sha256: headquarters.source.scenario_sha256.clone(),
                        oa_path: headquarters.source.oa_path.clone(),
                        oa_sha256: headquarters.source.oa_sha256.clone(),
                        characteristics_path: headquarters.source.characteristics_path.clone(),
                        characteristics_sha256: headquarters.source.characteristics_sha256.clone(),
                        map_path: headquarters.source.map_path.clone(),
                        map_sha256: headquarters.source.map_sha256.clone(),
                        places_path: headquarters.source.places_path.clone(),
                        places_sha256: headquarters.source.places_sha256.clone(),
                        rules: headquarters
                            .source
                            .rules
                            .iter()
                            .map(|(reference, path, sha256)| {
                                LocalHotseatOpeningHeadquartersRuleSource {
                                    reference: reference.clone(),
                                    path: path.clone(),
                                    sha256: sha256.clone(),
                                }
                            })
                            .collect(),
                    },
                })
                .collect(),
            scheduled_opening_arrivals,
            opening_rail_terminal: contract.opening_rail_terminal().cloned(),
            opening_harbor: contract.opening_harbor().cloned(),
            axis_free_placements: contract.document().get("axis_free_placements").map(|pool| {
                if viewer_side.as_str() == "axis" {
                    pool.clone()
                } else {
                    Value::Null
                }
            }),
            cw_free_placements: contract.document().get("cw_free_placements").map(|pool| {
                if viewer_side.as_str() == "cw" {
                    pool.clone()
                } else {
                    Value::Null
                }
            }),
            saharan_opening_placement: contract.document().get("saharan_opening_placement").map(
                |group| {
                    if viewer_side.as_str() == "axis" {
                        group.clone()
                    } else {
                        Value::Null
                    }
                },
            ),
            cairo_opening_placements: contract.document().get("cairo_opening_placements").map(
                |pool| {
                    if viewer_side.as_str() == "cw" {
                        pool.clone()
                    } else {
                        Value::Null
                    }
                },
            ),
            alexandria_opening_placements: contract
                .document()
                .get("alexandria_opening_placements")
                .map(|pool| {
                    if viewer_side.as_str() == "cw" {
                        pool.clone()
                    } else {
                        Value::Null
                    }
                }),
            supplemental_fixed_rosters: contract
                .document()
                .get("supplemental_fixed_rosters")
                .map(|pool| pool["by_side"][viewer_side.as_str()].clone()),
            opening_toe: contract.document().get("opening_toe").map(|pool| {
                pool["by_side"][viewer_side.as_str()]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|row| {
                        let evidence: OpeningToeEvidence = serde_json::from_value(row.clone())
                            .expect("verified opening TOE evidence");
                        let requirement = SessionToken::new(evidence.requirement_id.clone())
                            .expect("verified opening TOE requirement");
                        let recorded_location = self
                            .records
                            .get(&requirement)
                            .map(|r| r.value.as_str().to_owned());
                        let confirmed_current_toe_points = self
                            .confirmed_opening_toe(&evidence.unit_id)
                            .map(|r| r.current_toe_points);
                        LocalHotseatOpeningToe {
                            evidence,
                            recorded_location,
                            confirmed_current_toe_points,
                        }
                    })
                    .collect()
            }),
            opening_organisation:self.opening_organisation_view(viewer_side.as_str())?,
            opening_logistics:self.opening_logistics_ledger(viewer_side.as_str())?.map(|l|l.summary()),
            opening_capabilities:self.opening_capability_view(viewer_side.as_str())?,
            opening_fleet:contract.document().get("opening_fleet").map(|pool|{
                if viewer_side.as_str()!="cw"{Value::Null}else{
                    self.confirmed_opening_fleet().unwrap_or_else(||fleet_view(pool,None))
                }
            }),
            opening_unit_registry,
            opening_completion: contract.document().get("opening_completion").map(|pool|{
                let mut row=pool["by_side"][viewer_side.as_str()].clone();
                row["cargo"]["confirmed"]=serde_json::json!(self.confirmed_no_extra_opening_cargo(viewer_side.as_str()));
                row["repair"]["confirmed"]=serde_json::json!(self.confirmed_opening_repair_facilities(viewer_side.as_str()).is_some());
                let missing=own_requirements.iter().filter(|r|!self.records.contains_key(&r.id)).map(|r|r.id.as_str()).collect::<Vec<_>>();
                let reserve_pending=contract.conditional_opening_reserve_candidates().iter().filter(|r|r.owner==viewer_side.as_str() && !self.records.keys().any(|id|id.as_str()==r.candidate_id)).map(|r|r.candidate_id.as_str()).collect::<Vec<_>>();
                let recorded_rows=row["deployment_rows"].as_array().unwrap().iter().filter(|r|r["requirements"].as_array().unwrap().iter().all(|id|self.records.keys().any(|record|id==record.as_str()))).count();
                let axis=viewer_side.as_str()=="axis";
                row["actual_state"]=serde_json::json!({
                    "authoritative_unit_count":authoritative_unit_count,
                    "expected_regular_supply_count":if axis {22}else{15},
                    "recorded_regular_supply_count":regular_supply_count,
                    "expected_dummy_count":if axis {6}else{3},
                    "confirmed_dummy_count":confirmed_dummy_count,
                    "unresolved_supply_rows":if axis {serde_json::json!([{"source_pointer":"/abstractions/air_and_logistics/replaces/axis/supply/3","location":"B5925","count":1,"fuel_points":10,"ammo_points":null,"reason":"printed-dash-unresolved"}])}else{serde_json::json!([])}
                });
                row["recorded_deployment_rows"]=serde_json::json!(recorded_rows);
                row["required_records"]=serde_json::json!(own_requirements.len());
                row["missing_records"]=serde_json::json!(missing);
                row["reserve_pending"]=serde_json::json!(reserve_pending);
                row
            }),
            unattached_motorisation_pools: contract.document().get("unattached_motorisation_pools").map(|pool|{
                serde_json::json!({"air_facility_exclusion":pool["air_facility_exclusions"][viewer_side.as_str()],
                    "pools":pool["by_side"][viewer_side.as_str()].as_array().unwrap().iter().map(|row|{
                        let mut row=row.clone();
                        row["allocations"]=serde_json::json!(self.confirmed_unattached_motorisation(row["id"].as_str().unwrap()));
                        row
                    }).collect::<Vec<_>>()})
            }),
            remaining_motorisation_distributions: contract
                .document()
                .get("remaining_motorisation_distributions")
                .map(|pool| {
                    Value::Array(
                        pool["by_side"][viewer_side.as_str()]
                            .as_array()
                            .unwrap()
                            .iter()
                            .map(|row| {
                                let mut row = row.clone();
                                let location = self
                                    .records
                                    .get(
                                        &SessionToken::new(
                                            row["location_requirement_id"].as_str().unwrap(),
                                        )
                                        .unwrap(),
                                    )
                                    .map(|r| r.value.as_str().to_owned());
                                row["recorded_location"] = serde_json::json!(location);
                                row["allocations"] = self
                                    .confirmed_opening_motorisation_distribution(
                                        row["id"].as_str().unwrap(),
                                    )
                                    .unwrap_or(Value::Null);
                                row
                            })
                            .collect(),
                    )
                }),
            opening_motorisation_distributions: contract
                .document()
                .get("opening_motorisation_distributions")
                .map(|pool| {
                    Value::Array(
                        pool["by_side"][viewer_side.as_str()]
                            .as_array()
                            .unwrap()
                            .iter()
                            .map(|row| {
                                let mut row = row.clone();
                                row["allocations"] = self
                                    .confirmed_opening_motorisation_distribution(
                                        row["id"].as_str().unwrap(),
                                    )
                                    .unwrap_or(Value::Null);
                                row
                            })
                            .collect(),
                    )
                }),
            opening_motorisation: contract.document().get("opening_motorisation").map(|pool| {
                Value::Array(
                    pool["by_side"][viewer_side.as_str()]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|row| {
                            let mut row = row.clone();
                            let confirmed = self
                                .confirmed_opening_motorisation(row["unit_id"].as_str().unwrap())
                                .is_some();
                            row["confirmed"] = Value::Bool(confirmed);
                            row
                        })
                        .collect(),
                )
            }),
            opening_toe_refinements: contract.document().get("opening_toe_refinements").map(
                |pool| {
                    pool["by_side"][viewer_side.as_str()]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|row| {
                            let evidence: OpeningToeRefinement =
                                serde_json::from_value(row.clone())
                                    .expect("verified TOE refinement");
                            let requirement = SessionToken::new(evidence.requirement_id.clone())
                                .expect("verified TOE requirement");
                            let recorded_location = self
                                .records
                                .get(&requirement)
                                .map(|r| r.value.as_str().to_owned());
                            let confirmed_current_toe_points = self
                                .confirmed_opening_toe_refinement(&evidence.unit_id)
                                .map(|r| r.evidence.current_toe_points);
                            LocalHotseatOpeningToeRefinement {
                                evidence,
                                recorded_location,
                                confirmed_current_toe_points,
                            }
                        })
                        .collect()
                },
            ),
        };
        let opponent_recorded = recorded_count(&opponent_requirements);
        Ok(LocalHotseatSideView {
            schema: if has_fixed_confirmation_path {
                if contract.document()["opening_unit_materialization"]["schema_version"] == 5 {
                    "cna-local-hotseat-view/v40"
                } else if contract.document()["opening_unit_materialization"]["schema_version"] == 4
                {
                    "cna-local-hotseat-view/v39"
                } else if crate::source_setup_contract::effective_land_mode(contract.document()) {
                    "cna-local-hotseat-view/v38"
                } else if contract.document()["opening_unit_materialization"]["schema_version"] == 2
                {
                    "cna-local-hotseat-view/v37"
                } else if contract.document().get("opening_fleet").is_some() {
                    "cna-local-hotseat-view/v36"
                } else if contract.document().get("opening_capabilities").is_some() {
                    "cna-local-hotseat-view/v35"
                } else if contract.document().get("opening_logistics").is_some() {
                    "cna-local-hotseat-view/v34"
                } else if contract.document().get("opening_organisation").is_some() {
                    "cna-local-hotseat-view/v33"
                } else if contract.document().get("opening_unit_registry").is_some() {
                    "cna-local-hotseat-view/v32"
                } else if contract.document().get("opening_completion").is_some() {
                    "cna-local-hotseat-view/v31"
                } else if contract
                    .document()
                    .get("unattached_motorisation_pools")
                    .is_some()
                {
                    "cna-local-hotseat-view/v30"
                } else if contract
                    .document()
                    .get("remaining_motorisation_distributions")
                    .is_some()
                {
                    "cna-local-hotseat-view/v29"
                } else if contract
                    .document()
                    .get("opening_motorisation_distributions")
                    .is_some()
                {
                    "cna-local-hotseat-view/v28"
                } else if contract.document().get("opening_motorisation").is_some() {
                    "cna-local-hotseat-view/v27"
                } else if contract.document().get("opening_toe_refinements").is_some() {
                    "cna-local-hotseat-view/v26"
                } else if contract.document().get("opening_toe").is_some() {
                    "cna-local-hotseat-view/v25"
                } else if contract
                    .document()
                    .get("supplemental_fixed_rosters")
                    .is_some()
                {
                    "cna-local-hotseat-view/v24"
                } else if contract
                    .document()
                    .get("alexandria_opening_placements")
                    .is_some()
                {
                    "cna-local-hotseat-view/v23"
                } else if contract
                    .document()
                    .get("cairo_opening_placements")
                    .is_some()
                {
                    "cna-local-hotseat-view/v22"
                } else if contract
                    .document()
                    .get("saharan_opening_placement")
                    .is_some()
                {
                    "cna-local-hotseat-view/v21"
                } else if contract.document().get("cw_free_placements").is_some() {
                    "cna-local-hotseat-view/v20"
                } else if contract.document().get("axis_free_placements").is_some() {
                    "cna-local-hotseat-view/v19"
                } else if contract.opening_harbor().is_some() {
                    "cna-local-hotseat-view/v18"
                } else if has_retained_hq {
                    "cna-local-hotseat-view/v17"
                } else if has_tripoli_group {
                    "cna-local-hotseat-view/v16"
                } else if has_fixed_box_unit {
                    "cna-local-hotseat-view/v15"
                } else {
                    "cna-local-hotseat-view/v14"
                }
            } else if contract
                .groups()
                .iter()
                .any(|group| !group.opening_relationships().is_empty())
            {
                "cna-local-hotseat-view/v13"
            } else if contract.opening_rail_terminal().is_some() {
                "cna-local-hotseat-view/v12"
            } else if contract.opening_dummy_supply_groups().is_empty() {
                "cna-local-hotseat-view/v10"
            } else {
                "cna-local-hotseat-view/v11"
            },
            viewer_side: viewer_side.as_str().to_owned(),
            phase: self.phase.current().as_str().to_owned(),
            started: self.started,
            start_eligible: self.policy.is_start_eligible(),
            own,
            opponent_readiness: CoarseSetupReadiness {
                required: opponent_requirements.len(),
                recorded: opponent_recorded,
                complete: opponent_recorded == opponent_requirements.len(),
            },
        })
    }
}

#[derive(Debug)]
pub enum SessionCommandError {
    Rejected(String),
    Durable(DurableCommandError),
}

impl Display for SessionCommandError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Rejected(reason) => write!(formatter, "command rejected: {reason}"),
            Self::Durable(error) => Display::fmt(error, formatter),
        }
    }
}

impl Error for SessionCommandError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Rejected(_) => None,
            Self::Durable(error) => Some(error),
        }
    }
}

pub fn apply_setup_record(
    store: &mut DurableEventStore<SessionState>,
    policy: &SessionPolicy,
    request_id: &str,
    expected_version: u64,
    actor: SessionToken,
    requirement: SessionToken,
    value: SessionToken,
) -> Result<DurableTransactionReceipt, SessionCommandError> {
    ensure_policy(store.store().state(), policy)?;
    ensure_unused_request_id(store, request_id)?;
    // Give the bridge an unambiguous domain rejection before constructing an event.
    // The same domain and capacity remain checked in the reducer/state invariant.
    if let Some(limit) = free_placement_limit(policy, requirement.as_str(), value.as_str()) {
        if !policy
            .requirements
            .iter()
            .any(|r| r.id == requirement && r.owner == actor)
            || limit == 0
            || store.store().state().records.contains_key(&requirement)
        {
            return Err(SessionCommandError::Rejected(
                "free placement has wrong owner, invalid cell, or existing record".to_owned(),
            ));
        }
        let used = store
            .store()
            .state()
            .records
            .iter()
            .filter(|(id, record)| {
                record.value == value
                    && free_placement_limit(policy, id.as_str(), value.as_str()).is_some()
            })
            .count() as u64;
        if used >= limit {
            return Err(SessionCommandError::Rejected(
                "free placement exceeds conservative cell ceiling".to_owned(),
            ));
        }
    }
    if let Some(group) = policy
        .setup_contract
        .as_ref()
        .and_then(|c| c.get("saharan_opening_placement"))
        && group["id"] == requirement.as_str()
        && (actor.as_str() != "axis"
            || !group["locations"]
                .as_array()
                .unwrap()
                .iter()
                .any(|c| c == value.as_str())
            || store.store().state().records.contains_key(&requirement))
    {
        return Err(SessionCommandError::Rejected(
            "Saharan placement has wrong owner, invalid cell, or existing record".to_owned(),
        ));
    }
    if cairo_group(policy, requirement.as_str()).is_some()
        && (actor.as_str() != "cw"
            || store.store().state().records.contains_key(&requirement)
            || !cairo_choice_fits(
                store.store().state(),
                policy,
                requirement.as_str(),
                value.as_str(),
            ))
    {
        return Err(SessionCommandError::Rejected(
            "Cairo placement has wrong owner, invalid or occupied cell, or existing record"
                .to_owned(),
        ));
    }
    if let Some(pool) = policy
        .setup_contract
        .as_ref()
        .and_then(|c| c.get("alexandria_opening_placements"))
        && let Some(item) = ["group", "marker"]
            .iter()
            .map(|k| &pool[*k])
            .find(|item| item["id"] == requirement.as_str())
        && (actor.as_str() != "cw"
            || store.store().state().records.contains_key(&requirement)
            || !item["locations"]
                .as_array()
                .unwrap()
                .iter()
                .any(|c| c == value.as_str()))
    {
        return Err(SessionCommandError::Rejected(
            "Alexandria placement has wrong owner, invalid cell, or existing record".to_owned(),
        ));
    }
    if supplemental_roster(policy, requirement.as_str()).is_some()
        && (store.store().state().records.contains_key(&requirement)
            || !supplemental_roster_ready(
                store.store().state(),
                policy,
                requirement.as_str(),
                actor.as_str(),
                value.as_str(),
            ))
    {
        return Err(SessionCommandError::Rejected("Supplemental fixed roster requires its confirmed same-hex base and correct owner, and may only be recorded once".to_owned()));
    }
    if let Some(ready) = motorisation_distribution_ready(
        store.store().state(),
        policy,
        requirement.as_str(),
        actor.as_str(),
        value.as_str(),
    ) && (!ready || store.store().state().records.contains_key(&requirement))
    {
        return Err(SessionCommandError::Rejected("motorisation distribution requires confirmed prerequisites, exact conserved points, owner and priority minima".to_owned()));
    }
    if let Some((side, row)) = unattached_motorisation(policy, requirement.as_str())
        && (actor.as_str() != side
            || unattached_allocation(row, value.as_str()).is_none()
            || store.store().state().records.contains_key(&requirement))
    {
        return Err(SessionCommandError::Rejected("unattached motorisation requires owner, legal distinct locations and exact conserved points".to_owned()));
    }
    if let Some(ready) = completion_choice_ready(
        store.store().state(),
        policy,
        requirement.as_str(),
        actor.as_str(),
        value.as_str(),
    ) && (!ready || store.store().state().records.contains_key(&requirement))
    {
        return Err(SessionCommandError::Rejected("opening completion choice requires correct owner, exact value, prior motorisation where applicable, and no duplicate".to_owned()));
    }
    let mut events = vec![setup_record_event(
        actor.clone(),
        requirement.clone(),
        value.clone(),
    )?];
    if let Some(event) = player_supply_group_promotion_event(
        policy,
        store.store().state(),
        actor,
        requirement,
        value,
    )? {
        events.push(event);
    }
    transact_session(store, policy, request_id, expected_version, events)
}

/// Record multiple independent setup choices in one durable transaction.
/// The caller must keep source ordering and ownership checks at its boundary;
/// each event is still reduced through the same setup-record validation path.
pub fn apply_setup_records(
    store: &mut DurableEventStore<SessionState>,
    policy: &SessionPolicy,
    request_id: &str,
    expected_version: u64,
    actor: SessionToken,
    records: &[(SessionToken, SessionToken)],
) -> Result<DurableTransactionReceipt, SessionCommandError> {
    ensure_policy(store.store().state(), policy)?;
    ensure_unused_request_id(store, request_id)?;
    if records.len() < 2 {
        return Err(SessionCommandError::Rejected(
            "a setup batch requires at least two records".to_owned(),
        ));
    }
    let mut requirements = BTreeSet::new();
    let mut events = Vec::with_capacity(records.len() * 2);
    for (requirement, value) in records {
        if !requirements.insert(requirement.clone()) {
            return Err(SessionCommandError::Rejected(
                "a setup batch cannot repeat a requirement".to_owned(),
            ));
        }
        events.push(setup_record_event(
            actor.clone(),
            requirement.clone(),
            value.clone(),
        )?);
        if let Some(event) = player_supply_group_promotion_event(
            policy,
            store.store().state(),
            actor.clone(),
            requirement.clone(),
            value.clone(),
        )? {
            events.push(event);
        }
    }
    transact_session(store, policy, request_id, expected_version, events)
}

pub fn apply_start(
    store: &mut DurableEventStore<SessionState>,
    policy: &SessionPolicy,
    request_id: &str,
    expected_version: u64,
) -> Result<DurableTransactionReceipt, SessionCommandError> {
    ensure_policy(store.store().state(), policy)?;
    ensure_unused_request_id(store, request_id)?;
    if !policy.is_start_eligible() {
        return Err(SessionCommandError::Rejected(
            "partial source-bound setup contract is not Start-eligible".to_owned(),
        ));
    }
    let state = store.store().state();
    if state.phase.current().as_str() != SETUP_PHASE {
        return Err(SessionCommandError::Rejected(
            "Start has already been accepted or setup is no longer active".to_owned(),
        ));
    }
    let fingerprint = policy
        .fingerprint()
        .map_err(|error| SessionCommandError::Rejected(error.to_string()))?;
    let started = serde_json::to_value(StartedPayload {
        policy_fingerprint: fingerprint,
    })
    .map_err(|error| SessionCommandError::Rejected(error.to_string()))?;
    let events = vec![
        GameEvent::new(SESSION_STARTED_EVENT, started),
        build_phase_transition_event(PhaseCommand::new(
            phase_id(SETUP_PHASE)
                .map_err(|error| SessionCommandError::Rejected(error.to_string()))?,
            phase_id(FIRST_CHOICE_PHASE)
                .map_err(|error| SessionCommandError::Rejected(error.to_string()))?,
        ))
        .map_err(|error| SessionCommandError::Rejected(error.to_string()))?,
    ];
    transact_session(store, policy, request_id, expected_version, events)
}

pub fn apply_first_order_choice(
    store: &mut DurableEventStore<SessionState>,
    policy: &SessionPolicy,
    request_id: &str,
    expected_version: u64,
    actor: SessionToken,
    choice: FirstOrderChoice,
) -> Result<DurableTransactionReceipt, SessionCommandError> {
    ensure_policy(store.store().state(), policy)?;
    ensure_unused_request_id(store, request_id)?;
    let state = store.store().state();
    if state.phase.current().as_str() != FIRST_CHOICE_PHASE {
        let reason = if state.first_order.is_some() {
            "first-order choice has already been recorded"
        } else {
            "first-order choice is available only after Start"
        };
        return Err(SessionCommandError::Rejected(reason.to_owned()));
    }
    if actor != policy.first_choice_side {
        return Err(SessionCommandError::Rejected(format!(
            "only designated side {} may choose the first acting order",
            policy.first_choice_side
        )));
    }
    if state.first_order.is_some() {
        return Err(SessionCommandError::Rejected(
            "first-order choice has already been recorded".to_owned(),
        ));
    }

    let choice_event = serde_json::to_value(FirstOrderPayload { actor, choice })
        .map_err(|error| SessionCommandError::Rejected(error.to_string()))?;
    let events = vec![
        GameEvent::new(FIRST_ORDER_CHOSEN_EVENT, choice_event),
        build_phase_transition_event(PhaseCommand::new(
            phase_id(FIRST_CHOICE_PHASE)
                .map_err(|error| SessionCommandError::Rejected(error.to_string()))?,
            phase_id(ACTIVE_PHASE)
                .map_err(|error| SessionCommandError::Rejected(error.to_string()))?,
        ))
        .map_err(|error| SessionCommandError::Rejected(error.to_string()))?,
    ];
    transact_session(store, policy, request_id, expected_version, events)
}

pub fn load_session_state(
    json: &str,
    expected_bundle: &BundleIdentity,
    policy: &SessionPolicy,
) -> Result<EventStore<SessionState>, EventLogError> {
    policy
        .validate()
        .map_err(EventLogError::InvariantRejected)?;
    let machine = SessionMachine::new(policy)?;
    let mut first = true;
    let expected_initial = if policy
        .setup_contract
        .as_ref()
        .is_some_and(|c| c.get("opening_unit_materialization").is_some())
    {
        Some(SessionState::new(policy.clone())?)
    } else {
        None
    };
    EventStore::load_json(
        json,
        expected_bundle,
        &MigrationRegistry::new(),
        |state, event| reduce_session_event(state, event, policy, &machine),
        |state| {
            validate_session_state(state, policy, &machine)?;
            if first {
                first = false;
                if expected_initial
                    .as_ref()
                    .is_some_and(|expected| state != expected)
                {
                    return Err(
                        "durable opening initial state differs from empty source policy seed"
                            .into(),
                    );
                }
            }
            Ok(())
        },
    )
}

fn transact_session(
    store: &mut DurableEventStore<SessionState>,
    policy: &SessionPolicy,
    request_id: &str,
    expected_version: u64,
    events: Vec<GameEvent>,
) -> Result<DurableTransactionReceipt, SessionCommandError> {
    let machine = SessionMachine::new(policy)
        .map_err(|error| SessionCommandError::Rejected(error.to_string()))?;
    store
        .transact(
            request_id.to_owned(),
            expected_version,
            events,
            |state, event| reduce_session_event(state, event, policy, &machine),
            |state| validate_session_state(state, policy, &machine),
        )
        .map_err(SessionCommandError::Durable)
}

fn completion_choice<'a>(
    policy: &'a SessionPolicy,
    id: &str,
) -> Option<(&'static str, &'static str, &'a Value)> {
    let contract = policy.setup_contract.as_ref()?;
    if let Some(pool) = contract.get("opening_organisation")
        && let Some(found) = ["axis", "cw"].into_iter().find_map(|side| {
            let row = &pool["by_side"][side];
            (row["id"] == id).then_some((side, "organisation", row))
        })
    {
        return Some(found);
    }
    let pool = contract.get("opening_completion")?;
    ["axis", "cw"].into_iter().find_map(|side| {
        ["cargo", "repair"].into_iter().find_map(|key| {
            let row = &pool["by_side"][side][key];
            (row["id"] == id).then_some((side, key, row))
        })
    })
}

fn fleet_view(pool: &Value, recorded: Option<&str>) -> Value {
    let selected = recorded
        .and_then(|v| v.strip_prefix("valletta-"))
        .map(|v| v.split('-').collect::<Vec<_>>())
        .unwrap_or_default();
    let roster = pool["roster"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            let mut row = r.clone();
            row["port"] = recorded
                .map(|_| {
                    if selected.contains(&r["ship"].as_str().unwrap()) {
                        "valletta"
                    } else {
                        "alexandria"
                    }
                })
                .map(Value::from)
                .unwrap_or(Value::Null);
            row
        })
        .collect::<Vec<_>>();
    serde_json::json!({"id":pool["id"],"confirmed":recorded.is_some(),"roster":roster,
        "first_sail":pool["first_sail"],"undamaged":pool["undamaged"],"may_fire_before_first_sail":pool["may_fire_before_first_sail"],"ratings_status":pool["ratings_status"]})
}
fn completion_choice_ready(
    state: &SessionState,
    policy: &SessionPolicy,
    id: &str,
    actor: &str,
    value: &str,
) -> Option<bool> {
    if let Some(pool) = policy
        .setup_contract
        .as_ref()
        .and_then(|c| c.get("opening_fleet"))
        && pool["id"] == id
    {
        return Some(
            actor == "cw"
                && pool["choices"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|v| v == value),
        );
    }
    let (side, key, row) = completion_choice(policy, id)?;
    Some(
        actor == side
            && row["value"] == value
            && (key == "repair"
                || row["prerequisites"].as_array().unwrap().iter().all(|p| {
                    p.as_str()
                        .and_then(|id| SessionToken::new(id).ok())
                        .and_then(|id| state.records.get(&id))
                        .is_some_and(|r| r.actor.as_str() == side)
                })),
    )
}

fn unattached_motorisation<'a>(
    policy: &'a SessionPolicy,
    id: &str,
) -> Option<(&'static str, &'a Value)> {
    let pool = policy
        .setup_contract
        .as_ref()?
        .get("unattached_motorisation_pools")?;
    ["axis", "cw"].into_iter().find_map(|side| {
        pool["by_side"][side]
            .as_array()?
            .iter()
            .find(|r| r["id"] == id)
            .map(|r| (side, r))
    })
}

fn unattached_allocation(row: &Value, value: &str) -> Option<Vec<Value>> {
    if value.len() > 128 {
        return None;
    }
    let parts = value.strip_prefix("at-")?.split('-').collect::<Vec<_>>();
    if parts.is_empty()
        || parts.len() % 2 != 0
        || parts.len() / 2 > row["max_locations"].as_u64()? as usize
    {
        return None;
    }
    let mut last = "";
    let mut total = 0_u64;
    let mut allocations = Vec::new();
    for [location, count] in parts.as_chunks::<2>().0 {
        let points = count.parse::<u64>().ok()?;
        if *location <= last
            || !row["locations"].as_array()?.iter().any(|c| c == *location)
            || points == 0
            || points > row["points"].as_u64()?
            || *count != points.to_string()
        {
            return None;
        }
        total = total.checked_add(points)?;
        allocations.push(serde_json::json!({"location":location,"points":points}));
        last = location;
    }
    (total == row["points"].as_u64()?).then_some(allocations)
}

fn motorisation_distribution<'a>(
    policy: &'a SessionPolicy,
    id: &str,
) -> Option<(&'static str, &'a Value)> {
    let contract = policy.setup_contract.as_ref()?;
    [
        "opening_motorisation_distributions",
        "remaining_motorisation_distributions",
    ]
    .into_iter()
    .filter_map(|key| contract.get(key))
    .find_map(|pool| {
        ["axis", "cw"].into_iter().find_map(|side| {
            pool["by_side"][side]
                .as_array()?
                .iter()
                .find(|r| r["id"] == id)
                .map(|r| (side, r))
        })
    })
}

fn motorisation_points(row: &Value, value: &str) -> Option<Vec<u64>> {
    let values = value
        .strip_prefix("alloc-")?
        .split('-')
        .map(|s| {
            let n = s.parse::<u64>().ok()?;
            (s == n.to_string() && n <= row["distribution_points"].as_u64()?).then_some(n)
        })
        .collect::<Option<Vec<_>>>()?;
    let recipients = row["recipients"].as_array()?;
    (values.len() == recipients.len()
        && values.iter().sum::<u64>() == row["distribution_points"].as_u64()?
        && values
            .iter()
            .zip(recipients)
            .all(|(n, r)| *n >= r["minimum_points"].as_u64().unwrap()))
    .then_some(values)
}

fn motorisation_distribution_ready(
    state: &SessionState,
    policy: &SessionPolicy,
    id: &str,
    actor: &str,
    value: &str,
) -> Option<bool> {
    let (side, row) = motorisation_distribution(policy, id)?;
    Some(
        actor == side
            && motorisation_points(row, value).is_some()
            && row["prerequisites"].as_array().unwrap().iter().all(|p| {
                state.records.iter().any(|(id, record)| {
                    p["id"] == id.as_str()
                        && (p["value"] == record.value.as_str()
                            || p["values"].as_array().is_some_and(|values| {
                                values.iter().any(|v| v == record.value.as_str())
                            })
                            || (p["recorded"] == true
                                && motorisation_distribution(policy, id.as_str()).is_some_and(
                                    |(_, prior)| {
                                        motorisation_points(prior, record.value.as_str()).is_some()
                                    },
                                )))
                        && record.actor.as_str() == side
                })
            }),
    )
}

fn free_placement_limit(policy: &SessionPolicy, id: &str, cell: &str) -> Option<u64> {
    let contract = policy.setup_contract.as_ref()?;
    let pool = ["axis_free_placements", "cw_free_placements"]
        .iter()
        .filter_map(|key| contract.get(key))
        .find(|pool| {
            pool["requirements"]
                .as_array()
                .is_some_and(|rs| rs.iter().any(|r| r["id"] == id))
        })?;
    Some(
        pool["cell_limits"]
            .get(cell)
            .and_then(Value::as_u64)
            .unwrap_or(0),
    )
}

fn cairo_group<'a>(policy: &'a SessionPolicy, id: &str) -> Option<&'a Value> {
    policy
        .setup_contract
        .as_ref()?
        .get("cairo_opening_placements")?["groups"]
        .as_array()?
        .iter()
        .find(|g| g["id"] == id)
}

fn cairo_choice_fits(state: &SessionState, policy: &SessionPolicy, id: &str, cell: &str) -> bool {
    let Some(group) = cairo_group(policy, id) else {
        return false;
    };
    if !group["locations"]
        .as_array()
        .unwrap()
        .iter()
        .any(|c| c == cell)
    {
        return false;
    }
    let pool = &policy.setup_contract.as_ref().unwrap()["cairo_opening_placements"];
    let limit = pool["cell_limits"]
        .get(cell)
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let used: u64 = state
        .records
        .iter()
        .filter(|(other, record)| other.as_str() != id && record.value.as_str() == cell)
        .filter_map(|(other, _)| cairo_group(policy, other.as_str()))
        .map(|g| g["conservative_sp_ceiling"].as_u64().unwrap())
        .sum();
    used + group["conservative_sp_ceiling"].as_u64().unwrap() <= limit
}

fn supplemental_roster<'a>(
    policy: &'a SessionPolicy,
    id: &str,
) -> Option<(&'static str, &'a Value)> {
    let contract = policy.setup_contract.as_ref()?;
    let pool = ["supplemental_fixed_rosters", "opening_motorisation"]
        .into_iter()
        .filter_map(|key| contract.get(key))
        .find(|pool| {
            ["axis", "cw"].iter().any(|side| {
                pool["by_side"][*side]
                    .as_array()
                    .is_some_and(|rows| rows.iter().any(|r| r["id"] == id))
            })
        })?;
    ["axis", "cw"].into_iter().find_map(|side| {
        pool["by_side"][side]
            .as_array()?
            .iter()
            .find(|g| g["id"] == id)
            .map(|g| (side, g))
    })
}

fn supplemental_roster_ready(
    state: &SessionState,
    policy: &SessionPolicy,
    id: &str,
    actor: &str,
    cell: &str,
) -> bool {
    let Some((side, group)) = supplemental_roster(policy, id) else {
        return false;
    };
    actor == side
        && group["location"] == cell
        && state.records.iter().any(|(base, record)| {
            group["base_requirement_id"] == base.as_str()
                && record.actor.as_str() == actor
                && record.value.as_str() == cell
        })
}

fn validate_free_capacity(state: &SessionState, policy: &SessionPolicy) -> Result<(), String> {
    let mut occupied = BTreeMap::<&str, u64>::new();
    for (id, record) in &state.records {
        if let Some(limit) = free_placement_limit(policy, id.as_str(), record.value.as_str()) {
            let count = occupied.entry(record.value.as_str()).or_default();
            *count += 1;
            if *count > limit {
                return Err("free placement exceeds conservative cell ceiling".to_owned());
            }
        }
    }
    Ok(())
}

fn reduce_session_event(
    state: &mut SessionState,
    event: &LoggedEvent,
    policy: &SessionPolicy,
    machine: &SessionMachine,
) -> Result<(), String> {
    if &state.policy != policy {
        return Err("saved setup policy differs from the requested immutable policy".to_owned());
    }
    match event.event_type.as_str() {
        SETUP_RECORDED_EVENT => {
            if state.phase.current().as_str() != SETUP_PHASE || state.started {
                return Err("setup records are accepted only before Start".to_owned());
            }
            let payload: SetupRecordPayload = serde_json::from_value(event.payload.clone())
                .map_err(|error| format!("invalid setup record payload: {error}"))?;
            let requirement = policy
                .requirements
                .iter()
                .find(|candidate| candidate.id == payload.requirement);
            let reserve_candidate = policy
                .conditional_opening_reserve_candidates
                .iter()
                .find(|candidate| candidate.candidate_id == payload.requirement.as_str());
            if requirement.is_none() && reserve_candidate.is_none() {
                return Err(format!("unknown setup requirement {}", payload.requirement));
            }
            if state.records.contains_key(&payload.requirement) {
                return Err(format!(
                    "setup requirement {} already has a record",
                    payload.requirement
                ));
            }
            if let Some(requirement) = requirement {
                if payload.actor != requirement.owner {
                    return Err(format!(
                        "side {} does not own setup requirement {}",
                        payload.actor, requirement.id
                    ));
                }
                if !free_placement_limit(
                    policy,
                    payload.requirement.as_str(),
                    payload.value.as_str(),
                )
                .map_or_else(
                    || {
                        motorisation_distribution(policy, payload.requirement.as_str()).map_or_else(
                            || {
                                unattached_motorisation(policy, payload.requirement.as_str())
                                    .map_or_else(
                                        || requirement.allowed_values.contains(&payload.value),
                                        |(_, row)| {
                                            unattached_allocation(row, payload.value.as_str())
                                                .is_some()
                                        },
                                    )
                            },
                            |(_, row)| motorisation_points(row, payload.value.as_str()).is_some(),
                        )
                    },
                    |n| n > 0,
                ) {
                    return Err(format!(
                        "value {} is not allowed for setup requirement {}",
                        payload.value, requirement.id
                    ));
                }
            } else if let Some(candidate) = reserve_candidate {
                if payload.actor.as_str() != candidate.owner {
                    return Err(format!(
                        "side {} does not own conditional opening reserve {}",
                        payload.actor, candidate.candidate_id
                    ));
                }
                if payload.value.as_str() != TOBRUK_RESERVE_ALTERNATIVE {
                    return Err(
                        "conditional opening reserve accepts only the explicit Tobruk alternative"
                            .to_owned(),
                    );
                }
            }
            if cairo_group(policy, payload.requirement.as_str()).is_some()
                && !cairo_choice_fits(
                    state,
                    policy,
                    payload.requirement.as_str(),
                    payload.value.as_str(),
                )
            {
                return Err("Cairo opening placement exceeds shared city capacity".to_owned());
            }
            if supplemental_roster(policy, payload.requirement.as_str()).is_some()
                && !supplemental_roster_ready(
                    state,
                    policy,
                    payload.requirement.as_str(),
                    payload.actor.as_str(),
                    payload.value.as_str(),
                )
            {
                return Err(
                    "Supplemental fixed roster requires its confirmed same-hex base".to_owned(),
                );
            }
            if motorisation_distribution_ready(
                state,
                policy,
                payload.requirement.as_str(),
                payload.actor.as_str(),
                payload.value.as_str(),
            ) == Some(false)
            {
                return Err(
                    "motorisation distribution violates prerequisites or priority".to_owned(),
                );
            }
            if completion_choice_ready(
                state,
                policy,
                payload.requirement.as_str(),
                payload.actor.as_str(),
                payload.value.as_str(),
            ) == Some(false)
            {
                return Err("opening completion choice is not ready".to_owned());
            }
            if let Some((group_requirement_id, group_location)) =
                first_line_truck_split_prerequisite(policy, payload.requirement.as_str())?
            {
                let group_requirement = SessionToken::new(group_requirement_id.to_owned())
                    .map_err(|error| error.to_string())?;
                let group_record = state.records.get(&group_requirement).ok_or_else(|| {
                    "record the fixed group location before its truck split".to_owned()
                })?;
                if group_record.actor != payload.actor
                    || group_record.value.as_str() != group_location
                {
                    return Err(
                        "truck split requires the source-verified same-hex group placement"
                            .to_owned(),
                    );
                }
            }
            if policy
                .setup_contract
                .as_ref()
                .and_then(|contract| contract.get("opening_dummy_supply_groups"))
                .and_then(|projection| projection.get("groups"))
                .and_then(Value::as_array)
                .is_some_and(|groups| {
                    groups.iter().any(|group| {
                        group.get("requirement_id").and_then(Value::as_str)
                            == Some(payload.requirement.as_str())
                    })
                })
                && !opening_dummy_supply_ready(
                    policy,
                    state,
                    payload.requirement.as_str(),
                    payload.value.as_str(),
                )?
            {
                let owner = policy
                    .setup_contract
                    .as_ref()
                    .and_then(|contract| contract.get("opening_dummy_supply_groups"))
                    .and_then(|projection| projection.get("groups"))
                    .and_then(Value::as_array)
                    .and_then(|groups| {
                        groups.iter().find(|group| {
                            group.get("requirement_id").and_then(Value::as_str)
                                == Some(payload.requirement.as_str())
                        })
                    })
                    .and_then(|group| group.get("owner"))
                    .and_then(Value::as_str)
                    .unwrap_or("the owning side");
                let groups_required = match owner {
                    "axis" => "both Axis real supply groups",
                    "cw" => "all three real supply groups",
                    _ => "the owner's real supply groups",
                };
                return Err(format!(
                    "opening dummy supply requires {groups_required} to be recorded and promoted, with the chosen cell still empty"
                ));
            }
            let requirement = payload.requirement.clone();
            state.records.insert(
                payload.requirement,
                RecordedSetupChoice {
                    actor: payload.actor,
                    value: payload.value,
                },
            );
            state.materialize_opening_record(&requirement)?;
            Ok(())
        }
        PLAYER_SUPPLY_GROUP_PROMOTED_EVENT => {
            if state.phase.current().as_str() != SETUP_PHASE || state.started {
                return Err("opening supply groups can be promoted only during setup".to_owned());
            }
            let payload: PlayerSupplyGroupPromotionPayload =
                serde_json::from_value(event.payload.clone()).map_err(|error| {
                    format!("invalid opening supply promotion payload: {error}")
                })?;
            if state
                .promoted_player_supply_groups
                .contains_key(&payload.requirement)
            {
                return Err("opening supply group has already been promoted".to_owned());
            }
            let record = state.records.get(&payload.requirement).ok_or_else(|| {
                "opening supply group promotion requires a recorded location".to_owned()
            })?;
            if record.actor != payload.promotion.actor || record.value != payload.promotion.location
            {
                return Err(
                    "opening supply promotion differs from its saved setup choice".to_owned(),
                );
            }
            let expected = expected_player_supply_group_promotion(
                policy,
                state,
                payload.promotion.actor.clone(),
                payload.requirement.clone(),
                payload.promotion.location.clone(),
            )?
            .ok_or_else(|| "setup record is not an opening player supply group".to_owned())?;
            if payload.promotion != expected {
                return Err("opening supply promotion differs from verified source data".to_owned());
            }
            state
                .promoted_player_supply_groups
                .insert(payload.requirement, payload.promotion);
            Ok(())
        }
        SESSION_STARTED_EVENT => {
            if state.phase.current().as_str() != SETUP_PHASE || state.started {
                return Err("session cannot Start again".to_owned());
            }
            let payload: StartedPayload = serde_json::from_value(event.payload.clone())
                .map_err(|error| format!("invalid Start payload: {error}"))?;
            if !policy.is_start_eligible() {
                return Err("partial source-bound setup contract is not Start-eligible".to_owned());
            }
            if payload.policy_fingerprint != policy.fingerprint().map_err(|e| e.to_string())? {
                return Err("Start payload does not match immutable setup policy".to_owned());
            }
            let missing = missing_requirements(state, policy);
            if !missing.is_empty() {
                return Err(format!(
                    "setup incomplete; missing required records: {}",
                    join_tokens(&missing)
                ));
            }
            state.started = true;
            Ok(())
        }
        FIRST_ORDER_CHOSEN_EVENT => {
            if !state.started || state.phase.current().as_str() != FIRST_CHOICE_PHASE {
                return Err("first-order choice is available only after Start".to_owned());
            }
            if state.first_order.is_some() {
                return Err("first-order choice has already been recorded".to_owned());
            }
            let payload: FirstOrderPayload = serde_json::from_value(event.payload.clone())
                .map_err(|error| format!("invalid first-order choice payload: {error}"))?;
            if payload.actor != policy.first_choice_side {
                return Err(format!(
                    "only designated side {} may choose the first acting order",
                    policy.first_choice_side
                ));
            }
            let other = if payload.actor == policy.sides[0] {
                policy.sides[1].clone()
            } else {
                policy.sides[0].clone()
            };
            let acting_order = match payload.choice {
                FirstOrderChoice::First => [payload.actor.clone(), other],
                FirstOrderChoice::Second => [other, payload.actor.clone()],
            };
            state.first_order = Some(FirstOrderResult {
                actor: payload.actor,
                choice: payload.choice,
                acting_order,
            });
            Ok(())
        }
        crate::phase_command::PHASE_TRANSITION_EVENT => {
            match state.phase.current().as_str() {
                SETUP_PHASE => {
                    if !state.started || !missing_requirements(state, policy).is_empty() {
                        return Err(
                            "Start phase transition lacks complete validated setup".to_owned()
                        );
                    }
                }
                FIRST_CHOICE_PHASE => {
                    if !state.started || state.first_order.is_none() {
                        return Err(
                            "active phase transition requires the first-order choice".to_owned()
                        );
                    }
                }
                _ => return Err("no further phase transition is allowed".to_owned()),
            }
            reduce_phase_transition_event(&mut state.phase, event, machine)
        }
        other => Err(format!("unsupported session event type {other:?}")),
    }
}

fn validate_session_state(
    state: &SessionState,
    policy: &SessionPolicy,
    machine: &SessionMachine,
) -> Result<(), String> {
    policy.validate()?;
    if &state.policy != policy {
        return Err("saved setup policy differs from the requested immutable policy".to_owned());
    }
    if state.phase.machine_identity() != machine.identity() {
        return Err("saved phase machine identity differs from the session policy".to_owned());
    }

    for (requirement_id, record) in &state.records {
        let requirement = policy
            .requirements
            .iter()
            .find(|candidate| &candidate.id == requirement_id);
        if let Some(requirement) = requirement {
            if record.actor != requirement.owner {
                return Err(format!("record for {requirement_id} has the wrong owner"));
            }
            if !free_placement_limit(policy, requirement_id.as_str(), record.value.as_str())
                .map_or_else(
                    || {
                        motorisation_distribution(policy, requirement_id.as_str()).map_or_else(
                            || {
                                unattached_motorisation(policy, requirement_id.as_str())
                                    .map_or_else(
                                        || requirement.allowed_values.contains(&record.value),
                                        |(_, row)| {
                                            unattached_allocation(row, record.value.as_str())
                                                .is_some()
                                        },
                                    )
                            },
                            |(_, row)| motorisation_points(row, record.value.as_str()).is_some(),
                        )
                    },
                    |n| n > 0,
                )
            {
                return Err(format!(
                    "record for {requirement_id} has a disallowed value"
                ));
            }
        } else if let Some(candidate) = policy
            .conditional_opening_reserve_candidates
            .iter()
            .find(|candidate| candidate.candidate_id == requirement_id.as_str())
        {
            if record.actor.as_str() != candidate.owner
                || record.value.as_str() != TOBRUK_RESERVE_ALTERNATIVE
                || candidate.state != "conditional"
                || candidate.allocation_status != "unresolved"
                || candidate.selected_alternative.is_some()
                || candidate.active
            {
                return Err(format!(
                    "conditional reserve record {requirement_id} has an invalid owner or alternative"
                ));
            }
        } else {
            return Err(format!(
                "record references unknown setup requirement {requirement_id}"
            ));
        }
    }

    for (id, record) in &state.records {
        if motorisation_distribution_ready(
            state,
            policy,
            id.as_str(),
            record.actor.as_str(),
            record.value.as_str(),
        ) == Some(false)
        {
            return Err("motorisation distribution violates prerequisites or priority".to_owned());
        }
    }
    for (id, r) in &state.records {
        if completion_choice_ready(
            state,
            policy,
            id.as_str(),
            r.actor.as_str(),
            r.value.as_str(),
        ) == Some(false)
        {
            return Err("opening completion choice is not ready".to_owned());
        }
    }
    if state
        .policy
        .setup_contract
        .as_ref()
        .is_none_or(|c| c.get("opening_unit_materialization").is_none())
        && !state.materialized_opening_units.is_empty()
    {
        return Err("unauthorized durable opening units".into());
    }
    if let Some(registry) = state.opening_unit_registry()? {
        for side in ["axis", "cw"] {
            state.opening_logistics_with_registry(side, &registry)?;
        }
    }
    validate_free_capacity(state, policy)?;
    for (id, record) in &state.records {
        if supplemental_roster(policy, id.as_str()).is_some()
            && !supplemental_roster_ready(
                state,
                policy,
                id.as_str(),
                record.actor.as_str(),
                record.value.as_str(),
            )
        {
            return Err(
                "Supplemental fixed roster requires its confirmed same-hex base".to_owned(),
            );
        }
    }
    for (id, record) in &state.records {
        if cairo_group(policy, id.as_str()).is_some()
            && !cairo_choice_fits(state, policy, id.as_str(), record.value.as_str())
        {
            return Err("Cairo opening placement exceeds shared city capacity".to_owned());
        }
    }
    for (requirement_id, promotion) in &state.promoted_player_supply_groups {
        let record = state.records.get(requirement_id).ok_or_else(|| {
            format!("opening supply promotion {requirement_id} has no setup record")
        })?;
        if record.actor != promotion.actor || record.value != promotion.location {
            return Err(format!(
                "opening supply promotion {requirement_id} differs from its setup record"
            ));
        }
        let expected = expected_player_supply_group_promotion(
            policy,
            state,
            promotion.actor.clone(),
            requirement_id.clone(),
            promotion.location.clone(),
        )?
        .ok_or_else(|| format!("unknown opening supply group {requirement_id}"))?;
        if *promotion != expected {
            return Err(format!(
                "opening supply promotion {requirement_id} differs from verified source data"
            ));
        }
    }

    for requirement in policy.requirements.iter().filter(|requirement| {
        policy
            .setup_contract
            .as_ref()
            .and_then(|contract| contract.get("opening_dummy_supply_groups"))
            .and_then(|projection| projection.get("groups"))
            .and_then(Value::as_array)
            .is_some_and(|groups| {
                groups.iter().any(|group| {
                    group.get("requirement_id").and_then(Value::as_str)
                        == Some(requirement.id.as_str())
                })
            })
    }) {
        if state.records.contains_key(&requirement.id)
            && !opening_dummy_supply_ready(
                policy,
                state,
                requirement.id.as_str(),
                state
                    .records
                    .get(&requirement.id)
                    .map(|record| record.value.as_str())
                    .unwrap_or_default(),
            )?
        {
            return Err(
                "saved opening dummy choice no longer has verified prerequisites".to_owned(),
            );
        }
    }

    let current = state.phase.current().as_str();
    if !policy.is_start_eligible()
        && (state.started || current != SETUP_PHASE || state.first_order.is_some())
    {
        return Err("partial source-bound setup contract cannot pass Start".to_owned());
    }
    match current {
        SETUP_PHASE => {
            if state.started || state.first_order.is_some() {
                return Err("setup phase has contradictory Start or choice state".to_owned());
            }
        }
        FIRST_CHOICE_PHASE => {
            if !state.started || state.first_order.is_some() {
                return Err("first-choice phase has contradictory session state".to_owned());
            }
            let missing = missing_requirements(state, policy);
            if !missing.is_empty() {
                return Err(format!(
                    "first-choice phase has missing setup records: {}",
                    join_tokens(&missing)
                ));
            }
        }
        ACTIVE_PHASE => {
            if !state.started {
                return Err("active phase has no accepted Start".to_owned());
            }
            let missing = missing_requirements(state, policy);
            if !missing.is_empty() {
                return Err(format!(
                    "active phase has missing setup records: {}",
                    join_tokens(&missing)
                ));
            }
            let result = state
                .first_order
                .as_ref()
                .ok_or_else(|| "active phase has no first-order choice".to_owned())?;
            if result.actor != policy.first_choice_side {
                return Err("first-order choice actor differs from policy".to_owned());
            }
            let other = if result.actor == policy.sides[0] {
                policy.sides[1].clone()
            } else {
                policy.sides[0].clone()
            };
            let expected_order = match result.choice {
                FirstOrderChoice::First => [result.actor.clone(), other],
                FirstOrderChoice::Second => [other, result.actor.clone()],
            };
            if result.acting_order != expected_order {
                return Err(
                    "persisted acting order does not match the chosen preference".to_owned(),
                );
            }
        }
        _ => return Err("session phase is not recognized by the handoff machine".to_owned()),
    }
    Ok(())
}

fn missing_requirements(state: &SessionState, policy: &SessionPolicy) -> Vec<SessionToken> {
    policy
        .requirements
        .iter()
        .filter(|requirement| !state.records.contains_key(&requirement.id))
        .map(|requirement| requirement.id.clone())
        .collect()
}

fn ensure_policy(state: &SessionState, policy: &SessionPolicy) -> Result<(), SessionCommandError> {
    policy.validate().map_err(SessionCommandError::Rejected)?;
    if &state.policy != policy {
        return Err(SessionCommandError::Rejected(
            "supplied policy does not match the save's immutable setup policy".to_owned(),
        ));
    }
    Ok(())
}

fn ensure_unused_request_id(
    store: &DurableEventStore<SessionState>,
    request_id: &str,
) -> Result<(), SessionCommandError> {
    if store
        .store()
        .transactions()
        .iter()
        .any(|transaction| transaction.request_id == request_id)
    {
        return Err(SessionCommandError::Rejected(
            "request id has already been used".to_owned(),
        ));
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SetupRecordPayload {
    actor: SessionToken,
    requirement: SessionToken,
    value: SessionToken,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StartedPayload {
    policy_fingerprint: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FirstOrderPayload {
    actor: SessionToken,
    choice: FirstOrderChoice,
}

fn setup_record_event(
    actor: SessionToken,
    requirement: SessionToken,
    value: SessionToken,
) -> Result<GameEvent, SessionCommandError> {
    let payload = serde_json::to_value(SetupRecordPayload {
        actor,
        requirement,
        value,
    })
    .map_err(|error| SessionCommandError::Rejected(error.to_string()))?;
    Ok(GameEvent::new(SETUP_RECORDED_EVENT, payload))
}

fn player_supply_group_promotion_event(
    policy: &SessionPolicy,
    state: &SessionState,
    actor: SessionToken,
    requirement: SessionToken,
    choice: SessionToken,
) -> Result<Option<GameEvent>, SessionCommandError> {
    let Some(promotion) =
        expected_player_supply_group_promotion(policy, state, actor, requirement.clone(), choice)
            .map_err(SessionCommandError::Rejected)?
    else {
        return Ok(None);
    };
    let payload = serde_json::to_value(PlayerSupplyGroupPromotionPayload {
        requirement,
        promotion,
    })
    .map_err(|error| SessionCommandError::Rejected(error.to_string()))?;
    Ok(Some(GameEvent::new(
        PLAYER_SUPPLY_GROUP_PROMOTED_EVENT,
        payload,
    )))
}

fn expected_player_supply_group_promotion(
    policy: &SessionPolicy,
    state: &SessionState,
    actor: SessionToken,
    requirement: SessionToken,
    choice: SessionToken,
) -> Result<Option<PlayerSupplyGroupPromotion>, String> {
    let Some(contract) = policy.setup_contract.as_ref() else {
        return Ok(None);
    };
    let Some(groups) = contract
        .get("player_supply_groups")
        .and_then(|document| document.get("groups"))
        .and_then(Value::as_array)
    else {
        if contract.get("player_supply_groups").is_some() {
            return Err("verified player supply group list is malformed".to_owned());
        }
        return Ok(None);
    };
    let matching = groups
        .iter()
        .filter(|group| {
            group.get("requirement_id").and_then(Value::as_str) == Some(requirement.as_str())
        })
        .collect::<Vec<_>>();
    let Some(group) = matching.first() else {
        return Ok(None);
    };
    if matching.len() != 1 {
        return Err("verified player supply group identity is duplicated".to_owned());
    }
    let string_field = |value: &Value, name: &str| {
        value
            .get(name)
            .and_then(Value::as_str)
            .map(str::to_owned)
            .ok_or_else(|| format!("verified player supply group {name} is malformed"))
    };
    let number_field = |value: &Value, name: &str| {
        value
            .get(name)
            .and_then(Value::as_u64)
            .and_then(|number| u32::try_from(number).ok())
            .ok_or_else(|| format!("verified player supply group {name} is malformed"))
    };
    let owner = string_field(group, "owner")?;
    let location_options = group
        .get("location_options")
        .and_then(Value::as_array)
        .ok_or_else(|| "verified player supply group locations are malformed".to_owned())?;
    if owner != actor.as_str() {
        return Ok(None);
    }
    let count = number_field(group, "count")?;
    let source_pointer = string_field(group, "source_pointer")?;
    let distribution_options = group
        .get("distribution_options")
        .and_then(Value::as_array)
        .map(|options| options.iter().filter_map(Value::as_str).collect::<Vec<_>>())
        .unwrap_or_default();
    let mut allocations = Vec::new();
    if distribution_options.is_empty() {
        if !location_options
            .iter()
            .any(|candidate| candidate.as_str() == Some(choice.as_str()))
        {
            return Ok(None);
        }
        let axis_dump_location = match source_pointer.as_str() {
            "/abstractions/air_and_logistics/replaces/axis/supply/5" => Some("C0101"),
            "/abstractions/air_and_logistics/replaces/axis/supply/6" => Some("C0102"),
            _ => None,
        };
        if let Some(verified_location) = axis_dump_location {
            if count != 3 || choice.as_str() != verified_location {
                return Err(format!(
                    "Axis dump differs from its verified three-counter choice at {verified_location}"
                ));
            }
            ensure_player_supply_hex_capacity(
                policy,
                state,
                &requirement,
                verified_location,
                count,
                3,
            )?;
        }
    } else {
        if !distribution_options
            .iter()
            .any(|candidate| *candidate == choice.as_str())
        {
            return Ok(None);
        }
        allocations = parse_player_supply_distribution(choice.as_str(), location_options, count)?;
        ensure_city_supply_distribution_capacity(policy, state, &requirement, &allocations)?;
    }
    let source = group
        .get("source")
        .ok_or_else(|| "verified player supply group source is missing".to_owned())?;
    Ok(Some(PlayerSupplyGroupPromotion {
        actor,
        location: choice,
        allocations,
        source_pointer,
        scenario_sha256: string_field(source, "scenario_sha256")?,
        map_sha256: string_field(source, "map_sha256")?,
        count,
        ammo_points: number_field(group, "ammo_points")?,
        fuel_points: number_field(group, "fuel_points")?,
    }))
}

fn ensure_player_supply_hex_capacity(
    policy: &SessionPolicy,
    state: &SessionState,
    current_requirement: &SessionToken,
    location: &str,
    requested: u32,
    limit: u32,
) -> Result<(), String> {
    let mut occupied = u32::try_from(
        policy
            .initial_supplies
            .iter()
            .filter(|supply| {
                supply.location_kind() == "hex"
                    && supply.kind() == "regular-supply-unit"
                    && supply.location() == location
            })
            .count(),
    )
    .map_err(|_| "current supply occupancy overflows".to_owned())?;
    for (requirement, promotion) in &state.promoted_player_supply_groups {
        if requirement == current_requirement {
            continue;
        }
        let added = if promotion.allocations.is_empty() {
            if promotion.location.as_str() == location {
                promotion.count
            } else {
                0
            }
        } else {
            promotion
                .allocations
                .iter()
                .filter(|allocation| allocation.location == location)
                .try_fold(0_u32, |total, allocation| {
                    total
                        .checked_add(allocation.count)
                        .ok_or_else(|| "current supply occupancy overflows".to_owned())
                })?
        };
        occupied = occupied
            .checked_add(added)
            .ok_or_else(|| "current supply occupancy overflows".to_owned())?;
    }
    if !supply_capacity_allows(occupied, requested, limit) {
        return Err(format!(
            "regular supply placement exceeds the current {limit}-counter hex limit at {location}"
        ));
    }
    Ok(())
}

fn opening_dummy_supply_ready(
    policy: &SessionPolicy,
    state: &SessionState,
    requirement_id: &str,
    candidate: &str,
) -> Result<bool, String> {
    let Some(contract) = policy.setup_contract.as_ref() else {
        return Ok(false);
    };
    let groups = contract
        .get("player_supply_groups")
        .and_then(|projection| projection.get("groups"))
        .and_then(Value::as_array)
        .ok_or_else(|| "verified regular supply groups are malformed".to_owned())?;
    let dummy_groups = contract
        .get("opening_dummy_supply_groups")
        .and_then(|projection| projection.get("groups"))
        .and_then(Value::as_array)
        .ok_or_else(|| "verified opening dummy group is malformed".to_owned())?;
    let matching_dummy = dummy_groups
        .iter()
        .filter(|group| group.get("requirement_id").and_then(Value::as_str) == Some(requirement_id))
        .collect::<Vec<_>>();
    if matching_dummy.len() != 1 {
        return Err("verified opening dummy group identity is malformed".to_owned());
    }
    let dummy = matching_dummy[0];
    let owner = dummy
        .get("owner")
        .and_then(Value::as_str)
        .ok_or_else(|| "verified opening dummy owner is malformed".to_owned())?;
    let options = dummy
        .get("location_options")
        .and_then(Value::as_array)
        .ok_or_else(|| "verified opening dummy locations are malformed".to_owned())?;
    if dummy.get("count").and_then(Value::as_u64) != Some(3)
        || options.is_empty()
        || options.iter().any(|option| {
            option
                .as_str()
                .is_none_or(|value| !is_valid_hex_token(value))
        })
        || !options
            .iter()
            .any(|option| option.as_str() == Some(candidate))
    {
        return Ok(false);
    }
    let expected = match owner {
        "cw" => (3_usize, 6_usize, 9_u32),
        "axis" => (2_usize, 15_usize, 6_u32),
        _ => return Err("verified opening dummy owner is unsupported".to_owned()),
    };
    let owner_groups = groups
        .iter()
        .filter(|group| group.get("owner").and_then(Value::as_str) == Some(owner))
        .collect::<Vec<_>>();
    let fixed_real_count = policy
        .initial_supplies
        .iter()
        .filter(|supply| supply.owner() == owner && supply.kind() == "regular-supply-unit")
        .count();
    if owner_groups.len() != expected.0 || fixed_real_count != expected.1 {
        return Ok(false);
    }
    let mut promoted_count = 0_u32;
    for group in owner_groups {
        let group_count = group
            .get("count")
            .and_then(Value::as_u64)
            .and_then(|value| u32::try_from(value).ok())
            .ok_or_else(|| "verified regular supply count is malformed".to_owned())?;
        let id = group
            .get("requirement_id")
            .and_then(Value::as_str)
            .ok_or_else(|| "verified regular supply requirement is malformed".to_owned())?;
        let requirement = SessionToken::new(id.to_owned()).map_err(|error| error.to_string())?;
        let Some(record) = state.records.get(&requirement) else {
            return Ok(false);
        };
        if record.actor.as_str() != owner {
            return Ok(false);
        }
        let Some(promotion) = state.promoted_player_supply_groups.get(&requirement) else {
            return Ok(false);
        };
        let expected = expected_player_supply_group_promotion(
            policy,
            state,
            promotion.actor.clone(),
            requirement.clone(),
            promotion.location.clone(),
        )?
        .ok_or_else(|| "recorded opening supply is not source-verified".to_owned())?;
        if *promotion != expected || record.value != promotion.location {
            return Err(
                "recorded opening supply differs from its source-bound promotion".to_owned(),
            );
        }
        promoted_count = promoted_count
            .checked_add(promotion.count)
            .ok_or_else(|| "opening regular supply count overflowed".to_owned())?;
        if promotion.count != group_count {
            return Err("recorded opening supply count differs from its source row".to_owned());
        }
    }
    if promoted_count != expected.2 {
        return Ok(false);
    }
    let real_count = fixed_real_count
        .checked_add(promoted_count as usize)
        .ok_or_else(|| "opening real supply count overflowed".to_owned())?;
    let dummy_count = dummy_groups
        .iter()
        .filter(|group| group.get("owner").and_then(Value::as_str) == Some(owner))
        .try_fold(0_u32, |total, group| {
            let count = group
                .get("count")
                .and_then(Value::as_u64)
                .and_then(|value| u32::try_from(value).ok())
                .ok_or_else(|| "verified opening dummy count is malformed".to_owned())?;
            total
                .checked_add(count)
                .ok_or_else(|| "opening dummy count overflowed".to_owned())
        })?;
    if dummy_count as usize > real_count / 3 {
        return Ok(false);
    }

    if policy.initial_supplies.iter().any(|supply| supply.location() == candidate)
        || policy.initial_units.iter().any(|unit| {
            matches!(unit.state().location(), UnitLocation::At(LocationNode::Hex(hex)) if hex.as_str() == candidate)
        })
        || state.promoted_player_supply_groups.values().any(|promotion| {
            let allocations = if promotion.allocations.is_empty() {
                vec![PlayerSupplyGroupAllocation {
                    location: promotion.location.as_str().to_owned(),
                    count: promotion.count,
                }]
            } else {
                promotion.allocations.clone()
            };
            allocations.iter().any(|allocation| allocation.location == candidate)
        })
        || state.records.iter().any(|(id, record)| {
            id.as_str() != requirement_id
                && record_value_mentions_location(record.value.as_str(), candidate)
        })
    {
        return Ok(false);
    }
    Ok(true)
}

fn record_value_mentions_location(value: &str, location: &str) -> bool {
    value
        .split('.')
        .any(|part| part.split('x').next() == Some(location))
}

fn parse_player_supply_distribution(
    choice: &str,
    allowed_locations: &[Value],
    expected_count: u32,
) -> Result<Vec<PlayerSupplyGroupAllocation>, String> {
    let allowed = allowed_locations
        .iter()
        .filter_map(Value::as_str)
        .collect::<BTreeSet<_>>();
    let mut allocations = Vec::new();
    let mut total = 0_u32;
    let mut previous = None;
    for item in choice.split('.') {
        let (location, count_text) = item
            .split_once('x')
            .ok_or_else(|| "city supply distribution is malformed".to_owned())?;
        let count = count_text
            .parse::<u32>()
            .map_err(|_| "city supply distribution count is malformed".to_owned())?;
        if !is_valid_hex_token(location)
            || !allowed.contains(location)
            || count == 0
            || previous.is_some_and(|prior| prior >= location)
            || count.to_string() != count_text
        {
            return Err("city supply distribution contains an invalid or repeated hex".to_owned());
        }
        total = total
            .checked_add(count)
            .ok_or_else(|| "city supply distribution count overflows".to_owned())?;
        allocations.push(PlayerSupplyGroupAllocation {
            location: location.to_owned(),
            count,
        });
        previous = Some(location);
    }
    let canonical = allocations
        .iter()
        .map(|allocation| format!("{}x{}", allocation.location, allocation.count))
        .collect::<Vec<_>>()
        .join(".");
    if allocations.is_empty() || total != expected_count || canonical != choice {
        return Err("city supply distribution must place exactly three counters".to_owned());
    }
    Ok(allocations)
}

fn is_valid_hex_token(value: &str) -> bool {
    value.len() == 5
        && value.as_bytes()[0].is_ascii_uppercase()
        && value[1..].bytes().all(|byte| byte.is_ascii_digit())
}

fn ensure_city_supply_distribution_capacity(
    policy: &SessionPolicy,
    state: &SessionState,
    current_requirement: &SessionToken,
    allocations: &[PlayerSupplyGroupAllocation],
) -> Result<(), String> {
    for allocation in allocations {
        let mut occupied = policy
            .initial_supplies
            .iter()
            .filter(|supply| {
                supply.location_kind() == "hex"
                    && supply.kind() == "regular-supply-unit"
                    && supply.location() == allocation.location
            })
            .count() as u32;
        for (requirement, promotion) in &state.promoted_player_supply_groups {
            if requirement == current_requirement {
                continue;
            }
            if promotion.allocations.is_empty() {
                if promotion.location.as_str() == allocation.location {
                    occupied = occupied
                        .checked_add(promotion.count)
                        .ok_or_else(|| "current supply occupancy overflows".to_owned())?;
                }
            } else if let Some(existing) = promotion
                .allocations
                .iter()
                .find(|existing| existing.location == allocation.location)
            {
                occupied = occupied
                    .checked_add(existing.count)
                    .ok_or_else(|| "current supply occupancy overflows".to_owned())?;
            }
        }
        if !supply_capacity_allows(occupied, allocation.count, 5) {
            return Err(format!(
                "major-city supply distribution exceeds the current five-counter limit at {}",
                allocation.location
            ));
        }
    }
    Ok(())
}

fn supply_capacity_allows(occupied: u32, requested: u32, limit: u32) -> bool {
    occupied
        .checked_add(requested)
        .is_some_and(|total| total <= limit)
}

fn first_line_truck_split_prerequisite<'a>(
    policy: &'a SessionPolicy,
    requirement_id: &str,
) -> Result<Option<(&'a str, &'a str)>, String> {
    let Some(splits) = policy
        .setup_contract
        .as_ref()
        .and_then(|contract| contract.get("first_line_truck_splits"))
    else {
        return Ok(None);
    };
    let allocations = splits
        .get("allocations")
        .and_then(Value::as_array)
        .ok_or_else(|| "verified first-line truck split list is malformed".to_owned())?;
    for allocation in allocations {
        if allocation.get("requirement_id").and_then(Value::as_str) == Some(requirement_id) {
            let group_id = allocation
                .get("group_id")
                .and_then(Value::as_str)
                .ok_or_else(|| "truck split fixed-group identity is malformed".to_owned())?;
            let location = allocation
                .get("location")
                .and_then(Value::as_str)
                .ok_or_else(|| "truck split fixed-group location is malformed".to_owned())?;
            return Ok(Some((group_id, location)));
        }
    }
    Ok(None)
}

fn phase_id(value: &str) -> Result<OpaquePhaseId, EventLogError> {
    OpaquePhaseId::new(value)
}

fn validate_token(value: &str) -> Result<(), String> {
    if value.is_empty()
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte))
    {
        return Err(
            "session identifiers must use ASCII letters, digits, '.', '_' or '-'".to_owned(),
        );
    }
    Ok(())
}

fn join_tokens(tokens: &[SessionToken]) -> String {
    tokens
        .iter()
        .map(SessionToken::as_str)
        .collect::<Vec<_>>()
        .join(",")
}

fn validate_partial_setup_contract(
    contract: &Value,
    requirements: &[SetupRequirement],
) -> Result<(), String> {
    let object = contract
        .as_object()
        .ok_or_else(|| "source setup contract must be an object".to_owned())?;
    if object.get("schema_version").and_then(Value::as_u64) == Some(2) {
        return validate_selection_setup_contract(contract, object, requirements, None);
    }
    if matches!(
        object.get("schema_version").and_then(Value::as_u64),
        Some(3..=10)
    ) {
        return validate_hotseat_setup_contract(contract, object, requirements);
    }
    let expected_keys = [
        "schema_version",
        "contract_kind",
        "selection",
        "content_bundle",
        "source",
        "requirements",
        "coverage",
        "contract_sha256",
    ];
    if object.len() != expected_keys.len()
        || expected_keys.iter().any(|key| !object.contains_key(*key))
    {
        return Err("source setup contract has an unsupported shape".to_owned());
    }
    if object.get("schema_version").and_then(Value::as_u64) != Some(1)
        || object.get("contract_kind").and_then(Value::as_str)
            != Some("cna.setup.fixed-single-unit.v1")
    {
        return Err("source setup contract version or kind is unsupported".to_owned());
    }

    let selection = object
        .get("selection")
        .and_then(Value::as_object)
        .ok_or_else(|| "source setup contract has no selection".to_owned())?;
    let scenario_id = selection
        .get("scenario_id")
        .and_then(Value::as_str)
        .ok_or_else(|| "source setup contract selection has no scenario".to_owned())?;
    let side = selection
        .get("side")
        .and_then(Value::as_str)
        .ok_or_else(|| "source setup contract selection has no side".to_owned())?;
    let deployment_index = selection
        .get("deployment_index")
        .and_then(Value::as_u64)
        .ok_or_else(|| "source setup contract selection has no row index".to_owned())?;
    let slug = scenario_id
        .strip_prefix("scenario:")
        .filter(|slug| {
            !slug.is_empty()
                && slug
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
        })
        .ok_or_else(|| "source setup contract scenario ID is malformed".to_owned())?;
    if !matches!(side, "axis" | "cw") {
        return Err("source setup contract side is unsupported".to_owned());
    }

    let row_pointer = format!("/sides/{side}/deployments/{deployment_index}");
    let expected_source_path = format!("data/scenarios/{slug}.json");
    let source = object
        .get("source")
        .and_then(Value::as_object)
        .ok_or_else(|| "source setup contract has no source binding".to_owned())?;
    if source.get("path").and_then(Value::as_str) != Some(expected_source_path.as_str())
        || source.get("row_pointer").and_then(Value::as_str) != Some(row_pointer.as_str())
        || source.get("block_provenance").and_then(Value::as_str) != Some(scenario_id)
        || source
            .get("size_bytes")
            .and_then(Value::as_u64)
            .unwrap_or(0)
            == 0
        || !source
            .get("sha256")
            .and_then(Value::as_str)
            .is_some_and(|value| is_lower_hex(value, 64))
    {
        return Err("source setup contract source binding is malformed".to_owned());
    }

    let coverage = object
        .get("coverage")
        .and_then(Value::as_object)
        .ok_or_else(|| "source setup contract has no coverage status".to_owned())?;
    if coverage.get("kind").and_then(Value::as_str) != Some("single-fixed-unit-row")
        || coverage.get("complete").and_then(Value::as_bool) != Some(false)
        || coverage.get("start_eligible").and_then(Value::as_bool) != Some(false)
    {
        return Err(
            "source setup contract v1 must remain partial and not Start-eligible".to_owned(),
        );
    }

    let contract_requirements = object
        .get("requirements")
        .and_then(Value::as_array)
        .ok_or_else(|| "source setup contract has no requirements".to_owned())?;
    if contract_requirements.len() != 1 || requirements.len() != 1 {
        return Err("source setup contract v1 must contain one requirement".to_owned());
    }
    let value = &contract_requirements[0];
    let expected_id = format!("setup.{side}.deployment.{deployment_index}.unit.0.location");
    let contract_id = value.get("id").and_then(Value::as_str);
    let contract_side = value.get("side").and_then(Value::as_str);
    let unit_id = value.get("unit_id").and_then(Value::as_str);
    let pointer = value.get("source_pointer").and_then(Value::as_str);
    let location = value
        .get("location")
        .and_then(Value::as_object)
        .ok_or_else(|| "source setup contract location is malformed".to_owned())?;
    let location_kind = location.get("kind").and_then(Value::as_str);
    let location_id = location.get("id").and_then(Value::as_str);
    if contract_id != Some(expected_id.as_str())
        || contract_side != Some(side)
        || pointer != Some(row_pointer.as_str())
        || !unit_id.is_some_and(is_valid_unit_id)
        || location_kind != Some("fixed-hex")
        || !location_id.is_some_and(is_valid_hex_id)
    {
        return Err("source setup contract requirement is malformed".to_owned());
    }
    let requirement = &requirements[0];
    if requirement.id.as_str() != expected_id.as_str()
        || requirement.owner.as_str() != side
        || requirement.allowed_values.len() != 1
        || requirement.allowed_values[0].as_str() != location_id.unwrap_or_default()
    {
        return Err("session policy does not match its verified contract requirement".to_owned());
    }

    let content_bundle = object
        .get("content_bundle")
        .and_then(Value::as_object)
        .ok_or_else(|| "source setup contract has no content bundle".to_owned())?;
    let content_sha256 = content_bundle
        .get("content_sha256")
        .and_then(Value::as_str)
        .filter(|value| is_lower_hex(value, 64))
        .ok_or_else(|| "source setup contract content digest is malformed".to_owned())?;
    let bundle_id = content_bundle
        .get("bundle_id")
        .and_then(Value::as_str)
        .ok_or_else(|| "source setup contract has no bundle ID".to_owned())?;
    let source_pin = content_bundle
        .get("source_pin")
        .and_then(Value::as_object)
        .ok_or_else(|| "source setup contract has no source pin".to_owned())?;
    let source_commit = source_pin
        .get("commit")
        .and_then(Value::as_str)
        .filter(|value| is_lower_hex(value, 40))
        .ok_or_else(|| "source setup contract commit pin is malformed".to_owned())?;
    let source_tree = source_pin
        .get("tree")
        .and_then(Value::as_str)
        .filter(|value| is_lower_hex(value, 40))
        .ok_or_else(|| "source setup contract tree pin is malformed".to_owned())?;
    let bundle_identity =
        BundleIdentity::from_components(1, content_sha256, source_commit, source_tree)
            .map_err(|error| error.to_string())?;
    if bundle_identity.bundle_id() != bundle_id {
        return Err("source setup contract bundle identity is inconsistent".to_owned());
    }

    let digest = object
        .get("contract_sha256")
        .and_then(Value::as_str)
        .filter(|value| is_lower_hex(value, 64))
        .ok_or_else(|| "source setup contract digest is malformed".to_owned())?;
    let mut unsigned = contract.clone();
    unsigned
        .as_object_mut()
        .ok_or_else(|| "source setup contract must be an object".to_owned())?
        .remove("contract_sha256");
    let recomputed = canonical_state_hash(&unsigned).map_err(|error| error.to_string())?;
    if recomputed.strip_prefix("sha256:") != Some(digest) {
        return Err("source setup contract digest does not match its content".to_owned());
    }
    Ok(())
}

fn validate_selection_setup_contract(
    contract: &Value,
    object: &serde_json::Map<String, Value>,
    policy_requirements: &[SetupRequirement],
    mode: Option<&str>,
) -> Result<(), String> {
    let expected_keys = [
        "schema_version",
        "contract_kind",
        "selection",
        "content_bundle",
        "source",
        "requirements",
        "coverage",
        "contract_sha256",
    ];
    if object.len() != expected_keys.len()
        || expected_keys.iter().any(|key| !object.contains_key(*key))
        || object.get("contract_kind").and_then(Value::as_str)
            != Some("cna.setup.direct-fixed-single-unit-selection.v2")
    {
        return Err("source setup selection contract has an unsupported shape".to_owned());
    }
    let selection = object
        .get("selection")
        .and_then(Value::as_object)
        .ok_or_else(|| "source setup selection has no identity".to_owned())?;
    if selection.len() != 2 {
        return Err("source setup selection identity is malformed".to_owned());
    }
    let scenario_id = selection
        .get("scenario_id")
        .and_then(Value::as_str)
        .ok_or_else(|| "source setup selection has no scenario".to_owned())?;
    let side = selection
        .get("side")
        .and_then(Value::as_str)
        .ok_or_else(|| "source setup selection has no side".to_owned())?;
    let slug = scenario_id
        .strip_prefix("scenario:")
        .filter(|slug| {
            !slug.is_empty()
                && slug
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
        })
        .ok_or_else(|| "source setup selection scenario ID is malformed".to_owned())?;
    if !matches!(side, "axis" | "cw") {
        return Err("source setup selection side is unsupported".to_owned());
    }

    let source = object
        .get("source")
        .and_then(Value::as_object)
        .ok_or_else(|| "source setup selection has no source binding".to_owned())?;
    if source.len() != 4
        || source.get("path").and_then(Value::as_str)
            != Some(format!("data/scenarios/{slug}.json").as_str())
        || source.get("block_provenance").and_then(Value::as_str) != Some(scenario_id)
        || source
            .get("size_bytes")
            .and_then(Value::as_u64)
            .unwrap_or(0)
            == 0
        || !source
            .get("sha256")
            .and_then(Value::as_str)
            .is_some_and(|value| is_lower_hex(value, 64))
    {
        return Err("source setup selection source binding is malformed".to_owned());
    }

    let coverage = object
        .get("coverage")
        .and_then(Value::as_object)
        .ok_or_else(|| "source setup selection has no coverage status".to_owned())?;
    let requirement_values = object
        .get("requirements")
        .and_then(Value::as_array)
        .ok_or_else(|| "source setup selection has no requirements".to_owned())?;
    let uninterpreted = coverage
        .get("uninterpreted_row_indexes")
        .and_then(Value::as_array)
        .ok_or_else(|| "source setup selection coverage has no excluded rows".to_owned())?;
    let deployment_count = coverage
        .get("deployment_row_count")
        .and_then(Value::as_u64)
        .and_then(|value| usize::try_from(value).ok())
        .ok_or_else(|| "source setup selection row count is malformed".to_owned())?;
    let inherited_block_valid = match (
        coverage.get("kind").and_then(Value::as_str),
        coverage.get("inherited_block"),
    ) {
        (Some("direct-fixed-single-unit-rows"), None) => coverage.len() == 7,
        (Some("inherited-fixed-single-unit-rows"), Some(block)) => {
            let Some(block) = block.as_object() else {
                return Err("inherited setup source is malformed".to_owned());
            };
            let ancestor_id = block.get("scenario_id").and_then(Value::as_str);
            let ancestor_path = block.get("path").and_then(Value::as_str);
            let ancestor_slug = ancestor_id.and_then(|id| id.strip_prefix("scenario:"));
            let expected_path = ancestor_slug.map(|slug| format!("data/scenarios/{slug}.json"));
            coverage.len() == 8
                && block.len() == 4
                && ancestor_id.is_some_and(|id| id != scenario_id)
                && ancestor_slug.is_some_and(|slug| {
                    !slug.is_empty()
                        && slug.bytes().all(|byte| {
                            byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-'
                        })
                })
                && expected_path.as_deref() == ancestor_path
                && block
                    .get("size_bytes")
                    .and_then(Value::as_u64)
                    .is_some_and(|size| size > 0)
                && block
                    .get("sha256")
                    .and_then(Value::as_str)
                    .is_some_and(|value| is_lower_hex(value, 64))
        }
        _ => false,
    };
    if !inherited_block_valid
        || coverage.get("complete").and_then(Value::as_bool) != Some(false)
        || coverage.get("start_eligible").and_then(Value::as_bool) != Some(false)
        || coverage
            .get("supported_requirement_count")
            .and_then(Value::as_u64)
            != Some(requirement_values.len() as u64)
        || deployment_count != requirement_values.len() + uninterpreted.len()
        || requirement_values.len() < 2
        || policy_requirements.len() != requirement_values.len()
    {
        return Err("selection contract must remain partial and not Start-eligible".to_owned());
    }
    let ignored_fields = coverage
        .get("ignored_fields")
        .and_then(Value::as_array)
        .ok_or_else(|| "source setup selection ignored fields are malformed".to_owned())?;
    let mut ignored_previous = None;
    for field in ignored_fields {
        let field = field
            .as_str()
            .ok_or_else(|| "source setup selection ignored field is malformed".to_owned())?;
        if !matches!(field, "notes" | "trucks")
            || ignored_previous.is_some_and(|previous: &str| previous >= field)
        {
            return Err("source setup selection ignored fields are unsupported".to_owned());
        }
        ignored_previous = Some(field);
    }

    let mut excluded_indexes = BTreeSet::new();
    for item in uninterpreted {
        let index = item
            .as_u64()
            .and_then(|value| usize::try_from(value).ok())
            .ok_or_else(|| "source setup selection excluded row index is malformed".to_owned())?;
        if index >= deployment_count || !excluded_indexes.insert(index) {
            return Err("source setup selection excluded row index is invalid".to_owned());
        }
    }
    let mut expected_policy = BTreeMap::new();
    let mut included_indexes = BTreeSet::new();
    let mut unit_ids = BTreeSet::new();
    let mut previous_index = None;
    for value in requirement_values {
        let requirement = value
            .as_object()
            .ok_or_else(|| "source setup selection requirement is malformed".to_owned())?;
        if requirement.len() != 5 {
            return Err("source setup selection requirement has an unsupported shape".to_owned());
        }
        let id = requirement
            .get("id")
            .and_then(Value::as_str)
            .ok_or_else(|| "source setup selection requirement ID is malformed".to_owned())?;
        let requirement_side = requirement
            .get("side")
            .and_then(Value::as_str)
            .ok_or_else(|| "source setup selection requirement side is malformed".to_owned())?;
        let unit_id = requirement
            .get("unit_id")
            .and_then(Value::as_str)
            .ok_or_else(|| "source setup selection unit ID is malformed".to_owned())?;
        let pointer = requirement
            .get("source_pointer")
            .and_then(Value::as_str)
            .ok_or_else(|| "source setup selection source pointer is malformed".to_owned())?;
        let location = requirement
            .get("location")
            .and_then(Value::as_object)
            .ok_or_else(|| "source setup selection location is malformed".to_owned())?;
        if location.len() != 2 {
            return Err("source setup selection location kind is unsupported".to_owned());
        }
        let location_kind = location.get("kind").and_then(Value::as_str);
        let location_id = location
            .get("id")
            .and_then(Value::as_str)
            .ok_or_else(|| "source setup selection location ID is malformed".to_owned())?;
        let prefix = format!("/sides/{side}/deployments/");
        let index = pointer
            .strip_prefix(&prefix)
            .and_then(|value| value.parse::<usize>().ok())
            .ok_or_else(|| "source setup selection source pointer is malformed".to_owned())?;
        let expected_id = format!("setup.{side}.deployment.{index}.unit.0.location");
        let fixed_hex = location_kind == Some("fixed-hex") && is_valid_hex_id(location_id);
        let tripolitania_box = scenario_id == "scenario:grazianis-offensive"
            && mode == Some("land-only")
            && side == "axis"
            && index == 25
            && unit_id == "unit:it:4th-fanterie-mtr-regt"
            && location_kind == Some("holding-box")
            && location_id == "tripolitania";
        if requirement_side != side
            || pointer != format!("{prefix}{index}")
            || id != expected_id
            || !is_valid_unit_id(unit_id)
            || !(fixed_hex || tripolitania_box)
            || index >= deployment_count
            || excluded_indexes.contains(&index)
            || !included_indexes.insert(index)
            || !unit_ids.insert(unit_id)
            || previous_index.is_some_and(|previous| previous >= index)
        {
            return Err("source setup selection requirement is invalid or duplicated".to_owned());
        }
        previous_index = Some(index);
        expected_policy.insert((id.to_owned(), side.to_owned()), location_id.to_owned());
    }
    if included_indexes.len() + excluded_indexes.len() != deployment_count {
        return Err("source setup selection coverage omits unclassified rows".to_owned());
    }
    for requirement in policy_requirements {
        let key = (
            requirement.id.as_str().to_owned(),
            requirement.owner.as_str().to_owned(),
        );
        let Some(location_id) = expected_policy.remove(&key) else {
            return Err("session policy contains an unverified requirement".to_owned());
        };
        if requirement.allowed_values.len() != 1
            || requirement.allowed_values[0].as_str() != location_id
        {
            return Err(
                "session policy does not match its verified selection requirement".to_owned(),
            );
        }
    }
    if !expected_policy.is_empty() {
        return Err("session policy omits a verified selection requirement".to_owned());
    }

    let content_bundle = object
        .get("content_bundle")
        .and_then(Value::as_object)
        .ok_or_else(|| "source setup selection has no content bundle".to_owned())?;
    let content_sha256 = content_bundle
        .get("content_sha256")
        .and_then(Value::as_str)
        .filter(|value| is_lower_hex(value, 64))
        .ok_or_else(|| "source setup selection content digest is malformed".to_owned())?;
    let bundle_id = content_bundle
        .get("bundle_id")
        .and_then(Value::as_str)
        .ok_or_else(|| "source setup selection has no bundle ID".to_owned())?;
    let source_pin = content_bundle
        .get("source_pin")
        .and_then(Value::as_object)
        .ok_or_else(|| "source setup selection has no source pin".to_owned())?;
    let source_commit = source_pin
        .get("commit")
        .and_then(Value::as_str)
        .filter(|value| is_lower_hex(value, 40))
        .ok_or_else(|| "source setup selection commit pin is malformed".to_owned())?;
    let source_tree = source_pin
        .get("tree")
        .and_then(Value::as_str)
        .filter(|value| is_lower_hex(value, 40))
        .ok_or_else(|| "source setup selection tree pin is malformed".to_owned())?;
    let bundle_identity =
        BundleIdentity::from_components(1, content_sha256, source_commit, source_tree)
            .map_err(|error| error.to_string())?;
    if bundle_identity.bundle_id() != bundle_id {
        return Err("source setup selection bundle identity is inconsistent".to_owned());
    }
    let digest = object
        .get("contract_sha256")
        .and_then(Value::as_str)
        .filter(|value| is_lower_hex(value, 64))
        .ok_or_else(|| "source setup selection digest is malformed".to_owned())?;
    let mut unsigned = contract.clone();
    unsigned
        .as_object_mut()
        .ok_or_else(|| "source setup selection must be an object".to_owned())?
        .remove("contract_sha256");
    let recomputed = canonical_state_hash(&unsigned).map_err(|error| error.to_string())?;
    if recomputed.strip_prefix("sha256:") != Some(digest) {
        return Err("source setup selection digest does not match its content".to_owned());
    }
    Ok(())
}

fn validate_hotseat_setup_contract(
    contract: &Value,
    object: &serde_json::Map<String, Value>,
    policy_requirements: &[SetupRequirement],
) -> Result<(), String> {
    let schema_version = object.get("schema_version").and_then(Value::as_u64);
    let is_legacy = schema_version == Some(3)
        && object.get("contract_kind").and_then(Value::as_str)
            == Some("cna.setup.two-side-fixed-selection.v3")
        && !object.contains_key("fixed_groups")
        && !object.contains_key("initial_unit_state_schema_version");
    let is_groups_legacy = schema_version == Some(4)
        && object.get("contract_kind").and_then(Value::as_str)
            == Some("cna.setup.two-side-fixed-selection-and-groups.v4")
        && object.contains_key("fixed_groups")
        && !object.contains_key("initial_unit_state_schema_version");
    let is_v5_legacy = schema_version == Some(5)
        && object.get("contract_kind").and_then(Value::as_str)
            == Some("cna.setup.two-side-fixed-selection-groups-and-initial-units.v5")
        && object.contains_key("fixed_groups")
        && object
            .get("initial_unit_state_schema_version")
            .and_then(Value::as_u64)
            == Some(1)
        && !object.contains_key("initial_supply_state_schema_version");
    let is_v6_legacy = schema_version == Some(6)
        && object.get("contract_kind").and_then(Value::as_str)
            == Some("cna.setup.two-side-fixed-selection-groups-initial-units-and-supply.v6")
        && object.contains_key("fixed_groups")
        && object
            .get("initial_unit_state_schema_version")
            .and_then(Value::as_u64)
            == Some(1)
        && object
            .get("initial_supply_state_schema_version")
            .and_then(Value::as_u64)
            == Some(1)
        && !object.contains_key("conditional_opening_reserve_candidates");
    let is_v7_legacy = schema_version == Some(7)
        && object.get("contract_kind").and_then(Value::as_str)
            == Some(
                "cna.setup.two-side-fixed-selection-groups-initial-units-supply-and-conditional-reserves.v7",
            )
        && object.contains_key("fixed_groups")
        && object
            .get("initial_unit_state_schema_version")
            .and_then(Value::as_u64)
            == Some(1)
        && object
            .get("initial_supply_state_schema_version")
            .and_then(Value::as_u64)
            == Some(1)
        && object
            .get("conditional_opening_reserve_candidates")
            .and_then(Value::as_array)
            .is_some()
        && !object.contains_key("first_line_truck_splits");
    let is_v8_legacy = schema_version == Some(8)
        && object.get("contract_kind").and_then(Value::as_str)
            == Some(
                "cna.setup.two-side-fixed-selection-groups-initial-units-supply-reserves-and-truck-splits.v8",
            )
        && object.contains_key("fixed_groups")
        && object
            .get("initial_unit_state_schema_version")
            .and_then(Value::as_u64)
            == Some(1)
        && object
            .get("initial_supply_state_schema_version")
            .and_then(Value::as_u64)
            == Some(1)
        && object
            .get("conditional_opening_reserve_candidates")
            .and_then(Value::as_array)
            .is_some()
        && object.get("first_line_truck_splits").is_some()
        && !object.contains_key("opening_headquarters");
    let is_v9_legacy = schema_version == Some(9)
        && object.get("contract_kind").and_then(Value::as_str)
            == Some(
                "cna.setup.two-side-fixed-selection-groups-initial-units-supply-reserves-truck-splits-and-opening-hq.v9",
            )
        && object.contains_key("fixed_groups")
        && object
            .get("initial_unit_state_schema_version")
            .and_then(Value::as_u64)
            == Some(1)
        && object
            .get("initial_supply_state_schema_version")
            .and_then(Value::as_u64)
            == Some(1)
        && object
            .get("conditional_opening_reserve_candidates")
            .and_then(Value::as_array)
            .is_some()
        && object.get("first_line_truck_splits").is_some()
        && object.get("opening_headquarters").is_some()
        && !object.contains_key("player_supply_groups");
    let is_v10_legacy_supply = schema_version == Some(10)
        && object.get("contract_kind").and_then(Value::as_str)
            == Some(
                "cna.setup.two-side-fixed-selection-groups-initial-units-supply-reserves-truck-splits-opening-hq-and-attachments.v10",
            )
        && object.contains_key("fixed_groups")
        && object
            .get("initial_unit_state_schema_version")
            .and_then(Value::as_u64)
            == Some(1)
        && object
            .get("initial_supply_state_schema_version")
            .and_then(Value::as_u64)
            == Some(1)
        && object
            .get("conditional_opening_reserve_candidates")
            .and_then(Value::as_array)
            .is_some()
        && object.get("first_line_truck_splits").is_some()
        && object.get("opening_headquarters").is_some()
        && !object.contains_key("player_supply_groups");
    let is_v10_legacy_player_supply = schema_version == Some(10)
        && object.get("contract_kind").and_then(Value::as_str)
            == Some(
                "cna.setup.two-side-fixed-selection-groups-initial-units-supply-reserves-truck-splits-opening-hq-and-attachments.v10",
            )
        && object.contains_key("fixed_groups")
        && object
            .get("initial_unit_state_schema_version")
            .and_then(Value::as_u64)
            == Some(1)
        && object
            .get("initial_supply_state_schema_version")
            .and_then(Value::as_u64)
            == Some(2)
        && object
            .get("conditional_opening_reserve_candidates")
            .and_then(Value::as_array)
            .is_some()
        && object.get("first_line_truck_splits").is_some()
        && object.get("opening_headquarters").is_some();
    let is_v10_legacy_player_supply_groups = schema_version == Some(10)
        && object.get("contract_kind").and_then(Value::as_str)
            == Some(
                "cna.setup.two-side-fixed-selection-groups-initial-units-supply-reserves-truck-splits-opening-hq-and-attachments.v10",
            )
        && object.contains_key("fixed_groups")
        && object
            .get("initial_unit_state_schema_version")
            .and_then(Value::as_u64)
            == Some(1)
        && object
            .get("initial_supply_state_schema_version")
            .and_then(Value::as_u64)
            == Some(2)
        && object
            .get("conditional_opening_reserve_candidates")
            .and_then(Value::as_array)
            .is_some()
        && object.get("first_line_truck_splits").is_some()
        && object.get("opening_headquarters").is_some()
        && object.contains_key("player_supply_groups");
    let is_v10_legacy = is_v10_legacy_supply || is_v10_legacy_player_supply;
    let is_current = schema_version == Some(10)
        && object.get("contract_kind").and_then(Value::as_str)
            == Some(
                "cna.setup.two-side-fixed-selection-groups-initial-units-supply-reserves-truck-splits-opening-hq-and-attachments.v10",
            )
        && object.contains_key("fixed_groups")
        && object
            .get("initial_unit_state_schema_version")
            .and_then(Value::as_u64)
            == Some(1)
        && object
            .get("initial_supply_state_schema_version")
            .and_then(Value::as_u64)
            .is_some_and(|version| version == 3 || version == 4 || version == 5)
        && object
            .get("conditional_opening_reserve_candidates")
            .and_then(Value::as_array)
            .is_some()
        && object.get("first_line_truck_splits").is_some()
        && object.get("opening_headquarters").is_some()
        && object.contains_key("player_supply_groups");
    let is_current_with_dummy_groups =
        is_current && object.contains_key("opening_dummy_supply_groups");
    let is_current_with_rail_terminal =
        is_current_with_dummy_groups && object.contains_key("opening_rail_terminal");
    let legacy_keys = [
        "schema_version",
        "contract_kind",
        "selection",
        "mode_authority",
        "content_bundle",
        "source",
        "side_inputs",
        "coverage",
        "contract_sha256",
    ];
    let groups_legacy_keys = [
        "schema_version",
        "contract_kind",
        "selection",
        "mode_authority",
        "content_bundle",
        "source",
        "side_inputs",
        "fixed_groups",
        "coverage",
        "contract_sha256",
    ];
    let v5_keys = [
        "schema_version",
        "contract_kind",
        "selection",
        "mode_authority",
        "content_bundle",
        "source",
        "side_inputs",
        "fixed_groups",
        "initial_unit_state_schema_version",
        "coverage",
        "contract_sha256",
    ];
    let v6_keys = [
        "schema_version",
        "contract_kind",
        "selection",
        "mode_authority",
        "content_bundle",
        "source",
        "side_inputs",
        "fixed_groups",
        "initial_unit_state_schema_version",
        "initial_supply_state_schema_version",
        "coverage",
        "contract_sha256",
    ];
    let v7_keys = [
        "schema_version",
        "contract_kind",
        "selection",
        "mode_authority",
        "content_bundle",
        "source",
        "side_inputs",
        "fixed_groups",
        "initial_unit_state_schema_version",
        "initial_supply_state_schema_version",
        "conditional_opening_reserve_candidates",
        "coverage",
        "contract_sha256",
    ];
    let v8_keys = [
        "schema_version",
        "contract_kind",
        "selection",
        "mode_authority",
        "content_bundle",
        "source",
        "side_inputs",
        "fixed_groups",
        "initial_unit_state_schema_version",
        "initial_supply_state_schema_version",
        "conditional_opening_reserve_candidates",
        "first_line_truck_splits",
        "coverage",
        "contract_sha256",
    ];
    let v9_keys = [
        "schema_version",
        "contract_kind",
        "selection",
        "mode_authority",
        "content_bundle",
        "source",
        "side_inputs",
        "fixed_groups",
        "initial_unit_state_schema_version",
        "initial_supply_state_schema_version",
        "conditional_opening_reserve_candidates",
        "first_line_truck_splits",
        "opening_headquarters",
        "coverage",
        "contract_sha256",
    ];
    let v10_keys = [
        "schema_version",
        "contract_kind",
        "selection",
        "mode_authority",
        "content_bundle",
        "source",
        "side_inputs",
        "fixed_groups",
        "initial_unit_state_schema_version",
        "initial_supply_state_schema_version",
        "conditional_opening_reserve_candidates",
        "first_line_truck_splits",
        "opening_headquarters",
        "player_supply_groups",
        "coverage",
        "contract_sha256",
    ];
    let v11_keys = [
        "schema_version",
        "contract_kind",
        "selection",
        "mode_authority",
        "content_bundle",
        "source",
        "side_inputs",
        "fixed_groups",
        "initial_unit_state_schema_version",
        "initial_supply_state_schema_version",
        "conditional_opening_reserve_candidates",
        "first_line_truck_splits",
        "opening_headquarters",
        "player_supply_groups",
        "opening_dummy_supply_groups",
        "coverage",
        "contract_sha256",
    ];
    let v12_keys = [
        "schema_version",
        "contract_kind",
        "selection",
        "mode_authority",
        "content_bundle",
        "source",
        "side_inputs",
        "fixed_groups",
        "initial_unit_state_schema_version",
        "initial_supply_state_schema_version",
        "conditional_opening_reserve_candidates",
        "first_line_truck_splits",
        "opening_headquarters",
        "player_supply_groups",
        "opening_dummy_supply_groups",
        "opening_rail_terminal",
        "coverage",
        "contract_sha256",
    ];
    let mut harbor_keys = v12_keys.to_vec();
    harbor_keys.push("opening_harbor");
    if object.contains_key("axis_free_placements") {
        harbor_keys.push("axis_free_placements");
    }
    if object.contains_key("cw_free_placements") {
        harbor_keys.push("cw_free_placements");
    }
    if object.contains_key("saharan_opening_placement") {
        harbor_keys.push("saharan_opening_placement");
    }
    if object.contains_key("cairo_opening_placements") {
        harbor_keys.push("cairo_opening_placements");
    }
    if object.contains_key("alexandria_opening_placements") {
        harbor_keys.push("alexandria_opening_placements");
    }
    if object.contains_key("supplemental_fixed_rosters") {
        harbor_keys.push("supplemental_fixed_rosters");
    }
    if object.contains_key("opening_toe") {
        harbor_keys.push("opening_toe");
    }
    if object.contains_key("opening_toe_refinements") {
        harbor_keys.push("opening_toe_refinements");
    }
    if object.contains_key("opening_motorisation") {
        harbor_keys.push("opening_motorisation");
    }
    if object.contains_key("opening_motorisation_distributions") {
        harbor_keys.push("opening_motorisation_distributions");
    }
    if object.contains_key("remaining_motorisation_distributions") {
        harbor_keys.push("remaining_motorisation_distributions");
    }
    if object.contains_key("unattached_motorisation_pools") {
        harbor_keys.push("unattached_motorisation_pools");
    }
    if object.contains_key("opening_completion") {
        harbor_keys.push("opening_completion");
    }
    if object.contains_key("opening_unit_registry") {
        harbor_keys.push("opening_unit_registry");
    }
    if object.contains_key("opening_organisation") {
        harbor_keys.push("opening_organisation");
    }
    if object.contains_key("opening_logistics") {
        harbor_keys.push("opening_logistics");
    }
    if object.contains_key("opening_capabilities") {
        harbor_keys.push("opening_capabilities");
    }
    if object.contains_key("opening_fleet") {
        harbor_keys.push("opening_fleet");
    }
    if object.contains_key("opening_unit_materialization") {
        harbor_keys.push("opening_unit_materialization");
    }
    let expected_keys: &[&str] =
        if is_current_with_rail_terminal && object.contains_key("opening_harbor") {
            &harbor_keys
        } else if is_current_with_dummy_groups {
            if is_current_with_rail_terminal {
                &v12_keys
            } else {
                &v11_keys
            }
        } else if is_current || is_v10_legacy_player_supply_groups {
            &v10_keys
        } else if is_v10_legacy || is_v9_legacy {
            &v9_keys
        } else if is_v8_legacy {
            &v8_keys
        } else if is_v7_legacy {
            &v7_keys
        } else if is_v6_legacy {
            &v6_keys
        } else if is_v5_legacy {
            &v5_keys
        } else if is_groups_legacy {
            &groups_legacy_keys
        } else {
            &legacy_keys
        };
    let has_groups = is_groups_legacy
        || is_v5_legacy
        || is_v6_legacy
        || is_v7_legacy
        || is_v8_legacy
        || is_v9_legacy
        || is_v10_legacy
        || is_v10_legacy_player_supply_groups
        || is_current_with_dummy_groups
        || is_current;
    if !(is_legacy || has_groups)
        || object.len() != expected_keys.len()
        || expected_keys.iter().any(|key| !object.contains_key(*key))
    {
        return Err("source-bound hotseat contract has an unsupported shape".to_owned());
    }
    let selection = object
        .get("selection")
        .and_then(Value::as_object)
        .ok_or_else(|| "hotseat selection identity is absent".to_owned())?;
    let scenario_id = selection
        .get("scenario_id")
        .and_then(Value::as_str)
        .ok_or_else(|| "hotseat scenario identity is malformed".to_owned())?;
    let mode = selection
        .get("mode")
        .and_then(Value::as_str)
        .ok_or_else(|| "hotseat module mode is malformed".to_owned())?;
    if !crate::source_setup_contract::valid_axis_free_placements(contract, scenario_id, mode)
        || !crate::source_setup_contract::valid_cw_free_placements(contract, scenario_id, mode)
        || !crate::source_setup_contract::valid_saharan_opening_placement(
            contract,
            scenario_id,
            mode,
        )
        || !crate::source_setup_contract::valid_cairo_opening_placements(
            contract,
            scenario_id,
            mode,
        )
        || !crate::source_setup_contract::valid_alexandria_opening_placements(
            contract,
            scenario_id,
            mode,
        )
        || !crate::source_setup_contract::valid_supplemental_fixed_rosters(
            contract,
            scenario_id,
            mode,
        )
        || !crate::source_setup_contract::valid_opening_toe(contract, scenario_id, mode)
        || !crate::source_setup_contract::valid_opening_toe_refinements(contract, scenario_id, mode)
        || !crate::source_setup_contract::valid_opening_motorisation(contract, scenario_id, mode)
        || !crate::source_setup_contract::valid_motorisation_distributions(
            contract,
            scenario_id,
            mode,
        )
        || !crate::source_setup_contract::valid_remaining_motorisation_distributions(
            contract,
            scenario_id,
            mode,
        )
        || !crate::source_setup_contract::valid_unattached_motorisation(contract, scenario_id, mode)
        || !crate::source_setup_contract::valid_opening_completion(contract, scenario_id, mode)
        || !crate::source_setup_contract::valid_opening_unit_registry(contract, scenario_id, mode)
        || !crate::source_setup_contract::valid_opening_organisation(contract, scenario_id, mode)
        || !crate::source_setup_contract::valid_opening_logistics(contract, scenario_id, mode)
        || !crate::source_setup_contract::valid_opening_capabilities(contract, scenario_id, mode)
        || !crate::source_setup_contract::valid_opening_fleet(contract, scenario_id, mode)
        || !crate::source_setup_contract::valid_opening_unit_materialization(
            contract,
            scenario_id,
            mode,
        )
    {
        return Err("invalid source-bound free placement pool".to_owned());
    }
    if !crate::source_setup_contract::valid_opening_harbor_extension(contract, scenario_id, mode) {
        return Err(
            "opening harbor and el Grein do not match the source-bound extension".to_owned(),
        );
    }

    let slug = scenario_id
        .strip_prefix("scenario:")
        .filter(|slug| {
            !slug.is_empty()
                && slug
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
        })
        .ok_or_else(|| "hotseat scenario ID is malformed".to_owned())?;
    if selection.len() != 2
        || !matches!(
            mode,
            "land-only" | "land-air" | "land-logistics" | "land-air-logistics"
        )
    {
        return Err("hotseat scenario or module mode is unsupported".to_owned());
    }

    let mode_authority = object
        .get("mode_authority")
        .and_then(Value::as_object)
        .ok_or_else(|| "hotseat mode authority is absent".to_owned())?;
    if mode_authority.len() != 3
        || mode_authority.get("path").and_then(Value::as_str) != Some(MODE_MATRIX_PATH)
        || mode_authority
            .get("size_bytes")
            .and_then(Value::as_u64)
            .unwrap_or(0)
            == 0
        || !mode_authority
            .get("sha256")
            .and_then(Value::as_str)
            .is_some_and(|value| is_lower_hex(value, 64))
    {
        return Err("hotseat mode authority is malformed".to_owned());
    }

    let source = object
        .get("source")
        .and_then(Value::as_object)
        .ok_or_else(|| "hotseat source binding is absent".to_owned())?;
    if source.len() != 4
        || source.get("path").and_then(Value::as_str)
            != Some(format!("data/scenarios/{slug}.json").as_str())
        || source.get("block_provenance").and_then(Value::as_str) != Some(scenario_id)
        || source
            .get("size_bytes")
            .and_then(Value::as_u64)
            .unwrap_or(0)
            == 0
        || !source
            .get("sha256")
            .and_then(Value::as_str)
            .is_some_and(|value| is_lower_hex(value, 64))
    {
        return Err("hotseat source binding is malformed".to_owned());
    }
    let content_bundle = object
        .get("content_bundle")
        .and_then(Value::as_object)
        .ok_or_else(|| "hotseat content bundle is absent".to_owned())?;
    let content_sha256 = content_bundle
        .get("content_sha256")
        .and_then(Value::as_str)
        .filter(|value| is_lower_hex(value, 64))
        .ok_or_else(|| "hotseat content digest is malformed".to_owned())?;
    let bundle_id = content_bundle
        .get("bundle_id")
        .and_then(Value::as_str)
        .ok_or_else(|| "hotseat bundle ID is absent".to_owned())?;
    let source_pin = content_bundle
        .get("source_pin")
        .and_then(Value::as_object)
        .ok_or_else(|| "hotseat source pin is absent".to_owned())?;
    let source_commit = source_pin
        .get("commit")
        .and_then(Value::as_str)
        .filter(|value| is_lower_hex(value, 40))
        .ok_or_else(|| "hotseat source commit pin is malformed".to_owned())?;
    let source_tree = source_pin
        .get("tree")
        .and_then(Value::as_str)
        .filter(|value| is_lower_hex(value, 40))
        .ok_or_else(|| "hotseat source tree pin is malformed".to_owned())?;
    let identity = BundleIdentity::from_components(1, content_sha256, source_commit, source_tree)
        .map_err(|error| error.to_string())?;
    if identity.bundle_id() != bundle_id {
        return Err("hotseat bundle identity is inconsistent".to_owned());
    }

    let side_inputs = object
        .get("side_inputs")
        .and_then(Value::as_object)
        .ok_or_else(|| "hotseat side inputs are absent".to_owned())?;
    let coverage = object
        .get("coverage")
        .and_then(Value::as_object)
        .ok_or_else(|| "hotseat coverage is absent".to_owned())?;
    let coverage_by_side = coverage
        .get("by_side")
        .and_then(Value::as_object)
        .ok_or_else(|| "hotseat side coverage is absent".to_owned())?;
    if side_inputs.len() != 2
        || !side_inputs.contains_key("axis")
        || !side_inputs.contains_key("cw")
        || coverage.len() != 4
        || coverage.get("kind").and_then(Value::as_str)
            != Some("paired-side-fixed-single-unit-rows")
        || coverage.get("complete").and_then(Value::as_bool) != Some(false)
        || coverage.get("start_eligible").and_then(Value::as_bool) != Some(false)
        || coverage_by_side.len() != 2
        || !coverage_by_side.contains_key("axis")
        || !coverage_by_side.contains_key("cw")
    {
        return Err("hotseat coverage must contain both sides and remain partial".to_owned());
    }

    let mut expected_policy: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
    let mut requirement_ids = BTreeSet::new();
    let mut unit_ids = BTreeSet::new();
    for side in ["axis", "cw"] {
        let side_contract = side_inputs
            .get(side)
            .ok_or_else(|| "hotseat side contract is absent".to_owned())?;
        let side_object = side_contract
            .as_object()
            .ok_or_else(|| "hotseat side contract is malformed".to_owned())?;
        if side_object.get("source") != object.get("source")
            || side_object.get("content_bundle") != object.get("content_bundle")
        {
            return Err("hotseat sides mix source or content bundle identity".to_owned());
        }
        let items = side_object
            .get("requirements")
            .and_then(Value::as_array)
            .ok_or_else(|| "hotseat side requirements are absent".to_owned())?;
        let mut side_policy = Vec::with_capacity(items.len());
        for item in items {
            let id = item
                .get("id")
                .and_then(Value::as_str)
                .ok_or_else(|| "hotseat requirement ID is malformed".to_owned())?;
            let owner = item
                .get("side")
                .and_then(Value::as_str)
                .ok_or_else(|| "hotseat requirement side is malformed".to_owned())?;
            let location = item
                .get("location")
                .and_then(Value::as_object)
                .and_then(|location| location.get("id"))
                .and_then(Value::as_str)
                .ok_or_else(|| "hotseat requirement location is malformed".to_owned())?;
            let unit_id = item
                .get("unit_id")
                .and_then(Value::as_str)
                .ok_or_else(|| "hotseat requirement unit is malformed".to_owned())?;
            if owner != side
                || !requirement_ids.insert(id.to_owned())
                || !unit_ids.insert(unit_id.to_owned())
            {
                return Err(
                    "hotseat requirement has a conflicting side or duplicate identity".to_owned(),
                );
            }
            let setup_requirement = SetupRequirement::new(
                SessionToken::new(id.to_owned()).map_err(|error| error.to_string())?,
                SessionToken::new(owner.to_owned()).map_err(|error| error.to_string())?,
                vec![SessionToken::new(location.to_owned()).map_err(|error| error.to_string())?],
            );
            expected_policy.insert((id.to_owned(), side.to_owned()), vec![location.to_owned()]);
            side_policy.push(setup_requirement);
        }
        validate_selection_setup_contract(side_contract, side_object, &side_policy, Some(mode))?;

        let row_coverage = coverage_by_side
            .get(side)
            .and_then(Value::as_object)
            .ok_or_else(|| "hotseat per-side row coverage is malformed".to_owned())?;
        let deployment_rows = side_object
            .get("coverage")
            .and_then(Value::as_object)
            .and_then(|value| value.get("deployment_row_count"))
            .and_then(Value::as_u64)
            .ok_or_else(|| "hotseat side deployment count is malformed".to_owned())?;
        let uninterpreted_rows = side_object
            .get("coverage")
            .and_then(Value::as_object)
            .and_then(|value| value.get("uninterpreted_row_indexes"))
            .and_then(Value::as_array)
            .ok_or_else(|| "hotseat uninterpreted row list is malformed".to_owned())?;
        if row_coverage.len() != 3
            || row_coverage.get("deployment_rows").and_then(Value::as_u64) != Some(deployment_rows)
            || row_coverage.get("supported_rows").and_then(Value::as_u64)
                != Some(items.len() as u64)
            || row_coverage
                .get("uninterpreted_rows")
                .and_then(Value::as_u64)
                != Some(uninterpreted_rows.len() as u64)
        {
            return Err("hotseat side coverage does not match its contract".to_owned());
        }
    }

    if has_groups {
        let groups = object
            .get("fixed_groups")
            .and_then(Value::as_object)
            .ok_or_else(|| "hotseat fixed-group coverage is absent".to_owned())?;
        let groups_by_side = groups
            .get("by_side")
            .and_then(Value::as_object)
            .ok_or_else(|| "hotseat fixed-group side map is malformed".to_owned())?;
        let has_matruh_relationships =
            groups.get("schema_version").and_then(Value::as_u64) == Some(2);
        if groups.len() != if has_matruh_relationships { 5 } else { 4 }
            || has_matruh_relationships
                && (selection.get("scenario_id").and_then(Value::as_str)
                    != Some("scenario:grazianis-offensive")
                    || selection.get("mode").and_then(Value::as_str) != Some("land-only"))
            || groups.get("kind").and_then(Value::as_str)
                != Some("direct-fixed-multi-unit-row-groups")
            || groups.get("complete").and_then(Value::as_bool) != Some(false)
            || groups.get("start_eligible").and_then(Value::as_bool) != Some(false)
            || groups_by_side.len() != 2
            || !groups_by_side.contains_key("axis")
            || !groups_by_side.contains_key("cw")
        {
            return Err("hotseat fixed-group coverage is malformed or Start-eligible".to_owned());
        }
        for side in ["axis", "cw"] {
            let side_groups = groups_by_side
                .get(side)
                .and_then(Value::as_array)
                .ok_or_else(|| "hotseat fixed-group list is malformed".to_owned())?;
            let side_contract = side_inputs
                .get(side)
                .and_then(Value::as_object)
                .ok_or_else(|| "hotseat side contract is absent".to_owned())?;
            let side_coverage = side_contract
                .get("coverage")
                .and_then(Value::as_object)
                .ok_or_else(|| "hotseat side coverage is malformed".to_owned())?;
            let deployment_rows = side_coverage
                .get("deployment_row_count")
                .and_then(Value::as_u64)
                .ok_or_else(|| "hotseat deployment-row count is malformed".to_owned())?;
            let uninterpreted = side_coverage
                .get("uninterpreted_row_indexes")
                .and_then(Value::as_array)
                .ok_or_else(|| "hotseat uninterpreted-row list is malformed".to_owned())?;
            let mut row_indexes = BTreeSet::new();
            let mut previous_index = None;
            for group in side_groups {
                let item = group
                    .as_object()
                    .ok_or_else(|| "hotseat fixed-group requirement is malformed".to_owned())?;
                let id = item
                    .get("id")
                    .and_then(Value::as_str)
                    .ok_or_else(|| "hotseat fixed-group ID is malformed".to_owned())?;
                let owner = item
                    .get("side")
                    .and_then(Value::as_str)
                    .ok_or_else(|| "hotseat fixed-group side is malformed".to_owned())?;
                let pointer = item
                    .get("source_pointer")
                    .and_then(Value::as_str)
                    .ok_or_else(|| "hotseat fixed-group source pointer is malformed".to_owned())?;
                let prefix = format!("/sides/{side}/deployments/");
                let index = pointer
                    .strip_prefix(&prefix)
                    .ok_or_else(|| "hotseat fixed-group source pointer is malformed".to_owned())?
                    .parse::<u64>()
                    .map_err(|_| "hotseat fixed-group source pointer is malformed".to_owned())?;
                let expected_pointer = format!("{prefix}{index}");
                let expected_id = format!("setup.{side}.deployment.{index}.group.location");
                let is_matruh_group =
                    has_matruh_relationships && pointer == "/sides/cw/deployments/7";
                let group_unit_ids = item
                    .get("unit_ids")
                    .and_then(Value::as_array)
                    .ok_or_else(|| "hotseat fixed-group members are malformed".to_owned())?;
                let location = item
                    .get("location")
                    .and_then(Value::as_object)
                    .ok_or_else(|| "hotseat fixed-group location is malformed".to_owned())?;
                let location_id = location
                    .get("id")
                    .and_then(Value::as_str)
                    .ok_or_else(|| "hotseat fixed-group location ID is malformed".to_owned())?;
                let ignored_fields = item
                    .get("ignored_fields")
                    .and_then(Value::as_array)
                    .ok_or_else(|| "hotseat fixed-group ignored fields are malformed".to_owned())?;
                let attachments = if is_current || is_v10_legacy {
                    Some(
                        item.get("attachments")
                            .and_then(Value::as_array)
                            .ok_or_else(|| {
                                "hotseat fixed-group attachment list is malformed".to_owned()
                            })?,
                    )
                } else {
                    if item.contains_key("attachments") {
                        return Err(
                            "legacy hotseat group cannot carry opening attachments".to_owned()
                        );
                    }
                    None
                };
                let tripoli = has_matruh_relationships
                    && scenario_id == "scenario:grazianis-offensive"
                    && mode == "land-only"
                    && side == "axis"
                    && index == 24
                    && location.get("kind").and_then(Value::as_str) == Some("holding-box")
                    && location_id == "tripoli"
                    && ignored_fields.is_empty()
                    && attachments.is_some_and(Vec::is_empty)
                    && item.get("oa_members").is_some_and(|members| {
                        let units = group_unit_ids
                            .iter()
                            .filter_map(Value::as_str)
                            .map(str::to_owned)
                            .collect::<Vec<_>>();
                        units.len() == group_unit_ids.len()
                            && crate::source_setup_contract::valid_tripoli_group_members(
                                &units, members,
                            )
                    });
                let retained_hq = has_matruh_relationships
                    && scenario_id == "scenario:grazianis-offensive"
                    && mode == "land-only"
                    && location.get("kind").and_then(Value::as_str) == Some("fixed-hex")
                    && (if side == "axis" && index == 20 {
                        ignored_fields.is_empty()
                    } else {
                        ignored_fields == &[Value::from("trucks")]
                    })
                    && attachments.is_some_and(Vec::is_empty)
                    && item.get("oa_members").is_some_and(|members| {
                        let units = group_unit_ids
                            .iter()
                            .filter_map(Value::as_str)
                            .map(str::to_owned)
                            .collect::<Vec<_>>();
                        units.len() == group_unit_ids.len()
                            && crate::source_setup_contract::valid_retained_hq_members(
                                id,
                                location_id,
                                &units,
                                members,
                                crate::source_setup_contract::effective_land_mode(contract),
                            )
                    });
                if item.len()
                    != if tripoli || retained_hq {
                        8
                    } else if is_matruh_group {
                        9
                    } else if is_current || is_v10_legacy {
                        7
                    } else {
                        6
                    }
                    || id != expected_id
                    || owner != side
                    || pointer != expected_pointer
                    || index >= deployment_rows
                    || !uninterpreted.contains(&Value::from(index))
                    || !row_indexes.insert(index)
                    || previous_index.is_some_and(|previous| previous >= index)
                    || !requirement_ids.insert(id.to_owned())
                    || group_unit_ids.len() < 2
                    || location.len() != 2
                    || !(tripoli
                        || retained_hq
                        || (location.get("kind").and_then(Value::as_str) == Some("fixed-hex")
                            && is_valid_hex_id(location_id)
                            && !item.contains_key("oa_members")
                            && !crate::source_setup_contract::is_retained_hq_row(
                                scenario_id,
                                mode,
                                side,
                                index,
                            )))
                    || ignored_fields.len() > 1
                    || ignored_fields
                        .iter()
                        .any(|field| field.as_str() != Some("trucks"))
                {
                    return Err("hotseat contains an invalid fixed-group requirement".to_owned());
                }
                if is_matruh_group {
                    let expected_units = [
                        "unit:cw:selby-force-the-matruh-garrison",
                        "unit:cw:1-essex",
                        "unit:cw:1-dur-lt",
                        "unit:cw:1-sostff",
                        "unit:cw:1-buffs",
                        "unit:cw:1-hamp",
                    ];
                    let expected_relations = [
                        (
                            "unit:cw:1-essex",
                            "attached",
                            "/sides/cw/deployments/7/units/0/attached/0",
                            "/formations/3/units/12",
                            Some("unit:cw:23rd-infantry-bde-hq"),
                        ),
                        (
                            "unit:cw:1-dur-lt",
                            "attached",
                            "/sides/cw/deployments/7/units/0/attached/1",
                            "/formations/3/units/13",
                            Some("unit:cw:23rd-infantry-bde-hq"),
                        ),
                        (
                            "unit:cw:1-sostff",
                            "attached",
                            "/sides/cw/deployments/7/units/0/attached/2",
                            "/formations/7/units/4",
                            None,
                        ),
                        (
                            "unit:cw:1-buffs",
                            "assigned",
                            "/sides/cw/deployments/7/units/0/assigned/0",
                            "/formations/7/units/0",
                            None,
                        ),
                        (
                            "unit:cw:1-hamp",
                            "assigned",
                            "/sides/cw/deployments/7/units/0/assigned/1",
                            "/formations/7/units/2",
                            None,
                        ),
                    ];
                    let relationships = item
                        .get("opening_relationships")
                        .and_then(Value::as_array)
                        .ok_or_else(|| "Matruh opening relationships are malformed".to_owned())?;
                    let rule = item
                        .get("starting_attachment_rule")
                        .and_then(Value::as_object)
                        .ok_or_else(|| "Matruh attachment rule is malformed".to_owned())?;
                    if group_unit_ids
                        .iter()
                        .filter_map(Value::as_str)
                        .collect::<Vec<_>>()
                        != expected_units
                        || location_id != "D3714"
                        || ignored_fields != &[Value::String("trucks".to_owned())]
                        || relationships.len() != expected_relations.len()
                        || rule.len() != 3
                        || rule.get("reference").and_then(Value::as_str) != Some("CNA1979:4.25")
                        || rule.get("path").and_then(Value::as_str)
                            != Some("rules/70-organisation.md")
                        || !rule
                            .get("sha256")
                            .and_then(Value::as_str)
                            .is_some_and(|hash| {
                                hash.len() == 64
                                    && hash.bytes().all(|byte| {
                                        byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase()
                                    })
                            })
                    {
                        return Err(
                            "Matruh fixed-group relationship projection is invalid".to_owned()
                        );
                    }
                    for (
                        relationship,
                        (unit_id, relation_kind, scenario_pointer, oa_pointer, nominal_parent),
                    ) in relationships.iter().zip(expected_relations)
                    {
                        let relationship = relationship
                            .as_object()
                            .ok_or_else(|| "Matruh opening relationship is malformed".to_owned())?;
                        let oa_source = relationship
                            .get("oa_source")
                            .and_then(Value::as_object)
                            .ok_or_else(|| "Matruh OA source is malformed".to_owned())?;
                        let oa_parent_matches = match nominal_parent {
                            Some(parent) => {
                                relationship
                                    .get("oa_assigned_parent")
                                    .and_then(Value::as_str)
                                    == Some(parent)
                            }
                            None => relationship.get("oa_assigned_parent") == Some(&Value::Null),
                        };
                        let oa_hash_valid = oa_source
                            .get("sha256")
                            .and_then(Value::as_str)
                            .is_some_and(|hash| {
                                hash.len() == 64
                                    && hash.bytes().all(|byte| {
                                        byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase()
                                    })
                            });
                        if relationship.len() != 6
                            || relationship.get("unit_id").and_then(Value::as_str) != Some(unit_id)
                            || relationship.get("active_parent").and_then(Value::as_str)
                                != Some("unit:cw:selby-force-the-matruh-garrison")
                            || relationship
                                .get("scenario_relation")
                                .and_then(Value::as_str)
                                != Some(relation_kind)
                            || relationship
                                .get("scenario_source_pointer")
                                .and_then(Value::as_str)
                                != Some(scenario_pointer)
                            || !oa_parent_matches
                            || oa_source.len() != 3
                            || oa_source.get("path").and_then(Value::as_str)
                                != Some("data/oa/cw.json")
                            || !oa_hash_valid
                            || oa_source.get("pointer").and_then(Value::as_str) != Some(oa_pointer)
                        {
                            return Err("Matruh opening relationship source is invalid".to_owned());
                        }
                    }
                } else if item.contains_key("opening_relationships")
                    || item.contains_key("starting_attachment_rule")
                {
                    return Err(
                        "non-Matruh fixed group has unsupported opening relationships".to_owned(),
                    );
                }
                previous_index = Some(index);
                let mut member_ids = BTreeSet::new();
                for unit in group_unit_ids {
                    let unit_id = unit
                        .as_str()
                        .ok_or_else(|| "hotseat fixed-group member ID is malformed".to_owned())?;
                    if !is_valid_unit_id(unit_id)
                        || !member_ids.insert(unit_id.to_owned())
                        || !unit_ids.insert(unit_id.to_owned())
                    {
                        return Err(
                            "hotseat fixed group has an invalid or duplicate unit".to_owned()
                        );
                    }
                }
                if let Some(attachments) = attachments {
                    if attachments.len() > 1 {
                        return Err("hotseat fixed group contains too many attachments".to_owned());
                    }
                    for attachment in attachments {
                        let attachment = attachment
                            .as_object()
                            .ok_or_else(|| "hotseat opening attachment is malformed".to_owned())?;
                        let unit_id = attachment
                            .get("unit_id")
                            .and_then(Value::as_str)
                            .ok_or_else(|| "attached unit identity is malformed".to_owned())?;
                        let attached_to = attachment
                            .get("attached_to")
                            .and_then(Value::as_str)
                            .ok_or_else(|| "active attachment parent is malformed".to_owned())?;
                        let assigned_parent = attachment
                            .get("assigned_parent")
                            .and_then(Value::as_str)
                            .ok_or_else(|| "assigned parent identity is malformed".to_owned())?;
                        let scenario_pointer = attachment
                            .get("scenario_source_pointer")
                            .and_then(Value::as_str)
                            .ok_or_else(|| "scenario attachment source is malformed".to_owned())?;
                        let oa_source = attachment
                            .get("oa_source")
                            .and_then(Value::as_object)
                            .ok_or_else(|| "OA attachment source is malformed".to_owned())?;
                        let nation = unit_id
                            .strip_prefix("unit:")
                            .and_then(|value| value.split_once(':'))
                            .map(|(nation, _)| nation)
                            .ok_or_else(|| "attached unit identity is malformed".to_owned())?;
                        let oa_path = oa_source
                            .get("path")
                            .and_then(Value::as_str)
                            .ok_or_else(|| "OA attachment path is malformed".to_owned())?;
                        let oa_sha256 = oa_source
                            .get("sha256")
                            .and_then(Value::as_str)
                            .ok_or_else(|| "OA attachment digest is malformed".to_owned())?;
                        let oa_pointer = oa_source
                            .get("pointer")
                            .and_then(Value::as_str)
                            .ok_or_else(|| "OA attachment pointer is malformed".to_owned())?;
                        if attachment.len() != 5
                            || oa_source.len() != 3
                            || group_unit_ids.len() != 2
                            || group_unit_ids[0].as_str() != Some(attached_to)
                            || group_unit_ids[1].as_str() != Some(unit_id)
                            || unit_id == attached_to
                            || assigned_parent == attached_to
                            || assigned_parent == unit_id
                            || !is_valid_unit_id(unit_id)
                            || !is_valid_unit_id(attached_to)
                            || !is_valid_unit_id(assigned_parent)
                            || !member_ids.contains(unit_id)
                            || !member_ids.contains(attached_to)
                            || scenario_pointer != format!("{expected_pointer}/units/0/attached/0")
                            || oa_path != format!("data/oa/{nation}.json")
                            || !is_lower_hex(oa_sha256, 64)
                            || !is_valid_oa_attachment_pointer(oa_pointer)
                        {
                            return Err(
                                "hotseat opening attachment is invalid or ambiguous".to_owned()
                            );
                        }
                    }
                }
                expected_policy.insert(
                    (id.to_owned(), side.to_owned()),
                    vec![location_id.to_owned()],
                );
            }
        }
    }

    if is_current || is_v10_legacy || is_v9_legacy {
        let split_projection = object
            .get("first_line_truck_splits")
            .and_then(Value::as_object)
            .ok_or_else(|| "first-line truck split coverage is absent".to_owned())?;
        if split_projection.len() != 5
            || split_projection
                .get("schema_version")
                .and_then(Value::as_u64)
                != Some(1)
            || split_projection.get("kind").and_then(Value::as_str)
                != Some("direct-fixed-first-line-truck-motorisation-splits")
            || split_projection.get("complete").and_then(Value::as_bool) != Some(false)
            || split_projection
                .get("start_eligible")
                .and_then(Value::as_bool)
                != Some(false)
        {
            return Err("first-line truck split coverage is malformed".to_owned());
        }
        let allocations = split_projection
            .get("allocations")
            .and_then(Value::as_array)
            .ok_or_else(|| "first-line truck split list is malformed".to_owned())?;
        if allocations.len()
            > object
                .get("fixed_groups")
                .and_then(|groups| groups.get("by_side"))
                .and_then(Value::as_object)
                .map(|sides| {
                    sides
                        .values()
                        .filter_map(Value::as_array)
                        .map(Vec::len)
                        .sum()
                })
                .unwrap_or_default()
        {
            return Err("first-line truck split scope is unsupported".to_owned());
        }
        for allocation in allocations {
            let id = allocation
                .get("requirement_id")
                .and_then(Value::as_str)
                .ok_or_else(|| "first-line truck requirement ID is malformed".to_owned())?;
            let side = allocation
                .get("side")
                .and_then(Value::as_str)
                .ok_or_else(|| "first-line truck requirement side is malformed".to_owned())?;
            let group_id = allocation
                .get("group_id")
                .and_then(Value::as_str)
                .ok_or_else(|| "first-line truck group ID is malformed".to_owned())?;
            let location = allocation
                .get("location")
                .and_then(Value::as_str)
                .ok_or_else(|| "first-line truck location is malformed".to_owned())?;
            let values = allocation
                .get("choices")
                .and_then(Value::as_array)
                .ok_or_else(|| "first-line truck choices are malformed".to_owned())?
                .iter()
                .map(|choice| {
                    choice
                        .get("value")
                        .and_then(Value::as_str)
                        .map(str::to_owned)
                        .ok_or_else(|| "first-line truck choice is malformed".to_owned())
                })
                .collect::<Result<Vec<_>, _>>()?;
            let group = object
                .get("fixed_groups")
                .and_then(|groups| groups.get("by_side"))
                .and_then(|sides| sides.get(side))
                .and_then(Value::as_array)
                .and_then(|groups| {
                    groups.iter().find(|group| {
                        group.get("id").and_then(Value::as_str) == Some(group_id)
                            && group
                                .get("location")
                                .and_then(|location| location.get("id"))
                                .and_then(Value::as_str)
                                == Some(location)
                    })
                })
                .ok_or_else(|| "first-line truck split has no matching fixed group".to_owned())?;
            if values.len() < 2
                || values.iter().collect::<BTreeSet<_>>().len() != values.len()
                || side != "axis" && side != "cw"
                || group.get("unit_ids").and_then(Value::as_array).is_none()
                || expected_policy
                    .insert((id.to_owned(), side.to_owned()), values)
                    .is_some()
            {
                return Err("first-line truck split requirement is inconsistent".to_owned());
            }
        }
    }

    if is_current || is_v10_legacy_player_supply_groups {
        let projection = object
            .get("player_supply_groups")
            .and_then(Value::as_object)
            .ok_or_else(|| "player supply group projection is absent".to_owned())?;
        let groups = projection
            .get("groups")
            .and_then(Value::as_array)
            .ok_or_else(|| "player supply group list is malformed".to_owned())?;
        let is_target = scenario_id == "scenario:grazianis-offensive" && mode == "land-only";
        let group_schema = projection.get("schema_version").and_then(Value::as_u64);
        let legacy_groups = group_schema == Some(1)
            && projection.get("kind").and_then(Value::as_str)
                == Some("direct-together-player-supply-group-placements");
        let current_groups = group_schema == Some(2)
            && projection.get("kind").and_then(Value::as_str)
                == Some("direct-player-supply-group-placements");
        let previous_city_groups = current_groups && groups.len() == 2;
        let complete_current_groups = current_groups && matches!(groups.len(), 3..=5);
        let includes_axis_dump1 = current_groups && groups.len() >= 4;
        let includes_axis_dump2 = current_groups && groups.len() == 5;
        let expected_count = if !is_target {
            0
        } else if current_groups {
            match groups.len() {
                2..=5 => groups.len(),
                _ => usize::MAX,
            }
        } else if legacy_groups {
            1
        } else {
            usize::MAX
        };
        if projection.len() != 5
            || (!legacy_groups && !current_groups)
            || projection.get("complete").and_then(Value::as_bool) != Some(false)
            || projection.get("start_eligible").and_then(Value::as_bool) != Some(false)
            || groups.len() != expected_count
        {
            return Err("player supply group projection is malformed or Start-eligible".to_owned());
        }
        for (index, group) in groups.iter().enumerate() {
            let id = group
                .get("requirement_id")
                .and_then(Value::as_str)
                .ok_or_else(|| "player supply group requirement ID is malformed".to_owned())?;
            let owner = group
                .get("owner")
                .and_then(Value::as_str)
                .ok_or_else(|| "player supply group owner is malformed".to_owned())?;
            let pointer = group
                .get("source_pointer")
                .and_then(Value::as_str)
                .ok_or_else(|| "player supply group source pointer is malformed".to_owned())?;
            let options = group
                .get("location_options")
                .and_then(Value::as_array)
                .ok_or_else(|| "player supply group options are malformed".to_owned())?
                .iter()
                .map(|value| {
                    value
                        .as_str()
                        .map(str::to_owned)
                        .ok_or_else(|| "player supply group option is malformed".to_owned())
                })
                .collect::<Result<Vec<_>, _>>()?;
            let placement = group
                .get("placement")
                .ok_or_else(|| "player supply group placement is malformed".to_owned())?;
            let distribution_options = if current_groups {
                group
                    .get("distribution_options")
                    .and_then(Value::as_array)
                    .ok_or_else(|| "player supply group distributions are malformed".to_owned())?
                    .iter()
                    .map(|value| {
                        value.as_str().map(str::to_owned).ok_or_else(|| {
                            "player supply group distribution is malformed".to_owned()
                        })
                    })
                    .collect::<Result<Vec<_>, _>>()?
            } else {
                Vec::new()
            };
            let source = group
                .get("source")
                .and_then(Value::as_object)
                .ok_or_else(|| "player supply group source is malformed".to_owned())?;
            let rules = source
                .get("rule_references")
                .and_then(Value::as_array)
                .ok_or_else(|| "player supply group rule references are malformed".to_owned())?;
            let expected_scenario_path = format!(
                "data/scenarios/{}.json",
                scenario_id.trim_start_matches("scenario:")
            );
            let (expected_owner, expected_values, row_valid) = if pointer
                == "/abstractions/air_and_logistics/replaces/cw/supply/2"
            {
                let placement = placement.as_object();
                let placement_sheets_valid = placement.is_some_and(|placement| {
                    placement
                        .get("sheets")
                        .and_then(Value::as_array)
                        .is_some_and(|sheets| sheets.len() == 1 && sheets[0].as_str() == Some("D"))
                        && placement.len() == 3
                        && placement.get("west_of").and_then(Value::as_str) == Some("D3714")
                        && placement.get("together").and_then(Value::as_bool) == Some(true)
                });
                let valid = (legacy_groups
                    && group.as_object().map(serde_json::Map::len) == Some(9)
                    || current_groups
                        && group.as_object().map(serde_json::Map::len) == Some(10)
                        && distribution_options.is_empty())
                    && id == "setup.cw.supply.replaces.2.together-location"
                    && index == 0
                    && group.get("fuel_points").and_then(Value::as_u64) == Some(30)
                    && placement_sheets_valid
                    && options.len() >= 2
                    && rules.iter().filter_map(Value::as_str).collect::<Vec<_>>()
                        == ["CNA1979:59.2", "CNA1979:32.11", "R-189"];
                ("cw", options.clone(), valid)
            } else if pointer == "/abstractions/air_and_logistics/adds/cw/supply/1" {
                let cairo_cells = ["E1730", "E1829", "E1830", "E1930", "E1931"];
                let valid = (previous_city_groups || complete_current_groups)
                    && group.as_object().map(serde_json::Map::len) == Some(10)
                    && index == if previous_city_groups { 1 } else { 2 }
                    && id == "setup.cw.supply.adds.1.cairo-distribution"
                    && group.get("fuel_points").and_then(Value::as_u64) == Some(60)
                    && placement == &serde_json::json!({"place": "cairo"})
                    && options == cairo_cells.map(str::to_owned).to_vec()
                    && distribution_options == cairo_supply_distribution_options()
                    && rules.iter().filter_map(Value::as_str).collect::<Vec<_>>()
                        == ["CNA1979:60.92", "CNA1979:59.2", "CNA1979:32.11", "R-189"];
                ("cw", distribution_options, valid)
            } else if pointer == "/abstractions/air_and_logistics/adds/cw/supply/0" {
                let alexandria_cells = ["E3613", "E3714"];
                let valid = complete_current_groups
                    && group.as_object().map(serde_json::Map::len) == Some(10)
                    && index == 1
                    && id == "setup.cw.supply.adds.0.alexandria-distribution"
                    && group.get("fuel_points").and_then(Value::as_u64) == Some(60)
                    && placement == &serde_json::json!({"hexes": ["E3613", "E3714"]})
                    && options == alexandria_cells.map(str::to_owned).to_vec()
                    && distribution_options == alexandria_supply_distribution_options()
                    && rules.iter().filter_map(Value::as_str).collect::<Vec<_>>()
                        == ["CNA1979:60.92", "CNA1979:59.2", "CNA1979:32.11", "R-189"];
                ("cw", distribution_options, valid)
            } else if pointer == "/abstractions/air_and_logistics/replaces/axis/supply/5" {
                let valid = includes_axis_dump1
                    && group.as_object().map(serde_json::Map::len) == Some(10)
                    && index == 3
                    && id == "setup.axis.supply.replaces.5.dump1-location"
                    && group.get("fuel_points").and_then(Value::as_u64) == Some(50)
                    && placement
                        == &serde_json::json!({
                            "sheets": ["C"],
                            "not_within": {"of": "enemy-unit", "hexes": 4},
                            "region": "libya",
                            "together": true
                        })
                    && options == ["C0101".to_owned()]
                    && distribution_options.is_empty()
                    && rules.iter().filter_map(Value::as_str).collect::<Vec<_>>()
                        == ["CNA1979:60.92", "CNA1979:59.2", "CNA1979:32.11", "R-189"];
                ("axis", options.clone(), valid)
            } else if pointer == "/abstractions/air_and_logistics/replaces/axis/supply/6" {
                let valid = includes_axis_dump2
                    && group.as_object().map(serde_json::Map::len) == Some(10)
                    && index == 4
                    && id == "setup.axis.supply.replaces.6.dump2-location"
                    && group.get("fuel_points").and_then(Value::as_u64) == Some(50)
                    && placement
                        == &serde_json::json!({
                            "sheets": ["C"],
                            "not_within": {"of": "enemy-unit", "hexes": 4},
                            "region": "libya",
                            "together": true
                        })
                    && options == ["C0102".to_owned()]
                    && distribution_options.is_empty()
                    && rules.iter().filter_map(Value::as_str).collect::<Vec<_>>()
                        == ["CNA1979:60.92", "CNA1979:59.2", "CNA1979:32.11", "R-189"];
                ("axis", options.clone(), valid)
            } else {
                return Err("player supply group has an unsupported source pointer".to_owned());
            };
            let common_valid = owner == expected_owner
                && group.get("count").and_then(Value::as_u64) == Some(3)
                && group.get("ammo_points").and_then(Value::as_u64) == Some(40)
                && options.iter().all(|option| is_valid_hex_id(option))
                && options.iter().collect::<BTreeSet<_>>().len() == options.len()
                && options.windows(2).all(|pair| pair[0] < pair[1])
                && source.len() == 5
                && source.get("scenario_path").and_then(Value::as_str)
                    == Some(expected_scenario_path.as_str())
                && source.get("scenario_sha256")
                    == object.get("source").and_then(|value| value.get("sha256"))
                && source.get("map_path").and_then(Value::as_str) == Some("data/map/hexes.json")
                && source
                    .get("map_sha256")
                    .and_then(Value::as_str)
                    .is_some_and(|value| is_lower_hex(value, 64));
            if !common_valid || !row_valid {
                return Err("player supply group differs from its verified source row".to_owned());
            }
            if expected_policy
                .insert((id.to_owned(), owner.to_owned()), expected_values)
                .is_some()
            {
                return Err("player supply group duplicates a setup requirement".to_owned());
            }
        }
    }

    if is_current_with_dummy_groups {
        let projection = object
            .get("opening_dummy_supply_groups")
            .and_then(Value::as_object)
            .ok_or_else(|| "opening dummy supply projection is absent".to_owned())?;
        let groups = projection
            .get("groups")
            .and_then(Value::as_array)
            .ok_or_else(|| "opening dummy supply group list is malformed".to_owned())?;
        let target = scenario_id == "scenario:grazianis-offensive" && mode == "land-only";
        if projection.len() != 5
            || projection.get("schema_version").and_then(Value::as_u64) != Some(1)
            || projection.get("kind").and_then(Value::as_str)
                != Some("direct-player-opening-dummy-supply-groups")
            || projection.get("complete").and_then(Value::as_bool) != Some(false)
            || projection.get("start_eligible").and_then(Value::as_bool) != Some(false)
            || (target && !matches!(groups.len(), 1 | 3))
            || (!target && !groups.is_empty())
        {
            return Err(
                "opening dummy supply projection is malformed or Start-eligible".to_owned(),
            );
        }
        for group in groups {
            let group = group
                .as_object()
                .ok_or_else(|| "opening dummy supply group is malformed".to_owned())?;
            let source = group
                .get("source")
                .and_then(Value::as_object)
                .ok_or_else(|| "opening dummy supply source is malformed".to_owned())?;
            let expected_scenario_path = format!(
                "data/scenarios/{}.json",
                scenario_id.trim_start_matches("scenario:")
            );
            let source_pointer = group
                .get("source_pointer")
                .and_then(Value::as_str)
                .ok_or_else(|| "opening dummy source pointer is absent".to_owned())?;
            if groups.len() == 1
                && source_pointer != "/abstractions/air_and_logistics/replaces/cw/supply/3"
            {
                return Err(
                    "legacy opening dummy projection is not the prior Commonwealth row".to_owned(),
                );
            }
            let expected = match source_pointer {
                "/abstractions/air_and_logistics/replaces/cw/supply/3" => (
                    "setup.cw.supply.replaces.3.dummy-location",
                    "cw",
                    serde_json::json!({"sheets":["D"],"west_of":"D3714","together":true}),
                    vec!["D3613"],
                ),
                "/abstractions/air_and_logistics/replaces/axis/supply/8" => (
                    "setup.axis.supply.replaces.8.dummy-location",
                    "axis",
                    serde_json::json!({"sheets":["C"],"not_within":{"of":"enemy-unit","hexes":4},"region":"libya","together":true}),
                    vec!["C0103"],
                ),
                "/abstractions/air_and_logistics/replaces/axis/supply/9" => (
                    "setup.axis.supply.replaces.9.dummy-location",
                    "axis",
                    serde_json::json!({"sheets":["C"],"not_within":{"of":"enemy-unit","hexes":4},"region":"libya","together":true}),
                    vec!["C0104"],
                ),
                _ => return Err("opening dummy source pointer is unsupported".to_owned()),
            };
            if group.len() != 7
                || group.get("requirement_id").and_then(Value::as_str) != Some(expected.0)
                || group.get("owner").and_then(Value::as_str) != Some(expected.1)
                || group.get("count").and_then(Value::as_u64) != Some(3)
                || group.get("placement") != Some(&expected.2)
                || group
                    .get("location_options")
                    .and_then(Value::as_array)
                    .map(|options| options.iter().filter_map(Value::as_str).collect::<Vec<_>>())
                    != Some(expected.3.clone())
                || source.len() != 5
                || source.get("scenario_path").and_then(Value::as_str)
                    != Some(expected_scenario_path.as_str())
                || source.get("scenario_sha256")
                    != object.get("source").and_then(|value| value.get("sha256"))
                || source.get("map_path").and_then(Value::as_str) != Some("data/map/hexes.json")
                || !source
                    .get("map_sha256")
                    .and_then(Value::as_str)
                    .is_some_and(|value| is_lower_hex(value, 64))
                || source
                    .get("rule_references")
                    .and_then(Value::as_array)
                    .map(|rules| rules.iter().filter_map(Value::as_str).collect::<Vec<_>>())
                    != Some(vec![
                        "CNA1979:60.92",
                        "CNA1979:32.11",
                        "CNA1979:32.14",
                        "CNA1979:32.18",
                        "R-128",
                    ])
            {
                return Err(
                    "opening dummy supply group differs from its source-bound row".to_owned(),
                );
            }
            if expected_policy
                .insert(
                    (expected.0.to_owned(), expected.1.to_owned()),
                    expected.3.iter().map(|value| (*value).to_owned()).collect(),
                )
                .is_some()
            {
                return Err("opening dummy supply duplicates a setup requirement".to_owned());
            }
        }
    }

    if let Some(pool) = contract.get("axis_free_placements") {
        let cells = vec!["source-free-pool".to_owned()];
        for r in pool["requirements"].as_array().expect("verified roster") {
            if !unit_ids.insert(r["unit_id"].as_str().unwrap().to_owned())
                || expected_policy
                    .insert(
                        (r["id"].as_str().unwrap().to_owned(), "axis".to_owned()),
                        cells.clone(),
                    )
                    .is_some()
            {
                return Err("duplicate free placement identity".to_owned());
            }
        }
    }
    if let Some(pool) = contract.get("cw_free_placements") {
        let cells = vec!["source-free-pool".to_owned()];
        for r in pool["requirements"].as_array().expect("verified roster") {
            if !unit_ids.insert(r["unit_id"].as_str().unwrap().to_owned())
                || expected_policy
                    .insert(
                        (r["id"].as_str().unwrap().to_owned(), "cw".to_owned()),
                        cells.clone(),
                    )
                    .is_some()
            {
                return Err("duplicate free placement identity".to_owned());
            }
        }
    }
    if let Some(group) = contract.get("saharan_opening_placement") {
        for member in group["members"].as_array().unwrap() {
            if !unit_ids.insert(member["unit_id"].as_str().unwrap().to_owned()) {
                return Err("duplicate Saharan placement identity".to_owned());
            }
        }
        if expected_policy
            .insert(
                (group["id"].as_str().unwrap().to_owned(), "axis".to_owned()),
                group["locations"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|c| c.as_str().unwrap().to_owned())
                    .collect(),
            )
            .is_some()
        {
            return Err("duplicate Saharan placement requirement".to_owned());
        }
    }
    if let Some(pool) = contract.get("cairo_opening_placements") {
        for group in pool["groups"].as_array().unwrap() {
            for member in group["members"].as_array().unwrap() {
                if !unit_ids.insert(member["unit_id"].as_str().unwrap().to_owned()) {
                    return Err("duplicate Cairo placement identity".to_owned());
                }
            }
            if expected_policy
                .insert(
                    (group["id"].as_str().unwrap().to_owned(), "cw".to_owned()),
                    group["locations"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|c| c.as_str().unwrap().to_owned())
                        .collect(),
                )
                .is_some()
            {
                return Err("duplicate Cairo placement requirement".to_owned());
            }
        }
    }
    if let Some(pool) = contract.get("alexandria_opening_placements") {
        for member in pool["group"]["members"].as_array().unwrap() {
            if !unit_ids.insert(member["unit_id"].as_str().unwrap().to_owned()) {
                return Err("duplicate Alexandria placement identity".to_owned());
            }
        }
        for key in ["group", "marker"] {
            let item = &pool[key];
            if expected_policy
                .insert(
                    (item["id"].as_str().unwrap().to_owned(), "cw".to_owned()),
                    item["locations"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|c| c.as_str().unwrap().to_owned())
                        .collect(),
                )
                .is_some()
            {
                return Err("duplicate Alexandria placement requirement".to_owned());
            }
        }
    }
    if let Some(pool) = contract.get("supplemental_fixed_rosters") {
        for side in ["axis", "cw"] {
            for group in pool["by_side"][side].as_array().unwrap() {
                for member in group["members"].as_array().unwrap() {
                    if !unit_ids.insert(member["unit_id"].as_str().unwrap().to_owned()) {
                        return Err("duplicate supplemental roster identity".to_owned());
                    }
                }
                let base_key = (
                    group["base_requirement_id"].as_str().unwrap().to_owned(),
                    side.to_owned(),
                );
                let values = vec![group["location"].as_str().unwrap().to_owned()];
                if expected_policy.get(&base_key) != Some(&values)
                    || expected_policy
                        .insert(
                            (group["id"].as_str().unwrap().to_owned(), side.to_owned()),
                            values,
                        )
                        .is_some()
                {
                    return Err("supplemental roster base or requirement differs".to_owned());
                }
            }
        }
    }
    if let Some(pool) = contract.get("opening_toe") {
        let mut toe_ids = BTreeSet::new();
        for side in ["axis", "cw"] {
            for row in pool["by_side"][side].as_array().unwrap() {
                let id = row["unit_id"].as_str().unwrap();
                let req = row["requirement_id"].as_str().unwrap();
                if !toe_ids.insert(id.to_owned())
                    || !unit_ids.contains(id)
                    || !expected_policy.contains_key(&(req.to_owned(), side.to_owned()))
                {
                    return Err("opening TOE identity or placement requirement differs".to_owned());
                }
            }
        }
        if toe_ids.len()
            != if crate::source_setup_contract::effective_land_mode(contract) {
                276
            } else {
                285
            }
        {
            return Err("opening TOE roster differs".to_owned());
        }
    }
    if let Some(pool) = contract.get("opening_toe_refinements") {
        let mut ids = BTreeSet::new();
        for side in ["axis", "cw"] {
            for row in pool["by_side"][side].as_array().unwrap() {
                let id = row["unit_id"].as_str().unwrap();
                let req = row["requirement_id"].as_str().unwrap();
                let prior = contract["opening_toe"]["by_side"][side]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|r| r["unit_id"] == id);
                if !ids.insert(id.to_owned())
                    || !expected_policy.contains_key(&(req.to_owned(), side.to_owned()))
                    || !prior.is_some_and(|p| {
                        p["requirement_id"] == req
                            && p["current_toe_points"].is_null()
                            && p["printed_maximum_toe"] == row["printed_maximum_toe"]
                    })
                {
                    return Err(
                        "TOE refinement does not match prior unresolved placement evidence"
                            .to_owned(),
                    );
                }
            }
        }
    }
    if let Some(pool) = contract.get("opening_motorisation") {
        for row in pool["by_side"]["cw"].as_array().unwrap() {
            let base = (
                row["base_requirement_id"].as_str().unwrap().to_owned(),
                "cw".to_owned(),
            );
            let values = vec![row["location"].as_str().unwrap().to_owned()];
            if expected_policy.get(&base) != Some(&values)
                || expected_policy
                    .insert(
                        (row["id"].as_str().unwrap().to_owned(), "cw".to_owned()),
                        values,
                    )
                    .is_some()
            {
                return Err("motorisation placement prerequisite differs".to_owned());
            }
        }
    }
    if let Some(pool) = contract.get("opening_motorisation_distributions") {
        for side in ["axis", "cw"] {
            for row in pool["by_side"][side].as_array().unwrap() {
                for p in row["prerequisites"].as_array().unwrap() {
                    if expected_policy.get(&(p["id"].as_str().unwrap().to_owned(), side.to_owned()))
                        != Some(&vec![p["value"].as_str().unwrap().to_owned()])
                    {
                        return Err("motorisation distribution prerequisite differs".to_owned());
                    }
                }
                if expected_policy
                    .insert(
                        (row["id"].as_str().unwrap().to_owned(), side.to_owned()),
                        vec!["source-allocation-pool".to_owned()],
                    )
                    .is_some()
                {
                    return Err("duplicate motorisation distribution".to_owned());
                }
            }
        }
    }
    if let Some(pool) = contract.get("remaining_motorisation_distributions") {
        for side in ["axis", "cw"] {
            for row in pool["by_side"][side].as_array().unwrap() {
                for p in row["prerequisites"].as_array().unwrap() {
                    let expected = if p["recorded"] == true {
                        vec!["source-allocation-pool".to_owned()]
                    } else if let Some(values) = p["values"].as_array() {
                        values
                            .iter()
                            .map(|v| v.as_str().unwrap().to_owned())
                            .collect()
                    } else {
                        vec![p["value"].as_str().unwrap().to_owned()]
                    };
                    if expected_policy.get(&(p["id"].as_str().unwrap().to_owned(), side.to_owned()))
                        != Some(&expected)
                    {
                        return Err("remaining motorisation prerequisite differs".to_owned());
                    }
                }
                if expected_policy
                    .insert(
                        (row["id"].as_str().unwrap().to_owned(), side.to_owned()),
                        vec!["source-allocation-pool".to_owned()],
                    )
                    .is_some()
                {
                    return Err("duplicate remaining motorisation distribution".to_owned());
                }
            }
        }
    }
    if let Some(pool) = contract.get("unattached_motorisation_pools") {
        for side in ["axis", "cw"] {
            for row in pool["by_side"][side].as_array().unwrap() {
                if expected_policy
                    .insert(
                        (row["id"].as_str().unwrap().to_owned(), side.to_owned()),
                        vec!["source-unattached-pool".to_owned()],
                    )
                    .is_some()
                {
                    return Err("duplicate unattached motorisation pool".to_owned());
                }
            }
        }
    }
    if let Some(pool) = contract.get("opening_completion") {
        for side in ["axis", "cw"] {
            let row = &pool["by_side"][side];
            for d in row["deployment_rows"].as_array().unwrap() {
                if !d["requirements"].as_array().unwrap().iter().all(|id| {
                    expected_policy
                        .contains_key(&(id.as_str().unwrap().to_owned(), side.to_owned()))
                }) {
                    return Err("opening census has unknown placement requirement".to_owned());
                }
            }
            for id in row["cargo"]["prerequisites"].as_array().unwrap() {
                if !expected_policy
                    .contains_key(&(id.as_str().unwrap().to_owned(), side.to_owned()))
                {
                    return Err("cargo prerequisite not verified".to_owned());
                }
            }
            for key in ["cargo", "repair"] {
                let r = &row[key];
                if expected_policy
                    .insert(
                        (r["id"].as_str().unwrap().to_owned(), side.to_owned()),
                        vec![r["value"].as_str().unwrap().to_owned()],
                    )
                    .is_some()
                {
                    return Err("duplicate completion requirement".to_owned());
                }
            }
        }
    }
    if let Some(pool) = contract.get("opening_fleet")
        && expected_policy
            .insert(
                (pool["id"].as_str().unwrap().to_owned(), "cw".to_owned()),
                pool["choices"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| v.as_str().unwrap().to_owned())
                    .collect(),
            )
            .is_some()
    {
        return Err("duplicate opening fleet requirement".to_owned());
    }
    if let Some(pool) = contract.get("opening_unit_registry") {
        for side in ["axis", "cw"] {
            let base = contract["opening_toe"]["by_side"][side].as_array().unwrap();
            let rows: Vec<OpeningUnitRosterRow> =
                serde_json::from_value(pool["by_side"][side].clone()).map_err(|e| e.to_string())?;
            if rows.len() != base.len() {
                return Err("opening registry roster differs".to_owned());
            }
            for (row, prior) in rows.iter().zip(base) {
                let values = expected_policy
                    .get(&(row.requirement_id.clone(), side.to_owned()))
                    .ok_or("opening registry placement not verified")?;
                if prior["unit_id"] != row.unit_id
                    || prior["requirement_id"] != row.requirement_id
                    || row.nation != if side == "axis" { "it" } else { "cw" }
                    || (matches!(row.location_kind, OpeningRegistryLocationKind::HoldingBox)
                        != values.iter().any(|v| v == "tripoli" || v == "tripolitania"))
                {
                    return Err("opening registry identity or location kind differs".to_owned());
                }
            }
        }
    }
    if let Some(pool) = contract.get("opening_organisation") {
        for side in ["axis", "cw"] {
            let row = &pool["by_side"][side];
            let expected = contract["opening_unit_registry"]["by_side"][side]
                .as_array()
                .unwrap();
            let rows: Vec<OpeningOrganisationRow> =
                serde_json::from_value(row["rows"].clone()).map_err(|e| e.to_string())?;
            if rows.len() != expected.len()
                || rows
                    .iter()
                    .zip(expected)
                    .any(|(r, e)| r.unit_id != e["unit_id"])
            {
                return Err("organisation roster differs".to_owned());
            }
            for id in row["prerequisites"].as_array().unwrap() {
                if !expected_policy
                    .contains_key(&(id.as_str().unwrap().to_owned(), side.to_owned()))
                {
                    return Err("organisation placement prerequisite differs".to_owned());
                }
            }
            if expected_policy
                .insert(
                    (row["id"].as_str().unwrap().to_owned(), side.to_owned()),
                    vec![row["value"].as_str().unwrap().to_owned()],
                )
                .is_some()
            {
                return Err("duplicate organisation requirement".to_owned());
            }
        }
    }
    for requirement in policy_requirements {
        let key = (
            requirement.id.as_str().to_owned(),
            requirement.owner.as_str().to_owned(),
        );
        let Some(mut expected_values) = expected_policy.remove(&key) else {
            return Err("session policy contains an unverified hotseat requirement".to_owned());
        };
        expected_values.sort();
        let actual_values = requirement
            .allowed_values
            .iter()
            .map(|value| value.as_str().to_owned())
            .collect::<Vec<_>>();
        if actual_values != expected_values {
            return Err("session policy differs from its verified hotseat requirement".to_owned());
        }
    }
    if !expected_policy.is_empty() {
        return Err("session policy omits a verified hotseat requirement".to_owned());
    }

    let digest = object
        .get("contract_sha256")
        .and_then(Value::as_str)
        .filter(|value| is_lower_hex(value, 64))
        .ok_or_else(|| "hotseat contract digest is malformed".to_owned())?;
    let mut unsigned = contract.clone();
    unsigned
        .as_object_mut()
        .ok_or_else(|| "hotseat contract must be an object".to_owned())?
        .remove("contract_sha256");
    let recomputed = canonical_state_hash(&unsigned).map_err(|error| error.to_string())?;
    if recomputed.strip_prefix("sha256:") != Some(digest) {
        return Err("hotseat contract digest does not match its content".to_owned());
    }
    Ok(())
}

fn is_lower_hex(value: &str, length: usize) -> bool {
    value.len() == length
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn is_valid_oa_attachment_pointer(value: &str) -> bool {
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

fn is_valid_hex_id(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 5
        && (matches!(bytes[0], b'A'..=b'E') || bytes[0] == b'M')
        && bytes[1..].iter().all(u8::is_ascii_digit)
}

/// Construct an in-memory version-zero store for the caller's synthetic policy.
pub fn new_session_store(
    policy: &SessionPolicy,
) -> Result<EventStore<SessionState>, EventLogError> {
    EventStore::new(
        SessionState::new(policy.clone())?,
        policy.bundle_identity()?,
    )
}

/// Re-open the latest file-backed generation by replaying it under the same
/// immutable policy supplied at initialization.
pub fn load_session_store(
    repository: &crate::FileSaveRepository,
    policy: &SessionPolicy,
) -> Result<(DurableEventStore<SessionState>, crate::CommittedSnapshot), Box<dyn Error>> {
    let bundle = policy.bundle_identity()?;
    let snapshot = repository.load_latest_json()?;
    let event_store = load_session_state(snapshot.json(), &bundle, policy)?;
    let durable = DurableEventStore::new(repository.clone(), event_store)?;
    Ok((durable, snapshot))
}

#[cfg(test)]
mod player_supply_distribution_tests {
    use super::{parse_player_supply_distribution, supply_capacity_allows};
    use serde_json::Value;

    #[test]
    fn city_distribution_requires_exact_count_and_known_distinct_cells() {
        let allowed = ["E1730", "E1829", "E1830", "E1930", "E1931"]
            .into_iter()
            .map(Value::from)
            .collect::<Vec<_>>();
        let distribution = parse_player_supply_distribution("E1730x2.E1829x1", &allowed, 3)
            .expect("canonical distribution uses two verified city cells");
        assert_eq!(distribution.len(), 2);
        assert!(parse_player_supply_distribution("E1730x4", &allowed, 3).is_err());
        assert!(parse_player_supply_distribution("E1730x2.E1730x1", &allowed, 3).is_err());
        assert!(parse_player_supply_distribution("E1730x2.E1831x1", &allowed, 3).is_err());
        assert!(parse_player_supply_distribution("E1829x1.E1730x2", &allowed, 3).is_err());
    }

    #[test]
    fn city_distribution_obeys_the_five_counter_major_city_cap() {
        assert!(supply_capacity_allows(2, 3, 5));
        assert!(!supply_capacity_allows(3, 3, 5));
        assert!(!supply_capacity_allows(u32::MAX, 1, 5));
    }
}
