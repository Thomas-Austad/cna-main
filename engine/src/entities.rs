//! Source-neutral identity and location types for early entity bootstrapping.
//!
//! This foundation accepts only caller-supplied identifiers. It does not load
//! game data, assign nationalities to sides, or validate a location against a
//! source map or scenario.

use std::collections::BTreeMap;
use std::error::Error;
use std::fmt::{Display, Formatter};

use serde::{Deserialize, Deserializer, Serialize, Serializer};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EntityError {
    InvalidIdentifier {
        kind: &'static str,
        reason: &'static str,
    },
    TransitEndpointsMustDiffer,
    DuplicateRuntimeId(String),
}

impl Display for EntityError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidIdentifier { kind, reason } => {
                write!(formatter, "{kind}: {reason}")
            }
            Self::TransitEndpointsMustDiffer => {
                write!(formatter, "transit origin and destination must differ")
            }
            Self::DuplicateRuntimeId(id) => {
                write!(formatter, "runtime unit ID {id:?} is already registered")
            }
        }
    }
}

impl Error for EntityError {}

fn validate_identifier(kind: &'static str, value: &str) -> Result<(), EntityError> {
    if value.is_empty() || value.trim() != value {
        return Err(EntityError::InvalidIdentifier {
            kind,
            reason: "must be non-empty and have no edge whitespace",
        });
    }
    if value.chars().any(char::is_control) {
        return Err(EntityError::InvalidIdentifier {
            kind,
            reason: "must not contain control characters",
        });
    }
    Ok(())
}

macro_rules! identifier_type {
    ($name:ident) => {
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(String);

        impl $name {
            pub fn new(value: impl Into<String>) -> Result<Self, EntityError> {
                let value = value.into();
                validate_identifier(stringify!($name), &value)?;
                Ok(Self(value))
            }

            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl TryFrom<String> for $name {
            type Error = EntityError;

            fn try_from(value: String) -> Result<Self, Self::Error> {
                Self::new(value)
            }
        }

        impl Serialize for $name {
            fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
            where
                S: Serializer,
            {
                serializer.serialize_str(&self.0)
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
            where
                D: Deserializer<'de>,
            {
                let value = String::deserialize(deserializer)?;
                Self::new(value).map_err(serde::de::Error::custom)
            }
        }
    };
}

identifier_type!(UnitDefinitionId);
identifier_type!(RuntimeUnitId);
identifier_type!(SideId);
identifier_type!(NationId);
identifier_type!(HexId);
identifier_type!(LocationNodeId);

/// A graph-node kind. The ID types prevent a hex from being used as an
/// off-map/base/pool ID without an explicit conversion.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "id", rename_all = "snake_case")]
pub enum LocationNode {
    Hex(HexId),
    HoldingBox(LocationNodeId),
    ShipBase(LocationNodeId),
    AirBase(LocationNodeId),
    Pool(LocationNodeId),
}

/// A unit has exactly one tagged location state at a time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "status",
    content = "location",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum UnitLocation {
    At(LocationNode),
    InTransit {
        from: LocationNode,
        to: LocationNode,
    },
    Destroyed,
    Withdrawn,
    Captured(SideId),
}

impl UnitLocation {
    pub fn at(node: LocationNode) -> Self {
        Self::At(node)
    }

    pub fn in_transit(from: LocationNode, to: LocationNode) -> Result<Self, EntityError> {
        if from == to {
            return Err(EntityError::TransitEndpointsMustDiffer);
        }
        Ok(Self::InTransit { from, to })
    }

    pub fn destroyed() -> Self {
        Self::Destroyed
    }

    pub fn withdrawn() -> Self {
        Self::Withdrawn
    }

    pub fn captured(by: SideId) -> Self {
        Self::Captured(by)
    }
}

/// Minimum typed unit state needed to bootstrap a synthetic entity roster.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnitState {
    runtime_id: RuntimeUnitId,
    definition_id: UnitDefinitionId,
    side: SideId,
    nation: NationId,
    location: UnitLocation,
}

impl UnitState {
    pub fn new(
        runtime_id: RuntimeUnitId,
        definition_id: UnitDefinitionId,
        side: SideId,
        nation: NationId,
        location: UnitLocation,
    ) -> Self {
        Self {
            runtime_id,
            definition_id,
            side,
            nation,
            location,
        }
    }

    pub fn runtime_id(&self) -> &RuntimeUnitId {
        &self.runtime_id
    }

    pub fn definition_id(&self) -> &UnitDefinitionId {
        &self.definition_id
    }

    pub fn side(&self) -> &SideId {
        &self.side
    }

    pub fn nation(&self) -> &NationId {
        &self.nation
    }

    pub fn location(&self) -> &UnitLocation {
        &self.location
    }
}

/// Stable, duplicate-rejecting roster for the first entity-construction stage.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UnitRegistry {
    by_runtime_id: BTreeMap<RuntimeUnitId, UnitState>,
}

impl UnitRegistry {
    pub fn insert(&mut self, unit: UnitState) -> Result<(), EntityError> {
        let runtime_id = unit.runtime_id.clone();
        if self.by_runtime_id.contains_key(&runtime_id) {
            return Err(EntityError::DuplicateRuntimeId(
                runtime_id.as_str().to_owned(),
            ));
        }
        self.by_runtime_id.insert(runtime_id, unit);
        Ok(())
    }

    pub fn get(&self, runtime_id: &RuntimeUnitId) -> Option<&UnitState> {
        self.by_runtime_id.get(runtime_id)
    }

    pub fn len(&self) -> usize {
        self.by_runtime_id.len()
    }

    pub fn is_empty(&self) -> bool {
        self.by_runtime_id.is_empty()
    }
}
