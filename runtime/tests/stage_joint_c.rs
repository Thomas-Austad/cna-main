use cna_clock::{
    entities::HexId,
    event_log::{BundleIdentity, EventStore},
};
use cna_runtime::{
    CommandPublication, DurableEventStore, FileSaveRepository,
    stage_cursor::*,
    stage_joint_c::*,
    stage_organisation::*,
    stage_weather::{OperationsStage, ResolveWeatherCommand, Side},
};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};
fn h(s: &str) -> HexId {
    HexId::new(s).unwrap()
}
fn formation(id: &str, side: Side, hex: &str, attached: bool) -> FormationProfile {
    FormationProfile {
        parent: id.into(),
        owner: side,
        hex: h(hex),
        allowance_quarters: Some(32),
        ordinary_eligible: true,
        children: std::array::from_fn(|i| BattalionProfile {
            id: format!("{id}-{i}"),
            hex: h(hex),
            attached: i < 2 || attached,
            current_toe: 3,
            max_toe: 3,
            allowance_quarters: Some(32),
            ordinary_eligible: true,
        }),
    }
}
fn board() -> ControlledOrganisationBoard {
    let mut teacher = formation("teacher", Side::Cw, "E1730", false);
    teacher.children[2].current_toe = 2;
    teacher.children[2].max_toe = 6;
    ControlledOrganisationBoard {
        formations: vec![
            formation("student", Side::Cw, "E1730", true),
            teacher,
            formation("axis", Side::Axis, "C4321", false),
        ],
        fixed_stacks: BTreeMap::new(),
    }
}
fn inventory(clear: bool) -> ControlledJointInventory {
    let work = SideWork {
        reorganisation: MandatoryWork::VerifiedNone,
        construction: MandatoryWork::VerifiedNone,
        training: MandatoryWork::VerifiedNone,
    };
    let mut v = ControlledJointInventory {
        axis: work.clone(),
        cw: work,
        morale: BTreeMap::from([
            (
                "student".into(),
                MoraleProfile {
                    current: 0,
                    ceiling: 1,
                },
            ),
            (
                "teacher-2".into(),
                MoraleProfile {
                    current: 1,
                    ceiling: 1,
                },
            ),
        ]),
    };
    if !clear {
        v.axis.construction = MandatoryWork::Due;
        v.cw.training = MandatoryWork::Unknown;
    }
    v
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
fn both_choices_joint_c_to_d_training_and_replay() {
    use OrganisationSegment::*;
    let stage = OperationsStage {
        game_turn: 1,
        operations_stage: 1,
    };
    let entry = || {
        VerifiedStageEntry::graziani_gt1_after_verified_prelude(
            stage,
            Side::Axis,
            [1; 32],
            None,
            [74; 32],
        )
        .unwrap()
        .with_controlled_organisation(board())
        .unwrap()
    };
    let bundle =
        BundleIdentity::from_components(1, "a".repeat(64), "b".repeat(40), "c".repeat(40)).unwrap();
    for (choice, clear) in [
        (InitiativeChoice::First, true),
        (InitiativeChoice::Last, true),
        (InitiativeChoice::Last, false),
    ] {
        let a = entry()
            .with_controlled_joint_inventory(inventory(clear))
            .unwrap();
        let root = (0..4096)
            .find_map(|i| {
                let p =
                    std::env::temp_dir().join(format!("cna-joint-c-{}-{i}", std::process::id()));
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
        let finish = |actor, segment| FinishSegmentCommand {
            actor,
            stage,
            phase: StagePhase::COrganisation,
            segment,
        };
        let training = TrainingCommand {
            actor: Side::Cw,
            stage,
            phase: StagePhase::COrganisation,
            student: "student".into(),
            instructor: "teacher-2".into(),
        };
        let reject_finish =
            |s: &mut DurableEventStore<StageCursor>, id: &str, v: u64, c: FinishSegmentCommand| {
                let before = capture(&root);
                let old = s.store().state().clone();
                assert!(finish_organisation_segment(s, &a, id, v, c).is_err());
                assert_eq!(s.store().state(), &old);
                assert_eq!(capture(&root), before);
            };
        let reject_training =
            |s: &mut DurableEventStore<StageCursor>, id: &str, v: u64, c: TrainingCommand| {
                let before = capture(&root);
                let old = s.store().state().clone();
                assert!(declare_training(s, &a, id, v, c).is_err());
                assert_eq!(s.store().state(), &old);
                assert_eq!(capture(&root), before);
            };
        reject_finish(&mut store, "early", 0, finish(Side::Axis, Construction));
        reject_training(&mut store, "early-training", 0, training.clone());
        declare_initiative(
            &mut store,
            &a,
            "declare",
            0,
            DeclareCommand {
                actor: Side::Axis,
                stage,
                phase: StagePhase::ADeclaration,
                choice,
            },
        )
        .unwrap();
        reject_finish(&mut store, "weather-pending", 1, finish(Side::Cw, Training));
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
        if !clear {
            reject_finish(&mut store, "due", 2, finish(Side::Axis, Construction));
            reject_finish(&mut store, "unknown", 2, finish(Side::Cw, Training));
            reject_training(&mut store, "unknown-training", 2, training.clone());
            assert_eq!(store.store().state().phase(), StagePhase::COrganisation);
            fs::remove_dir_all(root).unwrap();
            continue;
        }
        let before_cp = store.store().state().organisation().unwrap().clone();
        reject_training(
            &mut store,
            "foreign",
            2,
            TrainingCommand {
                actor: Side::Axis,
                ..training.clone()
            },
        );
        reject_training(
            &mut store,
            "bad-instructor",
            2,
            TrainingCommand {
                instructor: "student-0".into(),
                ..training.clone()
            },
        );
        reject_training(
            &mut store,
            "wrong-phase",
            2,
            TrainingCommand {
                phase: StagePhase::BWeather,
                ..training.clone()
            },
        );
        reject_finish(&mut store, "stale", 1, finish(Side::Axis, Construction));
        reject_finish(
            &mut store,
            "wrong-stage",
            2,
            FinishSegmentCommand {
                stage: OperationsStage {
                    game_turn: 1,
                    operations_stage: 2,
                },
                ..finish(Side::Axis, Construction)
            },
        );
        // Axis training can be completed first; it performs no training.
        finish_organisation_segment(
            &mut store,
            &a,
            "axis-training",
            2,
            finish(Side::Axis, Training),
        )
        .unwrap();
        declare_training(&mut store, &a, "cw-training-declare", 3, training.clone()).unwrap();
        assert_eq!(store.store().state().organisation(), Some(&before_cp));
        let j = store.store().state().joint().unwrap();
        assert_eq!(
            j.training().get("student").map(String::as_str),
            Some("teacher-2")
        );
        assert!(j.in_training("student-0", store.store().state().organisation().unwrap()));
        reject_training(&mut store, "repeat-training", 4, training.clone());
        let reject_org = |s: &mut DurableEventStore<StageCursor>,
                          id: &str,
                          parent: &str,
                          child: &str,
                          actor,
                          action| {
            let before = capture(&root);
            let old = s.store().state().clone();
            let v = s.store().version();
            assert!(
                organise_assigned(
                    s,
                    &a,
                    id,
                    v,
                    OrganisationCommand {
                        actor,
                        stage,
                        phase: StagePhase::COrganisation,
                        parent: parent.into(),
                        child: child.into(),
                        action
                    }
                )
                .is_err()
            );
            assert_eq!(s.store().state(), &old);
            assert_eq!(capture(&root), before);
        };
        reject_org(
            &mut store,
            "student-locked",
            "student",
            "student-2",
            Side::Cw,
            OrganisationAction::Detach,
        );
        reject_org(
            &mut store,
            "teacher-locked",
            "teacher",
            "teacher-2",
            Side::Cw,
            OrganisationAction::Attach,
        );
        finish_organisation_segment(
            &mut store,
            &a,
            "cw-construction",
            4,
            finish(Side::Cw, Construction),
        )
        .unwrap();
        finish_organisation_segment(
            &mut store,
            &a,
            "axis-reorg",
            5,
            finish(Side::Axis, Reorganisation),
        )
        .unwrap();
        reject_org(
            &mut store,
            "closed-reorg",
            "axis",
            "axis-2",
            Side::Axis,
            OrganisationAction::Attach,
        );
        let save = repo.load_latest_json().unwrap();
        let replay = load_stage_cursor(save.json(), &bundle, &a).unwrap();
        assert_eq!(replay.state(), store.store().state());
        let mut store = DurableEventStore::new(repo.clone(), replay).unwrap();
        finish_organisation_segment(&mut store, &a, "cw-training", 6, finish(Side::Cw, Training))
            .unwrap();
        reject_training(&mut store, "training-closed", 7, training.clone());
        finish_organisation_segment(
            &mut store,
            &a,
            "cw-reorg",
            7,
            finish(Side::Cw, Reorganisation),
        )
        .unwrap();
        assert_eq!(store.store().state().phase(), StagePhase::COrganisation);
        let before = capture(&root);
        assert_eq!(
            finish_organisation_segment(
                &mut store,
                &a,
                "cw-reorg",
                7,
                finish(Side::Cw, Reorganisation)
            )
            .unwrap()
            .publication,
            CommandPublication::Duplicate
        );
        assert_eq!(capture(&root), before);
        reject_finish(
            &mut store,
            "duplicate-segment",
            8,
            finish(Side::Cw, Reorganisation),
        );
        finish_organisation_segment(
            &mut store,
            &a,
            "axis-construction",
            8,
            finish(Side::Axis, Construction),
        )
        .unwrap();
        assert_eq!(store.store().version(), 9);
        assert_eq!(store.store().state().phase(), StagePhase::DConvoyArrival);
        assert!(store.store().state().joint().unwrap().all_complete());
        assert_eq!(store.store().state().organisation(), Some(&before_cp));
        reject_finish(&mut store, "after-D", 9, finish(Side::Axis, Construction));
        reject_training(&mut store, "after-D-training", 9, training.clone());
        let save = repo.load_latest_json().unwrap();
        let replay = load_stage_cursor(save.json(), &bundle, &a).unwrap();
        assert_eq!(replay.state(), store.store().state());
        assert!(load_stage_cursor(save.json(), &bundle, &entry()).is_err());
        let original: serde_json::Value = serde_json::from_str(save.json()).unwrap();
        let mut forged = original.clone();
        forged["state"]["joint"]["completed_axis"][0] = serde_json::json!(false);
        assert!(load_stage_cursor(&forged.to_string(), &bundle, &a).is_err());
        let mut forged = original.clone();
        forged["initial_state"]["joint"]["completed_axis"][0] = serde_json::json!(true);
        assert!(load_stage_cursor(&forged.to_string(), &bundle, &a).is_err());
        let mut forged = original.clone();
        forged["state"]["joint"]["training"]["student"] = serde_json::json!("student-0");
        assert!(load_stage_cursor(&forged.to_string(), &bundle, &a).is_err());
        fs::remove_dir_all(root).unwrap();
    }
}
