//! The text, and the walk that spells it.
//!
//! Every row of the sorted block is a stop between two letters of the text: its last letter stands
//! just before the stop and its first letter just after. The original walk is drawn above the
//! letters, one arc a letter. Below them is the walk over the stops that are left.

use super::look::{Anchor, GOLD, GOLD_INK, INK, INK2, PAPER, RED, hue, letter, mono};
use super::rails::{post, tile};
use super::time::lerp;
use crate::trace::Miniature;
use fframes::Svgr;
use std::fmt::Write;

#[derive(Debug, Clone)]
pub struct TextLine {
    pub letters: Vec<u8>,
    /// The row that stands before each letter.
    pub rows: Vec<usize>,
    kept: Vec<bool>,
}

#[derive(Debug, Clone, Copy)]
pub struct LinePose {
    /// Left edge of the first letter, letter pitch, and the letters' centre.
    pub x: f32,
    pub col: f32,
    pub y: f32,
}

impl LinePose {
    /// Across the top, centred.
    pub fn top(n: usize) -> Self {
        let col = 52.0;
        Self { x: 960.0 - col * n as f32 / 2.0, col, y: 156.0 }
    }

    pub fn at(&self, k: usize) -> f32 {
        self.x + k as f32 * self.col
    }
}

/// How present each part is, 0 to 1.
#[derive(Clone, Copy)]
pub struct LineLook<'f> {
    /// Letters written so far; a fraction is the next one arriving.
    pub letters: f32,
    /// How present the stop of a row is.
    pub stop: &'f dyn Fn(usize) -> f32,
    /// The original walk above, the present one below, and the row numbers of the kept stops.
    pub above: f32,
    pub below: f32,
    pub numbers: f32,
    /// Row numbers of the stops that can go.
    pub small_numbers: f32,
    /// Stops that the next join closes, in red.
    pub mark: &'f dyn Fn(usize) -> f32,
    /// How far the kept rows' stops have become gold posts. Before, all stops look alike.
    pub gold: f32,
    /// Stops that are shown again, though the present walk still passes over them.
    pub again: &'f dyn Fn(usize) -> f32,
}

impl LineLook<'_> {
    /// Everything written, nothing gone.
    pub const FULL: LineLook<'static> = LineLook {
        letters: 1000.0,
        stop: &|_| 1.0,
        above: 1.0,
        below: 0.0,
        numbers: 1.0,
        small_numbers: 0.0,
        mark: &|_| 0.0,
        gold: 1.0,
        again: &|_| 0.0,
    };
}

impl TextLine {
    pub fn new(t: &Miniature) -> Self {
        Self {
            letters: t.block.clone(),
            rows: t.walk.clone(),
            kept: t.walk.iter().map(|r| t.open.retained.binary_search(r).is_ok()).collect(),
        }
    }

    pub fn len(&self) -> usize {
        self.letters.len()
    }

    pub fn is_empty(&self) -> bool {
        self.letters.is_empty()
    }

    pub fn is_kept(&self, k: usize) -> bool {
        self.kept[k]
    }

    pub fn draw<'a>(&self, pose: LinePose, look: LineLook) -> Svgr<'a> {
        let n = self.len();
        let y = pose.y;
        let presence: Vec<f32> = (0..n).map(|k| if self.kept[k] { 1.0 } else { (look.stop)(self.rows[k]).clamp(0.0, 1.0) }).collect();
        let written = |k: usize| (look.letters - k as f32).clamp(0.0, 1.0);

        let letters: Vec<Svgr<'a>> = (0..n)
            .filter(|&k| written(k) > 0.0)
            .map(|k| {
                let b = self.letters[k];
                let mark = letter(pose.at(k) + pose.col / 2.0, y, 38.0, hue(b), b);
                fframes::svgr!(<g opacity={written(k)}>{mark}</g>)
            })
            .collect();

        let mut above = String::new();
        for k in (0..n).filter(|&k| written(k) >= 1.0) {
            let (a, b, base) = (pose.at(k), pose.at(k + 1), y - 38.0);
            let _ = write!(above, "M{a:.1} {base:.1}Q{:.1} {:.1} {b:.1} {base:.1}", (a + b) / 2.0, base - 26.0);
        }
        let below = self.present_walk(pose, &presence, look.letters);

        let stops: Vec<Svgr<'a>> = (0..n)
            .filter(|&k| k == 0 || written(k - 1) >= 1.0)
            .map(|k| {
                let x = pose.at(k);
                let shown = if k == 0 { 1.0 } else { written(k - 1) };
                if self.kept[k] && look.gold >= 1.0 {
                    let label = mono(x, y + 114.0, 28.0, true, GOLD_INK, Anchor::Middle, self.rows[k].to_string());
                    fframes::svgr!(<g opacity={shown}>
                        {post(x, y - 38.0, y + 38.0, 1.0)}
                        <g opacity={look.numbers}>{label}</g>
                    </g>)
                } else if self.kept[k] {
                    // From a stop like any other to a post
                    let half = lerp(25.0, 38.0, look.gold);
                    let label = mono(x, y + 114.0, 28.0, true, GOLD_INK, Anchor::Middle, self.rows[k].to_string());
                    fframes::svgr!(<g opacity={shown}>
                        <rect x={x - 1.5} y={y - 25.0} width="3" height="50" fill={INK2} opacity={1.0 - look.gold} />
                        {post(x, y - half, y + half, look.gold)}
                        <g opacity={look.numbers * look.gold}>{label}</g>
                    </g>)
                } else {
                    let p = presence[k].max((look.again)(self.rows[k]));
                    let half = 25.0 * p;
                    let label = mono(x, y - 55.0, 26.0, false, INK2, Anchor::Middle, self.rows[k].to_string());
                    let hot = (look.mark)(self.rows[k]).clamp(0.0, 1.0);
                    let (w, reach) = (3.0 + 3.0 * hot, half + 8.0 * hot * p);
                    fframes::svgr!(<g opacity={p}>
                        <rect x={x - w / 2.0} y={y - reach} width={w} height={(2.0 * reach).max(0.5)} fill={if hot > 0.3 { RED } else { INK2 }} />
                        <g opacity={look.small_numbers}>{label}</g>
                    </g>)
                }
            })
            .collect();
        // The walk ends where it began: the first row's post again, open.
        let (xe, ye) = (pose.at(n), y - 38.0);
        let end = (look.letters >= n as f32).then(|| {
            let label = mono(xe, y + 114.0, 28.0, true, GOLD_INK, Anchor::Middle, self.rows[0].to_string());
            fframes::svgr!(<g opacity={look.gold}>
                <rect x={xe - 3.0} y={ye} width="6" height="76" fill="none" stroke={GOLD} stroke-width="2" />
                <g opacity={look.numbers}>{label}</g>
            </g>)
        });

        fframes::svgr!(<g>
            <path d={above} fill="none" stroke={INK2} stroke-width="2.2" opacity={look.above} />
            <path d={below} fill="none" stroke={INK} stroke-width="3.6" opacity={look.below} stroke-linejoin="round" />
            {stops}{end}{letters}
        </g>)
    }

    /// Where the original walk is after `steps` steps from the first letter, on its arcs.
    pub fn above_at(&self, pose: LinePose, steps: f32) -> (f32, f32) {
        let u = steps.fract();
        (pose.x + steps * pose.col, pose.y - 38.0 - 2.0 * u * (1.0 - u) * 26.0)
    }

    /// The original walk retraced in ink from step `from` to step `to`, with the walker at its head.
    pub fn walker<'a>(&self, pose: LinePose, from: f32, to: f32, opacity: f32) -> Svgr<'a> {
        if to <= from || opacity <= 0.0 {
            return Svgr::empty();
        }
        let pieces = ((to - from) * 12.0).ceil().max(1.0) as usize;
        let mut d = String::new();
        for i in 0..=pieces {
            let (x, y) = self.above_at(pose, lerp(from, to, i as f32 / pieces as f32));
            let _ = write!(d, "{}{x:.1} {y:.1}", if i == 0 { 'M' } else { 'L' });
        }
        let (x, y) = self.above_at(pose, to);
        fframes::svgr!(<g opacity={opacity}>
            <path d={d} fill="none" stroke={INK} stroke-width="4.5" stroke-linejoin="round" />
            <circle cx={x} cy={y} r="9" fill={INK} stroke={PAPER} stroke-width="2.5" />
        </g>)
    }

    /// The letters `from..to` as solid tiles in their places, `shown` of the way.
    pub fn tiles<'a>(&self, pose: LinePose, from: usize, to: usize, shown: f32) -> Svgr<'a> {
        if shown <= 0.0 {
            return Svgr::empty();
        }
        let each: Vec<Svgr<'a>> = (from..to)
            .map(|k| tile(pose.at(k) + pose.col / 2.0, pose.y, pose.col - 7.0, 54.0, 38.0, self.letters[k]))
            .collect();
        fframes::svgr!(<g opacity={shown}>{each}</g>)
    }

    /// Places where `word` stands in the text.
    pub fn find(&self, word: &[u8]) -> Vec<usize> {
        self.letters.windows(word.len()).enumerate().filter(|(_, w)| *w == word).map(|(i, _)| i).collect()
    }

    /// An outline around the letters `from..to`.
    pub fn frame<'a>(&self, pose: LinePose, from: usize, to: usize, dashed: bool, opacity: f32) -> Svgr<'a> {
        let dashes = if dashed { "9 6" } else { "none" };
        fframes::svgr!(<rect x={pose.at(from) + 5.0} y={pose.y - 32.0} width={(to - from) as f32 * pose.col - 10.0} height="64" rx="7"
            fill="none" stroke={RED} stroke-width="4.5" stroke-dasharray={dashes} opacity={opacity} />)
    }

    /// One arc from each stop to the next. An arc sags with its length; where a stop is leaving,
    /// the two arcs beside it sink into the one that replaces them.
    fn present_walk(&self, pose: LinePose, presence: &[f32], letters: f32) -> String {
        let n = self.len();
        let base = pose.y + 42.0;
        let sag = |a: usize, b: usize, x: f32| {
            let u = (x - a as f32) / (b - a) as f32;
            let depth = (13.0 + 4.6 * (b - a) as f32).min(35.0);
            4.0 * u * (1.0 - u) * depth
        };
        let hard: Vec<usize> = (0..n).filter(|&k| presence[k] >= 1.0).chain([n]).collect();
        let mut d = String::new();
        for pair in hard.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            if (b as f32) > letters {
                break;
            }
            let soft: Vec<usize> = (a + 1..b).filter(|&k| presence[k] > 0.0).collect();
            let p = soft.iter().map(|&k| presence[k]).fold(0.0, f32::max);
            let mut ends = vec![a];
            ends.extend(&soft);
            ends.push(b);
            let pieces = 10 * (b - a);
            for i in 0..=pieces {
                let x = a as f32 + i as f32 / 10.0;
                let part = ends.windows(2).find(|w| x <= w[1] as f32).expect("inside the segment");
                let deep = lerp(sag(a, b, x), sag(part[0], part[1], x), p);
                let _ = write!(d, "{}{:.1} {:.1}", if i == 0 { 'M' } else { 'L' }, pose.x + x * pose.col, base + deep);
            }
        }
        d
    }
}
