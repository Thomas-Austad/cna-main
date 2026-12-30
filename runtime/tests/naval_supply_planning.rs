use cna_clock::event_log::{BundleIdentity, EventStore};
use cna_runtime::{
    CommandPublication, DurableEventStore, FileSaveRepository, naval_supply_planning::*,
    stage_weather::Side,
};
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
fn exact_source_faces_and_calendar() {
    let t = ForwardSupplyTables::verified().unwrap();
    for (side, values, due) in [
        (
            Side::Axis,
            [0, 1, 1, 2, 2, 3],
            CalendarWeek {
                game_turn: 3,
                year: 1940,
                month: 10,
                week: 1,
            },
        ),
        (
            Side::Cw,
            [1, 1, 2, 2, 3, 3],
            CalendarWeek {
                game_turn: 5,
                year: 1940,
                month: 10,
                week: 3,
            },
        ),
    ] {
        assert_eq!(t.due(side), due);
        for (i, n) in values.into_iter().enumerate() {
            assert_eq!(t.quantity(side, i as u8 + 1).unwrap(), n)
        }
        for bad in [0, 7, 255] {
            assert!(t.quantity(side, bad).is_err())
        }
    }
}
#[test]
fn durable_fixed_initiative_and_both_forward_supply_rolls() {
    let bundle =
        BundleIdentity::from_components(1, "a".repeat(64), "b".repeat(40), "c".repeat(40)).unwrap();
    // Independent SHA256 Python oracle, prior entry [1;32].
    // All six faces per side, including rejection for each side and both orders.
    for (seed, axis, cw) in [
        (0, (6, 1), (1, 1)),
        (1, (4, 1), (1, 1)),
        (2, (2, 1), (4, 1)),
        (3, (5, 1), (5, 1)),
        (5, (3, 1), (2, 1)),
        (7, (1, 1), (3, 1)),
        (23, (3, 2), (3, 1)),
        (25, (5, 1), (6, 2)),
    ] {
        let a = ForwardSupplyAuthority::controlled_graziani_gt1_after_verified_entry(
            [1; 32], [seed; 32],
        )
        .unwrap();
        let root = (0..4096)
            .find_map(|i| {
                let p = std::env::temp_dir().join(format!(
                    "cna-forward-supply-{}-{seed}-{i}",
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
        let mut store = DurableEventStore::new(
            repo.clone(),
            EventStore::new(initial.clone(), bundle.clone()).unwrap(),
        )
        .unwrap();
        let initiative = FixedInitiativeCommand {
            game_turn: 1,
            phase: PreludePhase::IInitiative,
        };
        let plan = |actor| PlanSupplyCommand {
            actor,
            game_turn: 1,
            phase: PreludePhase::IINavalSupplyPlanning,
        };
        let reject_plan = |s: &mut DurableEventStore<ForwardSupplyState>,
                           actor,
                           id: &str,
                           v: u64,
                           c: PlanSupplyCommand| {
            let before = capture(&root);
            let old = s.store().state().clone();
            assert!(plan_forward_supply(s, &a, actor, id, v, c).is_err());
            assert_eq!(s.store().state(), &old);
            assert_eq!(capture(&root), before);
        };
        let reject_init = |s: &mut DurableEventStore<ForwardSupplyState>,
                           id: &str,
                           v: u64,
                           c: FixedInitiativeCommand| {
            let before = capture(&root);
            let old = s.store().state().clone();
            assert!(record_fixed_initiative(s, &a, id, v, c).is_err());
            assert_eq!(s.store().state(), &old);
            assert_eq!(capture(&root), before);
        };
        reject_plan(&mut store, Side::Axis, "early", 0, plan(Side::Axis));
        reject_init(
            &mut store,
            "wrong-phase",
            0,
            FixedInitiativeCommand {
                phase: PreludePhase::IINavalSupplyPlanning,
                ..initiative.clone()
            },
        );
        reject_init(
            &mut store,
            "wrong-turn",
            0,
            FixedInitiativeCommand {
                game_turn: 2,
                ..initiative.clone()
            },
        );
        reject_init(&mut store, "stale", 1, initiative.clone());
        assert_eq!(store.store().state(), &initial);
        record_fixed_initiative(&mut store, &a, "initiative", 0, initiative.clone()).unwrap();
        assert_eq!(store.store().state().initiative(), Some(Side::Axis));
        assert_eq!(
            store.store().state().phase(),
            PreludePhase::IINavalSupplyPlanning
        );
        let before = capture(&root);
        assert_eq!(
            record_fixed_initiative(&mut store, &a, "initiative", 0, initiative.clone())
                .unwrap()
                .publication,
            CommandPublication::Duplicate
        );
        assert_eq!(capture(&root), before);
        reject_init(&mut store, "repeat-init", 1, initiative.clone());
        reject_plan(&mut store, Side::Cw, "foreign", 1, plan(Side::Axis));
        reject_plan(
            &mut store,
            Side::Axis,
            "wrong-turn",
            1,
            PlanSupplyCommand {
                game_turn: 2,
                ..plan(Side::Axis)
            },
        );
        reject_plan(
            &mut store,
            Side::Axis,
            "wrong-plan-phase",
            1,
            PlanSupplyCommand {
                phase: PreludePhase::IInitiative,
                ..plan(Side::Axis)
            },
        );
        reject_plan(&mut store, Side::Axis, "stale-plan", 0, plan(Side::Axis));
        let first = if seed % 2 == 0 { Side::Axis } else { Side::Cw };
        let second = if first == Side::Axis {
            Side::Cw
        } else {
            Side::Axis
        };
        plan_forward_supply(&mut store, &a, first, "first-plan", 1, plan(first)).unwrap();
        assert_eq!(store.store().state().entitlement(second), None);
        reject_plan(&mut store, first, "reroll-first", 2, plan(first));
        let saved = repo.load_latest_json().unwrap();
        let replay = load_forward_supply(saved.json(), &bundle, &a).unwrap();
        assert_eq!(replay.state(), store.store().state());
        let mut store = DurableEventStore::new(repo.clone(), replay).unwrap();
        plan_forward_supply(&mut store, &a, second, "second-plan", 2, plan(second)).unwrap();
        assert_eq!(store.store().version(), 3);
        let state = store.store().state();
        assert!(state.both_forward_entitlements_recorded());
        assert_eq!(state.phase(), PreludePhase::IINavalSupplyPlanning); // deliberately NO phase advance
        for (side, (die, counter), column, quantities, due) in [
            (
                Side::Axis,
                axis,
                PlanningColumn::AxisB,
                [0, 1, 1, 2, 2, 3],
                CalendarWeek {
                    game_turn: 3,
                    year: 1940,
                    month: 10,
                    week: 1,
                },
            ),
            (
                Side::Cw,
                cw,
                PlanningColumn::CwI,
                [1, 1, 2, 2, 3, 3],
                CalendarWeek {
                    game_turn: 5,
                    year: 1940,
                    month: 10,
                    week: 3,
                },
            ),
        ] {
            let r = state.entitlement(side).unwrap();
            assert_eq!(
                (
                    r.owner,
                    r.die,
                    r.random_counter,
                    r.column,
                    r.real_supply_units,
                    r.due
                ),
                (
                    side,
                    die,
                    counter,
                    column,
                    quantities[usize::from(die - 1)],
                    due
                )
            );
            assert_eq!(
                r.planned_at,
                CalendarWeek {
                    game_turn: 1,
                    year: 1940,
                    month: 9,
                    week: 3
                }
            );
        }
        let before = capture(&root);
        assert_eq!(
            plan_forward_supply(&mut store, &a, second, "second-plan", 2, plan(second))
                .unwrap()
                .publication,
            CommandPublication::Duplicate
        );
        assert_eq!(capture(&root), before);
        reject_plan(&mut store, second, "reroll-second", 3, plan(second));
        reject_plan(&mut store, first, "second-plan", 3, plan(first));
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
            ("real_supply_units", serde_json::json!(99)),
            ("die", serde_json::json!(0)),
            ("random_counter", serde_json::json!(999)),
            (
                "due",
                serde_json::json!({"game_turn":4,"year":1940,"month":10,"week":2}),
            ),
        ] {
            let mut forged = original.clone();
            forged["state"]["axis"][field] = value;
            assert!(load_forward_supply(&forged.to_string(), &bundle, &a).is_err());
        }
        let mut forged = original.clone();
        forged["initial_state"] = forged["state"].clone();
        assert!(load_forward_supply(&forged.to_string(), &bundle, &a).is_err());
        let mut forged = original.clone();
        forged["transactions"][1]["events"][0]["payload"]["command"]["game_turn"] =
            serde_json::json!(2);
        assert!(load_forward_supply(&forged.to_string(), &bundle, &a).is_err());
        assert!(serde_json::from_value::<PlanSupplyCommand>(serde_json::json!({"actor":"axis","game_turn":1,"phase":"ii-naval-supply-planning","die":6})).is_err());
        fs::remove_dir_all(root).unwrap();
    }
    assert!(
        ForwardSupplyAuthority::controlled_graziani_gt1_after_verified_entry([0; 32], [0; 32])
            .is_err()
    );
}
