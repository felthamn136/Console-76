use ay3_core::chip::Ay38500;
use ay3_core::config::ChipVariant;
use ay3_core::pins::{DigitalInputPin, PinDrive};
use ay3_core::timing::RasterPosition;
use ay3_core::trace::MemoryTrace;
use ay3_core::video::ball::BallGenerator;
use ay3_core::video::field::FieldGenerator;
use ay3_core::video::frame::LogicalFrame;
use ay3_core::video::geometry::{RasterPoint, RasterRect};
use ay3_core::video::player::{BatSize, PlayerGenerator, PlayerSide};
use ay3_core::video::VideoSample;

fn fixture(variant: ChipVariant) -> Ay38500<MemoryTrace> {
    // Test coordinates only; positions are not verified hardware geometry.
    let origin = RasterPoint {
        h_clock: 0,
        v_line: 0,
    };
    let field = FieldGenerator::new_provisional(vec![
        RasterRect {
            left: 0,
            top: 0,
            width_clocks: 1,
            height_lines: 1,
        },
        RasterRect {
            left: 127,
            top: variant.lines_per_frame() as u16 - 1,
            width_clocks: 1,
            height_lines: 1,
        },
    ]);
    let player = PlayerGenerator::new_provisional(origin, BatSize::Small);
    let mut chip = Ay38500::with_trace(variant, MemoryTrace::default())
        .with_provisional_field(field)
        .with_provisional_ball(BallGenerator::new_provisional(origin))
        .with_provisional_player(PlayerSide::Left, player)
        .with_provisional_player(PlayerSide::Right, player);
    chip.drive(DigitalInputPin::Tennis, PinDrive::Low);
    chip
}

#[test]
fn captures_every_raster_position_and_matches_clocked_state() {
    for (variant, height, count) in [
        (ChipVariant::Ay38500, 312, 39_936),
        (ChipVariant::Ay38500_1, 262, 33_536),
    ] {
        let mut captured_chip = fixture(variant);
        let mut manual_chip = captured_chip.clone();
        let mut repeated_chip = captured_chip.clone();
        let frame = LogicalFrame::capture(&mut captured_chip).unwrap();
        let repeated = LogicalFrame::capture(&mut repeated_chip).unwrap();

        assert_eq!(frame.width(), 128);
        assert_eq!(frame.height(), height);
        assert_eq!(frame.samples().len(), count);
        assert_eq!(frame, repeated);
        assert_eq!(captured_chip, repeated_chip);
        for (index, sample) in frame.samples().iter().enumerate() {
            let position = manual_chip.timing().raster_position();
            assert_eq!(usize::from(position.horizontal_clock()), index % 128);
            assert_eq!(usize::from(position.vertical_line()), index / 128);
            assert_eq!(*sample, manual_chip.video_sample());
            assert_eq!(frame.sample(index % 128, index / 128), Some(*sample));
            let result = manual_chip.clock();
            assert_eq!(result.frame_completed, index == count - 1);
        }
        assert_eq!(captured_chip, manual_chip);
        assert_eq!(captured_chip.timing().master_clock(), count as u64);
        assert_eq!(captured_chip.timing().frame_counter(), 1);
        assert_eq!(
            captured_chip.timing().raster_position(),
            RasterPosition::new(variant, 0, 0).unwrap()
        );
        assert_eq!(frame.sample(128, 0), None);
        assert_eq!(frame.sample(0, height), None);
        assert_eq!(frame.sample(usize::MAX, usize::MAX), None);

        assert_eq!(
            frame.sample(0, 0),
            Some(VideoSample {
                ball: Some(true),
                left_player: Some(true),
                right_player: Some(true),
                score_field: Some(true),
                sync: None,
            })
        );
        assert_eq!(frame.sample(1, 0).unwrap().ball, Some(true));
        assert_eq!(frame.sample(1, 0).unwrap().score_field, Some(false));
        assert_eq!(
            frame.sample(127, height - 1).unwrap().score_field,
            Some(true)
        );
        assert_eq!(
            frame.sample(0, height - 1).unwrap().score_field,
            Some(false)
        );
    }
}

#[test]
fn capture_rejects_non_boundary_positions_without_advancing() {
    for clocks in [1, 128] {
        let mut chip = fixture(ChipVariant::Ay38500);
        chip.run_clocks(clocks);
        let before = chip.clone();
        let error = LogicalFrame::capture(&mut chip).unwrap_err();
        assert_eq!(error.position, before.timing().raster_position());
        assert_eq!(chip, before);
    }
}

#[test]
fn capture_works_at_later_frame_boundaries_and_preserves_unavailable_signals() {
    for variant in [ChipVariant::Ay38500, ChipVariant::Ay38500_1] {
        let mut chip = Ay38500::new(variant);
        chip.run_clocks(u64::from(variant.clocks_per_frame()));
        let mut normal = chip.clone();
        let frame = LogicalFrame::capture(&mut chip).unwrap();
        normal.run_clocks(u64::from(variant.clocks_per_frame()));
        assert_eq!(chip, normal);
        assert_eq!(chip.timing().frame_counter(), 2);
        assert!(frame.samples().iter().all(|sample| {
            *sample
                == VideoSample {
                    ball: None,
                    left_player: None,
                    right_player: None,
                    score_field: None,
                    sync: None,
                }
        }));
    }
}
