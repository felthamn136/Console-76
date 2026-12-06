use ay3_core::chip::Ay38500;
use ay3_core::config::ChipVariant;
use ay3_core::pins::{DigitalInputPin, PinDrive};
use ay3_core::trace::MemoryTrace;
use ay3_core::video::VideoSample;

#[test]
fn default_sample_has_inactive_picture_signals() {
    let sample = VideoSample::default();
    assert_eq!(sample.ball, Some(false));
    assert_eq!(sample.left_player, Some(false));
    assert_eq!(sample.right_player, Some(false));
    assert_eq!(sample.score_field, Some(false));
    assert_eq!(sample.sync, None);
}

#[test]
fn sample_supports_simultaneous_signals_and_comparison() {
    let sample = VideoSample {
        ball: Some(true),
        score_field: Some(true),
        ..VideoSample::default()
    };
    let copy = sample;
    let cloned = Clone::clone(&sample);
    assert_eq!(sample, copy);
    assert_eq!(sample, cloned);
    assert_eq!(sample.ball, Some(true));
    assert_eq!(sample.score_field, Some(true));
    assert!(format!("{sample:?}").contains("score_field"));
}

#[test]
fn sampling_is_read_only_and_reports_unimplemented_signals() {
    for variant in [ChipVariant::Ay38500, ChipVariant::Ay38500_1] {
        let mut chip = Ay38500::with_trace(variant, MemoryTrace::default());
        chip.drive(DigitalInputPin::Tennis, PinDrive::Low);
        chip.run_clocks(129);
        let before = chip.clone();

        assert_eq!(
            chip.video_sample(),
            VideoSample {
                ball: None,
                left_player: None,
                right_player: None,
                score_field: None,
                sync: None,
            }
        );
        assert_eq!(chip, before);
    }
}
