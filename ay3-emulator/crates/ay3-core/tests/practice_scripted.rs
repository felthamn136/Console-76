#[path = "support/practice_scenarios.rs"]
mod practice_scenarios;
#[allow(dead_code)]
#[path = "support/tennis_script.rs"]
mod tennis_script;

use ay3_core::config::ChipVariant;
use ay3_core::game::{BallContact, Contact, GameObservation, PracticePhase as Phase};
use tennis_script::{
    run_practice, ExpectedState as E, ScriptedExpectation, ScriptedInputEvent, TestInputAction as A,
};

#[test]
fn practice_scripts_match_and_replay_on_both_variants() {
    let scripts = practice_scenarios::scenarios();
    let names: std::collections::BTreeSet<_> = scripts.iter().map(|s| s.name).collect();
    for required in [
        "practice_reset",
        "practice_basic_serve",
        "practice_wall_reflection",
        "practice_top_reflection",
        "practice_bottom_reflection",
        "practice_bat_hit",
        "practice_miss",
        "practice_small_bat",
        "practice_large_bat",
        "practice_slow_ball",
        "practice_fast_ball",
    ] {
        assert!(names.contains(required), "missing {required}");
    }
    assert_eq!(names.len(), scripts.len());
    for mut script in scripts {
        for variant in [ChipVariant::Ay38500, ChipVariant::Ay38500_1] {
            script.variant = variant;
            let first = run_practice(&script).unwrap_or_else(|error| panic!("{error}"));
            let second = run_practice(&script).unwrap_or_else(|error| panic!("{error}"));
            assert_eq!(first, second, "{} {variant:?}", script.name);
            assert_eq!(
                first.trace_sink().game_events(),
                second.trace_sink().game_events()
            );
        }
    }
}

#[test]
fn practice_observations_are_traced_and_failures_include_context() {
    let mut script = practice_scenarios::scenarios()
        .into_iter()
        .find(|s| s.name == "practice_wall_reflection")
        .unwrap();
    let chip = run_practice(&script).unwrap();
    let trace = chip.trace_sink().game_events();
    assert_eq!(trace.len(), 2);
    assert_eq!(trace[0].master_clock, 1);
    assert_eq!(
        trace[0].game,
        ay3_core::game::ResolvedGameSelection::Practice
    );
    assert!(matches!(
        trace[0].observation,
        GameObservation::Contact(Contact {
            kind: BallContact::LeftWall,
            ..
        })
    ));
    assert_eq!(chip.snapshot().practice, *chip.practice_state());
    script.expectations[0].states = vec![E::Contacts(vec![])];
    let error = run_practice(&script).unwrap_err();
    for text in [
        "practice_wall_reflection",
        "master clock 1",
        "raster H=1 V=0",
        "current game Practice",
        "game state Some(Practice",
        "expected",
        "actual",
        "LeftWall",
    ] {
        assert!(error.contains(text), "missing {text:?} in {error:?}");
    }
}

#[test]
fn practice_right_display_score_is_preserved_and_reset() {
    let mut script = practice_scenarios::scenarios()
        .into_iter()
        .find(|s| s.name == "practice_miss")
        .unwrap();
    script.initial_scores = (0, 7);
    script.events = vec![ScriptedInputEvent {
        clock: 3,
        action: A::AssertReset,
    }];
    script.expectations = vec![
        ScriptedExpectation {
            clock: 1,
            states: vec![E::Scores(1, 7), E::PracticePhase(Phase::PointScored)],
        },
        ScriptedExpectation {
            clock: 3,
            states: vec![E::Scores(0, 0), E::PracticePhase(Phase::WaitingForServe)],
        },
    ];
    script.end_clock = 3;
    run_practice(&script).unwrap();
}
