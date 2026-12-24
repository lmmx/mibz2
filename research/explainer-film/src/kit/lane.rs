//! Time, from left to right: solid where something works, hatched where it waits.
//!
//! Waiting is what the film is about, so it looks the same everywhere: one load behind another, a
//! worker without a block, a caller without bytes.

use super::look::{Anchor, CELL, HAIR, INK2, mono};
use fframes::Svgr;
use std::fmt::Write;

/// Something works from `x0` to `x1`. `label` is set in white, if it fits.
pub fn busy<'a>(x0: f32, x1: f32, y: f32, height: f32, fill: &'a str, label: &str) -> Svgr<'a> {
    let w = (x1 - x0 - 2.0).max(0.5);
    let size = (height * 0.62).min(30.0);
    let fits = label.len() as f32 * size * 0.6 + 8.0 <= w;
    let text = (fits && !label.is_empty())
        .then(|| mono((x0 + x1) / 2.0, y + height / 2.0 + size * 0.36, size, true, "#FFFFFF", Anchor::Middle, label));
    fframes::svgr!(<g><rect x={x0 + 1.0} y={y} width={w} height={height} rx="3" fill={fill} />{text}</g>)
}

/// Something waits from `x0` to `x1`.
pub fn waits<'a>(x0: f32, x1: f32, y: f32, height: f32) -> Svgr<'a> {
    let (x0, x1) = (x0 + 1.0, x1 - 1.0);
    if x1 - x0 < 1.0 {
        return Svgr::empty();
    }
    // Rising diagonals, 11 px apart, cut off at the edges. They keep their places as the bar grows.
    let mut d = String::new();
    let mut foot = ((x0 - height) / 11.0).floor() * 11.0;
    while foot < x1 {
        let (a, b) = (foot.max(x0), (foot + height).min(x1));
        if b > a {
            let _ = write!(d, "M{a:.1} {:.1}L{b:.1} {:.1}", y + height - (a - foot), y + height - (b - foot));
        }
        foot += 11.0;
    }
    fframes::svgr!(<g>
        <rect x={x0} y={y} width={x1 - x0} height={height} rx="3" fill={CELL} stroke={HAIR} stroke-width="1.5" />
        <path d={d} fill="none" stroke={INK2} stroke-width="1.6" stroke-opacity="0.75" />
    </g>)
}
