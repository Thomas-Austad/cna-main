use cna_clock::{
    entities::HexId,
    event_log::{BundleIdentity, EventStore},
};
use cna_runtime::{CommandPublication, DurableEventStore, FileSaveRepository, foot_movement::*};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};
fn h(s: &str) -> HexId {
    HexId::new(s).unwrap()
}
struct Policy(ControlledFootBoard);
impl ControlledFootPolicy for Policy {
    fn identity(&self) -> &str {
        "controlled-foot-fixture-v1"
    }
    fn validate_seed(&self, board: &ControlledFootBoard) -> Result<(), String> {
        if board == &self.0 {
            Ok(())
        } else {
            Err("complete controlled seed differs".into())
        }
    }
}
fn board() -> ControlledFootBoard {
    let profile = FootProfile {
        definition_id: "unit:cw:1-ches".into(),
        current_toe: 3,
        cohesion: 0,
        independent: true,
        unmotorised: true,
        contact: false,
        engaged: false,
        reserve: false,
        ordinary_voluntary_eligible: true,
    };
    ControlledFootBoard {
        scope: ControlledFootScope::LandOnlyFirstVoluntaryMovement,
        stage: "GT1-OS1".into(),
        phasing_side: "cw".into(),
        normal_weather: true,
        ordinary_cells: ["E1730", "E1830", "E1829", "E1931"]
            .into_iter()
            .map(h)
            .collect::<BTreeSet<_>>(),
        pieces: BTreeMap::from([(
            "ches".into(),
            BoardPiece {
                side: "cw".into(),
                hex: h("E1730"),
                foot: Some(profile),
            },
        )]),
    }
}
fn command(from: &str, to: &str, permit: &str) -> FootStepCommand {
    FootStepCommand {
        actor: "cw".into(),
        stage: "GT1-OS1".into(),
        phase: "first-movement".into(),
        unit: "ches".into(),
        from: h(from),
        to: h(to),
        permit: permit.into(),
    }
}
fn bundle() -> BundleIdentity {
    BundleIdentity::from_components(1, "a".repeat(64), "b".repeat(40), "c".repeat(40)).unwrap()
}
struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        for i in 0..4096 {
            let p =
                std::env::temp_dir().join(format!("cna-foot-fixture-{}-{i}", std::process::id()));
            match fs::create_dir(&p) {
                Ok(()) => return Self(p),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("create fixture: {e}"),
            }
        }
        panic!("no unique fixture directory")
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn capture(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn walk(root: &Path, p: &Path, m: &mut BTreeMap<PathBuf, Vec<u8>>) {
        for e in fs::read_dir(p).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                walk(root, &p, m)
            } else {
                m.insert(
                    p.strip_prefix(root).unwrap().to_owned(),
                    fs::read(p).unwrap(),
                );
            }
        }
    }
    let mut m = BTreeMap::new();
    walk(root, root, &mut m);
    m
}
fn init(temp: &Temp, p: &Policy) -> DurableEventStore<FootMoveState> {
    let s = FootMoveState::new(p, p.0.clone()).unwrap();
    DurableEventStore::new(
        FileSaveRepository::new(&temp.0).unwrap(),
        EventStore::new(s, bundle()).unwrap(),
    )
    .unwrap()
}
fn reject(
    temp: &Temp,
    store: &mut DurableEventStore<FootMoveState>,
    p: &Policy,
    req: &str,
    v: u64,
    c: FootStepCommand,
    reason: &str,
) {
    let before = capture(&temp.0);
    let memory = store.store().state().clone();
    let e = apply_foot_step(store, p, req, v, c)
        .unwrap_err()
        .to_string();
    assert!(e.contains(reason), "{e}");
    assert_eq!(store.store().state(), &memory);
    assert_eq!(capture(&temp.0), before);
}
#[test]
fn actual_source_foot_step_durable_position_and_single_cp_ledger() {
    // Frozen source oracle: CW 1-Ches deployed N3, CPA8, full 1 SP.
    // E1730 to E1830 plain adjacent major-city hex costs exactly one CP.
    let p = Policy(board());
    let temp = Temp::new();
    let mut store = init(&temp, &p);
    let mut wrong = command("E1730", "E1830", "bad");
    wrong.actor = "axis".into();
    reject(
        &temp,
        &mut store,
        &p,
        "bad-actor",
        0,
        wrong,
        "actor/stage/phase",
    );
    let mut wrong = command("E1730", "E1830", "bad");
    wrong.phase = "later-movement".into();
    reject(
        &temp,
        &mut store,
        &p,
        "bad-phase",
        0,
        wrong,
        "actor/stage/phase",
    );
    let mut wrong = command("E1730", "E1830", "bad");
    wrong.stage = "GT1-OS2".into();
    reject(
        &temp,
        &mut store,
        &p,
        "bad-stage",
        0,
        wrong,
        "actor/stage/phase",
    );
    reject(
        &temp,
        &mut store,
        &p,
        "bad-origin",
        0,
        command("E1830", "E1730", "bad"),
        "origin",
    );
    reject(
        &temp,
        &mut store,
        &p,
        "nonadjacent",
        0,
        command("E1730", "E1931", "bad"),
        "not adjacent",
    );
    reject(
        &temp,
        &mut store,
        &p,
        "featured",
        0,
        command("E1730", "E1829", "bad"),
        "featured",
    );
    reject(
        &temp,
        &mut store,
        &p,
        "stale",
        1,
        command("E1730", "E1830", "bad"),
        "stale",
    );
    for i in 0..8 {
        let (from, to) = if i % 2 == 0 {
            ("E1730", "E1830")
        } else {
            ("E1830", "E1730")
        };
        let c = command(from, to, &format!("step-{i}"));
        let receipt = apply_foot_step(&mut store, &p, format!("move-{i}"), i, c).unwrap();
        assert!(matches!(
            receipt.publication,
            CommandPublication::Published(_)
        ));
        assert_eq!(store.store().state().board().pieces["ches"].hex, h(to));
        let f = store.store().state().fuel().unit("ches").unwrap();
        assert_eq!(f.spent_cp_quarters(), (i as u32 + 1) * 4);
        assert_eq!(f.land_charges(), 0);
        if i == 1 {
            let repo = FileSaveRepository::new(&temp.0).unwrap();
            let before = capture(&temp.0);
            let r =
                load_foot_state(repo.load_latest_json().unwrap().json(), &bundle(), &p).unwrap();
            assert_eq!(r.version(), 2);
            assert_eq!(r.state(), store.store().state());
            store = DurableEventStore::new(repo, r).unwrap();
            assert_eq!(capture(&temp.0), before);
        }
    }
    let before = capture(&temp.0);
    assert!(matches!(
        apply_foot_step(
            &mut store,
            &p,
            "move-0",
            0,
            command("E1730", "E1830", "step-0")
        )
        .unwrap()
        .publication,
        CommandPublication::Duplicate
    ));
    assert_eq!(capture(&temp.0), before);
    reject(
        &temp,
        &mut store,
        &p,
        "over-cpa",
        8,
        command("E1730", "E1830", "new"),
        "beyond CPA",
    );
    let repo = FileSaveRepository::new(&temp.0).unwrap();
    let saved = repo.load_latest_json().unwrap();
    let reopened = load_foot_state(saved.json(), &bundle(), &p).unwrap();
    assert_eq!(reopened.version(), 8);
    assert_eq!(reopened.state(), store.store().state());
    assert_eq!(capture(&temp.0), before);
    let mut forged: serde_json::Value = serde_json::from_str(saved.json()).unwrap();
    forged["initial_state"]["board"]["pieces"]["ches"]["hex"] = serde_json::json!("E1830");
    assert!(load_foot_state(&forged.to_string(), &bundle(), &p).is_err());
    for (key, value) in [
        ("policy_identity", serde_json::json!("forged-policy")),
        ("used_permits", serde_json::json!(["forged-permit"])),
    ] {
        let mut forged: serde_json::Value = serde_json::from_str(saved.json()).unwrap();
        forged["initial_state"]["fuel"][key] = value;
        assert!(
            load_foot_state(&forged.to_string(), &bundle(), &p)
                .unwrap_err()
                .to_string()
                .contains("foot ledger seed differs")
        );
    }
}
#[test]
fn controlled_foot_gate_rejects_occupied_hostile_mines_status_and_reused_permit() {
    for (label, mutate, reason) in [
        ("occupied", 0, "destination not empty"),
        ("hostile-adjacent", 1, "opposition within two"),
        ("mine-unknown", 2, "dynamic terrain"),
        ("contact", 3, "foot status"),
        ("reserve", 4, "foot status"),
        ("cohesion", 5, "foot status"),
        ("engaged", 6, "foot status"),
        ("motorised", 7, "foot status"),
        ("other-restriction", 8, "foot status"),
    ] {
        let mut b = board();
        match mutate {
            0 => {
                b.pieces.insert(
                    "friendly-marker".into(),
                    BoardPiece {
                        side: "cw".into(),
                        hex: h("E1830"),
                        foot: None,
                    },
                );
            }
            1 => {
                b.pieces.insert(
                    "enemy".into(),
                    BoardPiece {
                        side: "axis".into(),
                        hex: h("E1829"),
                        foot: None,
                    },
                );
            }
            2 => {
                b.ordinary_cells.remove(&h("E1830"));
            }
            3 => {
                b.pieces
                    .get_mut("ches")
                    .unwrap()
                    .foot
                    .as_mut()
                    .unwrap()
                    .contact = true
            }
            4 => {
                b.pieces
                    .get_mut("ches")
                    .unwrap()
                    .foot
                    .as_mut()
                    .unwrap()
                    .reserve = true
            }
            5 => {
                b.pieces
                    .get_mut("ches")
                    .unwrap()
                    .foot
                    .as_mut()
                    .unwrap()
                    .cohesion = -26
            }
            6 => {
                b.pieces
                    .get_mut("ches")
                    .unwrap()
                    .foot
                    .as_mut()
                    .unwrap()
                    .engaged = true
            }
            7 => {
                b.pieces
                    .get_mut("ches")
                    .unwrap()
                    .foot
                    .as_mut()
                    .unwrap()
                    .unmotorised = false;
            }
            _ => {
                b.pieces
                    .get_mut("ches")
                    .unwrap()
                    .foot
                    .as_mut()
                    .unwrap()
                    .ordinary_voluntary_eligible = false;
            }
        }
        let p = Policy(b);
        let temp = Temp::new();
        let mut store = init(&temp, &p);
        reject(
            &temp,
            &mut store,
            &p,
            label,
            0,
            command("E1730", "E1830", "bad"),
            reason,
        );
    }
    let mut b = board();
    b.pieces.get_mut("ches").unwrap().hex = h("A0101");
    b.ordinary_cells = [h("A0101"), h("A0102")].into_iter().collect();
    let boundary = Policy(b);
    let tmp = Temp::new();
    let mut blocked = init(&tmp, &boundary);
    reject(
        &tmp,
        &mut blocked,
        &boundary,
        "west-boundary",
        0,
        command("A0101", "A0102", "west"),
        "CW boundary",
    );
    let p = Policy(board());
    let temp = Temp::new();
    let mut store = init(&temp, &p);
    apply_foot_step(&mut store, &p, "first", 0, command("E1730", "E1830", "one")).unwrap();
    apply_foot_step(
        &mut store,
        &p,
        "return",
        1,
        command("E1830", "E1730", "two"),
    )
    .unwrap();
    reject(
        &temp,
        &mut store,
        &p,
        "repeat-new-request",
        2,
        command("E1730", "E1830", "one"),
        "permit already accounted",
    );
}
