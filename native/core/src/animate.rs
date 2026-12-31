//! Animation presets and keyframe chains, evaluated at a node-local frame.

use std::f64::consts::PI;

use crate::{
    easing::{Spring, progress},
    spec::{Animation, Direction, Keyframe},
};

const PRESET_SPRING: Spring = Spring { damping: 10.5, stiffness: 160.0, mass: 0.6 };
const CAPTION_SPRING: Spring = Spring { damping: 200.0, stiffness: 100.0, mass: 1.0 };
const KEYFRAME_SPRING: Spring = Spring { damping: 12.0, stiffness: 140.0, mass: 0.7 };

/// The combined effect of all animations of a node.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pose {
    pub opacity: f64,
    pub scale: f64,
    pub x: f64,
    pub y: f64,
    /// Degrees.
    pub rotate: f64,
    /// How much of a stroke is drawn, 0 – 1.
    pub draw: f64,
}

impl Default for Pose {
    fn default() -> Self {
        Self { opacity: 1.0, scale: 1.0, x: 0.0, y: 0.0, rotate: 0.0, draw: 1.0 }
    }
}

/// What the presets need to know about the video.
#[derive(Debug, Clone, Copy)]
pub struct Stage {
    pub fps: f64,
    /// Default travel of the slide presets, px.
    pub distance: f64,
}

pub fn pose(animations: &[Animation], frame: f64, stage: Stage) -> Pose {
    animations.iter().fold(Pose::default(), |pose, animation| {
        let t = progress(
            animation.easing,
            &PRESET_SPRING,
            frame,
            animation.start_frame as f64,
            animation.duration_in_frames as f64,
            stage.fps,
        );
        let effect = if animation.preset == "captionPop" {
            let length = animation.duration_in_frames as f64;
            caption_pop(CAPTION_SPRING.stretched(frame, length, stage.fps))
        } else {
            apply(animation, t, stage.distance)
        };
        Pose {
            opacity: pose.opacity * effect.opacity,
            scale: pose.scale * effect.scale,
            x: pose.x + effect.x,
            y: pose.y + effect.y,
            rotate: pose.rotate + effect.rotate,
            draw: pose.draw * effect.draw,
        }
    })
}

/// The entrance of a caption page: 80% → 100% while rising 50 px.
fn caption_pop(t: f64) -> Pose {
    let scale = 0.8 + 0.2 * t;
    Pose { scale, y: scale * 50.0 * (1.0 - t), ..Pose::default() }
}

fn apply(animation: &Animation, t: f64, distance: f64) -> Pose {
    let still = Pose::default();
    let option = |name: &str, default: f64| animation.options.get(name).copied().unwrap_or(default);
    let away = |default| match animation.direction.unwrap_or(default) {
        Direction::Left => (-1.0, 0.0),
        Direction::Right => (1.0, 0.0),
        Direction::Up => (0.0, -1.0),
        Direction::Down => (0.0, 1.0),
    };
    let clamped = t.clamp(0.0, 1.0);
    match animation.preset.as_str() {
        "fadeIn" => Pose { opacity: clamped, ..still },
        "fadeOut" => Pose { opacity: 1.0 - clamped, ..still },
        "popIn" => Pose { scale: t.max(0.0), opacity: (t / 0.3).clamp(0.0, 1.0), ..still },
        "slideIn" => {
            let (x, y) = away(Direction::Right);
            let remaining = (1.0 - t) * option("distance", distance);
            Pose { x: x * remaining, y: y * remaining, opacity: (t / 0.5).clamp(0.0, 1.0), ..still }
        }
        "slideOut" => {
            let (x, y) = away(Direction::Left);
            let travelled = t * option("distance", distance);
            Pose {
                x: x * travelled,
                y: y * travelled,
                opacity: 1.0 - ((t - 0.4) / 0.6).clamp(0.0, 1.0),
                ..still
            }
        }
        "pulse" => Pose { scale: 1.0 + option("amount", 0.12) * (PI * clamped).sin(), ..still },
        "wiggle" => {
            Pose { rotate: (clamped * PI * 4.0).sin() * option("amount", 6.0) * (1.0 - clamped), ..still }
        }
        "move" => Pose {
            x: option("x", 0.0) * t,
            y: option("y", 0.0) * t,
            rotate: option("rotate", 0.0) * t,
            scale: 1.0 + (option("scale", 1.0) - 1.0) * t,
            ..still
        },
        "shake" => {
            let envelope = (PI * clamped).sin();
            let jitter = |seed: f64| (noise(clamped * option("freq", 91.0) + seed) * 2.0 - 1.0) * envelope;
            let amplitude = distance * 0.045;
            Pose {
                x: jitter(0.13) * option("x", amplitude),
                y: jitter(19.7) * option("y", amplitude),
                rotate: jitter(47.3) * option("rotate", 1.4),
                scale: 1.0 + option("scale", 0.03) * envelope,
                ..still
            }
        }
        "drawOn" => Pose { draw: clamped, ..still },
        "drawOff" => Pose { draw: 1.0 - clamped, ..still },
        // `morph` and `crop` arrive as keyframes in the node's props.
        _ => still,
    }
}

/// Deterministic pseudo-random value in [0, 1).
fn noise(x: f64) -> f64 {
    let s = (x * 127.1).sin() * 43758.5453;
    s - s.floor()
}

/// Current value of a keyframe chain. Only the last started segment matters:
/// its `from` equals the settled value of every earlier one.
pub fn keyframe_value(keyframes: &[Keyframe], frame: f64, fps: f64) -> Vec<f64> {
    let active = keyframes.iter().rfind(|k| frame >= k.start_frame as f64).unwrap_or(&keyframes[0]);
    let t = progress(
        active.easing,
        &KEYFRAME_SPRING,
        frame,
        active.start_frame as f64,
        active.duration_in_frames as f64,
        fps,
    );
    active.from.iter().zip(&active.to).map(|(a, b)| a + (b - a) * t).collect()
}

#[cfg(test)]
mod tests {
    use serde::Deserialize;

    use super::*;

    /// Values that published videos were made with.
    #[derive(Deserialize)]
    struct Expected {
        frames: Vec<f64>,
        poses: Vec<ExpectedPose>,
        keyframes: Vec<ExpectedChain>,
    }

    #[derive(Deserialize)]
    struct ExpectedPose {
        animation: Animation,
        fps: f64,
        /// Opacity, scale, x, y, rotation and drawn part, for every frame.
        values: Vec<[f64; 6]>,
    }

    #[derive(Deserialize)]
    struct ExpectedChain {
        chain: Vec<Keyframe>,
        values: Vec<Vec<f64>>,
    }

    fn expected() -> Expected {
        serde_json::from_str(include_str!("../tests/animations.json")).unwrap()
    }

    fn assert_close(actual: &[f64], expected: &[f64], what: &str) {
        for (a, b) in actual.iter().zip(expected) {
            assert!((a - b).abs() < 1e-3 * b.abs().max(1.0), "{what}: {actual:?} instead of {expected:?}");
        }
    }

    #[test]
    fn presets_move_as_they_always_did() {
        let Expected { frames, poses, .. } = expected();
        for ExpectedPose { animation, fps, values } in poses {
            let what = format!("{} {:?}", animation.preset, animation.easing);
            let animations = [animation];
            for (frame, value) in frames.iter().zip(&values) {
                let p = pose(&animations, *frame, Stage { fps, distance: 324.0 });
                let actual = [p.opacity, p.scale, p.x, p.y, p.rotate, p.draw];
                assert_close(&actual, value, &format!("{what} at {frame}"));
            }
        }
    }

    #[test]
    fn keyframes_follow_each_other() {
        let Expected { frames, keyframes, .. } = expected();
        for ExpectedChain { chain, values } in keyframes {
            for (frame, value) in frames.iter().zip(&values) {
                let what = format!("{:?} at {frame}", chain[0].easing);
                assert_close(&keyframe_value(&chain, *frame, 30.0), value, &what);
            }
        }
    }
}
