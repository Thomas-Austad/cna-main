//! Source-bound controlled GT1 OS3 reinforcement presence in D. Does not
//! resolve convoy cargo, active attachment, tactical readiness or phase D.
use crate::{
    map_geometry::{MapGraph, Terrain},
    schedule_application::SchedulePosition,
    stage_cursor::StagePhase,
    stage_organisation::OrganisationState,
    stage_weather::{OperationsStage, Side},
};
use cna_clock::entities::HexId;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};
pub const ARRIVAL_EVENT: &str = "land.stage-source-reinforcement";
pub const POLISH_SCHEDULE_ID: &str = "reinforcement-schedule:row-0001";
const HQ: &str = "unit:cw:polish-hq";
const PINS: [(&str, &str); 10] = [
    (
        "rules/70-organisation.md",
        "c419c2b70315d688dc18a1206308f40738d09823f25954d6ba4995e173c947e9",
    ),
    (
        "rules/10-units-and-state.md",
        "09362ea60871dbcd933f735f21b4fc4d136e488cf9e4f9eed507cfb4a9e44c78",
    ),
    (
        "rulings/R-100.md",
        "4dcf182a9985cfc7d38d506efbaf75875a3a0cdbd90fadd01282101a83580b41",
    ),
    (
        "data/tables/reinforcement-schedule.json",
        "7b7a2a055babb0d6efe81730e0bba8a79a1c75aa4822a09d68bbe24fc90285a4",
    ),
    (
        "data/oa/cw.json",
        "456fce8a1e2917cb3ad2488ba8cde5f5f418a8bd08190fdf0e25c70202fdebe2",
    ),
    (
        "data/tables/unit-characteristics.json",
        "1bdba3d7b82ed934cd42af8414a451c06f7dd05fe6f20bbb8d3f5d4eba691a44",
    ),
    (
        "data/tables/weapon-systems.json",
        "1d42754e43dba22328753ef449a895236fcbf08210a0fbc9646ee2b56e600dbe",
    ),
    (
        "data/tables/formation-organisation.json",
        "6089e800c8faec94acc4f7ff62958e21f5f801db14b5d1d1e2a6c29de62ea9c4",
    ),
    (
        "data/tables/stacking-point-values.json",
        "3c67dea2606d2b07973842894ab6d90885369724940b561fce7ac8f66869ffd9",
    ),
    (
        "data/map/places.json",
        "87b000f6c57d276698ce31ea8346c674333a330df50d9c7496ab8b73eff0ce95",
    ),
];
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ControlledArrivalInventory {
    /// Trusted complete pre-arrival identity census, including counters not
    /// individually modeled in fixed stack aggregates. No client input.
    pub present_ids: BTreeSet<String>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "basis", rename_all = "kebab-case", deny_unknown_fields)]
pub enum ArrivalToe {
    Numeric { points: u32 },
    ExplicitWeapon { weapon_id: String, points: u32 },
    Unknown { reason: String },
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AttachmentEvidence {
    Unresolved,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArrivedCounter {
    pub id: String,
    pub nominal_assigned_parent: Option<String>,
    pub id_code: String,
    pub printed_cpa: u32,
    pub printed_max_toe: Option<u32>,
    pub current_toe: ArrivalToe,
    pub physical_attachment: AttachmentEvidence,
    pub effective_cpa: Option<u32>,
    pub first_hex_cp_spent: u32,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReinforcementReceipt {
    pub schedule_id: String,
    pub due: SchedulePosition,
    pub owner: Side,
    pub hex: HexId,
    pub counters: Vec<ArrivedCounter>,
    pub formation_current_morale: i8,
    pub formation_morale_ceiling: i8,
    pub printed_formation_sp: u32,
    pub conservative_reserved_sp: u32,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArrivalCommand {
    pub actor: Side,
    pub stage: OperationsStage,
    pub phase: StagePhase,
    pub schedule_id: String,
    pub hex: HexId,
}
pub(crate) struct ArrivalAuthority {
    inventory: ControlledArrivalInventory,
    template: ReinforcementReceipt,
    destinations: BTreeMap<HexId, u32>,
}
fn rows(v: &Value) -> Result<&Vec<Value>, String> {
    v["rows"].as_array().ok_or("missing source rows".into())
}
fn as_u32(v: &Value) -> Option<u32> {
    v.as_u64().and_then(|n| u32::try_from(n).ok())
}
fn string(v: &Value) -> Result<String, String> {
    v.as_str()
        .map(str::to_owned)
        .ok_or("missing source string".into())
}
impl ArrivalAuthority {
    pub(crate) fn new(
        inventory: ControlledArrivalInventory,
        org: &OrganisationState,
    ) -> Result<Self, String> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../vendor/cna");
        let mut bytes = Vec::new();
        for (path, pin) in PINS {
            bytes.push(crate::map_geometry::source_bytes(&root, path, pin)?);
        }
        let data = |index: usize| -> Result<Value, String> {
            serde_json::from_slice(&bytes[index]).map_err(|e| e.to_string())
        };
        let schedule = data(3)?;
        let row = rows(&schedule)?.first().ok_or("missing source arrival")?;
        if row["side"] != "cw"
            || row["game_turn"] != 1
            || row["opstage"] != 3
            || row["kind"] != "arrives"
            || row["units"] != serde_json::json!([HQ])
            || row.get("hq_only").is_some()
            || row.get("less").is_some()
        {
            return Err("unexpected reinforcement row".into());
        }
        let oa = data(4)?;
        let formation = oa["formations"]
            .as_array()
            .and_then(|f| f.iter().find(|f| f["id"] == "polish-carpathian-bde"))
            .ok_or("missing Polish OA")?;
        let units = formation["units"].as_array().ok_or("missing OA roster")?;
        let expected: BTreeSet<&str> = [
            HQ,
            "unit:cw:1-pol",
            "unit:cw:2-pol",
            "unit:cw:3-pol",
            "unit:cw:kopanski-mg",
            "unit:cw:1-polcv",
            "unit:cw:1-pol-at",
            "unit:cw:1-pol-arty",
        ]
        .into_iter()
        .collect();
        if units.len() != 8
            || units
                .iter()
                .filter_map(|u| u["id"].as_str())
                .collect::<BTreeSet<_>>()
                != expected
            || formation["basic_morale"] != 1
            || formation["basic_morale_alt"] != -1
        {
            return Err("unexpected source OA roster/morale".into());
        }
        let chars = data(5)?;
        let weapons = data(6)?;
        let forms = data(7)?;
        let stacks = data(8)?;
        let row = rows(&forms)?
            .iter()
            .find(|r| r["nation"] == "cw" && r["parent"] == "infantry-brigade-3sp")
            .ok_or("missing 3SP brigade chart")?;
        if row["sp"] != 3 {
            return Err("unexpected Polish parent stacking chart".into());
        }
        let mut upper = 3u32;
        let mut counters = Vec::new();
        for u in units {
            let id = string(&u["id"])?;
            if u["arrives"] != serde_json::json!({"game_turn":1,"opstage":3})
                || (id == HQ
                    && (!u["parent"].is_null() || u["organisation"] != "infantry-brigade-3sp"))
                || (id != HQ && u["parent"] != HQ)
            {
                return Err("unexpected OA arrival or paper relationship".into());
            }
            let code = string(&u["id_code"])?;
            let ch = rows(&chars)?
                .iter()
                .find(|r| r["nation"] == "cw" && r["id_code"] == code)
                .ok_or("missing characteristics")?;
            let max = as_u32(&ch["max_toe"]);
            let printed_cpa = as_u32(&ch["cpa"]).ok_or("unverified printed CPA")?;
            let toe = u["toe"].as_array().ok_or("missing OA TOE")?;
            let current_toe = match (u["toe_mark"].as_str(), toe.as_slice(), max) {
                (Some("N"), [], Some(n)) if n > 0 => ArrivalToe::Numeric { points: n },
                (Some("N"), [], None) if id == HQ => ArrivalToe::Unknown {
                    reason: "HQ has no numeric printed maximum or explicit own component".into(),
                },
                (Some("U@1"), [], Some(n)) if n >= 1 => ArrivalToe::Numeric { points: 1 },
                (None, [entry], Some(n)) => {
                    let name = string(&entry["weapon"])?;
                    let weapon_id = string(&weapons["oa_names"]["cw"][&name])?;
                    if !rows(&weapons)?
                        .iter()
                        .any(|r| r["id"] == weapon_id && r["nation"] == "cw")
                    {
                        return Err("unverified weapon mapping".into());
                    }
                    let points = as_u32(&entry["points"])
                        .filter(|p| *p > 0 && *p <= n)
                        .ok_or("invalid explicit arrival strength")?;
                    ArrivalToe::ExplicitWeapon { weapon_id, points }
                }
                _ => return Err("unproved Polish arrival TOE".into()),
            };
            if id != HQ {
                let equivalent = string(&ch["equivalent"])?;
                let sp = rows(&stacks)?
                    .iter()
                    .find(|r| r["equivalent"] == equivalent)
                    .and_then(|r| as_u32(&r["sp"]))
                    .ok_or("unverified child SP")?;
                upper = upper.checked_add(sp).ok_or("stack bound overflow")?;
            }
            counters.push(ArrivedCounter {
                id,
                nominal_assigned_parent: u["parent"].as_str().map(str::to_owned),
                id_code: code,
                printed_cpa,
                printed_max_toe: max,
                current_toe,
                physical_attachment: AttachmentEvidence::Unresolved,
                effective_cpa: None,
                first_hex_cp_spent: 0,
            });
        }
        if upper != 8 {
            return Err("unexpected conservative arrival stacking bound".into());
        }
        for id in org
            .board()
            .formations
            .iter()
            .flat_map(|f| std::iter::once(&f.parent).chain(f.children.iter().map(|c| &c.id)))
        {
            if !inventory.present_ids.contains(id) {
                return Err("incomplete trusted existing identity census".into());
            }
        }
        if inventory
            .present_ids
            .iter()
            .any(|id| id.is_empty() || id.trim() != id)
        {
            return Err("invalid prior identity".into());
        }
        let places = data(9)?;
        let city = places["places"]
            .as_array()
            .and_then(|p| {
                p.iter()
                    .find(|p| p["id"] == "cairo" && p["kind"] == "major-city")
            })
            .ok_or("missing Cairo source")?;
        let hexes: Vec<HexId> =
            serde_json::from_value(city["hexes"].clone()).map_err(|e| e.to_string())?;
        let graph = MapGraph::load_checkout()?;
        let mut destinations = BTreeMap::new();
        for h in hexes {
            if graph
                .hex(&h)
                .is_none_or(|cell| cell.terrain != Terrain::MajorCity)
                || graph.stack_ceiling(&h) != Some(8)
            {
                return Err("unverified Cairo capacity".into());
            }
            destinations.insert(h, 8);
        }
        if destinations.len() != 5 {
            return Err("unexpected Cairo city extent".into());
        }
        let template = ReinforcementReceipt {
            schedule_id: POLISH_SCHEDULE_ID.into(),
            due: SchedulePosition::new(1, 3).map_err(|e| e.to_string())?,
            owner: Side::Cw,
            hex: HexId::new("E1730").map_err(|e| e.to_string())?,
            counters,
            formation_current_morale: -1,
            formation_morale_ceiling: 1,
            printed_formation_sp: 3,
            conservative_reserved_sp: upper,
        };
        Ok(Self {
            inventory,
            template,
            destinations,
        })
    }
    pub(crate) fn apply(
        &self,
        org: &OrganisationState,
        c: &ArrivalCommand,
    ) -> Result<ReinforcementReceipt, String> {
        if c.actor != Side::Cw
            || c.stage.game_turn != 1
            || c.stage.operations_stage != 3
            || c.phase != StagePhase::DConvoyArrival
            || c.schedule_id != POLISH_SCHEDULE_ID
        {
            return Err("arrival wrong owner/due phase/schedule".into());
        }
        self.receipt(org, &c.hex)
    }
    fn receipt(
        &self,
        org: &OrganisationState,
        hex: &HexId,
    ) -> Result<ReinforcementReceipt, String> {
        if self
            .template
            .counters
            .iter()
            .any(|x| self.inventory.present_ids.contains(&x.id))
        {
            return Err("reinforcement identity already present".into());
        }
        let cap = self
            .destinations
            .get(hex)
            .ok_or("arrival not a verified Cairo city hex")?;
        // All eight conservative SP reserve the entire city. Do not infer an
        // existing zero-SP aggregate is empty or exploit training exemption.
        if *cap != self.template.conservative_reserved_sp
            || org.board().fixed_stacks.contains_key(hex)
            || org
                .board()
                .formations
                .iter()
                .any(|f| &f.hex == hex || f.children.iter().any(|c| &c.hex == hex))
        {
            return Err("arrival requires empty verified Cairo hex".into());
        }
        let mut r = self.template.clone();
        r.hex = hex.clone();
        Ok(r)
    }
    pub(crate) fn validate(
        &self,
        org: &OrganisationState,
        r: &ReinforcementReceipt,
    ) -> Result<(), String> {
        if *r != self.receipt(org, &r.hex)? {
            return Err("forged source reinforcement receipt".into());
        }
        Ok(())
    }
}
