use ay3_core::chip::Ay38500;
use ay3_core::config::ChipVariant;
use ay3_core::game::{TennisPhase, TennisState};
use ay3_core::pins::{DigitalInputPin, PinDrive};
use ay3_core::video::geometry::RasterPoint;
use ay3_core::video::player::PlayerSide;
use ay3_core::video::score::{ScoreGenerator, ScoreGeometry, ScoreValue};

#[test]
fn reset_prepares_a_new_game_independently_of_video_fixtures() {
    for variant in [ChipVariant::Ay38500, ChipVariant::Ay38500_1] {
        let origin = RasterPoint {
            h_clock: 0,
            v_line: 0,
        };
        let score = ScoreGenerator::new_provisional(
            ScoreGeometry {
                left_origin: origin,
                right_origin: origin,
            },
            Default::default(),
            ScoreValue::try_from(3).unwrap(),
            ScoreValue::try_from(4).unwrap(),
        );
        let mut chip = Ay38500::new(variant).with_provisional_score(score);
        assert_eq!(chip.tennis_state(), &TennisState::new());
        assert_eq!(chip.tennis_state().phase(), TennisPhase::Reset);

        chip.drive(DigitalInputPin::Tennis, PinDrive::Low);
        chip.drive(DigitalInputPin::Reset, PinDrive::Low);
        assert_eq!(chip.tennis_state().phase(), TennisPhase::WaitingForServe);
        let reset_state = chip.tennis_state().clone();
        chip.set_score(PlayerSide::Left, ScoreValue::try_from(9).unwrap())
            .unwrap();
        chip.run_clocks(u64::from(variant.clocks_per_frame()) + 1);
        assert_eq!(chip.tennis_state(), &reset_state);
    }
}
