//! Source-pinned GT1 land-only motorisation production and TOE eligibility.
//! This distinguishes the defined TOE replacement points (§20.2, §60.47)
//! from medium-truck-equivalent motorisation (§60.92, §32.51).
use crate::naval_supply_planning::CalendarWeek;
use crate::stage_weather::Side;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;
const PINS: [(&str, &str); 5] = [
    (
        "rules/70-organisation.md",
        "c419c2b70315d688dc18a1206308f40738d09823f25954d6ba4995e173c947e9",
    ),
    (
        "data/tables/axis-replacement-pool.json",
        "019ea828b59fe7180a262eeab774b5ecb9457c93724d90e3cd422187896247c3",
    ),
    (
        "data/tables/cw-production.json",
        "9a8fe850209975803c9be4b67666a5aa74cf2577d9f4e05c6dce288bde2e6131",
    ),
    (
        "data/errata/INDEX.md",
        "f1584592772fbffabdefa1243621aa51c9aa74422eb73207c6e537cf9cc09c37",
    ),
    (
        "data/scenarios/grazianis-offensive.json",
        "2058f8b5bb6aa007439648704dce54737519ccf6e2f1ece2613ef762835271b7",
    ),
];
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GT1ReplacementEligibility {
    pub axis_toe_types_eligible: u32,
    pub cw_toe_types_eligible: u32,
    pub axis_medium_truck_eligible: bool,
    pub axis_earliest_toe_planning_turn: u16,
    pub axis_earliest_medium_planning_turn: u16,
    pub cw_earliest_chart_planning_turn: u16,
    pub cw_earliest_infantry_band_turn: u16,
    pub cw_toe_arrival_embargo_until_year: u16,
    pub cw_toe_arrival_embargo_until_month: u8,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MotorisationEntitlement {
    pub owner: Side,
    pub planned_at: CalendarWeek,
    pub due: CalendarWeek,
    pub die: u8,
    pub random_counter: u64,
    pub medium_truck_points: u32,
    pub motorisation_points: u32,
    pub replacement_eligibility: GT1ReplacementEligibility,
}
pub struct MotorisationPlanningTables {
    planned: CalendarWeek,
    due: CalendarWeek,
    faces: [u32; 6],
    eligibility: GT1ReplacementEligibility,
}
fn min_period(rows: &[Value]) -> Result<u16, String> {
    let mut min = None;
    for r in rows {
        let periods = r["periods"]
            .as_array()
            .filter(|p| !p.is_empty())
            .ok_or("missing replacement pool periods")?;
        for p in periods {
            let turn = p["from_turn"]
                .as_u64()
                .and_then(|n| u16::try_from(n).ok())
                .ok_or("invalid replacement pool start")?;
            min = Some(min.map_or(turn, |old: u16| old.min(turn)));
        }
    }
    min.ok_or("empty replacement pool".into())
}
fn array<'a>(v: &'a Value, k: &str, n: usize) -> Result<&'a Vec<Value>, String> {
    v[k].as_array()
        .filter(|v| v.len() == n)
        .ok_or("unexpected source chart row count".into())
}
impl MotorisationPlanningTables {
    pub(crate) fn verified(planned: CalendarWeek, due: CalendarWeek) -> Result<Self, String> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../vendor/cna");
        let bytes = PINS
            .iter()
            .map(|(p, h)| crate::map_geometry::source_bytes(&root, p, h))
            .collect::<Result<Vec<_>, _>>()?;
        let data = |i: usize| -> Result<Value, String> {
            serde_json::from_slice(&bytes[i]).map_err(|e| e.to_string())
        };
        let axis = data(1)?;
        let cw = data(2)?;
        let scenario = data(4)?;
        if planned.game_turn!=1||due.game_turn!=5||due.year!=1940||due.month!=10||due.week!=3||
 scenario["abstractions"]["air_and_logistics"]["motorisation"]["from"]!=serde_json::json!(["medium"])||
 !scenario["sides"]["cw"]["reinforcements"].as_array().is_some_and(|v|v.iter().any(|r|r=="No Commonwealth replacement points arrive before November 1940 (60.47).")){
 return Err("unexpected scenario production boundary".into())
 }
        let trucks = array(&axis["trucks"], "rows", 3)?;
        let german = array(&axis["german"], "rows", 23)?;
        let italian = array(&axis["italian"], "rows", 20)?;
        let earliest_toe = min_period(german)?.min(min_period(italian)?);
        let medium = trucks
            .iter()
            .find(|r| r["item"] == "medium")
            .ok_or("missing Axis medium row")?;
        let earliest_medium = min_period(std::slice::from_ref(medium))?;
        if min_period(trucks)? <= 1 || earliest_toe != 2 || earliest_medium != 6 {
            return Err("unexpected Axis GT1 pool availability".into());
        }
        let bands = array(&cw["infantry"], "bands", 4)?;
        let earliest_band = bands
            .iter()
            .map(|r| {
                r[0].as_u64()
                    .and_then(|n| u16::try_from(n).ok())
                    .ok_or("invalid infantry production band")
            })
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .min()
            .ok_or("missing infantry band")?;
        let chart = array(&cw["chart"], "rows", 24)?;
        let earliest_cw = chart
            .iter()
            .map(|r| {
                r["from_turn"]
                    .as_u64()
                    .and_then(|n| u16::try_from(n).ok())
                    .ok_or("invalid CW production row")
            })
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .min()
            .ok_or("missing production chart")?;
        if earliest_band != 3 || earliest_cw != 3 || cw["trucks"]["arrive_turns_later"] != 4 {
            return Err("unexpected CW production bounds".into());
        }
        let rows = array(&cw["trucks"], "rows", 6)?;
        let mut faces = [0; 6];
        for (i, r) in rows.iter().enumerate() {
            if r["die"] != i + 1 {
                return Err("unexpected medium die order".into());
            }
            faces[i] = r["turns_1_30"]["medium"]
                .as_u64()
                .and_then(|n| u32::try_from(n).ok())
                .ok_or("missing CW medium capacity")?;
        }
        Ok(Self {
            planned,
            due,
            faces,
            eligibility: GT1ReplacementEligibility {
                axis_toe_types_eligible: 0,
                cw_toe_types_eligible: 0,
                axis_medium_truck_eligible: false,
                axis_earliest_toe_planning_turn: earliest_toe,
                axis_earliest_medium_planning_turn: earliest_medium,
                cw_earliest_chart_planning_turn: earliest_cw,
                cw_earliest_infantry_band_turn: earliest_band,
                cw_toe_arrival_embargo_until_year: 1940,
                cw_toe_arrival_embargo_until_month: 11,
            },
        })
    }
    pub fn quantity(&self, die: u8) -> Result<u32, String> {
        if !(1..=6).contains(&die) {
            return Err("invalid medium d6 face".into());
        }
        Ok(self.faces[usize::from(die - 1)])
    }
    pub fn eligibility(&self) -> &GT1ReplacementEligibility {
        &self.eligibility
    }
    pub(crate) fn entitlement(
        &self,
        die: u8,
        counter: u64,
    ) -> Result<MotorisationEntitlement, String> {
        let points = self.quantity(die)?;
        Ok(MotorisationEntitlement {
            owner: Side::Cw,
            planned_at: self.planned,
            due: self.due,
            die,
            random_counter: counter,
            medium_truck_points: points,
            motorisation_points: points,
            replacement_eligibility: self.eligibility.clone(),
        })
    }
}
