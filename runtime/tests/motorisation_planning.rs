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
fn gt1_source_replacement_eligibility_and_medium_commitments() {
    let bundle =
        BundleIdentity::from_components(1, "a".repeat(64), "b".repeat(40), "c".repeat(40)).unwrap();
    let quantities = [10, 12, 15, 15, 18, 20];
    // Independent Python SHA256 oracle. Every medium die face and an
    // additional rejected-byte seed, with unchanged existing source supply RNG.
    for (seed, die, counter) in [
        (0, 5, 1),
        (2, 2, 1),
        (5, 4, 1),
        (6, 1, 1),
        (8, 3, 1),
        (9, 6, 1),
        (19, 5, 2),
    ] {
        let a = ForwardSupplyAuthority::controlled_graziani_gt1_after_verified_entry(
            [1; 32], [seed; 32],
        )
        .unwrap();
        let t = a.motorisation_tables();
        let e = t.eligibility();
        assert_eq!(
            (
                e.axis_toe_types_eligible,
                e.cw_toe_types_eligible,
                e.axis_medium_truck_eligible
            ),
            (0, 0, false)
        );
        assert_eq!(
            (
                e.axis_earliest_toe_planning_turn,
                e.axis_earliest_medium_planning_turn,
                e.cw_earliest_chart_planning_turn,
                e.cw_earliest_infantry_band_turn
            ),
            (2, 6, 3, 3)
        );
        assert_eq!(
            (
                e.cw_toe_arrival_embargo_until_year,
                e.cw_toe_arrival_embargo_until_month
            ),
            (1940, 11)
        );
        for (i, n) in quantities.into_iter().enumerate() {
            assert_eq!(t.quantity(i as u8 + 1).unwrap(), n)
        }
        for bad in [0, 7, 255] {
            assert!(t.quantity(bad).is_err())
        }
        let root = (0..4096)
            .find_map(|i| {
                let p = std::env::temp_dir().join(format!(
                    "cna-gt1-motorisation-{}-{seed}-{i}",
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
        let command = PlanSupplyCommand {
            actor: Side::Cw,
            game_turn: 1,
            phase: PreludePhase::IINavalSupplyPlanning,
        };
        let reject = |s: &mut DurableEventStore<ForwardSupplyState>,
                      actor,
                      id: &str,
                      v: u64,
                      c: PlanSupplyCommand| {
            let before = capture(&root);
            let old = s.store().state().clone();
            assert!(plan_forward_motorisation(s, &a, actor, id, v, c).is_err());
            assert_eq!(s.store().state(), &old);
            assert_eq!(capture(&root), before);
        };
        reject(&mut store, Side::Cw, "early", 0, command.clone());
        record_fixed_initiative(
            &mut store,
            &a,
            "initiative",
            0,
            FixedInitiativeCommand {
                game_turn: 1,
                phase: PreludePhase::IInitiative,
            },
        )
        .unwrap();
        reject(&mut store, Side::Axis, "foreign", 1, command.clone());
        reject(
            &mut store,
            Side::Axis,
            "axis",
            1,
            PlanSupplyCommand {
                actor: Side::Axis,
                ..command.clone()
            },
        );
        reject(
            &mut store,
            Side::Cw,
            "wrong-turn",
            1,
            PlanSupplyCommand {
                game_turn: 2,
                ..command.clone()
            },
        );
        reject(
            &mut store,
            Side::Cw,
            "wrong-phase",
            1,
            PlanSupplyCommand {
                phase: PreludePhase::IInitiative,
                ..command.clone()
            },
        );
        reject(&mut store, Side::Cw, "stale", 0, command.clone());
        // Alternate order: prior-format saves without new field reopen before
        // committing motorisation, or plan motorisation before either supply roll.
        if seed % 2 == 0 {
            for (i, side) in [Side::Axis, Side::Cw].into_iter().enumerate() {
                plan_forward_supply(
                    &mut store,
                    &a,
                    side,
                    format!("supply-{i}"),
                    1 + i as u64,
                    PlanSupplyCommand {
                        actor: side,
                        ..command.clone()
                    },
                )
                .unwrap();
            }
            let saved = repo.load_latest_json().unwrap();
            assert!(!saved.json().contains("cw_motorisation"));
            let replay = load_forward_supply(saved.json(), &bundle, &a).unwrap();
            assert_eq!(replay.save_json().unwrap(), saved.json());
            store = DurableEventStore::new(repo.clone(), replay).unwrap();
        }
        let before_axis = store.store().state().entitlement(Side::Axis).cloned();
        let before_cw = store.store().state().entitlement(Side::Cw).cloned();
        let v = store.store().version();
        assert!(matches!(
            plan_forward_motorisation(&mut store, &a, Side::Cw, "motor", v, command.clone())
                .unwrap()
                .publication,
            CommandPublication::Published(_)
        ));
        let state = store.store().state();
        assert_eq!(state.entitlement(Side::Axis), before_axis.as_ref());
        assert_eq!(state.entitlement(Side::Cw), before_cw.as_ref());
        let r = state.motorisation().unwrap();
        assert_eq!(
            (
                r.owner,
                r.die,
                r.random_counter,
                r.medium_truck_points,
                r.motorisation_points
            ),
            (
                Side::Cw,
                die,
                counter,
                quantities[usize::from(die - 1)],
                quantities[usize::from(die - 1)]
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
        assert_eq!(
            r.due,
            CalendarWeek {
                game_turn: 5,
                year: 1940,
                month: 10,
                week: 3
            }
        );
        assert_eq!(&r.replacement_eligibility, e);
        let before = capture(&root);
        assert_eq!(
            plan_forward_motorisation(&mut store, &a, Side::Cw, "motor", v, command.clone())
                .unwrap()
                .publication,
            CommandPublication::Duplicate
        );
        assert_eq!(capture(&root), before);
        reject(&mut store, Side::Cw, "reroll", v + 1, command.clone());
        if seed % 2 != 0 {
            let saved = repo.load_latest_json().unwrap();
            let replay = load_forward_supply(saved.json(), &bundle, &a).unwrap();
            store = DurableEventStore::new(repo.clone(), replay).unwrap();
            for (i, side) in [Side::Axis, Side::Cw].into_iter().enumerate() {
                plan_forward_supply(
                    &mut store,
                    &a,
                    side,
                    format!("supply-{i}"),
                    2 + i as u64,
                    PlanSupplyCommand {
                        actor: side,
                        ..command.clone()
                    },
                )
                .unwrap();
            }
        }
        assert_eq!(store.store().version(), 4);
        assert_eq!(
            store.store().state().phase(),
            PreludePhase::IINavalSupplyPlanning
        );
        assert!(store.store().state().both_forward_entitlements_recorded());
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
            ("die", serde_json::json!(0)),
            ("random_counter", serde_json::json!(999)),
            ("medium_truck_points", serde_json::json!(99)),
            ("motorisation_points", serde_json::json!(0)),
            (
                "due",
                serde_json::json!({"game_turn":4,"year":1940,"month":10,"week":2}),
            ),
        ] {
            let mut forged = original.clone();
            forged["state"]["cw_motorisation"][field] = value;
            assert!(load_forward_supply(&forged.to_string(), &bundle, &a).is_err());
        }
        let mut forged = original.clone();
        forged["state"]["cw_motorisation"]["replacement_eligibility"]["axis_medium_truck_eligible"] =
            serde_json::json!(true);
        assert!(load_forward_supply(&forged.to_string(), &bundle, &a).is_err());
        let mut forged = original.clone();
        forged["initial_state"] = forged["state"].clone();
        assert!(load_forward_supply(&forged.to_string(), &bundle, &a).is_err());
        assert!(serde_json::from_value::<PlanSupplyCommand>(serde_json::json!({"actor":"cw","game_turn":1,"phase":"ii-naval-supply-planning","die":6})).is_err());
        fs::remove_dir_all(root).unwrap();
    }
}
