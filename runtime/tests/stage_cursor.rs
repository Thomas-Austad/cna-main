use cna_clock::event_log::{BundleIdentity, EventStore};
use cna_runtime::stage_cursor::*;
use cna_runtime::stage_weather::{OperationsStage, ResolveWeatherCommand, Sheet, Side, Weather};
use cna_runtime::{CommandPublication, DurableEventStore, FileSaveRepository};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};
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
fn controlled_declaration_weather_replay_and_failures() {
    let stage = OperationsStage {
        game_turn: 1,
        operations_stage: 1,
    };
    let bundle =
        BundleIdentity::from_components(1, "a".repeat(64), "b".repeat(40), "c".repeat(40)).unwrap();
    for (choice, order, dice, weather, loc, counter, sheets) in [
        (
            InitiativeChoice::First,
            PlayerOrder {
                player_a: Side::Axis,
                player_b: Side::Cw,
            },
            [5, 6],
            Weather::Sandstorm,
            Some(4),
            4,
            vec![Sheet::B, Sheet::C],
        ),
        (
            InitiativeChoice::Last,
            PlayerOrder {
                player_a: Side::Cw,
                player_b: Side::Axis,
            },
            [2, 4],
            Weather::Normal,
            None,
            2,
            vec![],
        ),
    ] {
        let a = VerifiedStageEntry::graziani_gt1_after_verified_prelude(
            stage,
            Side::Axis,
            [1; 32],
            None,
            [74; 32],
        )
        .unwrap();
        let initial = StageCursor::new(&a);
        let root = (0..4096)
            .find_map(|i| {
                let p = std::env::temp_dir()
                    .join(format!("cna-stage-cursor-{}-{i}", std::process::id()));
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
        let declare = DeclareCommand {
            actor: Side::Axis,
            stage,
            phase: StagePhase::ADeclaration,
            choice,
        };
        let roll = ResolveWeatherCommand {
            actor: Side::Axis,
            stage,
            phase: "B-weather".into(),
        };
        let reject_decl =
            |s: &mut DurableEventStore<StageCursor>, id: &str, v: u64, c: DeclareCommand| {
                let before = capture(&root);
                let old = s.store().state().clone();
                assert!(declare_initiative(s, &a, id, v, c).is_err());
                assert_eq!(s.store().state(), &old);
                assert_eq!(capture(&root), before);
            };
        let reject_roll =
            |s: &mut DurableEventStore<StageCursor>, id: &str, v: u64, c: ResolveWeatherCommand| {
                let before = capture(&root);
                let old = s.store().state().clone();
                assert!(resolve_stage_weather(s, &a, id, v, c).is_err());
                assert_eq!(s.store().state(), &old);
                assert_eq!(capture(&root), before);
            };
        reject_roll(&mut store, "early", 0, roll.clone());
        reject_decl(
            &mut store,
            "actor",
            0,
            DeclareCommand {
                actor: Side::Cw,
                ..declare.clone()
            },
        );
        reject_decl(
            &mut store,
            "phase",
            0,
            DeclareCommand {
                phase: StagePhase::BWeather,
                ..declare.clone()
            },
        );
        reject_decl(
            &mut store,
            "stage",
            0,
            DeclareCommand {
                stage: OperationsStage {
                    game_turn: 1,
                    operations_stage: 2,
                },
                ..declare.clone()
            },
        );
        reject_decl(&mut store, "stale", 1, declare.clone());
        assert_eq!(store.store().state(), &initial);
        assert!(matches!(
            declare_initiative(&mut store, &a, "declare", 0, declare.clone())
                .unwrap()
                .publication,
            CommandPublication::Published(_)
        ));
        let state = store.store().state();
        assert_eq!(state.phase(), StagePhase::BWeather);
        assert_eq!(state.order(), Some(order));
        assert!(state.weather().unwrap().outcome().is_none());
        assert_eq!(state.weather().unwrap().random_counter(), 0);
        let before = capture(&root);
        assert_eq!(
            declare_initiative(&mut store, &a, "declare", 0, declare.clone())
                .unwrap()
                .publication,
            CommandPublication::Duplicate
        );
        assert_eq!(capture(&root), before);
        reject_decl(
            &mut store,
            "change",
            1,
            DeclareCommand {
                choice: if choice == InitiativeChoice::First {
                    InitiativeChoice::Last
                } else {
                    InitiativeChoice::First
                },
                ..declare.clone()
            },
        );
        let first_json = repo.load_latest_json().unwrap();
        let first_replay = load_stage_cursor(first_json.json(), &bundle, &a).unwrap();
        assert_eq!(first_replay.state(), store.store().state());
        let mut store = DurableEventStore::new(repo.clone(), first_replay).unwrap();
        reject_roll(
            &mut store,
            "wrong-actor",
            1,
            ResolveWeatherCommand {
                actor: Side::Cw,
                ..roll.clone()
            },
        );
        reject_roll(
            &mut store,
            "wrong-stage",
            1,
            ResolveWeatherCommand {
                stage: OperationsStage {
                    game_turn: 1,
                    operations_stage: 3,
                },
                ..roll.clone()
            },
        );
        reject_roll(
            &mut store,
            "wrong-phase",
            1,
            ResolveWeatherCommand {
                phase: "A-declaration".into(),
                ..roll.clone()
            },
        );
        reject_roll(&mut store, "stale-roll", 0, roll.clone());
        assert!(matches!(
            resolve_stage_weather(&mut store, &a, "roll", 1, roll.clone())
                .unwrap()
                .publication,
            CommandPublication::Published(_)
        ));
        let state = store.store().state();
        assert_eq!(state.phase(), StagePhase::COrganisation);
        assert_eq!(state.order(), Some(order));
        let w = state.weather().unwrap();
        let o = w.outcome().unwrap();
        assert_eq!(
            (
                o.dice,
                o.weather,
                o.location_die,
                w.random_counter(),
                &o.affected_sheets
            ),
            (dice, weather, loc, counter, &sheets)
        );
        assert_eq!(store.store().version(), 2);
        let before = capture(&root);
        assert_eq!(
            resolve_stage_weather(&mut store, &a, "roll", 1, roll.clone())
                .unwrap()
                .publication,
            CommandPublication::Duplicate
        );
        assert_eq!(capture(&root), before);
        reject_roll(&mut store, "reroll", 2, roll.clone());
        reject_decl(&mut store, "late", 2, declare.clone());
        let json = repo.load_latest_json().unwrap();
        let replay = load_stage_cursor(json.json(), &bundle, &a).unwrap();
        assert_eq!(replay.state(), store.store().state());
        assert_eq!(replay.version(), 2);
        let mut reopened = DurableEventStore::new(repo.clone(), replay).unwrap();
        reject_roll(&mut reopened, "after-reopen", 2, roll.clone());
        let different = VerifiedStageEntry::graziani_gt1_after_verified_prelude(
            stage,
            Side::Axis,
            [2; 32],
            None,
            [74; 32],
        )
        .unwrap();
        assert!(load_stage_cursor(json.json(), &bundle, &different).is_err());
        let original: serde_json::Value = serde_json::from_str(json.json()).unwrap();
        for (field, value) in [
            ("phase", serde_json::json!("a-declaration")),
            ("authority_identity", serde_json::json!("forged")),
            (
                "order",
                serde_json::json!({"player_a":"axis","player_b":"axis"}),
            ),
            ("weather", serde_json::Value::Null),
        ] {
            let mut forged = original.clone();
            forged["state"][field] = value;
            assert!(load_stage_cursor(&forged.to_string(), &bundle, &a).is_err());
        }
        let mut forged = original.clone();
        forged["initial_state"] = forged["state"].clone();
        assert!(load_stage_cursor(&forged.to_string(), &bundle, &a).is_err());
        let mut forged = original.clone();
        forged["state"]["weather"]["random_counter"] = serde_json::json!(999);
        assert!(load_stage_cursor(&forged.to_string(), &bundle, &a).is_err());
        let mut forged = original.clone();
        forged["transactions"][0]["events"][0]["payload"]["command"]["actor"] =
            serde_json::json!("cw");
        assert!(load_stage_cursor(&forged.to_string(), &bundle, &a).is_err());
        fs::remove_dir_all(root).unwrap();
    }
}
#[test]
fn trusted_entry_constraints_and_no_player_supplied_authority() {
    let base = OperationsStage {
        game_turn: 1,
        operations_stage: 1,
    };
    let entry = |stage, side, prelude, previous| {
        VerifiedStageEntry::graziani_gt1_after_verified_prelude(
            stage, side, prelude, previous, [74; 32],
        )
    };
    assert!(entry(base, Side::Cw, [1; 32], None).is_err());
    assert!(entry(base, Side::Axis, [0; 32], None).is_err());
    assert!(entry(base, Side::Axis, [1; 32], Some([1; 32])).is_err());
    for os in [2, 3] {
        let stage = OperationsStage {
            operations_stage: os,
            ..base
        };
        assert!(entry(stage, Side::Axis, [1; 32], None).is_err());
        assert!(entry(stage, Side::Axis, [1; 32], Some([0; 32])).is_err());
        assert!(entry(stage, Side::Axis, [1; 32], Some([2; 32])).is_ok());
    }
    assert!(
        entry(
            OperationsStage {
                game_turn: 2,
                ..base
            },
            Side::Axis,
            [1; 32],
            None
        )
        .is_err()
    );
    assert!(
        entry(
            OperationsStage {
                operations_stage: 4,
                ..base
            },
            Side::Axis,
            [1; 32],
            Some([2; 32])
        )
        .is_err()
    );
    assert!(serde_json::from_value::<DeclareCommand>(serde_json::json!({"actor":"axis","stage":base,"phase":"a-declaration","choice":"first","seed":[1,2,3]})).is_err());
}
