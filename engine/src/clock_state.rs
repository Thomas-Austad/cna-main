//! Validated serialization and event-log adaptation for the tracked turn clock.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::event_log::{GameEvent, LoggedEvent};
use crate::{ClockError, ScenarioWindow, TimePoint, TurnClock};

pub const CLOCK_ADVANCE_EVENT: &str = "clock.advance";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClockPositionSnapshot {
    game_turn: u64,
    opstage: u64,
}

impl ClockPositionSnapshot {
    fn from_time_point(time_point: TimePoint) -> Self {
        Self {
            game_turn: u64::from(time_point.game_turn().get()),
            opstage: u64::from(time_point.opstage().get()),
        }
    }

    fn to_time_point(self) -> Result<TimePoint, ClockError> {
        TimePoint::new(self.game_turn, self.opstage)
    }

    pub const fn game_turn(self) -> u64 {
        self.game_turn
    }

    pub const fn opstage(self) -> u64 {
        self.opstage
    }
}

/// A serialization DTO that restores only through the clock's validated types.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TurnClockSnapshot {
    scenario_id: String,
    start: ClockPositionSnapshot,
    end: ClockPositionSnapshot,
    current: Option<ClockPositionSnapshot>,
}

impl TurnClockSnapshot {
    pub fn new(
        scenario_id: impl Into<String>,
        start: TimePoint,
        end: TimePoint,
        current: Option<TimePoint>,
    ) -> Result<Self, ClockError> {
        let window = ScenarioWindow::new(scenario_id, start, end)?;
        let clock = TurnClock::restore(window, current)?;
        Ok(Self::from_clock(&clock))
    }

    pub fn from_clock(clock: &TurnClock) -> Self {
        Self {
            scenario_id: clock.window().id().to_owned(),
            start: ClockPositionSnapshot::from_time_point(clock.window().start()),
            end: ClockPositionSnapshot::from_time_point(clock.window().end()),
            current: clock.current().map(ClockPositionSnapshot::from_time_point),
        }
    }

    pub fn restore(&self) -> Result<TurnClock, ClockError> {
        let window = ScenarioWindow::new(
            self.scenario_id.clone(),
            self.start.to_time_point()?,
            self.end.to_time_point()?,
        )?;
        TurnClock::restore(
            window,
            self.current
                .map(ClockPositionSnapshot::to_time_point)
                .transpose()?,
        )
    }

    pub fn validate(&self) -> Result<(), ClockError> {
        self.restore().map(|_| ())
    }

    pub fn current(&self) -> Result<Option<TimePoint>, ClockError> {
        self.restore().map(|clock| clock.current())
    }

    pub fn advance(&mut self) -> Result<Option<TimePoint>, ClockError> {
        let mut clock = self.restore()?;
        let next = clock.advance();
        *self = Self::from_clock(&clock);
        Ok(next)
    }

    pub fn scenario_id(&self) -> &str {
        &self.scenario_id
    }

    pub const fn start(&self) -> ClockPositionSnapshot {
        self.start
    }

    pub const fn end(&self) -> ClockPositionSnapshot {
        self.end
    }

    pub const fn current_position(&self) -> Option<ClockPositionSnapshot> {
        self.current
    }
}

pub fn advance_clock_event() -> GameEvent {
    GameEvent::new(CLOCK_ADVANCE_EVENT, json!({}))
}

/// Apply the existing clock transition as one event-log event.
pub fn reduce_clock_event(
    state: &mut TurnClockSnapshot,
    event: &LoggedEvent,
) -> Result<(), String> {
    if event.event_type != CLOCK_ADVANCE_EVENT {
        return Err(format!(
            "unsupported clock event type: {}",
            event.event_type
        ));
    }
    if !matches!(&event.payload, Value::Object(object) if object.is_empty()) {
        return Err("clock.advance does not accept a payload".to_owned());
    }
    if state
        .current()
        .map_err(|error| error.to_string())?
        .is_none()
    {
        return Err("cannot advance a finished clock".to_owned());
    }
    state.advance().map_err(|error| error.to_string())?;
    Ok(())
}

pub fn validate_clock_state(state: &TurnClockSnapshot) -> Result<(), String> {
    state.validate().map_err(|error| error.to_string())
}
