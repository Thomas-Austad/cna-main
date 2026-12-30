use cna_clock::event_log::{BundleIdentity, EventStore};
use cna_runtime::stage_weather::*;
use cna_runtime::{CommandPublication, DurableEventStore, FileSaveRepository};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

#[test]
fn source_calendar_and_all_sequential_faces() {
    let t = WeatherTables::verified().unwrap();
    use Season::*;
    use Weather::*;
    for turn in 1..=111 {
        let expected = match turn {
            1..=12 | 49..=60 | 97..=108 => Autumn,
            13..=24 | 61..=72 | 109..=111 => Winter,
            25..=36 | 73..=84 => Spring,
            _ => Summer,
        };
        assert_eq!(t.season(turn).unwrap(), expected, "GT {turn}");
    }
    assert!(t.season(0).is_err());
    assert!(t.season(112).is_err());
    for (season, expected) in [
        (Spring, [20, 9, 5, 2]),
        (Summer, [9, 20, 7, 0]),
        (Autumn, [17, 11, 3, 5]),
        (Winter, [26, 0, 0, 10]),
    ] {
        let mut counts = [0; 4];
        for a in 1..=6 {
            for b in 1..=6 {
                let d = a * 10 + b;
                let oracle = match season {
                    Spring => match d {
                        11..=42 => Normal,
                        43..=55 => Hot,
                        56..=64 => Sandstorm,
                        _ => Rainstorm,
                    },
                    Summer => match d {
                        11..=23 => Normal,
                        24..=55 => Hot,
                        _ => Sandstorm,
                    },
                    Autumn => match d {
                        11..=35 => Normal,
                        36..=54 => Hot,
                        55..=61 => Sandstorm,
                        _ => Rainstorm,
                    },
                    Winter => {
                        if d <= 52 {
                            Normal
                        } else {
                            Rainstorm
                        }
                    }
                };
                let actual = t.result(season, a, b).unwrap();
                assert_eq!(actual, oracle);
                counts[match actual {
                    Normal => 0,
                    Hot => 1,
                    Sandstorm => 2,
                    Rainstorm => 3,
                }] += 1;
            }
        }
        assert_eq!(counts, expected);
        for bad in [0, 7, 9, 255] {
            assert!(t.result(season, bad, 1).is_err());
            assert!(t.result(season, 1, bad).is_err());
        }
    }
    use Sheet::*;
    for (i, expected) in [
        vec![A, B],
        vec![C, D],
        vec![D, E],
        vec![B, C],
        vec![B, D],
        vec![B, C, D],
    ]
    .into_iter()
    .enumerate()
    {
        assert_eq!(t.storm_sheets(i as u8 + 1).unwrap(), expected);
    }
    assert!(t.storm_sheets(0).is_err());
    assert!(t.storm_sheets(7).is_err());
}
fn capture(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn walk(root: &Path, p: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
        for e in fs::read_dir(p).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                walk(root, &p, out)
            } else {
                out.insert(
                    p.strip_prefix(root).unwrap().to_owned(),
                    fs::read(p).unwrap(),
                );
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, root, &mut out);
    out
}
#[test]
fn durable_stage_weather_replay_rng_and_rejections() {
    let stage = OperationsStage {
        game_turn: 1,
        operations_stage: 1,
    };
    let bundle =
        BundleIdentity::from_components(1, "a".repeat(64), "b".repeat(40), "c".repeat(40)).unwrap();
    // Independent Python SHA256 oracle; 74 includes a rejected byte.
    for (seed, dice, weather, loc, counter, sheets) in [
        (3, [2, 4], Weather::Normal, None, 2, vec![]),
        (
            5,
            [4, 6],
            Weather::Hot,
            None,
            2,
            vec![Sheet::A, Sheet::B, Sheet::C, Sheet::D, Sheet::E],
        ),
        (
            0,
            [6, 6],
            Weather::Rainstorm,
            Some(3),
            3,
            vec![Sheet::D, Sheet::E],
        ),
        (
            74,
            [5, 6],
            Weather::Sandstorm,
            Some(4),
            4,
            vec![Sheet::B, Sheet::C],
        ),
    ] {
        let authority = StageWeatherAuthority::after_verified_declaration(
            stage,
            Side::Axis,
            DeclaredPlayer::A,
            [seed; 32],
        )
        .unwrap();
        let initial = StageWeatherState::new(&authority).unwrap();
        let root = (0..4096)
            .find_map(|i| {
                let p = std::env::temp_dir().join(format!(
                    "cna-stage-weather-{}-{seed}-{i}",
                    std::process::id()
                ));
                match fs::create_dir(&p) {
                    Ok(()) => Some(p),
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => None,
                    Err(e) => panic!("{e}"),
                }
            })
            .unwrap();
        let repo = FileSaveRepository::new(&root).unwrap();
        let mut store = DurableEventStore::new(
            repo.clone(),
            EventStore::new(initial.clone(), bundle.clone()).unwrap(),
        )
        .unwrap();
        let cmd = ResolveWeatherCommand {
            actor: Side::Axis,
            stage,
            phase: "B-weather".into(),
        };
        let reject = |s: &mut DurableEventStore<StageWeatherState>,
                      id: &str,
                      version: u64,
                      c: ResolveWeatherCommand| {
            let before = capture(&root);
            let state = s.store().state().clone();
            assert!(resolve_weather(s, &authority, id, version, c).is_err());
            assert_eq!(s.store().state(), &state);
            assert_eq!(capture(&root), before);
        };
        reject(
            &mut store,
            "actor",
            0,
            ResolveWeatherCommand {
                actor: Side::Cw,
                ..cmd.clone()
            },
        );
        reject(
            &mut store,
            "phase",
            0,
            ResolveWeatherCommand {
                phase: "C-organisation".into(),
                ..cmd.clone()
            },
        );
        reject(
            &mut store,
            "stage",
            0,
            ResolveWeatherCommand {
                stage: OperationsStage {
                    game_turn: 1,
                    operations_stage: 2,
                },
                ..cmd.clone()
            },
        );
        reject(&mut store, "stale", 1, cmd.clone());
        assert_eq!(store.store().state(), &initial);
        let outcome = WeatherOutcome {
            dice,
            weather,
            location_die: loc,
            affected_sheets: sheets,
        };
        assert!(matches!(
            resolve_weather(&mut store, &authority, "roll", 0, cmd.clone())
                .unwrap()
                .publication,
            CommandPublication::Published(_)
        ));
        assert_eq!(store.store().state().outcome(), Some(&outcome));
        assert_eq!(store.store().state().random_counter(), counter);
        let before = capture(&root);
        assert_eq!(
            resolve_weather(&mut store, &authority, "roll", 0, cmd.clone())
                .unwrap()
                .publication,
            CommandPublication::Duplicate
        );
        assert_eq!(capture(&root), before);
        reject(&mut store, "reroll", 1, cmd.clone());
        let json = repo.load_latest_json().unwrap();
        let replay = load_stage_weather(json.json(), &bundle, &authority).unwrap();
        assert_eq!(replay.version(), 1);
        assert_eq!(replay.state(), store.store().state());
        let mut reopened = DurableEventStore::new(repo.clone(), replay).unwrap();
        reject(&mut reopened, "after-reopen", 1, cmd.clone());
        let other = StageWeatherAuthority::after_verified_declaration(
            stage,
            Side::Axis,
            DeclaredPlayer::B,
            [seed; 32],
        )
        .unwrap();
        assert!(load_stage_weather(json.json(), &bundle, &other).is_err());
        let original: serde_json::Value = serde_json::from_str(json.json()).unwrap();
        for field in ["initial_state", "state"] {
            let mut forged = original.clone();
            forged[field]["random_counter"] = serde_json::json!(999);
            assert!(load_stage_weather(&forged.to_string(), &bundle, &authority).is_err());
        }
        let mut forged = original.clone();
        forged["initial_state"] = forged["state"].clone();
        assert!(load_stage_weather(&forged.to_string(), &bundle, &authority).is_err());
        let mut forged = original.clone();
        forged["state"]["outcome"]["dice"] = serde_json::json!([1, 1]);
        assert!(load_stage_weather(&forged.to_string(), &bundle, &authority).is_err());
        assert!(
            serde_json::from_value::<ResolveWeatherCommand>(
                serde_json::json!({"actor":"axis","stage":stage,"phase":"B-weather","dice":[1,1]})
            )
            .is_err()
        );
        fs::remove_dir_all(root).unwrap();
    }
    assert!(
        StageWeatherAuthority::after_verified_declaration(
            OperationsStage {
                game_turn: 1,
                operations_stage: 0
            },
            Side::Axis,
            DeclaredPlayer::A,
            [0; 32]
        )
        .is_err()
    );
}

#[test]
fn local_weather_keeps_geography_unknown_and_offmap_excluded() {
    let result = WeatherOutcome {
        dice: [5, 5],
        weather: Weather::Sandstorm,
        location_die: Some(3),
        affected_sheets: vec![Sheet::D, Sheet::E],
    };
    let map = |sheet, delta, north_of_coastal_hexes| WeatherLocation::Map {
        sheet,
        delta,
        north_of_coastal_hexes,
    };
    assert_eq!(
        result.at(map(Sheet::E, Some(true), None)),
        LocalWeather::Known(Weather::Normal)
    );
    assert_eq!(
        result.at(map(Sheet::D, None, Some(true))),
        LocalWeather::Known(Weather::Normal)
    );
    assert_eq!(
        result.at(map(Sheet::D, None, None)),
        LocalWeather::Unresolved
    );
    assert_eq!(
        result.at(map(Sheet::E, None, Some(false))),
        LocalWeather::Unresolved
    );
    assert_eq!(
        result.at(map(Sheet::E, Some(false), Some(false))),
        LocalWeather::Known(Weather::Sandstorm)
    );
    assert_eq!(
        result.at(map(Sheet::A, None, None)),
        LocalWeather::Known(Weather::Normal)
    );
    assert_eq!(
        result.at(WeatherLocation::ExcludedOffMap),
        LocalWeather::Excluded
    );
    assert_eq!(
        result.at(WeatherLocation::AlliedOffMapAirfield),
        LocalWeather::Known(Weather::Sandstorm)
    );
}
