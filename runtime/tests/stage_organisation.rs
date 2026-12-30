use cna_clock::{
    entities::HexId,
    event_log::{BundleIdentity, EventStore},
};
use cna_runtime::{
    CommandPublication, DurableEventStore, FileSaveRepository,
    stage_cursor::*,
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
fn formation(id: &str, side: Side, hex: &str, attached: bool, cp: Option<u32>) -> FormationProfile {
    FormationProfile {
        parent: id.into(),
        owner: side,
        hex: h(hex),
        allowance_quarters: cp,
        ordinary_eligible: true,
        children: std::array::from_fn(|i| BattalionProfile {
            id: format!("{id}-{i}"),
            hex: h(hex),
            attached: i < 2 || attached,
            current_toe: 3,
            max_toe: 3,
            allowance_quarters: cp,
            ordinary_eligible: true,
        }),
    }
}
fn board() -> ControlledOrganisationBoard {
    let mut far = formation("far", Side::Cw, "E1930", false, Some(32));
    far.children[2].hex = h("E1931");
    let mut shell = formation("shell", Side::Cw, "E1829", true, Some(32));
    shell.children[2].current_toe = 1;
    let mut status = formation("status", Side::Cw, "E1430", false, Some(32));
    status.children[2].ordinary_eligible = false;
    ControlledOrganisationBoard {
        formations: vec![
            formation("cw", Side::Cw, "E1730", false, Some(32)),
            formation("axis", Side::Axis, "C4321", true, Some(32)),
            formation("full", Side::Axis, "C4807", true, Some(32)),
            formation("unknown", Side::Cw, "E1830", false, None),
            far,
            shell,
            status,
        ],
        fixed_stacks: BTreeMap::from([(
            h("C4807"),
            FixedStack {
                owner: Side::Axis,
                sp: 6,
            },
        )]),
    }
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
fn durable_joint_organisation_both_sides_and_atomic_rejections() {
    let stage = OperationsStage {
        game_turn: 1,
        operations_stage: 1,
    };
    let seed = || {
        VerifiedStageEntry::graziani_gt1_after_verified_prelude(
            stage,
            Side::Axis,
            [1; 32],
            None,
            [74; 32],
        )
        .unwrap()
    };
    let authority = seed().with_controlled_organisation(board()).unwrap();
    let bundle =
        BundleIdentity::from_components(1, "a".repeat(64), "b".repeat(40), "c".repeat(40)).unwrap();
    let root = (0..4096)
        .find_map(|i| {
            let p = std::env::temp_dir().join(format!("cna-joint-org-{}-{i}", std::process::id()));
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
        EventStore::new(StageCursor::new(&authority), bundle.clone()).unwrap(),
    )
    .unwrap();
    let cmd = |actor, parent: &str, i, action| OrganisationCommand {
        actor,
        stage,
        phase: StagePhase::COrganisation,
        parent: parent.into(),
        child: format!("{parent}-{i}"),
        action,
    };
    let attach = cmd(Side::Cw, "cw", 2, OrganisationAction::Attach);
    let reject =
        |s: &mut DurableEventStore<StageCursor>, id: &str, v: u64, c: OrganisationCommand| {
            let before = capture(&root);
            let old = s.store().state().clone();
            assert!(organise_assigned(s, &authority, id, v, c).is_err());
            assert_eq!(s.store().state(), &old);
            assert_eq!(capture(&root), before);
        };
    reject(&mut store, "early-A", 0, attach.clone());
    declare_initiative(
        &mut store,
        &authority,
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
    reject(&mut store, "early-B", 1, attach.clone());
    resolve_stage_weather(
        &mut store,
        &authority,
        "weather",
        1,
        ResolveWeatherCommand {
            actor: Side::Axis,
            stage,
            phase: "B-weather".into(),
        },
    )
    .unwrap();
    assert_eq!(
        store
            .store()
            .state()
            .organisation()
            .unwrap()
            .visible_hex("cw-2"),
        Some(&h("E1730"))
    );
    reject(
        &mut store,
        "foreign",
        2,
        OrganisationCommand {
            actor: Side::Axis,
            ..attach.clone()
        },
    );
    reject(
        &mut store,
        "wrong-parent",
        2,
        OrganisationCommand {
            parent: "unknown".into(),
            ..attach.clone()
        },
    );
    reject(
        &mut store,
        "wrong-phase",
        2,
        OrganisationCommand {
            phase: StagePhase::BWeather,
            ..attach.clone()
        },
    );
    reject(
        &mut store,
        "wrong-stage",
        2,
        OrganisationCommand {
            stage: OperationsStage {
                game_turn: 1,
                operations_stage: 2,
            },
            ..attach.clone()
        },
    );
    reject(&mut store, "stale", 1, attach.clone());
    reject(
        &mut store,
        "shell-parent",
        2,
        cmd(Side::Cw, "cw", 0, OrganisationAction::Detach),
    );
    reject(
        &mut store,
        "shell-child",
        2,
        cmd(Side::Cw, "shell", 2, OrganisationAction::Detach),
    );
    reject(
        &mut store,
        "cap",
        2,
        cmd(Side::Axis, "full", 2, OrganisationAction::Detach),
    );
    reject(
        &mut store,
        "unknown-CPA",
        2,
        cmd(Side::Cw, "unknown", 2, OrganisationAction::Attach),
    );
    reject(
        &mut store,
        "not-colocated",
        2,
        cmd(Side::Cw, "far", 2, OrganisationAction::Attach),
    );
    reject(
        &mut store,
        "ineligible",
        2,
        cmd(Side::Cw, "status", 2, OrganisationAction::Attach),
    );
    let assert_state =
        |s: &StageCursor, id: &str, parent: &str, attached: bool, spent: u32, hex: &str| {
            assert_eq!(s.phase(), StagePhase::COrganisation);
            let o = s.organisation().unwrap();
            assert_eq!(o.assigned_parent(id), Some(parent));
            assert_eq!(o.attached_parent(id), attached.then_some(parent));
            assert_eq!(o.visible_hex(id), (!attached).then_some(&h(hex)));
            assert_eq!(o.spent_quarters(id), Some(spent));
            assert_eq!(o.spent_quarters(parent), Some(spent));
        };
    assert!(matches!(
        organise_assigned(&mut store, &authority, "cw-attach", 2, attach.clone())
            .unwrap()
            .publication,
        CommandPublication::Published(_)
    ));
    assert_state(store.store().state(), "cw-2", "cw", true, 4, "E1730");
    let before = capture(&root);
    assert_eq!(
        organise_assigned(&mut store, &authority, "cw-attach", 2, attach.clone())
            .unwrap()
            .publication,
        CommandPublication::Duplicate
    );
    assert_eq!(capture(&root), before);
    reject(&mut store, "repeat", 3, attach.clone());
    let detached = cmd(Side::Axis, "axis", 2, OrganisationAction::Detach);
    organise_assigned(&mut store, &authority, "axis-detach", 3, detached.clone()).unwrap();
    assert_state(store.store().state(), "axis-2", "axis", false, 4, "C4321");
    let saved = repo.load_latest_json().unwrap();
    let replay = load_stage_cursor(saved.json(), &bundle, &authority).unwrap();
    assert_eq!(replay.state(), store.store().state());
    let mut store = DurableEventStore::new(repo.clone(), replay).unwrap();
    organise_assigned(
        &mut store,
        &authority,
        "cw-detach",
        4,
        cmd(Side::Cw, "cw", 2, OrganisationAction::Detach),
    )
    .unwrap();
    assert_state(store.store().state(), "cw-2", "cw", false, 8, "E1730");
    organise_assigned(
        &mut store,
        &authority,
        "axis-attach",
        5,
        cmd(Side::Axis, "axis", 2, OrganisationAction::Attach),
    )
    .unwrap();
    assert_state(store.store().state(), "axis-2", "axis", true, 8, "C4321");
    for i in 0..6 {
        let v = 6 + i;
        let action = if i % 2 == 0 {
            OrganisationAction::Attach
        } else {
            OrganisationAction::Detach
        };
        organise_assigned(
            &mut store,
            &authority,
            format!("cw-budget-{i}"),
            v,
            cmd(Side::Cw, "cw", 2, action),
        )
        .unwrap();
    }
    assert_state(store.store().state(), "cw-2", "cw", false, 32, "E1730");
    reject(&mut store, "overspend", 12, attach.clone());
    reject(
        &mut store,
        "cw-attach",
        12,
        OrganisationCommand {
            action: OrganisationAction::Detach,
            ..attach.clone()
        },
    );
    let saved = repo.load_latest_json().unwrap();
    let replay = load_stage_cursor(saved.json(), &bundle, &authority).unwrap();
    assert_eq!(replay.state(), store.store().state());
    assert_eq!(replay.version(), 12);
    assert!(load_stage_cursor(saved.json(), &bundle, &seed()).is_err());
    let mut modified = board();
    modified.formations[0].allowance_quarters = Some(12);
    let other = seed().with_controlled_organisation(modified).unwrap();
    assert!(load_stage_cursor(saved.json(), &bundle, &other).is_err());
    let original: serde_json::Value = serde_json::from_str(saved.json()).unwrap();
    for field in ["initial_state", "state"] {
        let mut forged = original.clone();
        forged[field]["organisation"]["accounts"]["cw"]["spent_quarters"] = serde_json::json!(0);
        if field == "initial_state" {
            forged[field]["organisation"]["accounts"]["cw"]["spent_quarters"] =
                serde_json::json!(4);
        }
        assert!(load_stage_cursor(&forged.to_string(), &bundle, &authority).is_err());
    }
    let mut forged = original.clone();
    forged["state"]["organisation"]["board"]["formations"][0]["children"][2]["attached"] =
        serde_json::json!(true);
    assert!(load_stage_cursor(&forged.to_string(), &bundle, &authority).is_err());
    fs::remove_dir_all(root).unwrap();
}
