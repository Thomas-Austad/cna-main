//! Conditional owner-only geometry candidates for SPI 32.16. No control or payment.
use crate::map_geometry::{MapGraph, PreviewMode, SupplyTracePath};
use crate::opening_supply::{
    AbstractOpeningTariff, DirectOpeningAffordability, DirectOpeningSupply,
};
use crate::session_handoff::OpeningLogisticsLedger;
use cna_clock::entities::{HexId, LocationNode};
use serde::Serialize;
use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RoutedSupplyCandidate {
    pub stock: DirectOpeningSupply,
    pub affordability: DirectOpeningAffordability,
    pub unit_to_dump: SupplyTracePath,
    pub dump_to_unit: SupplyTracePath,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ConditionalSupplyRoutes {
    pub status: &'static str,
    pub candidates: Vec<RoutedSupplyCandidate>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OpeningSupplyTrace {
    pub trace_mode: &'static str,
    pub budget_cp_quarters: Option<u32>,
    pub odd_cpa_rounding_unresolved: bool,
    pub direction_basis: &'static str,
    pub normal: ConditionalSupplyRoutes,
    pub rainstorm: ConditionalSupplyRoutes,
    pub trace_verified: bool,
    pub expenditure_permitted: bool,
}
pub(crate) struct SupplyTraceContext<'a> {
    pub graph: &'a MapGraph,
    pub ledger: &'a OpeningLogisticsLedger,
    pub origin: &'a HexId,
    pub allowance: Option<u64>,
    pub tariff: &'a AbstractOpeningTariff,
    pub has_children: bool,
    pub immobile: bool,
    pub unknown_strength: bool,
    pub foot_infantry_type: bool,
    pub current_points: Option<u64>,
    pub actual_transport: u64,
}
pub(crate) fn derive_supply_trace(c: SupplyTraceContext<'_>) -> OpeningSupplyTrace {
    let budget = c
        .allowance
        .and_then(|v| u32::try_from(v.checked_mul(2)?).ok())
        .filter(|v| *v > 0 && *v <= 200);
    let (mode, trace_mode) = if c.immobile {
        (None, "immobile-cpa-unresolved")
    } else if budget.is_none() {
        (None, "cpa-unresolved")
    } else if c.has_children || (c.unknown_strength || !c.current_points.is_some_and(|n| n > 0)) {
        (None, "formation-or-strength-unresolved")
    } else if c.foot_infantry_type {
        if c.actual_transport == 0 {
            (Some(PreviewMode::Foot), "foot-infantry")
        } else if c.current_points == Some(c.actual_transport) {
            (Some(PreviewMode::Motorised), "medium-truck")
        } else {
            (None, "partial-transport-unresolved")
        }
    } else if matches!(
        c.tariff.fuel_basis,
        "tank-battalion"
            | "tank-company"
            | "gun-class-battalion"
            | "gun-class-company"
            | "recce-battalion"
            | "recce-company"
    ) {
        (Some(PreviewMode::Motorised), "medium-truck")
    } else {
        (None, "unit-class-unresolved")
    };
    let endpoints = c
        .ledger
        .regular_supplies
        .values()
        .filter_map(|r| match &r.location {
            LocationNode::Hex(h) if h != c.origin => Some(h.clone()),
            _ => None,
        })
        .collect::<BTreeSet<_>>();
    let search = |rain| {
        let Some((mode, budget)) = mode.zip(budget) else {
            return ConditionalSupplyRoutes {
                status: "trace-input-unresolved",
                candidates: vec![],
            };
        };
        let forward = c.graph.supply_paths(c.origin, mode, rain, budget, false);
        let reverse = c.graph.supply_paths(c.origin, mode, rain, budget, true);
        let candidates = endpoints
            .iter()
            .filter_map(|h| {
                let stock = DirectOpeningSupply::at(c.ledger, h);
                let affordability = DirectOpeningAffordability::inspect(&stock, c.tariff);
                Some(RoutedSupplyCandidate {
                    stock,
                    affordability,
                    unit_to_dump: forward.get(h)?.clone(),
                    dump_to_unit: reverse.get(h)?.clone(),
                })
            })
            .collect::<Vec<_>>();
        ConditionalSupplyRoutes {
            status: if candidates.is_empty() {
                "no-known-bidirectional-geometry-candidate"
            } else {
                "conditional-geometry-candidates"
            },
            candidates,
        }
    };
    OpeningSupplyTrace {
        trace_mode,
        budget_cp_quarters: budget,
        odd_cpa_rounding_unresolved: c.allowance.is_some_and(|n| n % 2 != 0),
        direction_basis: "each-direction-independently-within-exact-half-cpa",
        normal: search(false),
        rainstorm: search(true),
        trace_verified: false,
        expenditure_permitted: false,
    }
}
