//! Time: every curve is one of the framework's easings, evaluated on the scene's own clock.

use fframes::animation::{AnimationRuntime, Easing};
use std::sync::LazyLock;

static IN: LazyLock<AnimationRuntime> = LazyLock::new(|| AnimationRuntime::new(1.0, &Easing::EaseIn));
static OUT: LazyLock<AnimationRuntime> = LazyLock::new(|| AnimationRuntime::new(1.0, &Easing::EaseOut));
static BOTH: LazyLock<AnimationRuntime> = LazyLock::new(|| AnimationRuntime::new(1.0, &Easing::EaseInOut));
static SPRING: LazyLock<AnimationRuntime> = LazyLock::new(|| {
    AnimationRuntime::new(3.0, &Easing::Spring { mass: 1.0, stiffness: 190.0, damping: 21.0 })
});

fn unit(t: f32, a: f32, b: f32) -> f32 {
    if b <= a { f32::from(t >= a) } else { ((t - a) / (b - a)).clamp(0.0, 1.0) }
}

/// 0 before `a`, 1 after `b`, at an even pace.
pub fn linear(t: f32, a: f32, b: f32) -> f32 {
    unit(t, a, b)
}

/// 0 before `a`, 1 after `b`: for things that move from one place to another.
pub fn ease(t: f32, a: f32, b: f32) -> f32 {
    BOTH.solve(&unit(t, a, b))
}

/// The same, quick to start: for things that arrive.
pub fn arrive(t: f32, a: f32, b: f32) -> f32 {
    OUT.solve(&unit(t, a, b))
}

/// The same, slow to start: for things that leave.
pub fn depart(t: f32, a: f32, b: f32) -> f32 {
    IN.solve(&unit(t, a, b))
}

/// From 0 to 1 at `a`, with a slight overshoot.
pub fn spring(t: f32, a: f32) -> f32 {
    if t <= a { 0.0 } else { SPRING.solve(&(t - a).min(3.0)) }
}

/// In over `fade` seconds at `a`, out over `fade` seconds ending at `b`.
pub fn window(t: f32, a: f32, b: f32, fade: f32) -> f32 {
    arrive(t, a, a + fade).min(1.0 - depart(t, b - fade, b))
}

pub fn lerp(a: f32, b: f32, p: f32) -> f32 {
    a + (b - a) * p
}

/// Consecutive beats of the given lengths. `at(k)` is where beat `k` starts.
#[derive(Debug, Clone)]
pub struct Beats(Vec<f32>);

impl Beats {
    pub fn new(lengths: &[f32]) -> Self {
        let mut at = 0.0;
        let mut starts = vec![0.0];
        starts.extend(lengths.iter().map(|d| {
            at += d;
            at
        }));
        Self(starts)
    }

    pub fn at(&self, k: usize) -> f32 {
        self.0[k]
    }

    pub fn end(&self) -> f32 {
        *self.0.last().expect("at least the start")
    }

    /// The beat that `t` falls in, and the seconds since it started.
    pub fn now(&self, t: f32) -> (usize, f32) {
        let k = self.0[1..self.0.len() - 1].iter().take_while(|&&s| t >= s).count();
        (k, t - self.0[k])
    }
}
