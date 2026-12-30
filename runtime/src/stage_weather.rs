//! Isolated Land Game stage B weather transaction. The caller must possess
//! verified initiative/declaration authority; no live-session/Start integration.
use crate::{DurableCommandError, DurableEventStore, DurableTransactionReceipt};
use cna_clock::event_log::{
    BundleIdentity, EventLogError, EventStore, GameEvent, LoggedEvent, MigrationRegistry,
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, path::Path};

pub const WEATHER_EVENT: &str = "land.stage-weather";
const PHASE: &str = "B-weather";
const DOMAIN: &[u8] = b"cna-stage-weather-v1\0";
const RULES: [(&str, &str); 4] = [
    (
        "rules/20-sequence-of-play.md",
        "ea81b728909089c17aa60c1f5477a2dcfb84dd9bcc2e2c92971c732202f29acb",
    ),
    (
        "rules/90-special.md",
        "0c466a3b064d9d66b98c2880000b1161916b6b3510baadd9165e42651d4bf322",
    ),
    (
        "data/errata/E-025.json",
        "641f00972550e59e982971b23db701dd8b6ce761ec60135af76491280a250ec3",
    ),
    (
        "data/errata/INDEX.md",
        "f1584592772fbffabdefa1243621aa51c9aa74422eb73207c6e537cf9cc09c37",
    ),
];
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Season {
    Spring,
    Summer,
    Autumn,
    Winter,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Weather {
    Normal,
    Hot,
    Sandstorm,
    Rainstorm,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sheet {
    A,
    B,
    C,
    D,
    E,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    Axis,
    Cw,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeclaredPlayer {
    A,
    B,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OperationsStage {
    pub game_turn: u16,
    pub operations_stage: u8,
}
#[derive(Deserialize)]
struct Rows<T> {
    rows: Vec<T>,
}
#[derive(Deserialize)]
struct Date {
    month: u8,
    week: u8,
}
impl Date {
    fn index(&self) -> u8 {
        (self.month - 1) * 4 + self.week
    }
}
#[derive(Deserialize)]
struct CalendarRow {
    game_turn: u16,
    #[serde(flatten)]
    date: Date,
}
#[derive(Deserialize)]
struct SeasonRow {
    season: Season,
    from: Date,
    to: Date,
}
#[derive(Deserialize)]
struct Range {
    from: u8,
    to: u8,
}
#[derive(Deserialize)]
struct WeatherRow {
    season: Season,
    weather: BTreeMap<Weather, Option<Range>>,
}
#[derive(Deserialize)]
struct LocationRow {
    die: u8,
    sections: Vec<Sheet>,
}
pub struct WeatherTables {
    calendar: Vec<CalendarRow>,
    seasons: Vec<SeasonRow>,
    weather: Vec<WeatherRow>,
    location: Vec<LocationRow>,
}
fn source<T: DeserializeOwned>(root: &Path, path: &str, pin: &str) -> Result<Vec<T>, String> {
    let bytes = crate::map_geometry::source_bytes(root, path, pin)?;
    serde_json::from_slice::<Rows<T>>(&bytes)
        .map(|v| v.rows)
        .map_err(|e| e.to_string())
}
impl WeatherTables {
    pub fn verified() -> Result<Self, String> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../vendor/cna");
        for (path, pin) in RULES {
            crate::map_geometry::source_bytes(&root, path, pin)?;
        }
        Ok(Self {
            calendar: source(
                &root,
                "data/tables/calendar.json",
                "8873d7a56385fec1288ec71945ad7df6ed7cd7073457744f42f4ef639ae491fa",
            )?,
            seasons: source(
                &root,
                "data/tables/seasons.json",
                "9ff73cda2b89d17d83d3c1616cbb35919e1cd374d0cd4ac4a4b69212da7c8984",
            )?,
            weather: source(
                &root,
                "data/tables/weather.json",
                "1b9e46b7de161dc6f95b28f123918b10b9581b6f84389957fe13105f3e7b049a",
            )?,
            location: source(
                &root,
                "data/tables/foul-weather-location.json",
                "0638658b1264d492eef32147a71ff6afce33e0da7bab6a518c29195464d134be",
            )?,
        })
    }
    pub fn season(&self, turn: u16) -> Result<Season, String> {
        let d = self
            .calendar
            .iter()
            .find(|r| r.game_turn == turn)
            .ok_or("turn outside calendar")?
            .date
            .index();
        let mut matches = self.seasons.iter().filter(|r| {
            let (a, b) = (r.from.index(), r.to.index());
            if a <= b {
                (a..=b).contains(&d)
            } else {
                d >= a || d <= b
            }
        });
        let s = matches.next().ok_or("no season")?.season;
        if matches.next().is_some() {
            return Err("multiple seasons".into());
        }
        Ok(s)
    }
    pub fn result(&self, season: Season, first: u8, second: u8) -> Result<Weather, String> {
        if !(1..=6).contains(&first) || !(1..=6).contains(&second) {
            return Err("invalid d6 digit".into());
        }
        let reading = first * 10 + second;
        let row = self
            .weather
            .iter()
            .find(|r| r.season == season)
            .ok_or("no weather row")?;
        let mut hits = row.weather.iter().filter(|(_, r)| {
            r.as_ref()
                .is_some_and(|r| (r.from..=r.to).contains(&reading))
        });
        let w = *hits.next().ok_or("no weather result")?.0;
        if hits.next().is_some() {
            return Err("multiple weather results".into());
        }
        Ok(w)
    }
    pub fn storm_sheets(&self, die: u8) -> Result<Vec<Sheet>, String> {
        if !(1..=6).contains(&die) {
            return Err("invalid location digit".into());
        }
        Ok(self
            .location
            .iter()
            .find(|r| r.die == die)
            .ok_or("no storm row")?
            .sections
            .clone())
    }
}

/// Trusted stage owner, not player input. The host must bind the prior
/// initiative declaration and committed random seed; no public command accepts
/// seed, dice, initiative or declared player.
pub struct StageWeatherAuthority {
    stage: OperationsStage,
    initiative: Side,
    declared: DeclaredPlayer,
    seed: [u8; 32],
    tables: WeatherTables,
}
impl StageWeatherAuthority {
    pub fn after_verified_declaration(
        stage: OperationsStage,
        initiative: Side,
        declared: DeclaredPlayer,
        seed: [u8; 32],
    ) -> Result<Self, String> {
        let tables = WeatherTables::verified()?;
        tables.season(stage.game_turn)?;
        if !(1..=3).contains(&stage.operations_stage) {
            return Err("invalid operations stage".into());
        }
        Ok(Self {
            stage,
            initiative,
            declared,
            seed,
            tables,
        })
    }
    fn identity(&self) -> String {
        let mut h = Sha256::new();
        h.update(DOMAIN);
        h.update(b"authority\0");
        h.update(self.seed);
        h.update(self.stage.game_turn.to_be_bytes());
        h.update([
            self.stage.operations_stage,
            match self.initiative {
                Side::Axis => 0,
                Side::Cw => 1,
            },
            match self.declared {
                DeclaredPlayer::A => 0,
                DeclaredPlayer::B => 1,
            },
        ]);
        h.finalize().iter().map(|b| format!("{b:02x}")).collect()
    }
    fn roll(&self, counter: &mut u64) -> Result<u8, String> {
        // Each counter is a domain-separated SHA256 output. Rejection sampling
        // gives equal cardinality to every face; rejected bytes consume counters.
        loop {
            let mut h = Sha256::new();
            h.update(DOMAIN);
            h.update(b"die\0");
            h.update(self.seed);
            h.update(self.identity().as_bytes());
            h.update(counter.to_be_bytes());
            *counter = counter.checked_add(1).ok_or("random counter exhausted")?;
            let byte = h.finalize()[0];
            if byte < 252 {
                return Ok(byte % 6 + 1);
            }
        }
    }
    fn resolved(&self) -> Result<StageWeatherState, String> {
        let mut s = StageWeatherState::new(self)?;
        let first = self.roll(&mut s.random_counter)?;
        let second = self.roll(&mut s.random_counter)?;
        let weather = self.tables.result(s.season, first, second)?;
        let (location_die, affected_sheets) =
            if matches!(weather, Weather::Sandstorm | Weather::Rainstorm) {
                let die = self.roll(&mut s.random_counter)?;
                (Some(die), self.tables.storm_sheets(die)?)
            } else if weather == Weather::Hot {
                (None, vec![Sheet::A, Sheet::B, Sheet::C, Sheet::D, Sheet::E])
            } else {
                (None, vec![])
            };
        s.outcome = Some(WeatherOutcome {
            dice: [first, second],
            weather,
            location_die,
            affected_sheets,
        });
        Ok(s)
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WeatherOutcome {
    pub dice: [u8; 2],
    pub weather: Weather,
    pub location_die: Option<u8>,
    pub affected_sheets: Vec<Sheet>,
}
/// Caller may supply a source-verified land classification; missing coast
/// evidence is explicitly unknown, not assumed an affected hex.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WeatherLocation {
    Map {
        sheet: Sheet,
        delta: Option<bool>,
        north_of_coastal_hexes: Option<bool>,
    },
    ExcludedOffMap,
    AlliedOffMapAirfield,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocalWeather {
    Known(Weather),
    Excluded,
    Unresolved,
}
impl WeatherOutcome {
    pub fn at(&self, location: WeatherLocation) -> LocalWeather {
        let (sheet, delta, north) = match location {
            WeatherLocation::ExcludedOffMap => return LocalWeather::Excluded,
            WeatherLocation::AlliedOffMapAirfield => {
                return LocalWeather::Known(if self.affected_sheets.contains(&Sheet::E) {
                    self.weather
                } else {
                    Weather::Normal
                });
            }
            WeatherLocation::Map {
                sheet,
                delta,
                north_of_coastal_hexes,
            } => (sheet, delta, north_of_coastal_hexes),
        };
        if !self.affected_sheets.contains(&sheet) {
            return LocalWeather::Known(Weather::Normal);
        }
        if self.weather == Weather::Sandstorm {
            if north == Some(true) || (sheet == Sheet::E && delta == Some(true)) {
                return LocalWeather::Known(Weather::Normal);
            }
            if north.is_none() || (sheet == Sheet::E && delta.is_none()) {
                return LocalWeather::Unresolved;
            }
        }
        LocalWeather::Known(self.weather)
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StageWeatherState {
    authority_identity: String,
    stage: OperationsStage,
    initiative: Side,
    declared: DeclaredPlayer,
    season: Season,
    random_counter: u64,
    outcome: Option<WeatherOutcome>,
}
impl StageWeatherState {
    pub fn new(authority: &StageWeatherAuthority) -> Result<Self, String> {
        Ok(Self {
            authority_identity: authority.identity(),
            stage: authority.stage,
            initiative: authority.initiative,
            declared: authority.declared,
            season: authority.tables.season(authority.stage.game_turn)?,
            random_counter: 0,
            outcome: None,
        })
    }
    pub fn outcome(&self) -> Option<&WeatherOutcome> {
        self.outcome.as_ref()
    }
    pub fn random_counter(&self) -> u64 {
        self.random_counter
    }
    pub(crate) fn validate(&self, a: &StageWeatherAuthority) -> Result<(), String> {
        let expected = if self.outcome.is_none() {
            Self::new(a)?
        } else {
            a.resolved()?
        };
        if *self != expected {
            return Err("weather state differs from trusted deterministic result".into());
        }
        Ok(())
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResolveWeatherCommand {
    pub actor: Side,
    pub stage: OperationsStage,
    pub phase: String,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct WeatherEvent {
    authority_identity: String,
    command: ResolveWeatherCommand,
}
pub(crate) fn reduce(
    s: &mut StageWeatherState,
    event: &LoggedEvent,
    a: &StageWeatherAuthority,
) -> Result<(), String> {
    s.validate(a)?;
    if event.event_type != WEATHER_EVENT {
        return Err("unexpected weather event".into());
    }
    let e: WeatherEvent =
        serde_json::from_value(event.payload.clone()).map_err(|e| e.to_string())?;
    if e.authority_identity != a.identity()
        || e.command.actor != a.initiative
        || e.command.stage != a.stage
        || e.command.phase != PHASE
        || s.outcome.is_some()
    {
        return Err("weather actor/stage/phase mismatch or already resolved".into());
    }
    *s = a.resolved()?;
    Ok(())
}
fn invariant(e: String) -> DurableCommandError {
    DurableCommandError::Event(EventLogError::InvariantRejected(e))
}
pub(crate) fn weather_event(
    a: &StageWeatherAuthority,
    command: ResolveWeatherCommand,
) -> Result<GameEvent, String> {
    Ok(GameEvent::new(
        WEATHER_EVENT,
        serde_json::to_value(WeatherEvent {
            authority_identity: a.identity(),
            command,
        })
        .map_err(|e| e.to_string())?,
    ))
}
pub fn resolve_weather(
    store: &mut DurableEventStore<StageWeatherState>,
    a: &StageWeatherAuthority,
    request: impl Into<String>,
    version: u64,
    command: ResolveWeatherCommand,
) -> Result<DurableTransactionReceipt, DurableCommandError> {
    let s = store.store().state();
    s.validate(a).map_err(invariant)?;
    if store.store().version() == 0 && s.outcome.is_some() {
        return Err(invariant("resolved initial weather".into()));
    }
    let event = weather_event(a, command).map_err(invariant)?;
    store.transact(
        request,
        version,
        vec![event],
        |s, e| reduce(s, e, a),
        |s| s.validate(a),
    )
}
pub fn load_stage_weather(
    json: &str,
    bundle: &BundleIdentity,
    a: &StageWeatherAuthority,
) -> Result<EventStore<StageWeatherState>, EventLogError> {
    let mut first = true;
    EventStore::load_json(
        json,
        bundle,
        &MigrationRegistry::new(),
        |s, e| reduce(s, e, a),
        |s| {
            if first {
                first = false;
                if s.outcome.is_some() {
                    return Err("resolved initial weather".into());
                }
            }
            s.validate(a)
        },
    )
}
