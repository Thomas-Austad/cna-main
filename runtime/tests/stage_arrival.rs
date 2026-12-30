use cna_clock::{
    entities::HexId,
    event_log::{BundleIdentity, EventStore},
};
use cna_runtime::{
    CommandPublication, DurableEventStore, FileSaveRepository,
    stage_arrival::*,
    stage_cursor::*,
    stage_joint_c::*,
    stage_organisation::*,
    stage_weather::{OperationsStage, ResolveWeatherCommand, Side},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};
fn h(s: &str) -> HexId {
    HexId::new(s).unwrap()
}
fn board() -> ControlledOrganisationBoard {
    ControlledOrganisationBoard {
        formations: vec![FormationProfile {
            parent: "fixture-cw".into(),
            owner: Side::Cw,
            hex: h("E1829"),
            allowance_quarters: Some(32),
            ordinary_eligible: true,
            children: std::array::from_fn(|i| BattalionProfile {
                id: format!("fixture-cw-{i}"),
                hex: h("E1829"),
                attached: true,
                current_toe: 3,
                max_toe: 3,
                allowance_quarters: Some(32),
                ordinary_eligible: true,
            }),
        }],
        fixed_stacks: BTreeMap::from([(
            h("E1830"),
            FixedStack {
                owner: Side::Cw,
                sp: 1,
            },
        )]),
    }
}
fn inventory(prior: bool) -> ControlledArrivalInventory {
    let mut ids: BTreeSet<String> = [
        "fixture-cw",
        "fixture-cw-0",
        "fixture-cw-1",
        "fixture-cw-2",
        "fixture-fixed",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    if prior {
        ids.insert("unit:cw:1-pol".into());
    }
    ControlledArrivalInventory { present_ids: ids }
}
fn auth(os: u8, prior: bool) -> VerifiedStageEntry {
    let work = SideWork {
        reorganisation: MandatoryWork::VerifiedNone,
        construction: MandatoryWork::VerifiedNone,
        training: MandatoryWork::VerifiedNone,
    };
    VerifiedStageEntry::graziani_gt1_after_verified_prelude(
        OperationsStage {
            game_turn: 1,
            operations_stage: os,
        },
        Side::Axis,
        [1; 32],
        if os == 1 { None } else { Some([2; 32]) },
        [74; 32],
    )
    .unwrap()
    .with_controlled_organisation(board())
    .unwrap()
    .with_controlled_joint_inventory(ControlledJointInventory {
        axis: work.clone(),
        cw: work,
        morale: BTreeMap::new(),
    })
    .unwrap()
    .with_controlled_arrival_inventory(inventory(prior))
    .unwrap()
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
fn source_polish_due_arrival_and_reopen() {
    let bundle =
        BundleIdentity::from_components(1, "a".repeat(64), "b".repeat(40), "c".repeat(40)).unwrap();
    for (os, prior, hex) in [
        (1, false, "E1730"),
        (2, false, "E1730"),
        (3, true, "E1730"),
        (3, false, "E1730"),
        (3, false, "E1931"),
    ] {
        let stage = OperationsStage {
            game_turn: 1,
            operations_stage: os,
        };
        let a = auth(os, prior);
        let root = (0..4096)
            .find_map(|i| {
                let p = std::env::temp_dir()
                    .join(format!("cna-stage-arrival-{}-{i}", std::process::id()));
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
            EventStore::new(StageCursor::new(&a), bundle.clone()).unwrap(),
        )
        .unwrap();
        let cmd = ArrivalCommand {
            actor: Side::Cw,
            stage,
            phase: StagePhase::DConvoyArrival,
            schedule_id: POLISH_SCHEDULE_ID.into(),
            hex: h(hex),
        };
        let reject =
            |s: &mut DurableEventStore<StageCursor>, id: &str, v: u64, c: ArrivalCommand| {
                let before = capture(&root);
                let old = s.store().state().clone();
                assert!(apply_reinforcement_arrival(s, &a, id, v, c).is_err());
                assert_eq!(s.store().state(), &old);
                assert_eq!(capture(&root), before);
            };
        reject(&mut store, "early-A", 0, cmd.clone());
        declare_initiative(
            &mut store,
            &a,
            "declare",
            0,
            DeclareCommand {
                actor: Side::Axis,
                stage,
                phase: StagePhase::ADeclaration,
                choice: InitiativeChoice::Last,
            },
        )
        .unwrap();
        resolve_stage_weather(
            &mut store,
            &a,
            "weather",
            1,
            ResolveWeatherCommand {
                actor: Side::Axis,
                stage,
                phase: "B-weather".into(),
            },
        )
        .unwrap();
        reject(&mut store, "early-C", 2, cmd.clone());
        for (i, (actor, segment)) in [Side::Axis, Side::Cw]
            .into_iter()
            .flat_map(|actor| {
                [
                    OrganisationSegment::Reorganisation,
                    OrganisationSegment::Construction,
                    OrganisationSegment::Training,
                ]
                .into_iter()
                .map(move |s| (actor, s))
            })
            .enumerate()
        {
            finish_organisation_segment(
                &mut store,
                &a,
                format!("segment-{i}"),
                2 + i as u64,
                FinishSegmentCommand {
                    actor,
                    stage,
                    phase: StagePhase::COrganisation,
                    segment,
                },
            )
            .unwrap();
        }
        assert_eq!(store.store().state().phase(), StagePhase::DConvoyArrival);
        if os != 3 || prior {
            reject(&mut store, "not-due-or-present", 8, cmd.clone());
            fs::remove_dir_all(root).unwrap();
            continue;
        }
        let saved = repo.load_latest_json().unwrap();
        let replay = load_stage_cursor(saved.json(), &bundle, &a).unwrap();
        let mut store = DurableEventStore::new(repo.clone(), replay).unwrap();
        reject(
            &mut store,
            "wrong-owner",
            8,
            ArrivalCommand {
                actor: Side::Axis,
                ..cmd.clone()
            },
        );
        reject(
            &mut store,
            "wrong-id",
            8,
            ArrivalCommand {
                schedule_id: "reinforcement-schedule:row-0002".into(),
                ..cmd.clone()
            },
        );
        reject(
            &mut store,
            "wrong-stage",
            8,
            ArrivalCommand {
                stage: OperationsStage {
                    game_turn: 2,
                    operations_stage: 1,
                },
                ..cmd.clone()
            },
        );
        reject(
            &mut store,
            "wrong-phase",
            8,
            ArrivalCommand {
                phase: StagePhase::COrganisation,
                ..cmd.clone()
            },
        );
        reject(
            &mut store,
            "off-domain",
            8,
            ArrivalCommand {
                hex: h("E1430"),
                ..cmd.clone()
            },
        );
        reject(
            &mut store,
            "occupied-formation",
            8,
            ArrivalCommand {
                hex: h("E1829"),
                ..cmd.clone()
            },
        );
        reject(
            &mut store,
            "occupied-fixed",
            8,
            ArrivalCommand {
                hex: h("E1830"),
                ..cmd.clone()
            },
        );
        reject(&mut store, "stale", 7, cmd.clone());
        assert!(matches!(
            apply_reinforcement_arrival(&mut store, &a, "arrive", 8, cmd.clone())
                .unwrap()
                .publication,
            CommandPublication::Published(_)
        ));
        let state = store.store().state();
        assert_eq!(state.phase(), StagePhase::DConvoyArrival);
        let r = state.reinforcement().unwrap();
        assert_eq!(r.hex, h(hex));
        assert_eq!(r.counters.len(), 8);
        assert_eq!(r.schedule_id, POLISH_SCHEDULE_ID);
        assert_eq!(r.due.game_turn(), 1);
        assert_eq!(r.due.opstage(), 3);
        assert_eq!(
            (
                r.formation_current_morale,
                r.formation_morale_ceiling,
                r.printed_formation_sp,
                r.conservative_reserved_sp
            ),
            (-1, 1, 3, 8)
        );
        for (id, code, cpa, max, toe) in [
            (
                "polish-hq",
                "a",
                30,
                None,
                ArrivalToe::Unknown {
                    reason: "HQ has no numeric printed maximum or explicit own component".into(),
                },
            ),
            ("1-pol", "s", 10, Some(5), ArrivalToe::Numeric { points: 5 }),
            ("2-pol", "s", 10, Some(5), ArrivalToe::Numeric { points: 5 }),
            ("3-pol", "s", 10, Some(5), ArrivalToe::Numeric { points: 5 }),
            (
                "kopanski-mg",
                "w",
                8,
                Some(2),
                ArrivalToe::Numeric { points: 1 },
            ),
            (
                "1-polcv",
                "ss",
                45,
                Some(4),
                ArrivalToe::Numeric { points: 4 },
            ),
            (
                "1-pol-at",
                "dd",
                15,
                Some(2),
                ArrivalToe::ExplicitWeapon {
                    weapon_id: "weapon:cw:2-pounder".into(),
                    points: 1,
                },
            ),
            (
                "1-pol-arty",
                "y",
                20,
                Some(4),
                ArrivalToe::ExplicitWeapon {
                    weapon_id: "weapon:cw:18-pounder-gun".into(),
                    points: 4,
                },
            ),
        ] {
            let c = r
                .counters
                .iter()
                .find(|c| c.id == format!("unit:cw:{id}"))
                .unwrap();
            assert_eq!(
                (&c.id_code, c.printed_cpa, c.printed_max_toe, &c.current_toe),
                (&code.to_owned(), cpa, max, &toe)
            );
            assert_eq!(
                c.nominal_assigned_parent.as_deref(),
                (id != "polish-hq").then_some("unit:cw:polish-hq")
            );
            assert_eq!(c.physical_attachment, AttachmentEvidence::Unresolved);
            assert_eq!(c.effective_cpa, None);
            assert_eq!(c.first_hex_cp_spent, 0);
        }
        let before = capture(&root);
        assert_eq!(
            apply_reinforcement_arrival(&mut store, &a, "arrive", 8, cmd.clone())
                .unwrap()
                .publication,
            CommandPublication::Duplicate
        );
        assert_eq!(capture(&root), before);
        reject(&mut store, "duplicate-new", 9, cmd.clone());
        reject(
            &mut store,
            "arrive",
            9,
            ArrivalCommand {
                hex: h("E1930"),
                ..cmd.clone()
            },
        );
        let saved = repo.load_latest_json().unwrap();
        let replay = load_stage_cursor(saved.json(), &bundle, &a).unwrap();
        assert_eq!(replay.state(), store.store().state());
        assert_eq!(replay.version(), 9);
        let mut reopened = DurableEventStore::new(repo.clone(), replay).unwrap();
        reject(&mut reopened, "after-reopen", 9, cmd.clone());
        let original: serde_json::Value = serde_json::from_str(saved.json()).unwrap();
        let mut forged = original.clone();
        forged["state"]["reinforcement"]["counters"][1]["current_toe"]["points"] =
            serde_json::json!(99);
        assert!(load_stage_cursor(&forged.to_string(), &bundle, &a).is_err());
        let mut forged = original.clone();
        forged["initial_state"]["reinforcement"] = forged["state"]["reinforcement"].clone();
        assert!(load_stage_cursor(&forged.to_string(), &bundle, &a).is_err());
        fs::remove_dir_all(root).unwrap();
    }
}
