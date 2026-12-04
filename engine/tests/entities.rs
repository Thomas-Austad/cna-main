use cna_clock::entities::{
    HexId, LocationNode, LocationNodeId, NationId, RuntimeUnitId, SideId, UnitDefinitionId,
    UnitLocation, UnitRegistry, UnitState,
};
use serde_json::json;

fn synthetic_unit(id: &str, location: UnitLocation) -> UnitState {
    UnitState::new(
        RuntimeUnitId::new(id).unwrap(),
        UnitDefinitionId::new("synthetic-definition-1").unwrap(),
        SideId::new("synthetic-side-alpha").unwrap(),
        NationId::new("synthetic-nation-beta").unwrap(),
        location,
    )
}

#[test]
fn typed_unit_state_round_trips_with_separate_ids_side_and_nation() {
    let unit = synthetic_unit(
        "synthetic-runtime-1",
        UnitLocation::at(LocationNode::Hex(HexId::new("synthetic-hex-7").unwrap())),
    );

    let encoded = serde_json::to_value(&unit).unwrap();
    assert_eq!(
        encoded,
        json!({
            "runtime_id": "synthetic-runtime-1",
            "definition_id": "synthetic-definition-1",
            "side": "synthetic-side-alpha",
            "nation": "synthetic-nation-beta",
            "location": {
                "status": "at",
                "location": {
                    "kind": "hex",
                    "id": "synthetic-hex-7"
                }
            }
        })
    );
    assert_eq!(serde_json::from_value::<UnitState>(encoded).unwrap(), unit);
}

#[test]
fn invalid_or_edge_whitespace_identifiers_are_rejected_at_construction_and_load() {
    assert!(RuntimeUnitId::new("").is_err());
    assert!(RuntimeUnitId::new("  ").is_err());
    assert!(UnitDefinitionId::new(" synthetic-definition").is_err());
    assert!(NationId::new("synthetic\n nation").is_err());
    assert!(serde_json::from_str::<SideId>("\"  \"").is_err());
}

#[test]
fn one_location_variant_cannot_represent_map_and_transit_simultaneously() {
    let transit = UnitLocation::in_transit(
        LocationNode::HoldingBox(LocationNodeId::new("synthetic-origin").unwrap()),
        LocationNode::Pool(LocationNodeId::new("synthetic-destination").unwrap()),
    )
    .unwrap();
    let value = serde_json::to_value(&transit).unwrap();
    assert_eq!(
        value,
        json!({
            "status": "in_transit",
            "location": {
                "from": {"kind": "holding_box", "id": "synthetic-origin"},
                "to": {"kind": "pool", "id": "synthetic-destination"}
            }
        })
    );
    assert_eq!(
        serde_json::from_value::<UnitLocation>(value).unwrap(),
        transit
    );

    let conflicting = json!({
        "status": "at",
        "location": {"kind": "hex", "id": "synthetic-hex-7"},
        "from": {"kind": "holding_box", "id": "synthetic-origin"},
        "to": {"kind": "pool", "id": "synthetic-destination"}
    });
    assert!(serde_json::from_value::<UnitLocation>(conflicting).is_err());
}

#[test]
fn transit_between_the_same_typed_node_is_rejected() {
    let node = LocationNode::HoldingBox(LocationNodeId::new("synthetic-box").unwrap());
    assert!(UnitLocation::in_transit(node.clone(), node).is_err());
}

#[test]
fn tagged_location_nodes_cover_private_foundation_kinds() {
    let locations = [
        LocationNode::Hex(HexId::new("synthetic-hex").unwrap()),
        LocationNode::HoldingBox(LocationNodeId::new("synthetic-box").unwrap()),
        LocationNode::ShipBase(LocationNodeId::new("synthetic-ship-base").unwrap()),
        LocationNode::AirBase(LocationNodeId::new("synthetic-air-base").unwrap()),
        LocationNode::Pool(LocationNodeId::new("synthetic-pool").unwrap()),
    ];
    for location in locations {
        let encoded = serde_json::to_value(&location).unwrap();
        assert_eq!(
            serde_json::from_value::<LocationNode>(encoded).unwrap(),
            location
        );
    }
}

#[test]
fn duplicate_runtime_id_is_rejected_without_replacing_the_existing_unit() {
    let original = synthetic_unit(
        "synthetic-runtime-1",
        UnitLocation::at(LocationNode::Hex(HexId::new("synthetic-hex-a").unwrap())),
    );
    let replacement = synthetic_unit(
        "synthetic-runtime-1",
        UnitLocation::at(LocationNode::Hex(HexId::new("synthetic-hex-b").unwrap())),
    );
    let key = original.runtime_id().clone();
    let mut registry = UnitRegistry::default();
    registry.insert(original.clone()).unwrap();

    assert!(registry.insert(replacement).is_err());
    assert_eq!(registry.len(), 1);
    assert_eq!(registry.get(&key), Some(&original));
}

#[test]
fn terminal_location_states_are_distinct_and_serializable() {
    let captured = UnitLocation::captured(SideId::new("synthetic-side-capture").unwrap());
    assert_eq!(
        serde_json::to_value(&captured).unwrap(),
        json!({"status": "captured", "location": "synthetic-side-capture"})
    );
    for state in [UnitLocation::destroyed(), UnitLocation::withdrawn()] {
        let round_trip =
            serde_json::from_value::<UnitLocation>(serde_json::to_value(&state).unwrap()).unwrap();
        assert_eq!(round_trip, state);
    }
}
