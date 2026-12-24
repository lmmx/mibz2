//! Ribbons: rows that move together are one sash of constant horizontal width; rows that move one
//! by one are lines.

use super::look::{GOLD, PAPER};
use super::time::lerp;
use fframes::Svgr;
use std::fmt::Write;

pub type Point = (f32, f32);

/// The centre line from the upper rail to the lower: vertical at both ends.
pub fn curve(from: Point, to: Point, s: f32) -> Point {
    let h = (to.1 - from.1) * 0.5;
    let u = 1.0 - s;
    let (b0, b1, b2, b3) = (u * u * u, 3.0 * u * u * s, 3.0 * u * s * s, s * s * s);
    (
        (b0 + b1) * from.0 + (b2 + b3) * to.0,
        b0 * from.1 + b1 * (from.1 + h) + b2 * (to.1 - h) + b3 * to.1,
    )
}

/// The outline of the part `s0..s1` of a centre line widened by `half` to both sides.
pub fn outline(centre: impl Fn(f32) -> Point, half: f32, s0: f32, s1: f32, pieces: usize) -> String {
    let mut d = String::with_capacity(pieces * 32);
    for i in 0..=pieces {
        let (x, y) = centre(lerp(s0, s1, i as f32 / pieces as f32));
        let _ = write!(d, "{}{:.1} {:.1}", if i == 0 { 'M' } else { 'L' }, x - half, y);
    }
    for i in (0..=pieces).rev() {
        let (x, y) = centre(lerp(s0, s1, i as f32 / pieces as f32));
        let _ = write!(d, "L{:.1} {:.1}", x + half, y);
    }
    d.push('Z');
    d
}

/// The part `s0..s1` of a centre line as an open path.
pub fn stroke(centre: impl Fn(f32) -> Point, s0: f32, s1: f32, pieces: usize) -> String {
    let mut d = String::with_capacity(pieces * 14);
    for i in 0..=pieces {
        let (x, y) = centre(lerp(s0, s1, i as f32 / pieces as f32));
        let _ = write!(d, "{}{x:.1} {y:.1}", if i == 0 { 'M' } else { 'L' });
    }
    d
}

/// A run's rows, side by side: one band. `edge` is how clearly it is set off from its neighbours.
pub fn band<'a>(from: Point, to: Point, half: f32, fill: &'a str, opacity: f32, edge: f32) -> Svgr<'a> {
    let d = outline(|s| curve(from, to, s), half, 0.0, 1.0, 30);
    fframes::svgr!(<path d={d} fill={fill} fill-opacity={opacity} stroke={PAPER} stroke-width="2" stroke-opacity={edge} />)
}

/// Kept rows go one by one: a line each, over a pale wash.
pub fn threads<'a>(from: Point, to: Point, col: f32, tile: f32, width: usize, opacity: f32, wash: f32) -> Svgr<'a> {
    let (mut lines, mut washes) = (String::new(), String::new());
    for i in 0..width {
        let dx = (i as f32 + 0.5 - width as f32 / 2.0) * col;
        let (a, b) = ((from.0 + dx, from.1), (to.0 + dx, to.1));
        let h = (b.1 - a.1) * 0.5;
        let _ = write!(lines, "M{:.1} {:.1}C{:.1} {:.1} {:.1} {:.1} {:.1} {:.1}", a.0, a.1, a.0, a.1 + h, b.0, b.1 - h, b.0, b.1);
        washes.push_str(&outline(|s| curve(a, b, s), tile / 2.0, 0.0, 1.0, 24));
    }
    fframes::svgr!(<g opacity={opacity}>
        <path d={washes} fill={GOLD} fill-opacity={wash} />
        <path d={lines} fill="none" stroke={GOLD} stroke-width="3" />
    </g>)
}
