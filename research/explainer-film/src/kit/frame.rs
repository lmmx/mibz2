//! What stands around a diagram: the chapter's name, which data is shown, and brackets.

use super::look::{Anchor, INK, INK2, MONO, PAPER, RED, SERIF, rich};
use super::time::{linear, window};
use fframes::Svgr;

/// The chapter's name, for its first seconds.
pub fn heading<'a>(t: f32, text: &'a str) -> Svgr<'a> {
    let shown = window(t, 0.15, 4.2, 0.45);
    if shown <= 0.0 {
        return Svgr::empty();
    }
    fframes::svgr!(<text x="92" y="62" font-family={SERIF} font-size="46" font-weight="600" font-style="italic"
        fill={INK} opacity={shown}>{text}</text>)
}

/// What the numbers in the picture are about. The miniature and the real block never share one.
pub fn tag<'a>(text: &str, opacity: f32) -> Svgr<'a> {
    fframes::svgr!(<g opacity={0.92 * opacity}>{rich(1828.0, 60.0, 30.0, Anchor::End, text)}</g>)
}

pub const MINIATURE: &str = "Miniature: 33 rows. A long run is 3 or more";
pub const REAL: &str = "A real block: 899,931 rows. A long run is 17 or more";
/// The same two, where long runs are not the matter: before the film has said what they are, and after.
pub const SMALL: &str = "Miniature: 33 rows";
pub const BLOCK: &str = "A real block: 899,931 rows";

/// The miniature's tag while it learns what a long run is: the first words move over and the rest
/// comes in behind them, `p` of the way from [`SMALL`] to [`MINIATURE`].
pub fn tag_told<'a>(p: f32, opacity: f32) -> Svgr<'a> {
    let (head, rest) = MINIATURE.split_at(SMALL.len());
    let (head, rest) = (head.to_owned(), rest.to_owned());
    fframes::svgr!(<g opacity={0.92 * opacity}>
        {rich(1828.0 - TOLD * p, 60.0, 30.0, Anchor::End, &head)}
        <g opacity={linear(p, 0.6, 1.0)}>{rich(1828.0 - TOLD, 60.0, 30.0, Anchor::Start, &rest)}</g>
    </g>)
}

/// How wide the words are by which the two differ, measured in the tag's type.
const TOLD: f32 = 297.4;

/// Where a figure on screen comes from: machine, version, corpus.
pub fn source<'a>(text: &str, opacity: f32) -> Svgr<'a> {
    fframes::svgr!(<g opacity={0.8 * opacity}>{rich(960.0, 1050.0, 28.0, Anchor::Middle, text)}</g>)
}

/// A bracket over `x0..x1` that opens downwards, with its label above.
pub fn bracket<'a>(x0: f32, x1: f32, y: f32, label: &str, opacity: f32) -> Svgr<'a> {
    let d = format!("M{x0:.1} {:.1}V{y:.1}H{x1:.1}V{:.1}", y + 12.0, y + 12.0);
    fframes::svgr!(<g opacity={opacity}>
        <path d={d} fill="none" stroke={INK} stroke-width="3" />
        {rich((x0 + x1) / 2.0, y - 16.0, 36.0, Anchor::Middle, label)}
    </g>)
}

/// The frame around the number of the text's own row, whose digits are set at `x`, `y` in `size`.
pub fn numbered<'a>(x: f32, y: f32, size: f32, opacity: f32) -> Svgr<'a> {
    fframes::svgr!(<rect x={x - size * 0.84} y={y - size} width={size * 1.68} height={size * 1.3} rx={size * 0.35} fill={PAPER}
        stroke={RED} stroke-width="4" opacity={opacity} />)
}

/// A hairline rule under a plate that shows another block's data.
pub fn rule<'a>(y: f32, opacity: f32) -> Svgr<'a> {
    fframes::svgr!(<rect x="92" y={y} width="1736" height="1.6" fill={INK2} opacity={opacity} />)
}

/// A number that changes, with what it counts: `27 stops left`. Centred on `x`.
pub fn counter<'a>(x: f32, y: f32, value: &str, what: &str, opacity: f32) -> Svgr<'a> {
    let (value, what) = (value.to_owned(), format!(" {what}"));
    fframes::svgr!(<text x={x} y={y} font-family={SERIF} font-size="34" font-weight="600" fill={INK2} opacity={opacity}
        text-anchor="middle"><tspan font-family={MONO} font-size="31" font-weight="700" fill={INK}>{value}</tspan><tspan>{what}</tspan></text>)
}

/// A number with its thousands marked: 899,931.
pub fn thousands(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}
