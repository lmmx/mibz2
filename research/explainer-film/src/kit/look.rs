//! The palette, the type sizes, and the two ways of setting text.
//!
//! Paper, ink and flat overprinted colour. Cool hues are rows that move together and can go; gold
//! is a row that is kept; red is the one thing happening now. Each of the three also has a shape
//! of its own (a thin tick, a thick post, an outline), so no distinction rests on colour alone.

use fframes::Svgr;

pub const PAPER: &str = "#F5EFE2";
pub const CELL: &str = "#FBF7EC";
pub const INK: &str = "#1C1A17";
pub const INK2: &str = "#6F685A";
pub const HAIR: &str = "#CFC6B3";
pub const GOLD: &str = "#E3A021";
pub const GOLD_PALE: &str = "#F6E0AE";
/// Gold dark enough to read as text on paper.
pub const GOLD_INK: &str = "#94600C";
pub const RED: &str = "#C93A22";
pub const TEAL: &str = "#0F6E74";

pub const SERIF: &str = "EB Garamond";
pub const MONO: &str = "JetBrains Mono";

/// Caption size, and the smallest size used for anything that must be read.
pub const CAPTION: f32 = 50.0;
pub const SMALL: f32 = 28.0;

/// The letter's own colour, the same in every scene. All are cool or grey: gold and red have
/// meanings of their own.
pub fn hue(byte: u8) -> &'static str {
    match byte {
        b'a' => BLUE,
        b'n' => SEA,
        b'b' => VIOLET,
        b'!' => GREEN,
        b' ' => GREY,
        b',' => SLATE,
        _ => "#57514A",
    }
}

pub const BLUE: &str = "#1F5FA8";
pub const SEA: &str = "#0F7F86";
pub const VIOLET: &str = "#5B4FA0";
pub const GREEN: &str = "#3E8E55";
pub const GREY: &str = "#7F8C9A";
pub const SLATE: &str = "#46566A";

/// One letter centred on (`x`, `y`). A space is drawn as an open box, and a run's count as `+2`.
pub fn letter<'a>(x: f32, y: f32, size: f32, fill: &'a str, byte: u8) -> Svgr<'a> {
    match byte {
        b' ' => {
            let (w, h) = (size * 0.24, size * 0.17);
            let base = y + size * 0.36;
            let d = format!("M{:.1} {:.1}V{base:.1}H{:.1}V{:.1}", x - w, base - h, x + w, base - h);
            fframes::svgr!(<path d={d} fill="none" stroke={fill} stroke-width={size * 0.1} />)
        }
        0..=9 => {
            let size = size * 0.8;
            mono(x, y + size * 0.36, size, true, fill, Anchor::Middle, format!("+{byte}"))
        }
        _ => mono(x, y + size * 0.36, size, true, fill, Anchor::Middle, (byte as char).to_string()),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Anchor {
    Start,
    Middle,
    End,
}

impl Anchor {
    fn name(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::Middle => "middle",
            Self::End => "end",
        }
    }
}

/// Data: letters, bytes, row numbers. `bold` is weight 700, otherwise 500.
pub fn mono<'a>(x: f32, y: f32, size: f32, bold: bool, fill: &'a str, anchor: Anchor, text: impl Into<String>) -> Svgr<'a> {
    let weight = if bold { 700 } else { 500 };
    fframes::svgr!(<text x={x} y={y} font-family={MONO} font-size={size} font-weight={weight} fill={fill}
        text-anchor={anchor.name()}>{text.into()}</text>)
}

/// Words about the data.
pub fn serif<'a>(x: f32, y: f32, size: f32, fill: &'a str, anchor: Anchor, text: impl Into<String>) -> Svgr<'a> {
    fframes::svgr!(<text x={x} y={y} font-family={SERIF} font-size={size} font-weight="600" fill={fill}
        text-anchor={anchor.name()}>{text.into()}</text>)
}

/// A run of sentences with emphasis: `_italic_`, `[kept]` in gold, `{now}` in red, `` `data` `` in mono.
pub fn rich<'a>(x: f32, y: f32, size: f32, anchor: Anchor, text: &str) -> Svgr<'a> {
    let mut spans: Vec<Svgr<'a>> = Vec::new();
    let mut plain = String::new();
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        let close = match c {
            '_' => '_',
            '[' => ']',
            '{' => '}',
            '`' => '`',
            _ => {
                plain.push(c);
                rest = &rest[c.len_utf8()..];
                continue;
            }
        };
        let body = &rest[1..];
        let end = body.find(close).unwrap_or_else(|| panic!("unclosed {c} in {text:?}"));
        if !plain.is_empty() {
            let p = std::mem::take(&mut plain);
            spans.push(fframes::svgr!(<tspan>{p}</tspan>));
        }
        let inner = body[..end].to_owned();
        spans.push(match c {
            '_' => fframes::svgr!(<tspan font-style="italic">{inner}</tspan>),
            '[' => fframes::svgr!(<tspan fill={GOLD_INK}>{inner}</tspan>),
            '{' => fframes::svgr!(<tspan fill={RED}>{inner}</tspan>),
            _ => fframes::svgr!(<tspan font-family={MONO} font-weight="700" font-size={size * 0.8}>{inner}</tspan>),
        });
        rest = &body[end + 1..];
    }
    if !plain.is_empty() {
        spans.push(fframes::svgr!(<tspan>{plain}</tspan>));
    }
    fframes::svgr!(<text x={x} y={y} font-family={SERIF} font-size={size} font-weight="600" fill={INK}
        text-anchor={anchor.name()}>{spans}</text>)
}
