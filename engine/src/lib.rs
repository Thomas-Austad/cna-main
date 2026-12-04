//! Pure, deterministic campaign time and schedule primitives.
//!
//! Callers pass source JSON bytes into the validators; the engine does not read
//! files, consult wall-clock time, or access a network.

pub mod clock_state;
pub mod entities;
pub mod event_log;

use std::error::Error;
use std::fmt::{Display, Formatter};

use serde::Deserialize;

pub const LAST_GAME_TURN: u8 = 111;
pub const OPERATIONS_STAGES_PER_TURN: u8 = 3;

const TURN_PHASES: [TurnPhase; 2] = [TurnPhase::InitiativeDetermination, TurnPhase::NavalConvoy];
const JOINT_STAGE_PHASES: [StagePhase; 5] = [
    StagePhase::A,
    StagePhase::B,
    StagePhase::C,
    StagePhase::D,
    StagePhase::E,
];
const PLAYER_STAGE_PHASES: [StagePhase; 6] = [
    StagePhase::F,
    StagePhase::G,
    StagePhase::H,
    StagePhase::J,
    StagePhase::K,
    StagePhase::L,
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClockError {
    path: String,
    message: String,
}

impl ClockError {
    fn new(path: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            message: message.into(),
        }
    }

    pub fn path(&self) -> &str {
        &self.path
    }

    pub fn message(&self) -> &str {
        &self.message
    }
}

impl Display for ClockError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}: {}", self.path, self.message)
    }
}

impl Error for ClockError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GameTurn(u8);

impl GameTurn {
    pub fn new(value: u64) -> Result<Self, ClockError> {
        if (1..=u64::from(LAST_GAME_TURN)).contains(&value) {
            Ok(Self(value as u8))
        } else {
            Err(ClockError::new(
                "game_turn",
                format!("must be between 1 and {LAST_GAME_TURN}, got {value}"),
            ))
        }
    }

    pub const fn get(self) -> u8 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct OperationsStage(u8);

impl OperationsStage {
    pub fn new(value: u64) -> Result<Self, ClockError> {
        if (1..=u64::from(OPERATIONS_STAGES_PER_TURN)).contains(&value) {
            Ok(Self(value as u8))
        } else {
            Err(ClockError::new(
                "opstage",
                format!("must be between 1 and {OPERATIONS_STAGES_PER_TURN}, got {value}"),
            ))
        }
    }

    pub const fn get(self) -> u8 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TimePoint {
    game_turn: GameTurn,
    opstage: OperationsStage,
}

impl TimePoint {
    pub fn new(game_turn: u64, opstage: u64) -> Result<Self, ClockError> {
        Ok(Self {
            game_turn: GameTurn::new(game_turn)?,
            opstage: OperationsStage::new(opstage)?,
        })
    }

    pub const fn game_turn(self) -> GameTurn {
        self.game_turn
    }

    pub const fn opstage(self) -> OperationsStage {
        self.opstage
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CalendarDate {
    year: u16,
    month: u8,
    week: u8,
}

impl CalendarDate {
    pub fn new(year: u64, month: u64, week: u64) -> Result<Self, ClockError> {
        let year = u16::try_from(year)
            .ok()
            .filter(|year| *year > 0)
            .ok_or_else(|| ClockError::new("year", "must be a positive 16-bit year"))?;
        let month = u8::try_from(month)
            .ok()
            .filter(|month| (1..=12).contains(month))
            .ok_or_else(|| ClockError::new("month", "must be between 1 and 12"))?;
        let week = u8::try_from(week)
            .ok()
            .filter(|week| (1..=4).contains(week))
            .ok_or_else(|| ClockError::new("week", "must be between 1 and 4"))?;
        Ok(Self { year, month, week })
    }

    pub const fn year(self) -> u16 {
        self.year
    }

    pub const fn month(self) -> u8 {
        self.month
    }

    pub const fn week(self) -> u8 {
        self.week
    }

    fn next(self, path: &str) -> Result<Self, ClockError> {
        if self.week < 4 {
            Ok(Self {
                week: self.week + 1,
                ..self
            })
        } else if self.month < 12 {
            Ok(Self {
                month: self.month + 1,
                week: 1,
                ..self
            })
        } else {
            let year = self
                .year
                .checked_add(1)
                .ok_or_else(|| ClockError::new(path, "year overflow"))?;
            Ok(Self {
                year,
                month: 1,
                week: 1,
            })
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CalendarEntry {
    game_turn: GameTurn,
    date: CalendarDate,
}

impl CalendarEntry {
    pub fn new(game_turn: u64, year: u64, month: u64, week: u64) -> Result<Self, ClockError> {
        Ok(Self {
            game_turn: GameTurn::new(game_turn)?,
            date: CalendarDate::new(year, month, week)?,
        })
    }

    pub const fn game_turn(self) -> GameTurn {
        self.game_turn
    }

    pub const fn date(self) -> CalendarDate {
        self.date
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Calendar {
    entries: Vec<CalendarEntry>,
}

#[derive(Debug, Deserialize)]
struct CalendarDocument {
    rows: Vec<CalendarRow>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CalendarRow {
    game_turn: u64,
    year: u64,
    month: u64,
    week: u64,
}

impl Calendar {
    /// Parse the validated calendar artifact from an in-memory JSON string.
    pub fn from_json(input: &str) -> Result<Self, ClockError> {
        let document: CalendarDocument = serde_json::from_str(input).map_err(|error| {
            ClockError::new("$.rows", format!("invalid calendar input: {error}"))
        })?;
        let mut entries = Vec::with_capacity(document.rows.len());
        for (index, row) in document.rows.into_iter().enumerate() {
            let path = format!("$.rows[{index}]");
            let entry = CalendarEntry::new(row.game_turn, row.year, row.month, row.week).map_err(
                |error| ClockError::new(format!("{path}.{}", error.path), error.message),
            )?;
            entries.push(entry);
        }
        Self::from_entries(entries)
    }

    /// Validate rows produced by another strict source importer.
    pub fn from_entries(entries: Vec<CalendarEntry>) -> Result<Self, ClockError> {
        if entries.len() != usize::from(LAST_GAME_TURN) {
            return Err(ClockError::new(
                "$.rows",
                format!(
                    "expected exactly {LAST_GAME_TURN} turns, found {}",
                    entries.len()
                ),
            ));
        }

        for (index, entry) in entries.iter().enumerate() {
            let expected_turn = (index + 1) as u8;
            if entry.game_turn.get() != expected_turn {
                return Err(ClockError::new(
                    format!("$.rows[{index}].game_turn"),
                    format!(
                        "expected ordered Game-Turn {expected_turn}, found {}",
                        entry.game_turn.get()
                    ),
                ));
            }
            if index > 0 {
                let expected_date = entries[index - 1]
                    .date
                    .next(&format!("$.rows[{index}].date"))?;
                if entry.date != expected_date {
                    return Err(ClockError::new(
                        format!("$.rows[{index}]"),
                        format!(
                            "expected calendar date {expected_date:?}, found {:?}",
                            entry.date
                        ),
                    ));
                }
            }
        }

        for (turn, expected) in [
            (
                1_u8,
                CalendarDate {
                    year: 1940,
                    month: 9,
                    week: 3,
                },
            ),
            (
                35_u8,
                CalendarDate {
                    year: 1941,
                    month: 6,
                    week: 1,
                },
            ),
            (
                111_u8,
                CalendarDate {
                    year: 1943,
                    month: 1,
                    week: 1,
                },
            ),
        ] {
            let actual = entries[usize::from(turn - 1)].date;
            if actual != expected {
                return Err(ClockError::new(
                    format!("$.rows[{}]", turn - 1),
                    format!(
                        "rule §5.1 anchor for Game-Turn {turn} is {expected:?}, found {actual:?}"
                    ),
                ));
            }
        }

        Ok(Self { entries })
    }

    pub fn date_at(&self, game_turn: GameTurn) -> CalendarDate {
        self.entries[usize::from(game_turn.get() - 1)].date
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScenarioWindow {
    id: String,
    start: TimePoint,
    end: TimePoint,
}

#[derive(Debug, Deserialize)]
struct ScenarioDocument {
    id: String,
    start: ScenarioTimePoint,
    end: ScenarioTimePoint,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ScenarioTimePoint {
    game_turn: u64,
    opstage: u64,
}

impl ScenarioWindow {
    pub fn new(
        id: impl Into<String>,
        start: TimePoint,
        end: TimePoint,
    ) -> Result<Self, ClockError> {
        let id = id.into();
        if !id.starts_with("scenario:") || id.len() == "scenario:".len() {
            return Err(ClockError::new(
                "$.id",
                "expected a nonempty scenario:<slug> ID",
            ));
        }
        if start > end {
            return Err(ClockError::new(
                "$.start",
                format!("scenario start {start:?} is after end {end:?}"),
            ));
        }
        Ok(Self { id, start, end })
    }

    /// Read only the stable ID and inclusive start/end bounds from a scenario JSON object.
    pub fn from_json(input: &str) -> Result<Self, ClockError> {
        let document: ScenarioDocument = serde_json::from_str(input).map_err(|error| {
            let detail = error.to_string();
            let path = if detail.contains("`id`") {
                "$.id"
            } else if detail.contains("`start`") {
                "$.start"
            } else if detail.contains("`end`") {
                "$.end"
            } else {
                "$"
            };
            ClockError::new(path, format!("invalid scenario bounds: {detail}"))
        })?;
        let start = parse_scenario_time_point(document.start, "$.start")?;
        let end = parse_scenario_time_point(document.end, "$.end")?;
        Self::new(document.id, start, end)
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub const fn start(&self) -> TimePoint {
        self.start
    }

    pub const fn end(&self) -> TimePoint {
        self.end
    }
}

fn parse_scenario_time_point(
    value: ScenarioTimePoint,
    path: &str,
) -> Result<TimePoint, ClockError> {
    TimePoint::new(value.game_turn, value.opstage)
        .map_err(|error| ClockError::new(format!("{path}.{}", error.path), error.message))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TurnPhase {
    InitiativeDetermination,
    NavalConvoy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StagePhase {
    A,
    B,
    C,
    D,
    E,
    F,
    G,
    H,
    J,
    K,
    L,
}

impl StagePhase {
    pub const fn letter(self) -> char {
        match self {
            Self::A => 'A',
            Self::B => 'B',
            Self::C => 'C',
            Self::D => 'D',
            Self::E => 'E',
            Self::F => 'F',
            Self::G => 'G',
            Self::H => 'H',
            Self::J => 'J',
            Self::K => 'K',
            Self::L => 'L',
        }
    }

    pub fn from_letter(letter: char) -> Result<Self, ClockError> {
        match letter {
            'A' => Ok(Self::A),
            'B' => Ok(Self::B),
            'C' => Ok(Self::C),
            'D' => Ok(Self::D),
            'E' => Ok(Self::E),
            'F' => Ok(Self::F),
            'G' => Ok(Self::G),
            'H' => Ok(Self::H),
            'J' => Ok(Self::J),
            'K' => Ok(Self::K),
            'L' => Ok(Self::L),
            _ => Err(ClockError::new(
                "phase",
                format!("unknown operations-stage phase label {letter:?}; there is no phase I"),
            )),
        }
    }

    pub const fn scope(self) -> ClockScope {
        match self {
            Self::A | Self::B | Self::C | Self::D | Self::E => ClockScope::Joint,
            Self::F | Self::G | Self::H | Self::J | Self::K | Self::L => ClockScope::PlayerSpecific,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClockScope {
    TurnLevel,
    Joint,
    PlayerSpecific,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayerPosition {
    A,
    B,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClockStep {
    TurnLevel {
        at: TimePoint,
        phases: [TurnPhase; 2],
    },
    JointStage {
        at: TimePoint,
        phases: [StagePhase; 5],
    },
    PlayerStage {
        at: TimePoint,
        player: PlayerPosition,
        phases: [StagePhase; 6],
    },
}

impl ClockStep {
    pub const fn scope(&self) -> ClockScope {
        match self {
            Self::TurnLevel { .. } => ClockScope::TurnLevel,
            Self::JointStage { .. } => ClockScope::Joint,
            Self::PlayerStage { .. } => ClockScope::PlayerSpecific,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TurnClock {
    window: ScenarioWindow,
    current: Option<TimePoint>,
}

impl TurnClock {
    pub fn new(window: ScenarioWindow) -> Self {
        let current = Some(window.start());
        Self { window, current }
    }

    /// Restore a validated clock position from a save snapshot.
    pub fn restore(window: ScenarioWindow, current: Option<TimePoint>) -> Result<Self, ClockError> {
        if let Some(current) = current
            && (current < window.start() || current > window.end())
        {
            return Err(ClockError::new(
                "current",
                format!("clock position {current:?} is outside the inclusive scenario window"),
            ));
        }
        Ok(Self { window, current })
    }

    pub const fn window(&self) -> &ScenarioWindow {
        &self.window
    }

    pub const fn current(&self) -> Option<TimePoint> {
        self.current
    }

    pub const fn is_finished(&self) -> bool {
        self.current.is_none()
    }

    /// Expose cadence layers for the current stage without mutating the clock.
    pub fn steps_at_current(&self) -> Option<Vec<ClockStep>> {
        let at = self.current?;
        let mut steps = Vec::with_capacity(4);
        if at.opstage.get() == 1 {
            steps.push(ClockStep::TurnLevel {
                at,
                phases: TURN_PHASES,
            });
        }
        steps.push(ClockStep::JointStage {
            at,
            phases: JOINT_STAGE_PHASES,
        });
        for player in [PlayerPosition::A, PlayerPosition::B] {
            steps.push(ClockStep::PlayerStage {
                at,
                player,
                phases: PLAYER_STAGE_PHASES,
            });
        }
        Some(steps)
    }

    /// Complete the current stage and return the next in-window position.
    /// On the inclusive scenario end, the clock becomes terminal and returns `None`.
    pub fn advance(&mut self) -> Option<TimePoint> {
        let current = self.current?;
        if current == self.window.end() {
            self.current = None;
            return None;
        }

        let next = if current.opstage.get() < OPERATIONS_STAGES_PER_TURN {
            TimePoint {
                game_turn: current.game_turn,
                opstage: OperationsStage(current.opstage.get() + 1),
            }
        } else {
            TimePoint {
                game_turn: GameTurn(current.game_turn.get() + 1),
                opstage: OperationsStage(1),
            }
        };
        if next > self.window.end() {
            self.current = None;
            return None;
        }
        self.current = Some(next);
        self.current
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn types_reject_out_of_range_turns_and_stages() {
        for value in [0, 112, u64::MAX] {
            assert!(GameTurn::new(value).is_err());
        }
        for value in [0, 4, u64::MAX] {
            assert!(OperationsStage::new(value).is_err());
        }
    }

    #[test]
    fn operations_stage_phase_labels_preserve_the_source_gap() {
        let letters: String = JOINT_STAGE_PHASES
            .iter()
            .chain(PLAYER_STAGE_PHASES.iter())
            .map(|phase| phase.letter())
            .collect();
        assert_eq!(letters, "ABCDEFGHJKL");
    }
}
