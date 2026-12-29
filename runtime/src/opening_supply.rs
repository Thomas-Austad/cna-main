//! Read-only source-bound Land Game opening stock and tariff inputs.
use crate::map_geometry::{PreviewMode, source_bytes};
use crate::session_handoff::{OpeningLogisticsLedger, OpeningUnitRegistry};
use cna_clock::entities::{HexId, LocationNode, RuntimeUnitId};
use serde::Serialize;
use serde_json::Value;
use std::path::Path;

const PINS: &[(&str, &str)] = &[
    (
        "rules/95-abstract-logistics-and-air.md",
        "a104df36c5bff48b653b73d59fab58a201e4b089f2729ff252db6983e0d7daea",
    ),
    (
        "rulings/R-119.md",
        "66809e32ca2de7d812f3b898a7f06fefe2bd38a13392b2fe29d876f8ee07c1c6",
    ),
    (
        "rulings/R-120.md",
        "2596fef2f825ff3773ab31b3bceaeef171794028cb95e74ac7f49340c355f8dd",
    ),
    (
        "rulings/R-121.md",
        "69256d4bbb05044827fa1a345a531d059bfdeced58bee79411f82c8d5657ab76",
    ),
    (
        "rulings/R-129.md",
        "9b134323debffe480e40c75a2680fa5678ed10ad4590e22558c328cd16265d8d",
    ),
    (
        "rulings/R-013.md",
        "908a0fadb1ce52308061fda4bb5faad51e324e1c99b30ffa79984c20d2956f78",
    ),
    (
        "rulings/R-148.md",
        "3326a3f4b6d872fe0311649bc6fb211833ffb3244181beba125e6ad7ddd53ed9",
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
        "data/oa/it.json",
        "04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c",
    ),
    (
        "data/oa/cw.json",
        "456fce8a1e2917cb3ad2488ba8cde5f5f418a8bd08190fdf0e25c70202fdebe2",
    ),
    (
        "rules/50-stacking-and-zoc.md",
        "3624ad8cc4a139c71cd5c8b094121fd2e793fd6b3f53580a9fe10823a15134cc",
    ),
];
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SupplyCandidate {
    pub inventory_id: String,
    pub fuel_points: u32,
    pub ammo_points: Option<u32>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DirectOpeningSupply {
    pub hex_id: HexId,
    pub regular: Vec<SupplyCandidate>,
    pub dummy_count: usize,
    pub known_fuel: u64,
    pub known_ammo: u64,
    pub unknown_ammo_count: usize,
    pub trace_verified: bool,
    pub expenditure_permitted: bool,
}
impl DirectOpeningSupply {
    pub fn at(ledger: &OpeningLogisticsLedger, hex: &HexId) -> Self {
        let location = LocationNode::Hex(hex.clone());
        let regular = ledger
            .regular_supplies
            .values()
            .filter(|r| r.location == location)
            .map(|r| SupplyCandidate {
                inventory_id: r.inventory_id.clone(),
                fuel_points: r.fuel_points,
                ammo_points: r.ammo_points,
            })
            .collect::<Vec<_>>();
        Self {
            hex_id: hex.clone(),
            known_fuel: regular.iter().map(|r| u64::from(r.fuel_points)).sum(),
            known_ammo: regular
                .iter()
                .filter_map(|r| r.ammo_points.map(u64::from))
                .sum(),
            unknown_ammo_count: regular.iter().filter(|r| r.ammo_points.is_none()).count(),
            dummy_count: ledger
                .dummy_supplies
                .values()
                .filter(|r| **r == location)
                .count(),
            regular,
            trace_verified: false,
            expenditure_permitted: false,
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AbstractOpeningTariff {
    pub fuel_per_land_charge: Option<u32>,
    pub fuel_basis: &'static str,
    pub ammo_half_points_defend: Option<u32>,
    pub ammo_half_points_nonphasing_barrage: Option<u32>,
    pub ammo_half_points_phasing_assault: Option<u32>,
    pub ammo_half_points_phasing_barrage: Option<u32>,
    pub ammo_basis: &'static str,
    pub stage_spending_known: bool,
    pub combat_commitment_known: bool,
    pub expenditure_permitted: bool,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DirectChargeEvidence {
    pub charge: Option<u32>,
    pub status: &'static str,
    pub sufficient_candidates: Vec<String>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DirectOpeningAffordability {
    pub fuel: DirectChargeEvidence,
    pub defend: DirectChargeEvidence,
    pub nonphasing_barrage: DirectChargeEvidence,
    pub phasing_assault: DirectChargeEvidence,
    pub phasing_barrage: DirectChargeEvidence,
    pub expenditure_permitted: bool,
}
fn charge_evidence(
    stock: &DirectOpeningSupply,
    charge: Option<u32>,
    ammo: bool,
) -> DirectChargeEvidence {
    let Some(n) = charge else {
        return DirectChargeEvidence {
            charge,
            status: "charge-unresolved",
            sufficient_candidates: vec![],
        };
    };
    if n == 0 {
        return DirectChargeEvidence {
            charge,
            status: "zero-charge",
            sufficient_candidates: vec![],
        };
    }
    let sufficient_candidates = stock
        .regular
        .iter()
        .filter(|r| {
            if ammo {
                r.ammo_points.is_some_and(|a| a >= n)
            } else {
                r.fuel_points >= n
            }
        })
        .map(|r| r.inventory_id.clone())
        .collect::<Vec<_>>();
    let status = if !sufficient_candidates.is_empty() {
        "confirmed-individually-sufficient-candidate"
    } else if ammo && stock.unknown_ammo_count > 0 {
        "unknown-ammunition-no-known-sufficient-candidate"
    } else {
        "no-known-sufficient-direct-candidate"
    };
    DirectChargeEvidence {
        charge,
        status,
        sufficient_candidates,
    }
}
impl DirectOpeningAffordability {
    pub fn inspect(stock: &DirectOpeningSupply, tariff: &AbstractOpeningTariff) -> Self {
        let ammo = |n: Option<u32>| charge_evidence(stock, n.map(|half| half.div_ceil(2)), true);
        Self {
            fuel: charge_evidence(stock, tariff.fuel_per_land_charge, false),
            defend: ammo(tariff.ammo_half_points_defend),
            nonphasing_barrage: ammo(tariff.ammo_half_points_nonphasing_barrage),
            phasing_assault: ammo(tariff.ammo_half_points_phasing_assault),
            phasing_barrage: ammo(tariff.ammo_half_points_phasing_barrage),
            expenditure_permitted: false,
        }
    }
}
fn ammo_half(eq: &str, shell: Option<bool>) -> Option<u32> {
    match (eq, shell) {
        ("company", _) | ("battalion", Some(true)) => Some(1),
        ("battalion", Some(false)) => Some(2),
        _ => None,
    }
}
pub(crate) struct TariffContext<'a> {
    pub registry: &'a OpeningUnitRegistry,
    pub ledger: &'a OpeningLogisticsLedger,
    pub id: &'a RuntimeUnitId,
    pub side: &'a str,
    pub id_code: &'a str,
    pub shell: Option<bool>,
    pub has_children: bool,
    pub mode: PreviewMode,
    pub immobile: bool,
}
pub(crate) fn derive_tariff(ctx: TariffContext<'_>) -> Result<AbstractOpeningTariff, String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../vendor/cna");
    let source = PINS
        .iter()
        .map(|(p, h)| source_bytes(&root, p, h))
        .collect::<Result<Vec<_>, _>>()?;
    let chars: Value = serde_json::from_slice(&source[7]).map_err(|e| e.to_string())?;
    let weapons: Value = serde_json::from_slice(&source[8]).map_err(|e| e.to_string())?;
    let nation = if ctx.side == "axis" {
        "it"
    } else if ctx.side == "cw" {
        "cw"
    } else {
        return Err("invalid tariff owner".into());
    };
    let row = chars["rows"]
        .as_array()
        .ok_or("tariff chart absent")?
        .iter()
        .find(|r| r["nation"] == nation && r["id_code"] == ctx.id_code)
        .ok_or("tariff unit chart row absent")?;
    let oa: Value = serde_json::from_slice(&source[if nation == "it" { 9 } else { 10 }])
        .map_err(|e| e.to_string())?;
    let source_unit = oa["formations"]
        .as_array()
        .ok_or("tariff OA formations absent")?
        .iter()
        .flat_map(|f| f["units"].as_array().into_iter().flatten())
        .find(|u| u["id"] == ctx.id.as_str() && u["id_code"] == ctx.id_code)
        .ok_or("tariff OA counter absent")?;
    let (_, meta) = ctx.registry.get(ctx.id).ok_or("tariff unit absent")?;
    let eq = row["equivalent"].as_str().unwrap_or("");
    let unit_type = row["unit_type"].as_str().unwrap_or("");
    let points = meta.strength.counter_points();
    let positive = points.is_some_and(|p| p > 0);
    let combat = [
        "Infantry",
        "Tank",
        "Recce",
        "Reconnaissance",
        "Anti-tank",
        "Anti-air",
        "Light Anti-air",
        "Heavy Anti-air",
        "Artillery",
    ]
    .iter()
    .any(|p| unit_type.starts_with(p));
    let transport = ctx
        .ledger
        .attached
        .iter()
        .filter(|a| &a.unit == ctx.id)
        .map(|a| a.transport_points)
        .sum::<u64>();
    let (fuel, fuel_basis) = if ctx.has_children {
        (None, "formation-components-unresolved")
    } else if ctx.immobile {
        (None, "immobile-no-land-charge")
    } else if !positive {
        (None, "current-strength-unresolved-or-zero")
    } else if unit_type.starts_with("Tank") && eq == "battalion" && ctx.shell == Some(false) {
        (Some(2), "tank-battalion")
    } else if unit_type.starts_with("Tank")
        && (eq == "company" || (eq == "battalion" && ctx.shell == Some(true)))
    {
        (Some(1), "tank-company")
    } else if unit_type.starts_with("Infantry") && ctx.mode == PreviewMode::Foot && transport == 0 {
        (Some(0), "foot-infantry")
    } else if unit_type.starts_with("Infantry")
        && ctx.mode == PreviewMode::Motorised
        && eq == "battalion"
        && ctx.shell == Some(false)
        && points == Some(transport)
    {
        (Some(1), "motorisation-carrying-infantry-battalion")
    } else if unit_type.starts_with("Artillery")
        || unit_type.contains("Anti-tank")
        || unit_type.contains("Anti-air")
    {
        // Exact gun-class weapon evidence: no armour-class SP or mixed type.
        let wp = match &meta.strength {
            crate::session_handoff::PromotedOpeningStrength::Counter(e) => {
                &e.weapon_system_points[..]
            }
            crate::session_handoff::PromotedOpeningStrength::RefinedCounter(e) => {
                &e.weapon_system_points[..]
            }
            _ => &[][..],
        };
        let guns = !wp.is_empty()
            && Some(wp.iter().map(|w| w.points).sum()) == points
            && wp.iter().all(|w| {
                weapons["rows"].as_array().unwrap().iter().any(|r| {
                    r["id"] == w.weapon_id
                        && matches!(
                            r["class"].as_str(),
                            Some("artillery" | "anti-tank" | "anti-air")
                        )
                        && r["armour_protection"].is_null()
                })
            });
        if guns && eq == "battalion" && ctx.shell == Some(false) && transport == 0 {
            (Some(1), "gun-class-battalion")
        } else if guns
            && (eq == "company" || (eq == "battalion" && ctx.shell == Some(true)))
            && transport == 0
        {
            (Some(0), "gun-class-company")
        } else {
            (None, "gun-class-or-motorisation-unresolved")
        }
    } else if (unit_type.starts_with("Recce") || unit_type.starts_with("Reconnaissance"))
        && eq == "battalion"
        && ctx.shell == Some(false)
        && matches!(
            source_unit["vehicle"].as_str(),
            Some("armoured-car" | "tank")
        )
    {
        (Some(1), "recce-battalion")
    } else if (unit_type.starts_with("Recce") || unit_type.starts_with("Reconnaissance"))
        && (eq == "company" || (eq == "battalion" && ctx.shell == Some(true)))
        && matches!(
            source_unit["vehicle"].as_str(),
            Some("armoured-car" | "tank")
        )
        && transport == 0
    {
        (Some(0), "recce-company")
    } else {
        (None, "fuel-class-or-transport-unresolved")
    };
    let (ammo, ammo_basis) = if ctx.has_children {
        (None, "formation-components-unresolved")
    } else if !positive {
        (None, "current-strength-unresolved-or-zero")
    } else if combat {
        (
            ammo_half(eq, ctx.shell),
            if ammo_half(eq, ctx.shell).is_some() {
                "conditional-committed-counter"
            } else {
                "counter-equivalent-unresolved"
            },
        )
    } else {
        (None, "combat-role-unresolved")
    };
    Ok(AbstractOpeningTariff {
        fuel_per_land_charge: fuel,
        fuel_basis,
        ammo_half_points_defend: ammo,
        ammo_half_points_nonphasing_barrage: ammo.map(|n| n * 2),
        ammo_half_points_phasing_assault: ammo.map(|n| n * 2),
        ammo_half_points_phasing_barrage: ammo.map(|n| n * 4),
        ammo_basis,
        stage_spending_known: false,
        combat_commitment_known: false,
        expenditure_permitted: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn direct_stock_never_treats_dummies_or_unknown_as_payable() {
        use crate::session_handoff::OpeningRegularSupply;
        let h = HexId::new("B5925").unwrap();
        let loc = LocationNode::Hex(h.clone());
        let mut ledger = OpeningLogisticsLedger::default();
        ledger.regular_supplies.insert(
            "partial".into(),
            OpeningRegularSupply {
                inventory_id: "partial".into(),
                location: loc.clone(),
                fuel_points: 10,
                ammo_points: None,
            },
        );
        ledger.dummy_supplies.insert("dummy".into(), loc);
        let r = DirectOpeningSupply::at(&ledger, &h);
        assert_eq!(
            (
                r.regular.len(),
                r.dummy_count,
                r.known_fuel,
                r.known_ammo,
                r.unknown_ammo_count
            ),
            (1, 1, 10, 0, 1)
        );
        assert_eq!(r.regular[0].ammo_points, None);
        assert!(!r.expenditure_permitted && !r.trace_verified);
        assert_eq!(
            charge_evidence(&r, Some(10), false).status,
            "confirmed-individually-sufficient-candidate"
        );
        assert_eq!(
            charge_evidence(&r, Some(11), false).status,
            "no-known-sufficient-direct-candidate"
        );
        assert_eq!(
            charge_evidence(&r, Some(1), true).status,
            "unknown-ammunition-no-known-sufficient-candidate"
        );
        assert_eq!(charge_evidence(&r, Some(0), false).status, "zero-charge");
        assert_eq!(charge_evidence(&r, None, false).status, "charge-unresolved");

        assert_eq!(
            DirectOpeningSupply::at(&ledger, &HexId::new("C4321").unwrap())
                .regular
                .len(),
            0
        );
    }
    #[test]
    fn ammo_half_equivalent_and_rounding_inputs() {
        assert_eq!(ammo_half("company", None), Some(1));
        assert_eq!(ammo_half("battalion", Some(true)), Some(1));
        assert_eq!(ammo_half("battalion", Some(false)), Some(2));
        assert_eq!(ammo_half("battalion", None), None);
        assert_eq!(ammo_half("brigade", Some(false)), None);
    }
}
