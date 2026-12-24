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

/// Adds the part `s0..s1` of a line to a path: from where the path ends, or as its start. Between
/// two `breaks` a line is a polynomial of degree three at most, so the one cubic through four of its
/// points is the line itself, at any size.
pub fn follow(d: &mut String, line: impl Fn(f32) -> Point, s0: f32, s1: f32, breaks: &[f32]) {
    let (low, high) = (s0.min(s1), s0.max(s1));
    let mut stops: Vec<f32> = breaks.iter().copied().filter(|&b| low < b && b < high).collect();
    if s1 < s0 {
        stops.reverse();
    }
    stops.push(s1);
    let (x, y) = line(s0);
    let _ = write!(d, "{}{x:.2} {y:.2}", if d.is_empty() { 'M' } else { 'L' });
    let mut from = s0;
    for to in stops {
        let [a, b, c, e] = [0.0, 1.0 / 3.0, 2.0 / 3.0, 1.0].map(|u| line(lerp(from, to, u)));
        let handle = |a: f32, b: f32, c: f32, e: f32| (18.0 * b - 5.0 * a - 9.0 * c + 2.0 * e) / 6.0;
        let (p, q) = ((handle(a.0, b.0, c.0, e.0), handle(a.1, b.1, c.1, e.1)), (handle(e.0, c.0, b.0, a.0), handle(e.1, c.1, b.1, a.1)));
        let _ = write!(d, "C{:.2} {:.2} {:.2} {:.2} {:.2} {:.2}", p.0, p.1, q.0, q.1, e.0, e.1);
        from = to;
    }
}

/// The part `s0..s1` of a line without breaks, widened by `half` to both sides.
pub fn outline(centre: impl Fn(f32) -> Point, half: f32, s0: f32, s1: f32) -> String {
    let side = |by: f32| {
        let centre = &centre;
        move |s: f32| {
            let (x, y) = centre(s);
            (x + by, y)
        }
    };
    let mut d = String::new();
    follow(&mut d, side(-half), s0, s1, &[]);
    follow(&mut d, side(half), s1, s0, &[]);
    d.push('Z');
    d
}

/// The part `s0..s1` of a line as an open path: nothing where the part has no length yet.
pub fn stroke(line: impl Fn(f32) -> Point, s0: f32, s1: f32, breaks: &[f32]) -> String {
    let mut d = String::new();
    if (s1 - s0).abs() > 1e-4 {
        follow(&mut d, line, s0, s1, breaks);
    }
    d
}

/// A run's rows, side by side: one band. `edge` is how clearly it is set off from its neighbours.
pub fn band<'a>(from: Point, to: Point, half: f32, fill: &'a str, opacity: f32, edge: f32) -> Svgr<'a> {
    let d = outline(|s| curve(from, to, s), half, 0.0, 1.0);
    fframes::svgr!(<path d={d} fill={fill} fill-opacity={opacity} stroke={PAPER} stroke-width="2" stroke-opacity={edge} />)
}

/// Kept rows go one by one: a line each, over a pale wash.
pub fn threads<'a>(from: Point, to: Point, col: f32, tile: f32, width: usize, opacity: f32, wash: f32) -> Svgr<'a> {
    let (mut lines, mut washes) = (String::new(), String::new());
    for i in 0..width {
        let dx = (i as f32 + 0.5 - width as f32 / 2.0) * col;
        let line = |s: f32| curve((from.0 + dx, from.1), (to.0 + dx, to.1), s);
        lines.push_str(&stroke(line, 0.0, 1.0, &[]));
        washes.push_str(&outline(line, tile / 2.0, 0.0, 1.0));
    }
    fframes::svgr!(<g opacity={opacity}>
        <path d={washes} fill={GOLD} fill-opacity={wash} />
        <path d={lines} fill="none" stroke={GOLD} stroke-width="3" />
    </g>)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The points of a path of cubics, `per` to each piece.
    fn points(d: &str, per: usize) -> Vec<Point> {
        let numbers: Vec<f32> = d.split(|c: char| c.is_alphabetic() || c == ' ').filter_map(|n| n.parse().ok()).collect();
        let at: Vec<Point> = numbers.chunks(2).map(|p| (p[0], p[1])).collect();
        (0..(at.len() - 1) / 3)
            .flat_map(|k| (0..=per).map(move |i| (k, i as f32 / per as f32)))
            .map(|(k, u)| {
                let v = 1.0 - u;
                let of = |f: fn(&Point) -> f32| {
                    let p: Vec<f32> = at[3 * k..3 * k + 4].iter().map(f).collect();
                    v * v * v * p[0] + 3.0 * v * v * u * p[1] + 3.0 * v * u * u * p[2] + u * u * u * p[3]
                };
                (of(|p| p.0), of(|p| p.1))
            })
            .collect()
    }

    /// What is drawn is the line itself, bends and all, not something near it.
    #[test]
    fn a_path_is_its_line() {
        let (from, to) = ((92.0, 330.0), (1828.0, 852.0));
        let line = |s: f32| if s < 0.42 { (from.0, lerp(to.1, from.1, s / 0.42)) } else { curve(from, to, (s - 0.42) / 0.58) };
        for (s0, s1) in [(0.0, 1.0), (0.1, 0.3), (0.3, 0.77), (0.5, 0.9), (1.0, 0.2)] {
            let d = stroke(line, s0, s1, &[0.42]);
            let mut stops = vec![s0];
            if s0.min(s1) < 0.42 && s0.max(s1) > 0.42 {
                stops.push(0.42);
            }
            stops.push(s1);
            let expected = stops.windows(2).flat_map(|w| (0..=10).map(|i| line(lerp(w[0], w[1], i as f32 / 10.0))));
            for (drawn, (x, y)) in points(&d, 10).into_iter().zip(expected) {
                assert!((drawn.0 - x).abs() < 0.05 && (drawn.1 - y).abs() < 0.05, "{drawn:?} against {x} {y}");
            }
        }
        assert_eq!(stroke(line, 0.5, 0.5, &[0.42]), "");
    }
}
