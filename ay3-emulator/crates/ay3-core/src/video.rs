//! Independent logical video signals and their generators.

use crate::pins::PinDrive;
use crate::timing::RasterPosition;
use ball::BallGenerator;
use field::FieldGenerator;
use player::{PlayerGenerator, PlayerSide};
use score::{ScoreGenerator, ScoreNotConfigured, ScoreValue};

/// Ball signal generator.
pub mod ball;

/// Static field geometry generator.
pub mod field;

/// Headless logical frame capture.
pub mod frame;

/// Raster-coordinate geometry and nominal element dimensions.
pub mod geometry;

/// Static player geometry generator.
pub mod player;

/// Provisional score glyph generation.
pub mod score;

fn combine_known_signals(first: Option<bool>, second: Option<bool>) -> Option<bool> {
    match (first, second) {
        (Some(true), _) | (_, Some(true)) => Some(true),
        (Some(false), Some(false)) => Some(false),
        _ => None,
    }
}

/// Logical signals at one raster position.
///
/// `Some(true)` is active, `Some(false)` is inactive, and `None` means the
/// signal is unavailable. The default describes inactive picture signals and
/// an unavailable sync signal; it is not necessarily the state of a chip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VideoSample {
    pub ball: Option<bool>,
    pub left_player: Option<bool>,
    pub right_player: Option<bool>,
    pub score_field: Option<bool>,
    pub sync: Option<bool>,
}

impl Default for VideoSample {
    fn default() -> Self {
        Self {
            ball: Some(false),
            left_player: Some(false),
            right_player: Some(false),
            score_field: Some(false),
            sync: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum VideoPin {
    Ball,
    RightPlayer,
    LeftPlayer,
    ScoreAndField,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct VideoOutput {
    // TODO(HARDWARE-VERIFY): Establish output pin polarity before reporting a drive.
    drive: Option<PinDrive>,
    active: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct VideoGenerator {
    output: Option<VideoOutput>,
}

impl VideoGenerator {
    fn set_active(&mut self, active: bool) -> bool {
        self.set_optional_active(Some(active))
    }

    fn set_optional_active(&mut self, active: Option<bool>) -> bool {
        let previous = self.output.map(|output| output.active);
        self.output = active.map(|active| VideoOutput {
            drive: None,
            active,
        });
        matches!((previous, active), (Some(before), Some(after)) if before != after)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct VideoGenerators {
    ball: VideoGenerator,
    right_player: VideoGenerator,
    left_player: VideoGenerator,
    score_and_field: VideoGenerator,
    field: Option<FieldGenerator>,
    right_bat: Option<PlayerGenerator>,
    left_bat: Option<PlayerGenerator>,
    right_forward: Option<PlayerGenerator>,
    left_forward: Option<PlayerGenerator>,
    ball_geometry: Option<BallGenerator>,
    score: Option<ScoreGenerator>,
}

impl VideoGenerators {
    pub(crate) const fn new() -> Self {
        Self {
            ball: VideoGenerator { output: None },
            right_player: VideoGenerator { output: None },
            left_player: VideoGenerator { output: None },
            score_and_field: VideoGenerator { output: None },
            field: None,
            right_bat: None,
            left_bat: None,
            right_forward: None,
            left_forward: None,
            ball_geometry: None,
            score: None,
        }
    }

    pub(crate) fn set_provisional_field(&mut self, field: FieldGenerator, raster: RasterPosition) {
        self.field = Some(field);
        self.update_score_and_field(raster);
    }

    pub(crate) fn set_provisional_score(&mut self, score: ScoreGenerator, raster: RasterPosition) {
        self.score = Some(score);
        self.update_score_and_field(raster);
    }

    pub(crate) fn set_score(
        &mut self,
        side: PlayerSide,
        value: ScoreValue,
        raster: RasterPosition,
    ) -> Result<(), ScoreNotConfigured> {
        self.score
            .as_mut()
            .ok_or(ScoreNotConfigured)?
            .set_score(side, value);
        self.update_score_and_field(raster);
        Ok(())
    }

    pub(crate) fn set_game_scores(
        &mut self,
        left: ScoreValue,
        right: ScoreValue,
        raster: RasterPosition,
    ) -> bool {
        if let Some(score) = &mut self.score {
            score.set_score(PlayerSide::Left, left);
            score.set_score(PlayerSide::Right, right);
            self.update_score_and_field(raster)
        } else {
            false
        }
    }

    fn update_score_and_field(&mut self, raster: RasterPosition) -> bool {
        let field = self.field.as_ref().map(|field| field.output(raster));
        let score = self.score.as_ref().map(|score| score.output(raster));
        let combined = match (field, score) {
            (Some(field), Some(score)) => combine_known_signals(Some(field), score),
            (Some(field), None) => Some(field),
            (None, Some(score)) => score,
            (None, None) => None,
        };
        self.score_and_field.set_optional_active(combined)
    }

    pub(crate) fn set_provisional_player(
        &mut self,
        side: PlayerSide,
        player: PlayerGenerator,
        raster: RasterPosition,
    ) {
        let active = player.output(raster);
        match side {
            PlayerSide::Left => {
                self.left_bat = Some(player);
                self.left_forward = None;
                self.left_player.set_active(active);
            }
            PlayerSide::Right => {
                self.right_bat = Some(player);
                self.right_forward = None;
                self.right_player.set_active(active);
            }
        }
    }

    pub(crate) fn set_soccer_players(
        &mut self,
        side: PlayerSide,
        goalkeeper: PlayerGenerator,
        forward: PlayerGenerator,
        raster: RasterPosition,
    ) {
        // TODO(HARDWARE-VERIFY): Both objects provisionally share their
        // participant's player-video output.
        let active = goalkeeper.output(raster) || forward.output(raster);
        match side {
            PlayerSide::Left => {
                self.left_bat = Some(goalkeeper);
                self.left_forward = Some(forward);
                self.left_player.set_active(active);
            }
            PlayerSide::Right => {
                self.right_bat = Some(goalkeeper);
                self.right_forward = Some(forward);
                self.right_player.set_active(active);
            }
        }
    }

    pub(crate) fn clear_game_player(&mut self, side: PlayerSide) {
        match side {
            PlayerSide::Left => {
                self.left_bat = None;
                self.left_forward = None;
                self.left_player.set_active(false);
            }
            PlayerSide::Right => {
                self.right_bat = None;
                self.right_forward = None;
                self.right_player.set_active(false);
            }
        }
    }

    pub(crate) fn set_provisional_ball(&mut self, ball: BallGenerator, raster: RasterPosition) {
        let active = ball.output(raster);
        self.ball_geometry = Some(ball);
        self.ball.set_active(active);
    }

    pub(crate) fn update_ball(&mut self, ball: BallGenerator) {
        self.ball_geometry = Some(ball);
    }

    pub(crate) fn clear_game_ball(&mut self) {
        self.ball_geometry = None;
        self.ball.set_active(false);
    }

    pub(crate) fn clock(&mut self, raster: RasterPosition) -> bool {
        let mut changed = false;
        if self.field.is_some() || self.score.is_some() {
            changed |= self.update_score_and_field(raster);
        }
        if let Some(player) = &self.left_bat {
            changed |= self.left_player.set_active(
                player.output(raster)
                    || self
                        .left_forward
                        .is_some_and(|forward| forward.output(raster)),
            );
        }
        if let Some(player) = &self.right_bat {
            changed |= self.right_player.set_active(
                player.output(raster)
                    || self
                        .right_forward
                        .is_some_and(|forward| forward.output(raster)),
            );
        }
        if let Some(ball) = &self.ball_geometry {
            changed |= self.ball.set_active(ball.output(raster));
        }
        changed
    }

    pub(crate) fn output(&self, pin: VideoPin) -> Option<PinDrive> {
        match pin {
            VideoPin::Ball => self.ball.output,
            VideoPin::RightPlayer => self.right_player.output,
            VideoPin::LeftPlayer => self.left_player.output,
            VideoPin::ScoreAndField => self.score_and_field.output,
        }
        .and_then(|output| output.drive)
    }

    pub(crate) fn sample(&self) -> VideoSample {
        VideoSample {
            ball: self.ball.output.map(|output| output.active),
            left_player: self.left_player.output.map(|output| output.active),
            right_player: self.right_player.output.map(|output| output.active),
            score_field: self.score_and_field.output.map(|output| output.active),
            sync: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{VideoGenerators, VideoOutput, VideoPin, VideoSample};
    use crate::pins::PinDrive;

    #[test]
    fn generator_outputs_are_independent() {
        let mut video = VideoGenerators::new();
        video.ball.output = Some(VideoOutput {
            drive: Some(PinDrive::Low),
            active: true,
        });
        video.right_player.output = Some(VideoOutput {
            drive: Some(PinDrive::High),
            active: false,
        });
        video.left_player.output = Some(VideoOutput {
            drive: Some(PinDrive::Open),
            active: false,
        });

        assert_eq!(video.output(VideoPin::Ball), Some(PinDrive::Low));
        assert_eq!(video.output(VideoPin::RightPlayer), Some(PinDrive::High));
        assert_eq!(video.output(VideoPin::LeftPlayer), Some(PinDrive::Open));
        assert_eq!(video.output(VideoPin::ScoreAndField), None);

        video.score_and_field.output = Some(VideoOutput {
            drive: Some(PinDrive::Low),
            active: true,
        });
        assert_eq!(video.output(VideoPin::Ball), Some(PinDrive::Low));
        assert_eq!(video.output(VideoPin::RightPlayer), Some(PinDrive::High));
        assert_eq!(video.output(VideoPin::LeftPlayer), Some(PinDrive::Open));
        assert_eq!(video.output(VideoPin::ScoreAndField), Some(PinDrive::Low));
        assert_eq!(
            video.sample(),
            VideoSample {
                ball: Some(true),
                left_player: Some(false),
                right_player: Some(false),
                score_field: Some(true),
                sync: None,
            }
        );
    }
}
