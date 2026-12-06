//! Provisional game geometry shared with field and player generators.
//!
//! TODO(GEOMETRY-VERIFY): Boundary, bat, scoring-plane and playable-area
//! positions and their relationships have not been verified against hardware.

use crate::config::ChipVariant;
use crate::game::soccer::{
    InvalidSoccerSideGeometry, SoccerObjects, SoccerSide, SoccerSideGeometry,
};
use crate::paddle::{NormalisedPaddle, PaddlePositionError};
use crate::video::field::FieldGenerator;
use crate::video::geometry::{RasterRect, BALL_SIZE, LARGE_BAT_SIZE};
use crate::video::player::{BatSize, PlayerGenerator, PlayerSide};
use core::fmt;

/// A half-open vertical interval in internal raster lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VerticalSpan {
    pub top: u16,
    pub bottom: u16,
}

/// Provisional goal posts and the opening between their inner edges.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GoalGeometry {
    pub upper_post: RasterRect,
    pub lower_post: RasterRect,
    pub opening: VerticalSpan,
}

/// Visible end-region overlaps; these do not indicate whether a goal was scored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GoalEndRegions {
    pub upper_post: bool,
    pub opening: bool,
    pub lower_post: bool,
}

impl GoalGeometry {
    /// Tests a rectangle against the visible posts and opening at this end.
    pub fn detect_end_regions(self, ball: RasterRect) -> GoalEndRegions {
        let overlaps = |region: RasterRect| {
            u32::from(ball.left) < u32::from(region.left) + u32::from(region.width_clocks)
                && u32::from(ball.left) + u32::from(ball.width_clocks) > u32::from(region.left)
                && u32::from(ball.top) < u32::from(region.top) + u32::from(region.height_lines)
                && u32::from(ball.top) + u32::from(ball.height_lines) > u32::from(region.top)
                && ball.width_clocks > 0
                && ball.height_lines > 0
                && region.width_clocks > 0
                && region.height_lines > 0
        };
        GoalEndRegions {
            upper_post: overlaps(self.upper_post),
            opening: overlaps(RasterRect {
                left: self.upper_post.left,
                top: self.opening.top,
                width_clocks: self.upper_post.width_clocks,
                height_lines: self.opening.bottom.saturating_sub(self.opening.top),
            }),
            lower_post: overlaps(self.lower_post),
        }
    }
}

/// Caller-supplied Soccer field, goals and per-participant object paths.
///
/// TODO(GEOMETRY-VERIFY): All coordinates and object movement relationships
/// are provisional; no hardware positions or defaults have been established.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProvisionalSoccerGeometry {
    pub top_boundary: RasterRect,
    pub bottom_boundary: RasterRect,
    pub centre_line: RasterRect,
    pub left_goal: GoalGeometry,
    pub right_goal: GoalGeometry,
    pub left_side: SoccerSideGeometry,
    pub right_side: SoccerSideGeometry,
}

/// Semantic Soccer geometry with field video built from the same rectangles.
///
/// Each side's goalkeeper and forward are derived from that side's paddle;
/// object Y positions are not independent inputs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoccerGeometry {
    variant: ChipVariant,
    field: FieldGenerator,
    left_goal: GoalGeometry,
    right_goal: GoalGeometry,
    left_side: SoccerSideGeometry,
    right_side: SoccerSideGeometry,
}

/// Invalid provisional Soccer geometry or a chip variant mismatch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InvalidSoccerGeometry {
    OutOfRaster,
    Boundaries,
    Goals,
    ObjectSides,
    VariantMismatch,
}

impl fmt::Display for InvalidSoccerGeometry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let reason = match self {
            Self::OutOfRaster => "field rectangles must be nonempty and within the raster",
            Self::Boundaries => "top and bottom boundaries must be vertically ordered",
            Self::Goals => "goal posts and openings must be aligned and ordered",
            Self::ObjectSides => "goalkeepers and forwards must occupy their specified halves",
            Self::VariantMismatch => "geometry variant does not match the chip",
        };
        write!(f, "invalid Soccer geometry: {reason}")
    }
}

impl std::error::Error for InvalidSoccerGeometry {}

impl SoccerGeometry {
    /// Validates explicit fixtures without asserting their positions match hardware.
    pub fn new_provisional(
        variant: ChipVariant,
        fixture: ProvisionalSoccerGeometry,
    ) -> Result<Self, InvalidSoccerGeometry> {
        if fixture.left_side.variant() != variant || fixture.right_side.variant() != variant {
            return Err(InvalidSoccerGeometry::VariantMismatch);
        }
        let top = fixture.top_boundary;
        let bottom = fixture.bottom_boundary;
        let centre = fixture.centre_line;
        let goals = [fixture.left_goal, fixture.right_goal];
        let in_raster = |rect: RasterRect| {
            rect.width_clocks > 0
                && rect.height_lines > 0
                && u32::from(rect.left) + u32::from(rect.width_clocks) <= variant.clocks_per_line()
                && u32::from(rect.top) + u32::from(rect.height_lines) <= variant.lines_per_frame()
        };
        if ![
            top,
            bottom,
            centre,
            goals[0].upper_post,
            goals[0].lower_post,
            goals[1].upper_post,
            goals[1].lower_post,
        ]
        .into_iter()
        .all(in_raster)
        {
            return Err(InvalidSoccerGeometry::OutOfRaster);
        }
        let top_end = u32::from(top.top) + u32::from(top.height_lines);
        if top_end + u32::from(BALL_SIZE.height_lines) > u32::from(bottom.top) {
            return Err(InvalidSoccerGeometry::Boundaries);
        }
        for goal in goals {
            let upper = goal.upper_post;
            let lower = goal.lower_post;
            let opening = goal.opening;
            if upper.left != lower.left
                || upper.width_clocks != lower.width_clocks
                || u32::from(upper.top) + u32::from(upper.height_lines) != u32::from(opening.top)
                || opening.bottom != lower.top
                || opening.top >= opening.bottom
                || u32::from(opening.top) < top_end
                || opening.bottom > bottom.top
            {
                return Err(InvalidSoccerGeometry::Goals);
            }
        }
        let centre_left = u32::from(centre.left);
        let centre_right = centre_left + u32::from(centre.width_clocks);
        if u32::from(goals[0].upper_post.left) >= centre_left
            || u32::from(goals[1].upper_post.left) < centre_right
        {
            return Err(InvalidSoccerGeometry::Goals);
        }
        let left_edge = u32::from(goals[0].upper_post.left);
        let right_edge =
            u32::from(goals[1].upper_post.left) + u32::from(goals[1].upper_post.width_clocks);
        let left_inner = left_edge + u32::from(goals[0].upper_post.width_clocks);
        let right_inner = u32::from(goals[1].upper_post.left);
        if left_inner + u32::from(BALL_SIZE.width_clocks) > right_inner {
            return Err(InvalidSoccerGeometry::Goals);
        }
        if [top, bottom].into_iter().any(|boundary| {
            u32::from(boundary.left) > left_edge
                || u32::from(boundary.left) + u32::from(boundary.width_clocks) < right_edge
        }) || u32::from(centre.top) >= u32::from(bottom.top)
            || u32::from(centre.top) + u32::from(centre.height_lines) <= top_end
        {
            return Err(InvalidSoccerGeometry::Boundaries);
        }
        if u32::from(fixture.left_side.goalkeeper().h_clock) >= centre_left
            || u32::from(fixture.right_side.forward().h_clock) >= centre_left
            || u32::from(fixture.right_side.goalkeeper().h_clock) < centre_right
            || u32::from(fixture.left_side.forward().h_clock) < centre_right
        {
            return Err(InvalidSoccerGeometry::ObjectSides);
        }
        Ok(Self {
            variant,
            field: FieldGenerator::new_provisional(vec![
                top,
                bottom,
                centre,
                goals[0].upper_post,
                goals[0].lower_post,
                goals[1].upper_post,
                goals[1].lower_post,
            ]),
            left_goal: goals[0],
            right_goal: goals[1],
            left_side: fixture.left_side,
            right_side: fixture.right_side,
        })
    }

    /// Returns the raster variant used to validate the fixtures.
    pub const fn variant(&self) -> ChipVariant {
        self.variant
    }

    /// Returns the field generator containing both goals' visible posts.
    pub const fn field(&self) -> &FieldGenerator {
        &self.field
    }

    /// Returns the provisional top boundary.
    pub fn top_boundary(&self) -> RasterRect {
        self.field.elements()[0]
    }

    /// Returns the provisional bottom boundary.
    pub fn bottom_boundary(&self) -> RasterRect {
        self.field.elements()[1]
    }

    /// Returns the provisional centre line.
    pub fn centre_line(&self) -> RasterRect {
        self.field.elements()[2]
    }

    /// Returns the goal at the selected end of the field.
    pub const fn goal(&self, side: PlayerSide) -> GoalGeometry {
        match side {
            PlayerSide::Left => self.left_goal,
            PlayerSide::Right => self.right_goal,
        }
    }

    /// Derives the participant's goalkeeper and opposing-half forward.
    pub fn side_objects(
        &self,
        side: SoccerSide<'_>,
    ) -> Result<Option<SoccerObjects>, InvalidSoccerSideGeometry> {
        side.objects(match side.side() {
            PlayerSide::Left => &self.left_side,
            PlayerSide::Right => &self.right_side,
        })
    }
}

/// Caller-supplied three-sided court for Practice and Squash.
///
/// TODO(GEOMETRY-VERIFY): Wall and boundary positions and dimensions are
/// fixtures, not confirmed hardware geometry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProvisionalSquashCourtGeometry {
    pub left_wall: RasterRect,
    pub top_boundary: RasterRect,
    pub bottom_boundary: RasterRect,
}

/// A provisional court and the field generator using the same rectangles.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SquashCourtGeometry {
    variant: ChipVariant,
    field: FieldGenerator,
}

/// Invalid provisional court geometry or a chip variant mismatch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InvalidSquashCourtGeometry {
    OutOfRaster,
    Boundaries,
    LeftWall,
    VariantMismatch,
}

impl fmt::Display for InvalidSquashCourtGeometry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let reason = match self {
            Self::OutOfRaster => "court rectangles must be nonempty and within the raster",
            Self::Boundaries => "top and bottom boundaries must be vertically ordered",
            Self::LeftWall => "left wall must connect the left ends of both boundaries",
            Self::VariantMismatch => "geometry variant does not match the chip",
        };
        write!(f, "invalid Squash court geometry: {reason}")
    }
}

impl std::error::Error for InvalidSquashCourtGeometry {}

impl SquashCourtGeometry {
    /// Validates a connected fixture without asserting its positions match hardware.
    pub fn new_provisional(
        variant: ChipVariant,
        fixture: ProvisionalSquashCourtGeometry,
    ) -> Result<Self, InvalidSquashCourtGeometry> {
        let wall = fixture.left_wall;
        let top = fixture.top_boundary;
        let bottom = fixture.bottom_boundary;
        let in_raster = |rect: RasterRect| {
            rect.width_clocks > 0
                && rect.height_lines > 0
                && u32::from(rect.left) + u32::from(rect.width_clocks) <= variant.clocks_per_line()
                && u32::from(rect.top) + u32::from(rect.height_lines) <= variant.lines_per_frame()
        };
        if ![wall, top, bottom].into_iter().all(in_raster) {
            return Err(InvalidSquashCourtGeometry::OutOfRaster);
        }
        let top_end = u32::from(top.top) + u32::from(top.height_lines);
        if top_end >= u32::from(bottom.top) {
            return Err(InvalidSquashCourtGeometry::Boundaries);
        }
        let wall_right = u32::from(wall.left) + u32::from(wall.width_clocks);
        let wall_bottom = u32::from(wall.top) + u32::from(wall.height_lines);
        if u32::from(wall.top) > top_end
            || wall_bottom < u32::from(bottom.top)
            || [top, bottom]
                .iter()
                .any(|boundary| wall.left > boundary.left || wall_right < u32::from(boundary.left))
            || (u32::from(wall.top) == top_end && wall_right == u32::from(top.left))
            || (wall_bottom == u32::from(bottom.top) && wall_right == u32::from(bottom.left))
        {
            return Err(InvalidSquashCourtGeometry::LeftWall);
        }
        Ok(Self {
            variant,
            field: FieldGenerator::new_provisional(vec![wall, top, bottom]),
        })
    }

    /// Returns the raster variant used to validate the fixture.
    pub const fn variant(&self) -> ChipVariant {
        self.variant
    }

    /// Returns the field generator built from the court's three rectangles.
    pub const fn field(&self) -> &FieldGenerator {
        &self.field
    }

    /// Returns the provisional left wall.
    pub fn left_wall(&self) -> RasterRect {
        self.field.elements()[0]
    }

    /// Returns the provisional top boundary.
    pub fn top_boundary(&self) -> RasterRect {
        self.field.elements()[1]
    }

    /// Returns the provisional bottom boundary.
    pub fn bottom_boundary(&self) -> RasterRect {
        self.field.elements()[2]
    }

    pub(crate) fn validate_bat(&self, bat: PlayerGenerator) -> Result<(), CourtBatError> {
        let top = self.top_boundary();
        let bottom = self.bottom_boundary();
        let inner_top = top.top + top.height_lines;
        let wall = self.left_wall();
        let wall_right = u32::from(wall.left) + u32::from(wall.width_clocks);
        let bat_x = u32::from(bat.bounds().left);
        let boundary_right = [top, bottom]
            .into_iter()
            .map(|line| u32::from(line.left) + u32::from(line.width_clocks))
            .min()
            .expect("two boundaries");
        if bottom.top - inner_top < LARGE_BAT_SIZE.height_lines
            || bat_x < wall_right + u32::from(BALL_SIZE.width_clocks)
        {
            return Err(CourtBatError::Travel);
        }
        if bat_x + u32::from(LARGE_BAT_SIZE.width_clocks) > boundary_right {
            return Err(CourtBatError::Outside);
        }
        Ok(())
    }

    pub(crate) fn position_bat(
        &self,
        bat: PlayerGenerator,
        paddle: Option<NormalisedPaddle>,
    ) -> PlayerGenerator {
        let top = self.top_boundary();
        let inner_top = top.top + top.height_lines;
        let travel = self.bottom_boundary().top - inner_top - bat.bounds().height_lines;
        let top = match paddle {
            Some(position) => inner_top + position.raster_offset(travel),
            None => bat.bounds().top.clamp(inner_top, inner_top + travel),
        };
        bat.with_vertical_position(top)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CourtBatError {
    Outside,
    Travel,
}

/// Caller-supplied fixture geometry; none of these positions is hardware-verified.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProvisionalTennisGeometry {
    pub top_boundary: RasterRect,
    pub bottom_boundary: RasterRect,
    /// Other visible field elements, such as a centre line.
    pub other_field_elements: Vec<RasterRect>,
    pub left_bat: PlayerGenerator,
    pub right_bat: PlayerGenerator,
    pub left_scoring_plane: u8,
    pub right_scoring_plane: u8,
}

/// Validated provisional geometry for one raster variant.
///
/// The playable area is the half-open rectangle between the scoring planes
/// and the inner edges of the two boundary rectangles. This is a fixture
/// convention, not a verified collision or scoring rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TennisGeometry {
    variant: ChipVariant,
    field: FieldGenerator,
    left_bat: PlayerGenerator,
    right_bat: PlayerGenerator,
    left_scoring_plane: u8,
    right_scoring_plane: u8,
}

/// Invalid provisional geometry or a mismatch with the chip variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InvalidTennisGeometry {
    Boundaries,
    ScoringPlanes,
    Bats,
    PlayableArea,
    BatTravel,
    VariantMismatch,
}

impl fmt::Display for InvalidTennisGeometry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let reason = match self {
            Self::Boundaries => "boundaries must be nonempty, ordered, and within the raster",
            Self::ScoringPlanes => {
                "scoring planes must be ordered within the raster and boundaries"
            }
            Self::Bats => "bats must be within the raster and between the scoring planes",
            Self::PlayableArea => "playable area must fit the nominal ball",
            Self::BatTravel => "playable area must fit a large bat",
            Self::VariantMismatch => "geometry variant does not match the chip",
        };
        write!(f, "invalid Tennis geometry: {reason}")
    }
}

impl std::error::Error for InvalidTennisGeometry {}

impl TennisGeometry {
    /// Validates a fixture without asserting its positions match hardware.
    ///
    /// The playable height must accommodate the large bat, so either pin 13
    /// setting can be applied without producing an illegal paddle range.
    pub fn new_provisional(
        variant: ChipVariant,
        fixture: ProvisionalTennisGeometry,
    ) -> Result<Self, InvalidTennisGeometry> {
        let top = fixture.top_boundary;
        let bottom = fixture.bottom_boundary;
        let rect_in_raster = |rect: RasterRect| {
            rect.width_clocks > 0
                && rect.height_lines > 0
                && u32::from(rect.left) + u32::from(rect.width_clocks) <= variant.clocks_per_line()
                && u32::from(rect.top) + u32::from(rect.height_lines) <= variant.lines_per_frame()
        };
        let top_end = u32::from(top.top) + u32::from(top.height_lines);
        if !rect_in_raster(top) || !rect_in_raster(bottom) || top_end >= u32::from(bottom.top) {
            return Err(InvalidTennisGeometry::Boundaries);
        }

        let left = u32::from(fixture.left_scoring_plane);
        let right = u32::from(fixture.right_scoring_plane);
        if left >= right
            || right >= variant.clocks_per_line()
            || [top, bottom].iter().any(|line| {
                u32::from(line.left) > left
                    || u32::from(line.left) + u32::from(line.width_clocks) < right
            })
        {
            return Err(InvalidTennisGeometry::ScoringPlanes);
        }
        let left_bat = fixture.left_bat.bounds();
        let right_bat = fixture.right_bat.bounds();
        if !rect_in_raster(left_bat)
            || !rect_in_raster(right_bat)
            || u32::from(left_bat.left) < left
            || u32::from(right_bat.left) + u32::from(right_bat.width_clocks) > right
            || left_bat.left >= right_bat.left
        {
            return Err(InvalidTennisGeometry::Bats);
        }
        if right - left < u32::from(BALL_SIZE.width_clocks)
            || u32::from(bottom.top) - top_end < u32::from(BALL_SIZE.height_lines)
        {
            return Err(InvalidTennisGeometry::PlayableArea);
        }
        if u32::from(bottom.top) - top_end < u32::from(LARGE_BAT_SIZE.height_lines) {
            return Err(InvalidTennisGeometry::BatTravel);
        }

        let mut elements = vec![top, bottom];
        elements.extend(fixture.other_field_elements);
        Ok(Self {
            variant,
            field: FieldGenerator::new_provisional(elements),
            left_bat: fixture.left_bat,
            right_bat: fixture.right_bat,
            left_scoring_plane: fixture.left_scoring_plane,
            right_scoring_plane: fixture.right_scoring_plane,
        })
    }

    /// Returns the raster variant used to validate the fixture.
    pub const fn variant(&self) -> ChipVariant {
        self.variant
    }

    /// Returns the field generator containing both boundary rectangles.
    pub const fn field(&self) -> &FieldGenerator {
        &self.field
    }

    /// Returns the top boundary used by the field generator.
    pub fn top_boundary(&self) -> RasterRect {
        self.field.elements()[0]
    }

    /// Returns the bottom boundary used by the field generator.
    pub fn bottom_boundary(&self) -> RasterRect {
        self.field.elements()[1]
    }

    /// Returns the player generator used for the selected bat.
    pub const fn bat(&self, side: PlayerSide) -> PlayerGenerator {
        match side {
            PlayerSide::Left => self.left_bat,
            PlayerSide::Right => self.right_bat,
        }
    }

    /// Returns the selected bat's horizontal raster clock.
    pub const fn bat_x(&self, side: PlayerSide) -> u8 {
        self.bat(side).bounds().left
    }

    /// Returns the selected side's provisional scoring plane.
    pub const fn scoring_plane(&self, side: PlayerSide) -> u8 {
        match side {
            PlayerSide::Left => self.left_scoring_plane,
            PlayerSide::Right => self.right_scoring_plane,
        }
    }

    /// Returns the fixture's half-open ball playable area.
    pub fn playable_area(&self) -> RasterRect {
        let top = self.top_boundary();
        RasterRect {
            left: self.left_scoring_plane,
            top: top.top + top.height_lines,
            width_clocks: u16::from(self.right_scoring_plane - self.left_scoring_plane),
            height_lines: self.bottom_boundary().top - (top.top + top.height_lines),
        }
    }

    pub(crate) fn position_bat(
        &mut self,
        side: PlayerSide,
        position: NormalisedPaddle,
    ) -> Result<PlayerGenerator, PaddlePositionError> {
        let area = self.playable_area();
        let player = self.bat(side);
        let travel = area
            .height_lines
            .checked_sub(player.bounds().height_lines)
            .ok_or(PaddlePositionError::BatTooTall)?;
        let player = player.with_vertical_position(area.top + position.raster_offset(travel));
        match side {
            PlayerSide::Left => self.left_bat = player,
            PlayerSide::Right => self.right_bat = player,
        }
        Ok(player)
    }

    pub(crate) fn set_bat_size(
        &mut self,
        size: BatSize,
        left_position: Option<NormalisedPaddle>,
        right_position: Option<NormalisedPaddle>,
    ) {
        let area = self.playable_area();
        let travel = area.height_lines - size.dimensions().height_lines;
        for (side, position) in [
            (PlayerSide::Left, left_position),
            (PlayerSide::Right, right_position),
        ] {
            let player = self.bat(side).with_size(size);
            let top = match position {
                Some(position) => area.top + position.raster_offset(travel),
                None => player.bounds().top.clamp(area.top, area.top + travel),
            };
            let player = player.with_vertical_position(top);
            match side {
                PlayerSide::Left => self.left_bat = player,
                PlayerSide::Right => self.right_bat = player,
            }
        }
    }
}
