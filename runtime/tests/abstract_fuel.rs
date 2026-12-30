use cna_clock::event_log::{BundleIdentity, EventStore};
use cna_runtime::abstract_fuel::*;
use cna_runtime::{CommandPublication, DurableEventStore, FileSaveRepository};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

struct FixturePolicy;
impl FuelMovementPolicy for FixturePolicy {
    fn identity(&self) -> &str {
        "fixture-verified-movement-v1"
    }
    fn validate_seed(&self, state: &FuelStageState) -> Result<(), String> {
        let (units, stocks) = fixture_seed();
        if state.stage() == "GT1-OS1"
            && state.phase() == "movement"
            && state.units() == &units
            && state.stocks() == &stocks
        {
            Ok(())
        } else {
            Err("fixture seed differs".into())
        }
    }
    fn verified_movement(
        &self,
        _: &FuelStageState,
        c: &FuelMovementCommand,
    ) -> Result<VerifiedMovement, String> {
        let (unit, mode, cp) = match c.permit.as_str() {
            "first" => ("tank", MovementMode::Land, 16),
            "exact" => ("tank", MovementMode::Land, 24),
            "cross" => ("tank", MovementMode::Land, 4),
            "later" => ("tank", MovementMode::Land, 4),
            "too-far" => ("tank", MovementMode::Land, 36),
            "foot" => ("foot", MovementMode::Land, 4),
            "rail" => ("rail", MovementMode::TroopRail, 0),
            "sea" => ("rail", MovementMode::TroopSeaBetweenPorts, 0),
            "unknown" => ("unknown", MovementMode::Land, 4),
            "immobile" => ("immobile", MovementMode::Land, 4),
            "rail-land" => ("rail", MovementMode::Land, 4),
            "wrong-rail-cp" => ("rail", MovementMode::TroopRail, 4),
            "wrong-sea-cp" => ("rail", MovementMode::TroopSeaBetweenPorts, 4),
            "wrong-land-cp" => ("rail", MovementMode::Land, 0),
            "immobile-rail" => ("immobile", MovementMode::TroopRail, 0),
            "cross-first" => ("cross-first", MovementMode::Land, 44),
            "deplete" => ("deplete", MovementMode::Land, 4),
            "partial" => ("partial", MovementMode::Land, 4),
            _ => return Err("unverified movement permit".into()),
        };
        if c.unit != unit {
            return Err("permit unit mismatch".into());
        }
        Ok(VerifiedMovement {
            mode,
            cp_quarters: cp,
        })
    }
    fn legal_supply_range(
        &self,
        _: &FuelStageState,
        c: &FuelMovementCommand,
        supply: &str,
    ) -> Result<(), String> {
        if matches!(
            (c.permit.as_str(), supply),
            ("first" | "cross" | "later" | "too-far", "real")
                | ("first", "short")
                | ("cross-first", "three")
                | ("cross-first", "four")
                | ("rail-land", "rail-stock")
                | ("deplete", "deplete")
                | ("partial", "partial")
        ) {
            Ok(())
        } else {
            Err("no verified legal range".into())
        }
    }
}
fn cmd(unit: &str, permit: &str, stock: Option<&str>) -> FuelMovementCommand {
    FuelMovementCommand {
        actor: "axis".into(),
        stage: "GT1-OS1".into(),
        phase: "movement".into(),
        unit: unit.into(),
        permit: permit.into(),
        supply: stock.map(str::to_owned),
    }
}
fn capture(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn walk(root: &Path, p: &Path, m: &mut BTreeMap<PathBuf, Vec<u8>>) {
        for e in fs::read_dir(p).unwrap() {
            let e = e.unwrap();
            let p = e.path();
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
fn fixture_seed() -> (
    BTreeMap<String, FuelUnitAccount>,
    BTreeMap<String, FuelStock>,
) {
    let units = [
        ("tank", FuelRate::Two, 40),
        ("foot", FuelRate::Zero, 40),
        ("rail", FuelRate::Two, 40),
        ("unknown", FuelRate::Unknown, 40),
        ("immobile", FuelRate::One, 0),
        ("deplete", FuelRate::One, 40),
        ("partial", FuelRate::One, 40),
        ("cross-first", FuelRate::Two, 40),
    ]
    .into_iter()
    .map(|(id, rate, cpa)| (id.into(), FuelUnitAccount::new("axis", cpa, rate)))
    .collect();
    let stock = [
        ("real", FuelStock::real("axis", 4, Some(10))),
        ("dummy", FuelStock::dummy("axis")),
        ("foreign", FuelStock::real("cw", 60, Some(40))),
        ("rail-stock", FuelStock::real("axis", 2, Some(1))),
        ("short", FuelStock::real("axis", 1, Some(10))),
        ("three", FuelStock::real("axis", 3, Some(10))),
        ("four", FuelStock::real("axis", 4, Some(10))),
        ("untraced", FuelStock::real("axis", 60, Some(40))),
        ("deplete", FuelStock::real("axis", 1, Some(0))),
        ("partial", FuelStock::real("axis", 1, None)),
    ]
    .into_iter()
    .map(|(k, v)| (k.into(), v))
    .collect();
    (units, stock)
}
#[test]
fn source_fuel_transaction_atomic_replay_and_exact_threshold() {
    let policy = FixturePolicy;
    let (units, stock) = fixture_seed();
    let initial = FuelStageState::new(&policy, "GT1-OS1", "movement", units, stock).unwrap();
    let bundle =
        BundleIdentity::from_components(1, "a".repeat(64), "b".repeat(40), "c".repeat(40)).unwrap();
    let root = (0..4096)
        .find_map(|i| {
            let p =
                std::env::temp_dir().join(format!("cna-fuel-fixture-{}-{i}", std::process::id()));
            match fs::create_dir(&p) {
                Ok(()) => Some(p),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => None,
                Err(e) => panic!("create fixture directory: {e}"),
            }
        })
        .expect("unique fuel fixture directory");
    let repo = FileSaveRepository::new(&root).unwrap();
    let mut store = DurableEventStore::new(
        repo.clone(),
        EventStore::new(initial, bundle.clone()).unwrap(),
    )
    .unwrap();
    let reject = |s: &mut DurableEventStore<FuelStageState>,
                  name: &str,
                  version: u64,
                  c: FuelMovementCommand| {
        let before = capture(&root);
        let state = s.store().state().clone();
        assert!(apply_fuel_movement(s, &policy, name, version, c).is_err());
        assert_eq!(s.store().state(), &state);
        assert_eq!(capture(&root), before);
    };
    let mut wrong = cmd("tank", "first", Some("real"));
    wrong.actor = "cw".into();
    reject(&mut store, "wrong-actor", 0, wrong);
    let mut wrong = cmd("tank", "first", Some("real"));
    wrong.phase = "setup".into();
    reject(&mut store, "wrong-phase", 0, wrong);
    let mut wrong = cmd("tank", "first", Some("real"));
    wrong.stage = "GT1-OS2".into();
    reject(&mut store, "wrong-stage", 0, wrong);
    for (i, s) in [
        None,
        Some("dummy"),
        Some("foreign"),
        Some("short"),
        Some("untraced"),
    ]
    .into_iter()
    .enumerate()
    {
        reject(
            &mut store,
            &format!("bad-stock-{i}"),
            0,
            cmd("tank", "first", s),
        );
    }
    reject(
        &mut store,
        "unknown",
        0,
        cmd("unknown", "unknown", Some("real")),
    );
    reject(
        &mut store,
        "immobile",
        0,
        cmd("immobile", "immobile", Some("real")),
    );
    reject(&mut store, "stale", 1, cmd("tank", "first", Some("real")));
    reject(
        &mut store,
        "atomic-double-short",
        0,
        cmd("cross-first", "cross-first", Some("three")),
    );
    for (i, (permit, stock, spent, fuel, charges)) in [
        ("first", Some("real"), 16, 2, 1),
        ("exact", None, 40, 2, 1),
        ("cross", Some("real"), 44, 0, 2),
        ("later", None, 48, 0, 2),
    ]
    .into_iter()
    .enumerate()
    {
        let receipt = apply_fuel_movement(
            &mut store,
            &policy,
            permit,
            i as u64,
            cmd("tank", permit, stock),
        )
        .unwrap();
        assert!(matches!(
            receipt.publication,
            CommandPublication::Published(_)
        ));
        assert_eq!(
            store
                .store()
                .state()
                .unit("tank")
                .unwrap()
                .spent_cp_quarters(),
            spent
        );
        assert_eq!(
            store.store().state().unit("tank").unwrap().land_charges(),
            charges
        );
        assert_eq!(
            store.store().state().stock("real").unwrap().fuel(),
            Some(fuel)
        );
    }
    let before = capture(&root);
    let duplicate = apply_fuel_movement(
        &mut store,
        &policy,
        "first",
        0,
        cmd("tank", "first", Some("real")),
    )
    .unwrap();
    assert!(matches!(
        duplicate.publication,
        CommandPublication::Duplicate
    ));
    assert_eq!(capture(&root), before);
    reject(
        &mut store,
        "permit-reuse",
        4,
        cmd("tank", "first", Some("real")),
    );
    reject(
        &mut store,
        "too-far",
        4,
        cmd("tank", "too-far", Some("real")),
    );
    for permit in ["wrong-rail-cp", "wrong-sea-cp", "wrong-land-cp"] {
        reject(&mut store, permit, 4, cmd("rail", permit, None));
    }
    let stock_before_transport = store.store().state().stocks().clone();
    for (i, (unit, permit, stock)) in [
        ("foot", "foot", None),
        ("rail", "rail", None),
        ("rail", "sea", None),
        ("rail", "rail-land", Some("rail-stock")),
        ("immobile", "immobile-rail", None),
        ("deplete", "deplete", Some("deplete")),
        ("partial", "partial", Some("partial")),
    ]
    .into_iter()
    .enumerate()
    {
        let before_transport = store.store().state().stocks().clone();
        apply_fuel_movement(
            &mut store,
            &policy,
            permit,
            (4 + i) as u64,
            cmd(unit, permit, stock),
        )
        .unwrap();
        if matches!(permit, "rail" | "sea" | "immobile-rail") {
            assert_eq!(
                store
                    .store()
                    .state()
                    .unit(unit)
                    .unwrap()
                    .spent_cp_quarters(),
                0
            );
            assert_eq!(store.store().state().unit(unit).unwrap().land_charges(), 0);
            assert_eq!(store.store().state().stocks(), &before_transport);
            if permit != "immobile-rail" {
                assert_eq!(store.store().state().stocks(), &stock_before_transport);
            }
        }
        if permit == "rail-land" {
            assert_eq!(
                store
                    .store()
                    .state()
                    .unit(unit)
                    .unwrap()
                    .spent_cp_quarters(),
                4
            );
            assert_eq!(store.store().state().unit(unit).unwrap().land_charges(), 1);
            assert_eq!(
                store.store().state().stock("rail-stock").unwrap().fuel(),
                Some(0)
            );
        }
    }

    apply_fuel_movement(
        &mut store,
        &policy,
        "atomic-double",
        11,
        cmd("cross-first", "cross-first", Some("four")),
    )
    .unwrap();
    assert_eq!(
        store
            .store()
            .state()
            .unit("cross-first")
            .unwrap()
            .land_charges(),
        2
    );
    assert_eq!(store.store().state().stock("four").unwrap().fuel(), Some(0));
    assert_eq!(
        store
            .store()
            .state()
            .unit("foot")
            .unwrap()
            .spent_cp_quarters(),
        4
    );
    assert_eq!(store.store().state().stock("deplete"), None);
    assert_eq!(
        store.store().state().stock("partial").unwrap().fuel(),
        Some(0)
    );
    assert_eq!(store.store().state().stock("partial").unwrap().ammo(), None);
    assert_eq!(
        store.store().state().unit("rail").unwrap().land_charges(),
        1
    );
    let before = capture(&root);
    let mut forged: serde_json::Value =
        serde_json::from_str(repo.load_latest_json().unwrap().json()).unwrap();
    forged["initial_state"]["units"]["tank"]["rate"] = serde_json::json!("zero");
    assert!(
        load_fuel_stage(&forged.to_string(), &bundle, &policy)
            .unwrap_err()
            .to_string()
            .contains("initial state invariant failed")
    );
    let reopened =
        load_fuel_stage(repo.load_latest_json().unwrap().json(), &bundle, &policy).unwrap();
    assert_eq!(reopened.state(), store.store().state());
    assert_eq!(reopened.version(), 12);
    assert_eq!(capture(&root), before);
    fs::remove_dir_all(root).unwrap();
}
