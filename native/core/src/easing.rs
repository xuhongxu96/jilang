//! Easing curves and the spring behind `bouncy`.

use crate::spec::Easing;

pub struct Spring {
    pub damping: f64,
    pub stiffness: f64,
    pub mass: f64,
}

/// Progress 0 → 1 of a segment that starts at `start` and lasts `duration`.
pub fn progress(easing: Easing, spring: &Spring, frame: f64, start: f64, duration: f64, fps: f64) -> f64 {
    if easing == Easing::Bouncy {
        return spring.stretched((frame - start).max(0.0), duration, fps);
    }
    let t = if duration <= 0.0 {
        if frame < start { 0.0 } else { 1.0 }
    } else {
        ((frame - start) / duration).clamp(0.0, 1.0)
    };
    curve(easing, t)
}

pub fn curve(easing: Easing, t: f64) -> f64 {
    match easing {
        Easing::Linear | Easing::Bouncy => t,
        Easing::In => t * t * t,
        Easing::Out => 1.0 - (1.0 - t).powi(3),
        Easing::InOut if t < 0.5 => (2.0 * t).powi(3) / 2.0,
        Easing::InOut => 1.0 - (2.0 * (1.0 - t)).powi(3) / 2.0,
        Easing::Smooth => cubic_bezier(0.16, 1.0, 0.3, 1.0, t),
    }
}

fn cubic_bezier(x1: f64, y1: f64, x2: f64, y2: f64, x: f64) -> f64 {
    if x <= 0.0 || x >= 1.0 {
        return x.clamp(0.0, 1.0);
    }
    let at = |a: f64, b: f64, u: f64| {
        let v = 1.0 - u;
        3.0 * v * v * u * a + 3.0 * v * u * u * b + u * u * u
    };
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..48 {
        let mid = (low + high) / 2.0;
        if at(x1, x2, mid) < x {
            low = mid;
        } else {
            high = mid;
        }
    }
    at(y1, y2, (low + high) / 2.0)
}

impl Spring {
    /// Position of a damped oscillator released from 0 towards 1.
    pub fn position(&self, seconds: f64) -> f64 {
        let omega = (self.stiffness / self.mass).sqrt();
        let zeta = self.damping / (2.0 * (self.stiffness * self.mass).sqrt());
        if zeta < 1.0 {
            let damped = omega * (1.0 - zeta * zeta).sqrt();
            let (sin, cos) = (damped * seconds).sin_cos();
            1.0 - (-zeta * omega * seconds).exp() * (zeta * omega / damped * sin + cos)
        } else {
            1.0 - (-omega * seconds).exp() * (1.0 + omega * seconds)
        }
    }

    /// Frames until the spring stays within 0.5% of its target.
    pub fn settle_frames(&self, fps: f64) -> f64 {
        const THRESHOLD: f64 = 0.005;
        let mut settled = 0;
        let mut frame = 0;
        while frame - settled < 20 {
            if (self.position(frame as f64 / fps) - 1.0).abs() >= THRESHOLD {
                settled = frame + 1;
            }
            frame += 1;
        }
        settled as f64
    }

    /// The spring with its natural length stretched to `duration` frames.
    pub fn stretched(&self, frame: f64, duration: f64, fps: f64) -> f64 {
        if frame > duration {
            return 1.0;
        }
        self.position(frame * self.settle_frames(fps) / duration / fps)
    }
}
