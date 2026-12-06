#[path = "support/squash_scenarios.rs"]
mod squash_scenarios;
#[allow(dead_code)]
#[path = "support/tennis_script.rs"]
mod tennis_script;

use ay3_core::config::ChipVariant;
use ay3_core::game::{BallContact, Contact, GameObservation, ResolvedGameSelection};
use tennis_script::{run_squash, ExpectedState as E};

#[test]
fn squash_scripts_match_and_replay_on_both_variants() {
    let scripts = squash_scenarios::scenarios();
    let names: std::collections::BTreeSet<_> = scripts.iter().map(|script| script.name).collect();
    for required in [
        "squash_initial_player",
        "squash_first_valid_hit",
        "squash_second_valid_hit",
        "squash_wrong_player_contact",
        "squash_turn_alternation",
        "squash_wall_reflection",
        "squash_top_reflection",
        "squash_bottom_reflection",
        "squash_miss",
        "squash_score",
    ] {
        assert!(names.contains(required), "missing {required}");
    }
    assert_eq!(names.len(), scripts.len());
    for mut script in scripts {
        for variant in [ChipVariant::Ay38500, ChipVariant::Ay38500_1] {
            script.variant = variant;
            let first = run_squash(&script).unwrap_or_else(|error| panic!("{error}"));
            let second = run_squash(&script).unwrap_or_else(|error| panic!("{error}"));
            assert_eq!(first, second, "{} {variant:?}", script.name);
            assert_eq!(
                first.trace_sink().game_events(),
                second.trace_sink().game_events()
            );
        }
    }
}

#[test]
fn squash_failures_include_turn_and_observations_are_traced() {
    let mut script = squash_scenarios::scenarios()
        .into_iter()
        .find(|script| script.name == "squash_wrong_player_contact")
        .unwrap();
    let chip = run_squash(&script).unwrap();
    let trace = chip.trace_sink().game_events();
    assert_eq!(trace[0].master_clock, 1);
    assert_eq!(trace[0].game, ResolvedGameSelection::Squash);
    assert!(matches!(
        trace[0].observation,
        GameObservation::Contact(Contact {
            kind: BallContact::LeftBat,
            ..
        })
    ));
    script.expectations[0].states = vec![E::Contacts(vec![])];
    let error = run_squash(&script).unwrap_err();
    for text in [
        "squash_wrong_player_contact",
        "master clock 1",
        "raster H=1 V=0",
        "current game Squash",
        "game state Some(Squash",
        "enabled-player Some(Right)",
        "expected",
        "actual",
        "LeftBat",
    ] {
        assert!(error.contains(text), "missing {text:?} in {error:?}");
    }
}
