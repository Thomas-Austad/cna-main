use cna_clock::{
    Calendar, ClockScope, ClockStep, GameTurn, OperationsStage, PlayerPosition, ScenarioWindow,
    StagePhase, TimePoint, TurnClock, TurnPhase,
};
use serde_json::Value;

const CALENDAR_SOURCE: &str = include_str!("../../vendor/cna/data/tables/calendar.json");
const ORACLE: &str = include_str!("fixtures/clock-expectations.json");

const SCENARIOS: [(&str, &str); 9] = [
    (
        "scenario:campaign-game",
        include_str!("../../vendor/cna/data/scenarios/campaign-game.json"),
    ),
    (
        "scenario:desert-fox-campaign",
        include_str!("../../vendor/cna/data/scenarios/desert-fox-campaign.json"),
    ),
    (
        "scenario:grazianis-offensive",
        include_str!("../../vendor/cna/data/scenarios/grazianis-offensive.json"),
    ),
    (
        "scenario:italian-campaign",
        include_str!("../../vendor/cna/data/scenarios/italian-campaign.json"),
    ),
    (
        "scenario:operation-crusader",
        include_str!("../../vendor/cna/data/scenarios/operation-crusader.json"),
    ),
    (
        "scenario:rommels-arrival",
        include_str!("../../vendor/cna/data/scenarios/rommels-arrival.json"),
    ),
    (
        "scenario:short-campaign-game",
        include_str!("../../vendor/cna/data/scenarios/short-campaign-game.json"),
    ),
    (
        "scenario:the-last-chance",
        include_str!("../../vendor/cna/data/scenarios/the-last-chance.json"),
    ),
    (
        "scenario:the-long-retreat",
        include_str!("../../vendor/cna/data/scenarios/the-long-retreat.json"),
    ),
];

#[test]
fn source_calendar_has_111_ordered_turns_and_rule_anchors() {
    let calendar = Calendar::from_json(CALENDAR_SOURCE).expect("pinned calendar is valid");
    assert_eq!(calendar, Calendar::from_json(CALENDAR_SOURCE).unwrap());
    assert_eq!(calendar.len(), 111);
    for expected in serde_json::from_str::<Value>(ORACLE).unwrap()["calendar_examples"]
        .as_array()
        .unwrap()
    {
        let turn = GameTurn::new(expected["game_turn"].as_u64().unwrap()).unwrap();
        let actual = calendar.date_at(turn);
        assert_eq!(actual.year(), expected["year"].as_u64().unwrap() as u16);
        assert_eq!(actual.month(), expected["month"].as_u64().unwrap() as u8);
        assert_eq!(actual.week(), expected["week"].as_u64().unwrap() as u8);
    }
    assert_eq!(calendar.date_at(GameTurn::new(111).unwrap()).year(), 1943);
}

#[test]
fn each_pinned_scenario_inclusive_window_matches_the_independent_oracle() {
    let oracle = serde_json::from_str::<Value>(ORACLE).unwrap();
    let expected = oracle["scenarios"].as_array().unwrap();
    assert_eq!(SCENARIOS.len(), expected.len());

    for ((source_id, source), expected) in SCENARIOS.iter().zip(expected) {
        let window = ScenarioWindow::from_json(source).expect("scenario bounds parse");
        assert_eq!(window.id(), *source_id);
        assert_eq!(window.id(), expected["id"].as_str().unwrap());
        assert_eq!(point_array(window.start()), expected["start"]);
        assert_eq!(point_array(window.end()), expected["end"]);

        let mut clock = TurnClock::new(window.clone());
        assert_eq!(clock.current(), Some(window.start()));
        let mut observed = vec![clock.current().unwrap()];
        while clock.advance().is_some() {
            observed.push(clock.current().unwrap());
        }
        assert_eq!(observed.first().copied(), Some(window.start()));
        assert_eq!(observed.last().copied(), Some(window.end()));
        assert_eq!(observed.len(), stage_count(window.start(), window.end()));
        assert!(clock.is_finished());
        assert_eq!(clock.advance(), None);
    }
}

#[test]
fn full_campaign_visits_all_333_stages_and_terminates_at_111_3() {
    let window = ScenarioWindow::new(
        "scenario:test-full-campaign",
        TimePoint::new(1, 1).unwrap(),
        TimePoint::new(111, 3).unwrap(),
    )
    .unwrap();
    let mut clock = TurnClock::new(window);
    let mut stages = Vec::new();
    let mut turn_level_count = 0;
    let mut joint_count = 0;
    let mut player_count = 0;

    loop {
        let current = clock.current().unwrap();
        stages.push(current);
        for step in clock.steps_at_current().unwrap() {
            match step {
                ClockStep::TurnLevel { .. } => turn_level_count += 1,
                ClockStep::JointStage { .. } => joint_count += 1,
                ClockStep::PlayerStage { .. } => player_count += 1,
            }
        }
        if clock.advance().is_none() {
            break;
        }
    }

    assert_eq!(stages.len(), 111 * 3);
    assert_eq!(stages[0], TimePoint::new(1, 1).unwrap());
    assert_eq!(stages[1], TimePoint::new(1, 2).unwrap());
    assert_eq!(stages[2], TimePoint::new(1, 3).unwrap());
    assert_eq!(stages[3], TimePoint::new(2, 1).unwrap());
    assert_eq!(
        stages.last().copied(),
        Some(TimePoint::new(111, 3).unwrap())
    );
    assert_eq!(
        (turn_level_count, joint_count, player_count),
        (111, 333, 666)
    );
}

#[test]
fn stage_one_schedule_separates_turn_joint_and_player_work_in_order() {
    let window = ScenarioWindow::new(
        "scenario:test-first-stage",
        TimePoint::new(1, 1).unwrap(),
        TimePoint::new(1, 1).unwrap(),
    )
    .unwrap();
    let clock = TurnClock::new(window);
    let steps = clock.steps_at_current().unwrap();
    assert_eq!(steps.len(), 4);
    assert_eq!(
        steps[0],
        ClockStep::TurnLevel {
            at: TimePoint::new(1, 1).unwrap(),
            phases: [TurnPhase::InitiativeDetermination, TurnPhase::NavalConvoy],
        }
    );
    assert_eq!(
        steps[1],
        ClockStep::JointStage {
            at: TimePoint::new(1, 1).unwrap(),
            phases: [
                StagePhase::A,
                StagePhase::B,
                StagePhase::C,
                StagePhase::D,
                StagePhase::E
            ],
        }
    );
    assert!(matches!(
        steps[2],
        ClockStep::PlayerStage {
            player: PlayerPosition::A,
            ..
        }
    ));
    assert!(matches!(
        steps[3],
        ClockStep::PlayerStage {
            player: PlayerPosition::B,
            ..
        }
    ));
}

#[test]
fn mid_turn_start_skips_elapsed_turn_level_steps_and_separates_stage_roles() {
    let window = ScenarioWindow::new(
        "scenario:test-mid-turn",
        TimePoint::new(57, 3).unwrap(),
        TimePoint::new(58, 1).unwrap(),
    )
    .unwrap();
    let mut clock = TurnClock::new(window);

    let first = clock.steps_at_current().unwrap();
    assert_eq!(Some(first.clone()), clock.steps_at_current());
    assert_eq!(first.len(), 3);
    assert!(matches!(first[0], ClockStep::JointStage { .. }));
    assert!(matches!(
        first[1],
        ClockStep::PlayerStage {
            player: PlayerPosition::A,
            ..
        }
    ));
    assert!(matches!(
        first[2],
        ClockStep::PlayerStage {
            player: PlayerPosition::B,
            ..
        }
    ));
    assert!(
        first
            .iter()
            .all(|step| step.scope() != ClockScope::TurnLevel)
    );

    assert_eq!(clock.advance(), Some(TimePoint::new(58, 1).unwrap()));
    let next_turn = clock.steps_at_current().unwrap();
    assert!(matches!(next_turn[0], ClockStep::TurnLevel { .. }));
}

#[test]
fn stage_phase_labels_are_source_scoped_and_phase_i_is_rejected() {
    assert_eq!(
        [
            StagePhase::A,
            StagePhase::B,
            StagePhase::C,
            StagePhase::D,
            StagePhase::E
        ]
        .map(StagePhase::letter),
        ['A', 'B', 'C', 'D', 'E']
    );
    assert_eq!(
        [
            StagePhase::F,
            StagePhase::G,
            StagePhase::H,
            StagePhase::J,
            StagePhase::K,
            StagePhase::L
        ]
        .map(StagePhase::letter),
        ['F', 'G', 'H', 'J', 'K', 'L']
    );
    assert_eq!(StagePhase::A.scope(), ClockScope::Joint);
    assert_eq!(StagePhase::E.scope(), ClockScope::Joint);
    assert_eq!(StagePhase::F.scope(), ClockScope::PlayerSpecific);
    assert_eq!(StagePhase::L.scope(), ClockScope::PlayerSpecific);
    assert!(StagePhase::from_letter('I').is_err());
    assert!(StagePhase::from_letter('M').is_err());
    assert_eq!(OperationsStage::new(4).unwrap_err().path(), "opstage");
}

#[test]
fn malformed_calendar_inputs_fail_with_an_actionable_path() {
    let mut missing: Value = serde_json::from_str(CALENDAR_SOURCE).unwrap();
    missing["rows"].as_array_mut().unwrap().pop();
    let error = Calendar::from_json(&missing.to_string()).unwrap_err();
    assert_eq!(error.path(), "$.rows");

    let mut duplicate: Value = serde_json::from_str(CALENDAR_SOURCE).unwrap();
    duplicate["rows"][1]["game_turn"] = Value::from(1);
    let error = Calendar::from_json(&duplicate.to_string()).unwrap_err();
    assert_eq!(error.path(), "$.rows[1].game_turn");

    let duplicate_field = CALENDAR_SOURCE.replacen(
        "\"game_turn\": 1,",
        "\"game_turn\": 1, \"game_turn\": 2,",
        1,
    );
    assert_ne!(duplicate_field, CALENDAR_SOURCE);
    let error = Calendar::from_json(&duplicate_field).unwrap_err();
    assert_eq!(error.path(), "$.rows");
    assert!(error.message().contains("duplicate field `game_turn`"));

    let mut invalid_week: Value = serde_json::from_str(CALENDAR_SOURCE).unwrap();
    invalid_week["rows"][0]["week"] = Value::from(5);
    let error = Calendar::from_json(&invalid_week.to_string()).unwrap_err();
    assert_eq!(error.path(), "$.rows[0].week");

    let mut unknown_field: Value = serde_json::from_str(CALENDAR_SOURCE).unwrap();
    unknown_field["rows"][0]["fifth_week"] = Value::from(5);
    let error = Calendar::from_json(&unknown_field.to_string()).unwrap_err();
    assert!(error.message().contains("unknown field `fifth_week`"));

    let mut bad_anchor: Value = serde_json::from_str(CALENDAR_SOURCE).unwrap();
    for row in bad_anchor["rows"].as_array_mut().unwrap() {
        row["year"] = Value::from(row["year"].as_u64().unwrap() + 1);
    }
    let error = Calendar::from_json(&bad_anchor.to_string()).unwrap_err();
    assert!(error.to_string().contains("rule §5.1 anchor"));
}

#[test]
fn malformed_scenario_bounds_fail_closed() {
    assert!(
        ScenarioWindow::new(
            "scenario:reversed",
            TimePoint::new(2, 1).unwrap(),
            TimePoint::new(1, 3).unwrap(),
        )
        .is_err()
    );
    assert!(TimePoint::new(1, 4).is_err());
    assert!(
        ScenarioWindow::new(
            "",
            TimePoint::new(1, 1).unwrap(),
            TimePoint::new(1, 3).unwrap(),
        )
        .is_err()
    );
    let mut malformed: Value =
        serde_json::from_str(SCENARIOS[2].1).expect("pinned scenario is valid JSON");
    malformed["start"]["opstage"] = Value::from(4);
    let error = ScenarioWindow::from_json(&malformed.to_string()).unwrap_err();
    assert_eq!(error.path(), "$.start.opstage");

    let duplicate_field = r#"{"id":"scenario:duplicate","start":{"game_turn":1,"game_turn":2,"opstage":1},"end":{"game_turn":1,"opstage":3}}"#;
    let error = ScenarioWindow::from_json(duplicate_field).unwrap_err();
    assert!(error.message().contains("duplicate field `game_turn`"));
}

fn stage_count(start: TimePoint, end: TimePoint) -> usize {
    let first = i32::from(start.game_turn().get()) * 3 + i32::from(start.opstage().get());
    let last = i32::from(end.game_turn().get()) * 3 + i32::from(end.opstage().get());
    (last - first + 1) as usize
}

fn point_array(point: TimePoint) -> Value {
    Value::Array(vec![
        Value::from(point.game_turn().get()),
        Value::from(point.opstage().get()),
    ])
}
