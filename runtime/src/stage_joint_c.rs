//! Completion protocol for a controlled, fully scoped joint organisation phase.
use crate::{
    stage_cursor::StagePhase,
    stage_organisation::{OrganisationCommand, OrganisationState},
    stage_weather::{OperationsStage, Side},
};
use cna_clock::entities::HexId;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};
pub const FINISH_SEGMENT_EVENT: &str = "land.stage-finish-organisation-segment";
pub const TRAINING_EVENT: &str = "land.stage-declare-training";
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum OrganisationSegment {
    Reorganisation,
    Construction,
    Training,
}
impl OrganisationSegment {
    fn index(self) -> usize {
        match self {
            Self::Reorganisation => 0,
            Self::Construction => 1,
            Self::Training => 2,
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MandatoryWork {
    VerifiedNone,
    Due,
    Unknown,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SideWork {
    pub reorganisation: MandatoryWork,
    pub construction: MandatoryWork,
    pub training: MandatoryWork,
}
impl SideWork {
    fn get(&self, s: OrganisationSegment) -> MandatoryWork {
        match s {
            OrganisationSegment::Reorganisation => self.reorganisation,
            OrganisationSegment::Construction => self.construction,
            OrganisationSegment::Training => self.training,
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MoraleProfile {
    pub current: i8,
    pub ceiling: i8,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ControlledJointInventory {
    pub axis: SideWork,
    pub cw: SideWork,
    /// Trusted current basic morale and assigned ceiling for precisely the
    /// controlled CW student brigade and/or instructor infantry battalion.
    pub morale: BTreeMap<String, MoraleProfile>,
}
impl ControlledJointInventory {
    fn work(&self, side: Side, seg: OrganisationSegment) -> MandatoryWork {
        match side {
            Side::Axis => &self.axis,
            Side::Cw => &self.cw,
        }
        .get(seg)
    }
}
pub(crate) struct JointAuthority {
    inventory: ControlledJointInventory,
    cairo: BTreeSet<HexId>,
}
impl JointAuthority {
    pub(crate) fn new(
        inventory: ControlledJointInventory,
        org: &OrganisationState,
    ) -> Result<Self, String> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../vendor/cna");
        crate::map_geometry::source_bytes(
            &root,
            "rules/20-sequence-of-play.md",
            "ea81b728909089c17aa60c1f5477a2dcfb84dd9bcc2e2c92971c732202f29acb",
        )?;
        crate::map_geometry::source_bytes(
            &root,
            "rules/10-units-and-state.md",
            "09362ea60871dbcd933f735f21b4fc4d136e488cf9e4f9eed507cfb4a9e44c78",
        )?;
        let places = crate::map_geometry::source_bytes(
            &root,
            "data/map/places.json",
            "87b000f6c57d276698ce31ea8346c674333a330df50d9c7496ab8b73eff0ce95",
        )?;
        let value: serde_json::Value =
            serde_json::from_slice(&places).map_err(|e| e.to_string())?;
        let city = value["places"]
            .as_array()
            .or_else(|| value["rows"].as_array())
            .and_then(|v| {
                v.iter()
                    .find(|v| v["id"] == "cairo" && v["kind"] == "major-city")
            })
            .ok_or("missing Cairo source place")?;
        let cairo: BTreeSet<HexId> =
            serde_json::from_value(city["hexes"].clone()).map_err(|e| e.to_string())?;
        if cairo.len() != 5 {
            return Err("unexpected Cairo source extent".into());
        }
        for (id, m) in &inventory.morale {
            if !(-3..=3).contains(&m.current)
                || !(-3..=3).contains(&m.ceiling)
                || m.current > m.ceiling
                || !org.board().formations.iter().any(|f| {
                    f.owner == Side::Cw
                        && (f.parent == *id || f.children.iter().any(|c| c.id == *id))
                })
            {
                return Err("invalid controlled morale profile".into());
            }
        }
        Ok(Self { inventory, cairo })
    }
    fn ready(&self, side: Side, seg: OrganisationSegment) -> bool {
        self.inventory.work(side, seg) == MandatoryWork::VerifiedNone
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JointCState {
    completed_axis: [bool; 3],
    completed_cw: [bool; 3],
    /// Student formation -> distinct detached instructor battalion. Stage
    /// declaration only, not a completed-stage or morale increase.
    training: BTreeMap<String, String>,
}
impl JointCState {
    pub(crate) fn new() -> Self {
        Self {
            completed_axis: [false; 3],
            completed_cw: [false; 3],
            training: BTreeMap::new(),
        }
    }
    pub fn completed(&self, side: Side, seg: OrganisationSegment) -> bool {
        (match side {
            Side::Axis => self.completed_axis,
            Side::Cw => self.completed_cw,
        })[seg.index()]
    }
    pub fn all_complete(&self) -> bool {
        self.completed_axis
            .iter()
            .chain(&self.completed_cw)
            .all(|x| *x)
    }
    pub fn training(&self) -> &BTreeMap<String, String> {
        &self.training
    }
    pub fn in_training(&self, id: &str, org: &OrganisationState) -> bool {
        self.training.iter().any(|(student, instructor)| {
            student == id || instructor == id || org.assigned_parent(id) == Some(student.as_str())
        })
    }
    pub(crate) fn may_organise(
        &self,
        c: &OrganisationCommand,
        org: &OrganisationState,
    ) -> Result<(), String> {
        if self.completed(c.actor, OrganisationSegment::Reorganisation)
            || self.in_training(&c.parent, org)
            || self.in_training(&c.child, org)
        {
            return Err("organisation segment closed or training participant locked".into());
        }
        Ok(())
    }
    pub(crate) fn finish(
        &mut self,
        a: &JointAuthority,
        c: &FinishSegmentCommand,
    ) -> Result<(), String> {
        if self.completed(c.actor, c.segment) || !a.ready(c.actor, c.segment) {
            return Err("segment already completed or mandatory work unresolved".into());
        }
        (match c.actor {
            Side::Axis => &mut self.completed_axis,
            Side::Cw => &mut self.completed_cw,
        })[c.segment.index()] = true;
        Ok(())
    }
    fn verify_training(
        a: &JointAuthority,
        org: &OrganisationState,
        student: &str,
        instructor: &str,
    ) -> Result<(), String> {
        let f = org
            .board()
            .formations
            .iter()
            .find(|f| f.owner == Side::Cw && f.parent == student)
            .ok_or("unknown CW trainee brigade")?;
        let (ifrm, i) = org
            .board()
            .formations
            .iter()
            .filter(|x| x.owner == Side::Cw)
            .find_map(|x| {
                x.children
                    .iter()
                    .find(|i| i.id == instructor)
                    .map(|i| (x, i))
            })
            .ok_or("unknown CW instructor battalion")?;
        let sm = a
            .inventory
            .morale
            .get(student)
            .ok_or("unknown trainee morale")?;
        let im = a
            .inventory
            .morale
            .get(instructor)
            .ok_or("unknown instructor morale")?;
        if student == ifrm.parent
            || !a.cairo.contains(&f.hex)
            || i.hex != f.hex
            || i.attached
            || !i.ordinary_eligible
            || !f.ordinary_eligible
            || sm.current >= sm.ceiling
            || im.current != im.ceiling
            || i.current_toe == 0
            || u64::from(i.current_toe) * 4 < u64::from(i.max_toe)
            || org.spent_quarters(student) != Some(0)
            || org.spent_quarters(instructor) != Some(0)
            || f.children.iter().any(|c| {
                !c.attached || !c.ordinary_eligible || org.spent_quarters(&c.id) != Some(0)
            })
        {
            return Err("training location, strength, morale, attachment or CP ineligible".into());
        }
        Ok(())
    }
    pub(crate) fn declare_training(
        &mut self,
        a: &JointAuthority,
        org: &OrganisationState,
        c: &TrainingCommand,
    ) -> Result<(), String> {
        if c.actor != Side::Cw
            || self.completed(c.actor, OrganisationSegment::Training)
            || !a.ready(c.actor, OrganisationSegment::Training)
            || self.in_training(&c.student, org)
            || self.in_training(&c.instructor, org)
        {
            return Err("training unavailable, closed or participant already committed".into());
        }
        Self::verify_training(a, org, &c.student, &c.instructor)?;
        self.training
            .insert(c.student.clone(), c.instructor.clone());
        Ok(())
    }
    pub(crate) fn validate(
        &self,
        a: &JointAuthority,
        org: &OrganisationState,
    ) -> Result<(), String> {
        for side in [Side::Axis, Side::Cw] {
            for seg in [
                OrganisationSegment::Reorganisation,
                OrganisationSegment::Construction,
                OrganisationSegment::Training,
            ] {
                if self.completed(side, seg) && !a.ready(side, seg) {
                    return Err("completed unresolved segment".into());
                }
            }
        }
        let mut instructors = BTreeSet::new();
        for (s, i) in &self.training {
            if !a.ready(Side::Cw, OrganisationSegment::Training) || !instructors.insert(i) {
                return Err("duplicate or unsupported training declaration".into());
            }
            Self::verify_training(a, org, s, i)?;
        }
        Ok(())
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FinishSegmentCommand {
    pub actor: Side,
    pub stage: OperationsStage,
    pub phase: StagePhase,
    pub segment: OrganisationSegment,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrainingCommand {
    pub actor: Side,
    pub stage: OperationsStage,
    pub phase: StagePhase,
    pub student: String,
    pub instructor: String,
}
