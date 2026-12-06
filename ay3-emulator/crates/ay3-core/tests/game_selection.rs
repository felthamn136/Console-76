use ay3_core::chip::Ay38500;
use ay3_core::config::ChipVariant;
use ay3_core::game::ball::{BallAngle, BallState, HorizontalDirection, VerticalDirection};
use ay3_core::game::{GameState, ResolvedGameSelection, TennisPhase};
use ay3_core::pins::{DigitalInputPin, PinDrive};
use ay3_core::timing::RasterPosition;

const SELECTORS: [DigitalInputPin; 4] = [
    DigitalInputPin::Tennis,
    DigitalInputPin::Soccer,
    DigitalInputPin::Squash,
    DigitalInputPin::Practice,
];

#[test]
fn all_selector_masks_resolve_without_changing_drives() {
    for variant in [ChipVariant::Ay38500, ChipVariant::Ay38500_1] {
        for inactive in [PinDrive::Open, PinDrive::High] {
            for mask in 0_u8..16 {
                let mut chip = Ay38500::new(variant);
                for (bit, pin) in SELECTORS.into_iter().enumerate() {
                    chip.drive(
                        pin,
                        if mask & (1 << bit) != 0 {
                            PinDrive::Low
                        } else {
                            inactive
                        },
                    );
                }
                let expected = match mask {
                    0 => ResolvedGameSelection::None,
                    1 => ResolvedGameSelection::Tennis,
                    2 => ResolvedGameSelection::Soccer,
                    4 => ResolvedGameSelection::Squash,
                    8 => ResolvedGameSelection::Practice,
                    mask => ResolvedGameSelection::Invalid { mask },
                };
                assert_eq!(chip.game_selection(), expected);
                assert_eq!(chip.snapshot().game_selection, expected);
                assert!(match expected {
                    ResolvedGameSelection::Tennis => {
                        matches!(chip.game_state(), Some(GameState::Tennis(_)))
                    }
                    ResolvedGameSelection::Soccer => {
                        matches!(chip.game_state(), Some(GameState::Soccer(_)))
                    }
                    ResolvedGameSelection::Squash => {
                        matches!(chip.game_state(), Some(GameState::Squash(_)))
                    }
                    ResolvedGameSelection::Practice => {
                        matches!(chip.game_state(), Some(GameState::Practice(_)))
                    }
                    ResolvedGameSelection::Rifle1 => {
                        matches!(chip.game_state(), Some(GameState::Rifle1(_)))
                    }
                    ResolvedGameSelection::Rifle2 => {
                        matches!(chip.game_state(), Some(GameState::Rifle2(_)))
                    }
                    ResolvedGameSelection::None | ResolvedGameSelection::Invalid { .. } => {
                        chip.game_state().is_none()
                    }
                });
                for (bit, pin) in SELECTORS.into_iter().enumerate() {
                    let drive = if mask & (1 << bit) != 0 {
                        PinDrive::Low
                    } else {
                        inactive
                    };
                    assert_eq!(chip.input_drive(pin), drive);
                }
            }
        }
    }
}

#[test]
fn all_six_selector_masks_resolve_without_changing_physical_drives() {
    let selectors = [
        DigitalInputPin::Tennis,
        DigitalInputPin::Soccer,
        DigitalInputPin::Squash,
        DigitalInputPin::Practice,
        DigitalInputPin::RifleGame1,
        DigitalInputPin::RifleGame2,
    ];
    for variant in [ChipVariant::Ay38500, ChipVariant::Ay38500_1] {
        for inactive in [PinDrive::Open, PinDrive::High] {
            for mask in 0_u8..64 {
                let mut chip = Ay38500::new(variant);
                for (bit, pin) in selectors.into_iter().enumerate() {
                    chip.drive(
                        pin,
                        if mask & (1 << bit) != 0 {
                            PinDrive::Low
                        } else {
                            inactive
                        },
                    );
                }
                let expected = match mask {
                    0 => ResolvedGameSelection::None,
                    1 => ResolvedGameSelection::Tennis,
                    2 => ResolvedGameSelection::Soccer,
                    4 => ResolvedGameSelection::Squash,
                    8 => ResolvedGameSelection::Practice,
                    16 => ResolvedGameSelection::Rifle1,
                    32 => ResolvedGameSelection::Rifle2,
                    mask => ResolvedGameSelection::Invalid { mask },
                };
                assert_eq!(chip.game_selection(), expected, "{variant:?} mask={mask}");
                assert_eq!(chip.snapshot().game_selection, expected);
                assert!(
                    matches!(
                        (expected, chip.game_state()),
                        (ResolvedGameSelection::None, None)
                            | (ResolvedGameSelection::Invalid { .. }, None)
                            | (ResolvedGameSelection::Tennis, Some(GameState::Tennis(_)))
                            | (ResolvedGameSelection::Soccer, Some(GameState::Soccer(_)))
                            | (ResolvedGameSelection::Squash, Some(GameState::Squash(_)))
                            | (
                                ResolvedGameSelection::Practice,
                                Some(GameState::Practice(_))
                            )
                            | (ResolvedGameSelection::Rifle1, Some(GameState::Rifle1(_)))
                            | (ResolvedGameSelection::Rifle2, Some(GameState::Rifle2(_)))
                    ),
                    "{variant:?} mask={mask}"
                );
                for (bit, pin) in selectors.into_iter().enumerate() {
                    assert_eq!(
                        chip.input_drive(pin),
                        if mask & (1 << bit) != 0 {
                            PinDrive::Low
                        } else {
                            inactive
                        },
                        "{variant:?} mask={mask} pin={pin:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn rifle_selection_and_conflicts_do_not_advance_or_reset_tennis() {
    for variant in [ChipVariant::Ay38500, ChipVariant::Ay38500_1] {
        for rifle in [DigitalInputPin::RifleGame1, DigitalInputPin::RifleGame2] {
            let mut chip = Ay38500::new(variant);
            let ball = BallState::new(
                RasterPosition::new(variant, 30, 30).unwrap(),
                HorizontalDirection::Right,
                VerticalDirection::Down,
                BallAngle::Degrees20,
            );
            chip.set_tennis_ball_state(ball).unwrap();
            let original = chip.tennis_state().clone();
            chip.drive(rifle, PinDrive::Low);
            for tennis_drive in [PinDrive::Open, PinDrive::Low] {
                chip.drive(DigitalInputPin::Tennis, tennis_drive);
                chip.run_clocks(100);
                chip.drive(DigitalInputPin::Reset, PinDrive::Low);
                chip.drive(DigitalInputPin::Reset, PinDrive::Open);
                chip.drive_manual_serve_action(PinDrive::Low);
                chip.drive_manual_serve_action(PinDrive::Open);
                assert_eq!(chip.tennis_state(), &original, "{variant:?} {rifle:?}");
                assert!(chip.game_observations().is_empty());
                assert_eq!(chip.input_drive(rifle), PinDrive::Low);
            }
        }
    }
}

#[test]
fn only_uniquely_selected_tennis_receives_gameplay_clocks_and_inputs() {
    for variant in [ChipVariant::Ay38500, ChipVariant::Ay38500_1] {
        let mut chip = Ay38500::new(variant);
        let ball = BallState::new(
            RasterPosition::new(variant, 30, 30).unwrap(),
            HorizontalDirection::Right,
            VerticalDirection::Down,
            BallAngle::Degrees20,
        );
        chip.set_tennis_ball_state(ball).unwrap();
        let original = chip.tennis_state().clone();

        for selector in [
            None,
            Some(DigitalInputPin::Soccer),
            Some(DigitalInputPin::Squash),
            Some(DigitalInputPin::Practice),
        ] {
            if let Some(pin) = selector {
                chip.drive(pin, PinDrive::Low);
            }
            chip.run_clocks(100);
            chip.drive(DigitalInputPin::Reset, PinDrive::Low);
            chip.drive(DigitalInputPin::Reset, PinDrive::Open);
            assert_eq!(chip.tennis_state(), &original);
            if let Some(pin) = selector {
                chip.drive(pin, PinDrive::Open);
            }
        }

        chip.drive(DigitalInputPin::Tennis, PinDrive::Low);
        chip.drive(DigitalInputPin::Soccer, PinDrive::Low);
        chip.run_clocks(100);
        chip.drive(DigitalInputPin::Reset, PinDrive::Low);
        chip.drive(DigitalInputPin::Reset, PinDrive::Open);
        assert_eq!(chip.tennis_state(), &original);

        chip.drive(DigitalInputPin::Soccer, PinDrive::Open);
        chip.clock();
        assert_eq!(chip.tennis_state().ball().unwrap().movement_counter(), 1);
        chip.drive(DigitalInputPin::Reset, PinDrive::Low);
        chip.drive(DigitalInputPin::Reset, PinDrive::Open);
        assert_eq!(chip.tennis_state().phase(), TennisPhase::WaitingForServe);
        chip.drive(DigitalInputPin::Soccer, PinDrive::Low);
        chip.drive_manual_serve_action(PinDrive::Low);
        assert!(!chip.tennis_state().manual_serve_pending());
        chip.drive(DigitalInputPin::Soccer, PinDrive::Open);
        chip.drive_manual_serve_action(PinDrive::Low);
        assert!(!chip.tennis_state().manual_serve_pending());
        chip.drive_manual_serve_action(PinDrive::Open);
        chip.drive_manual_serve_action(PinDrive::Low);
        assert!(chip.tennis_state().manual_serve_pending());
    }
}
