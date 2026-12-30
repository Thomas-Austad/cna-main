use cna_clock::event_log::{BundleIdentity, EventStore};
use cna_runtime::{
    CommandPublication, DurableEventStore, FileSaveRepository, naval_supply_planning::*,
    stage_weather::Side,
};
use sha2::{Digest, Sha256};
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
fn finish_legacy_prelude(
    store: &mut DurableEventStore<ForwardSupplyState>,
    a: &ForwardSupplyAuthority,
) {
    record_fixed_initiative(
        store,
        a,
        "initiative",
        0,
        FixedInitiativeCommand {
            game_turn: 1,
            phase: PreludePhase::IInitiative,
        },
    )
    .unwrap();
    for (i, side) in [Side::Axis, Side::Cw].into_iter().enumerate() {
        plan_forward_supply(
            store,
            a,
            side,
            format!("supply-{i}"),
            1 + i as u64,
            PlanSupplyCommand {
                actor: side,
                game_turn: 1,
                phase: PreludePhase::IINavalSupplyPlanning,
            },
        )
        .unwrap();
    }
    plan_forward_motorisation(
        store,
        a,
        Side::Cw,
        "motor",
        3,
        PlanSupplyCommand {
            actor: Side::Cw,
            game_turn: 1,
            phase: PreludePhase::IINavalSupplyPlanning,
        },
    )
    .unwrap();
}
#[test]
fn secret_opening_allowance_roll_and_replay() {
    let bundle =
        BundleIdentity::from_components(1, "a".repeat(64), "b".repeat(40), "c".repeat(40)).unwrap();
    // Fixed independent Python SHA256 oracle, all six accepted faces plus
    // one rejected byte. No campaign modifier, no player-supplied dice.
    for (seed, die, counter) in [
        (0, 6, 1),
        (1, 4, 1),
        (2, 1, 1),
        (5, 2, 1),
        (7, 3, 1),
        (9, 5, 1),
        (167, 4, 2),
    ] {
        let a = ForwardSupplyAuthority::controlled_graziani_gt1_after_verified_entry(
            [1; 32], [seed; 32],
        )
        .unwrap();
        let root = (0..4096)
            .find_map(|i| {
                let p = std::env::temp_dir().join(format!(
                    "cna-secret-opening-naval-{}-{seed}-{i}",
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
        let initial = ForwardSupplyState::new(&a);
        let cw_before =
            serde_json::to_string(&initial.opening_naval_allowance_view(Side::Cw)).unwrap();
        assert_eq!(cw_before, "null");
        assert!(initial.opening_naval_allowance_view(Side::Axis).is_none());
        let mut store = DurableEventStore::new(
            repo.clone(),
            EventStore::new(initial.clone(), bundle.clone()).unwrap(),
        )
        .unwrap();
        let cmd = PlanSupplyCommand {
            actor: Side::Axis,
            game_turn: 1,
            phase: PreludePhase::IInitiative,
        };
        let reject = |s: &mut DurableEventStore<ForwardSupplyState>,
                      actor,
                      id: &str,
                      v: u64,
                      c: PlanSupplyCommand| {
            let before = capture(&root);
            let old = s.store().state().clone();
            assert!(record_opening_naval_allowance(s, &a, actor, id, v, c).is_err());
            assert_eq!(s.store().state(), &old);
            assert_eq!(capture(&root), before);
        };
        reject(&mut store, Side::Cw, "foreign", 0, cmd.clone());
        reject(
            &mut store,
            Side::Cw,
            "cw",
            0,
            PlanSupplyCommand {
                actor: Side::Cw,
                ..cmd.clone()
            },
        );
        reject(
            &mut store,
            Side::Axis,
            "wrong-turn",
            0,
            PlanSupplyCommand {
                game_turn: 2,
                ..cmd.clone()
            },
        );
        reject(
            &mut store,
            Side::Axis,
            "wrong-phase",
            0,
            PlanSupplyCommand {
                phase: PreludePhase::IINavalSupplyPlanning,
                ..cmd.clone()
            },
        );
        reject(&mut store, Side::Axis, "stale", 1, cmd.clone());
        assert_eq!(store.store().state(), &initial);
        assert!(matches!(
            record_opening_naval_allowance(&mut store, &a, Side::Axis, "allowance", 0, cmd.clone())
                .unwrap()
                .publication,
            CommandPublication::Published(_)
        ));
        let state = store.store().state().clone();
        assert_eq!(state.phase(), PreludePhase::IInitiative);
        assert_eq!(state.initiative(), None);
        assert_eq!(
            state.opening_naval_allowance_view(Side::Axis),
            Some(OpeningNavalAllowanceView {
                initial_allowance: die
            })
        );
        assert_eq!(
            serde_json::to_value(state.opening_naval_allowance_view(Side::Axis)).unwrap(),
            serde_json::json!({"initial_allowance":die})
        );
        assert_eq!(
            serde_json::to_string(&state.opening_naval_allowance_view(Side::Cw)).unwrap(),
            cw_before
        );
        let raw = serde_json::to_value(&state).unwrap();
        assert_eq!(
            raw["axis_opening_naval_allowance"]["random_counter"],
            counter
        );
        assert!(!raw.to_string().contains("\"seed\""));
        let before = capture(&root);
        assert_eq!(
            record_opening_naval_allowance(&mut store, &a, Side::Axis, "allowance", 0, cmd.clone())
                .unwrap()
                .publication,
            CommandPublication::Duplicate
        );
        assert_eq!(capture(&root), before);
        reject(&mut store, Side::Axis, "reroll", 1, cmd.clone());
        let saved = repo.load_latest_json().unwrap();
        let replay = load_forward_supply(saved.json(), &bundle, &a).unwrap();
        assert_eq!(replay.state(), &state);
        assert_eq!(replay.version(), 1);
        let mut store = DurableEventStore::new(repo.clone(), replay).unwrap();
        let fixed = FixedInitiativeCommand {
            game_turn: 1,
            phase: PreludePhase::IInitiative,
        };
        record_fixed_initiative(&mut store, &a, "initiative", 1, fixed).unwrap();
        reject(&mut store, Side::Axis, "late", 2, cmd.clone());
        for (i, side) in [Side::Axis, Side::Cw].into_iter().enumerate() {
            plan_forward_supply(
                &mut store,
                &a,
                side,
                format!("supply-{i}"),
                2 + i as u64,
                PlanSupplyCommand {
                    actor: side,
                    game_turn: 1,
                    phase: PreludePhase::IINavalSupplyPlanning,
                },
            )
            .unwrap();
        }
        plan_forward_motorisation(
            &mut store,
            &a,
            Side::Cw,
            "motor",
            4,
            PlanSupplyCommand {
                actor: Side::Cw,
                game_turn: 1,
                phase: PreludePhase::IINavalSupplyPlanning,
            },
        )
        .unwrap();
        assert_eq!(store.store().version(), 5);
        assert_eq!(
            store.store().state().phase(),
            PreludePhase::IINavalSupplyPlanning
        );
        assert_eq!(
            store
                .store()
                .state()
                .opening_naval_allowance_view(Side::Axis),
            Some(OpeningNavalAllowanceView {
                initial_allowance: die
            })
        );
        assert_eq!(
            serde_json::to_string(&store.store().state().opening_naval_allowance_view(Side::Cw))
                .unwrap(),
            cw_before
        );
        let legacy_dir = root.join("legacy-comparison");
        fs::create_dir(&legacy_dir).unwrap();
        let legacy_repo = FileSaveRepository::new(&legacy_dir).unwrap();
        let mut legacy = DurableEventStore::new(
            legacy_repo,
            EventStore::new(ForwardSupplyState::new(&a), bundle.clone()).unwrap(),
        )
        .unwrap();
        finish_legacy_prelude(&mut legacy, &a);
        for side in [Side::Axis, Side::Cw] {
            assert_eq!(
                store.store().state().entitlement(side),
                legacy.store().state().entitlement(side)
            );
        }
        assert_eq!(
            store.store().state().motorisation(),
            legacy.store().state().motorisation()
        );
        let saved = repo.load_latest_json().unwrap();
        let replay = load_forward_supply(saved.json(), &bundle, &a).unwrap();
        assert_eq!(replay.state(), store.store().state());
        let other = ForwardSupplyAuthority::controlled_graziani_gt1_after_verified_entry(
            [2; 32], [seed; 32],
        )
        .unwrap();
        assert!(load_forward_supply(saved.json(), &bundle, &other).is_err());
        let original: serde_json::Value = serde_json::from_str(saved.json()).unwrap();
        for (field, value) in [
            ("initial_allowance", serde_json::json!(8)),
            ("random_counter", serde_json::json!(999)),
            ("owner", serde_json::json!("cw")),
        ] {
            let mut forged = original.clone();
            forged["state"]["axis_opening_naval_allowance"][field] = value;
            assert!(load_forward_supply(&forged.to_string(), &bundle, &a).is_err());
        }
        let mut forged = original.clone();
        forged["initial_state"]["axis_opening_naval_allowance"] =
            original["state"]["axis_opening_naval_allowance"].clone();
        assert!(load_forward_supply(&forged.to_string(), &bundle, &a).is_err());
        let mut forged = original.clone();
        forged["transactions"][0]["events"][0]["payload"]["command"]["actor"] =
            serde_json::json!("cw");
        assert!(load_forward_supply(&forged.to_string(), &bundle, &a).is_err());
        assert!(
            serde_json::from_value::<PlanSupplyCommand>(
                serde_json::json!({"actor":"axis","game_turn":1,"phase":"i-initiative","die":6})
            )
            .is_err()
        );
        fs::remove_dir_all(root).unwrap();
    }
}
#[test]
fn legacy_without_allowance_stays_byte_compatible_and_fenced() {
    let bundle =
        BundleIdentity::from_components(1, "a".repeat(64), "b".repeat(40), "c".repeat(40)).unwrap();
    let a = ForwardSupplyAuthority::controlled_graziani_gt1_after_verified_entry([1; 32], [0; 32])
        .unwrap();
    let root = (0..4096)
        .find_map(|i| {
            let p = std::env::temp_dir().join(format!(
                "cna-legacy-without-naval-{}-{i}",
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
        EventStore::new(ForwardSupplyState::new(&a), bundle.clone()).unwrap(),
    )
    .unwrap();
    finish_legacy_prelude(&mut store, &a);
    let old = repo.load_latest_json().unwrap();
    assert!(!old.json().contains("axis_opening_naval_allowance"));
    // Actual pristine b7c1e02 native build, same synthetic seed, IDs and commands.
    let actual = Sha256::digest(old.json().as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    assert_eq!(
        actual,
        "54bae9665f3596fa7e79edb3b18b6ad7e237c93d11d3a761de555c0a637d4320"
    );
    let replay = load_forward_supply(old.json(), &bundle, &a).unwrap();
    assert_eq!(replay.save_json().unwrap(), old.json());
    assert!(
        replay
            .state()
            .opening_naval_allowance_view(Side::Axis)
            .is_none()
    );
    let before = capture(&root);
    let mut store = DurableEventStore::new(repo.clone(), replay).unwrap();
    assert!(
        record_opening_naval_allowance(
            &mut store,
            &a,
            Side::Axis,
            "late",
            4,
            PlanSupplyCommand {
                actor: Side::Axis,
                game_turn: 1,
                phase: PreludePhase::IInitiative
            }
        )
        .is_err()
    );
    assert_eq!(capture(&root), before);
    fs::remove_dir_all(root).unwrap();
}
