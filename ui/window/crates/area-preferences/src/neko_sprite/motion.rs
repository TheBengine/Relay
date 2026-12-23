// SPDX-License-Identifier: AGPL-3.0-or-later AND MIT
// SPDX-FileCopyrightText: 2022 adryd
// From fluxer_app/src/features/accessibility/components/NekoSprite.tsx

//! What the cat does, apart from the page.

pub const NEKO_HALF: f64 = 16.0;
const FRICTION: f64 = 0.9;
const BOUNCE_FRICTION: f64 = 0.85;
const MAX_FLING_SPEED: f64 = 5.0;
const FLING_SAMPLE_WINDOW_MS: f64 = 100.0;
const FLING_STALE_MS: f64 = 80.0;
const WALL_SLOW_NEAR_MS: f64 = 90.0;
const WALL_SLOW_SCALE: f64 = 0.5;

/// Where in the picture each posture is, in cells.
pub fn sprites(name: &str) -> &'static [(i32, i32)] {
    match name {
        "alert" => &[(-7, -3)],
        "tired" => &[(-3, -2)],
        "sleeping" => &[(-2, 0), (-2, -1)],
        "scratchSelf" => &[(-5, 0), (-6, 0), (-7, 0)],
        "scratchWallN" => &[(0, 0), (0, -1)],
        "scratchWallS" => &[(-7, -1), (-6, -2)],
        "scratchWallE" => &[(-2, -2), (-2, -3)],
        "scratchWallW" => &[(-4, 0), (-4, -1)],
        "lookN" => &[(-8, -2)],
        "lookS" => &[(-8, -3)],
        "lookE" => &[(-8, -1)],
        "lookW" => &[(-8, 0)],
        "wallSquishSmall" => &[(-9, 0)],
        "wallSquishLarge" => &[(-9, -1)],
        "ceilingSquishSmall" => &[(-9, -2)],
        "ceilingSquishLarge" => &[(-9, -3)],
        "floorSquishSmall" => &[(-10, -1)],
        "floorSquishLarge" => &[(-10, -2)],
        "sulk" => &[(-10, -2), (-10, -3)],
        "N" => &[(-1, -2), (-1, -3)],
        "NE" => &[(0, -2), (0, -3)],
        "E" => &[(-3, 0), (-3, -1)],
        "SE" => &[(-5, -1), (-5, -2)],
        "S" => &[(-6, -3), (-7, -2)],
        "SW" => &[(-5, -3), (-6, -1)],
        "W" => &[(-4, -2), (-4, -3)],
        "NW" => &[(-1, 0), (-1, -1)],
        _ => &[(-3, -3)],
    }
}

/// `Math.min(Math.max(value, min), max)`, which does not mind `min > max`.
pub fn clamp(value: f64, min: f64, max: f64) -> f64 {
    value.max(min).min(max)
}

/// How much of the speed is left after so many milliseconds.
pub fn decay(milliseconds: f64) -> f64 {
    FRICTION.powf(milliseconds / 16.67)
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Velocity {
    pub x: f64,
    pub y: f64,
}
impl Velocity {
    pub fn speed(self) -> f64 {
        self.x.hypot(self.y)
    }
}

/// Where the middle of the cat may be.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub min_x: f64,
    pub max_x: f64,
    pub min_y: f64,
    pub max_y: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wall {
    Min,
    Max,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AxisStep {
    pub position: f64,
    pub velocity: f64,
    /// The one it bounced off.
    pub wall: Option<Wall>,
}

pub fn reflect_axis(position: f64, velocity: f64, delta: f64, min: f64, max: f64) -> AxisStep {
    let next = position + velocity * delta;
    let back = |position: f64, wall| AxisStep {
        position: clamp(position, min, max),
        velocity: -velocity * BOUNCE_FRICTION,
        wall: Some(wall),
    };
    if next < min {
        back(min + (min - next) * BOUNCE_FRICTION, Wall::Min)
    } else if next > max {
        back(max - (next - max) * BOUNCE_FRICTION, Wall::Max)
    } else {
        AxisStep { position: next, velocity, wall: None }
    }
}

fn time_to_bound_ms(position: f64, velocity: f64, min: f64, max: f64) -> f64 {
    if velocity == 0.0 {
        return f64::INFINITY;
    }
    let decay_per_ms = FRICTION.ln() / 16.67;
    let distance = if velocity > 0.0 { max - position } else { position - min };
    let reach = 1.0 + (distance * decay_per_ms) / velocity.abs();
    if reach <= 0.0 {
        return f64::INFINITY;
    }
    reach.ln() / decay_per_ms
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Surface {
    Wall,
    Ceiling,
    Floor,
}
impl Surface {
    pub fn squish(self, large: bool) -> &'static str {
        match (self, large) {
            (Surface::Wall, false) => "wallSquishSmall",
            (Surface::Wall, true) => "wallSquishLarge",
            (Surface::Ceiling, false) => "ceilingSquishSmall",
            (Surface::Ceiling, true) => "ceilingSquishLarge",
            (Surface::Floor, false) => "floorSquishSmall",
            (Surface::Floor, true) => "floorSquishLarge",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PredictedWallHit {
    pub time_to_impact_ms: f64,
    pub surface: Surface,
    pub mirror: bool,
}

pub fn predict_wall_hit((x, y): (f64, f64), velocity: Velocity, bounds: Bounds) -> Option<PredictedWallHit> {
    let time_x = time_to_bound_ms(x, velocity.x, bounds.min_x, bounds.max_x);
    let time_y = time_to_bound_ms(y, velocity.y, bounds.min_y, bounds.max_y);
    let time_to_impact_ms = time_x.min(time_y);
    if !time_to_impact_ms.is_finite() {
        return None;
    }
    let (surface, mirror) = if time_x <= time_y {
        (Surface::Wall, velocity.x < 0.0)
    } else {
        (if velocity.y < 0.0 { Surface::Ceiling } else { Surface::Floor }, false)
    };
    Some(PredictedWallHit { time_to_impact_ms, surface, mirror })
}

/// Time goes slower just before a wall.
pub fn approach_time_scale(remaining_ms: f64) -> f64 {
    if remaining_ms >= WALL_SLOW_NEAR_MS {
        return 1.0;
    }
    WALL_SLOW_SCALE + (1.0 - WALL_SLOW_SCALE) * remaining_ms.max(0.0) / WALL_SLOW_NEAR_MS
}

#[derive(Clone, Copy, Debug)]
pub struct DragSample {
    pub x: f64,
    pub y: f64,
    pub at: f64,
}

/// How fast the cat was being dragged when it was let go; nothing if it was held still.
pub fn fling_velocity(samples: &[DragSample], released_at: f64) -> Velocity {
    if samples.last().is_none_or(|newest| released_at - newest.at > FLING_STALE_MS) {
        return Velocity::default();
    }
    let Some(first) = samples.iter().find(|sample| released_at - sample.at <= FLING_SAMPLE_WINDOW_MS) else {
        return Velocity::default();
    };
    let last = samples[samples.len() - 1];
    let time = last.at - first.at;
    if time <= 0.0 {
        return Velocity::default();
    }
    let velocity = Velocity { x: (last.x - first.x) / time, y: (last.y - first.y) / time };
    let scale = (MAX_FLING_SPEED / velocity.speed()).min(1.0);
    Velocity { x: velocity.x * scale, y: velocity.y * scale }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_bounces_off_the_walls_with_less_speed() {
        assert_eq!(reflect_axis(50.0, 1.0, 10.0, 16.0, 100.0), AxisStep { position: 60.0, velocity: 1.0, wall: None });
        assert_eq!(reflect_axis(95.0, 1.0, 15.0, 16.0, 100.0), AxisStep { position: 91.5, velocity: -0.85, wall: Some(Wall::Max) });
        assert_eq!(reflect_axis(20.0, -1.0, 14.0, 16.0, 100.0), AxisStep { position: 24.5, velocity: 0.85, wall: Some(Wall::Min) });
    }

    #[test]
    fn a_wall_is_foreseen_only_if_it_gets_there() {
        let bounds = Bounds { min_x: 16.0, max_x: 1000.0, min_y: 16.0, max_y: 700.0 };
        assert_eq!(predict_wall_hit((500.0, 300.0), Velocity { x: 0.1, y: 0.0 }, bounds), None);
        let hit = predict_wall_hit((900.0, 300.0), Velocity { x: 4.0, y: 0.0 }, bounds).unwrap();
        assert_eq!((hit.surface, hit.mirror), (Surface::Wall, false));
        assert!((hit.time_to_impact_ms - 27.2).abs() < 0.5, "{hit:?}");
        let up = predict_wall_hit((500.0, 60.0), Velocity { x: 0.0, y: -3.0 }, bounds).unwrap();
        assert_eq!(up.surface, Surface::Ceiling);
    }

    #[test]
    fn a_throw_has_the_speed_of_the_last_moments() {
        let samples = [(0.0, 0.0), (10.0, 150.0), (60.0, 200.0)].map(|(x, at)| DragSample { x, y: 0.0, at });
        assert_eq!(fling_velocity(&samples, 210.0), Velocity { x: 1.0, y: 0.0 });
        assert_eq!(fling_velocity(&samples, 290.0), Velocity::default());
        let fast = [(0.0, 0.0), (600.0, 50.0)].map(|(x, at)| DragSample { x, y: 0.0, at });
        assert_eq!(fling_velocity(&fast, 60.0), Velocity { x: 5.0, y: 0.0 });
    }
}
