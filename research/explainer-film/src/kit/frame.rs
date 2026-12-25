//! What stands around a diagram: the chapter's name, which data is shown, and brackets.

use super::look::{Anchor, HAIR, INK, INK2, MONO, PAPER, RED, SERIF, rich};
use super::time::linear;
use fframes::Svgr;

/// A chapter's number and name, alone on the paper before its first picture.
pub fn card<'a>(number: usize, name: &'a str, shown: f32) -> Svgr<'a> {
    fframes::svgr!(<g opacity={shown} text-anchor="middle" font-family={SERIF} font-weight="600">
        <text x="960" y="420" font-size="60" fill={INK2}>{format!("Chapter {number}")}</text>
        <text x="960" y="560" font-size="118" font-style="italic" fill={INK}>{name}</text>
    </g>)
}

/// Where we are: the chapter's number and name, and one mark for each chapter, the present one filling as it runs.
pub fn progress<'a>(k: usize, all: usize, p: f32, name: &'a str) -> Svgr<'a> {
    let (x0, x1, y) = (900.0, 1828.0, 1052.0);
    let step = (x1 - x0) / all as f32;
    let marks: Vec<Svgr<'a>> = (0..all)
        .map(|i| {
            let (x, w) = (x0 + i as f32 * step, step - 8.0);
            let full = if i < k {
                1.0
            } else if i == k {
                p.clamp(0.0, 1.0)
            } else {
                0.0
            };
            // The present one is taller, so it is found without colour
            let h = if i == k { 14.0 } else { 7.0 };
            fframes::svgr!(<g>
                <rect x={x} y={y - h / 2.0} width={w} height={h} rx="3" fill={HAIR} />
                <rect x={x} y={y - h / 2.0} width={w * full} height={h} rx="3" fill={INK2} />
            </g>)
        })
        .collect();
    let number = format!("{} of {all}", k + 1);
    fframes::svgr!(<g>
        <text x="92" y={y + 11.0} font-family={SERIF} font-size="32" font-weight="600" fill={INK2}>
            <tspan fill={INK}>{number}</tspan><tspan dx="18" font-style="italic">{name}</tspan></text>
        {marks}
    </g>)
}

/// What the numbers in the picture are about. The miniature and the real block never share one.
pub fn tag<'a>(text: &str, opacity: f32) -> Svgr<'a> {
    fframes::svgr!(<g opacity={0.92 * opacity}>{rich(1828.0, 60.0, 30.0, Anchor::End, text)}</g>)
}

pub const MINIATURE: &str = "Our small text: 33 rows. A long run is 3 or more";
pub const REAL: &str = "A real block: 899,931 rows. A long run is 17 or more";
/// The same two, where long runs are not the matter: before the film has said what they are, and after.
pub const SMALL: &str = "Our small text: 33 rows";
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
