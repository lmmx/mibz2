//! The genuine block's exchange, all 7,786 ribbons of it, at any point of its 11,215 steps.
//!
//! The replay follows the same rule as the miniature's; the tests compare its step counts with the
//! recorded ones. Ribbons are drawn at their true widths and places: about 580 columns to a pixel.

use super::look::{BLUE, GOLD, GREEN, GREY, INK, INK2, SEA, SLATE, VIOLET};
use crate::trace::Block;
use fframes::Svgr;
use std::collections::BTreeMap;
use std::fmt::Write;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Piece {
    up: u32,
    down: u32,
    width: u32,
    /// The first letter of its word, or `NONE` for rows without one.
    letter: u16,
}

const NONE: u16 = 256;

#[derive(Debug)]
struct Snapshot {
    step: usize,
    size: usize,
    /// Steps that the walk through the text still has: one for each kept row, and one for each row of
    /// a long run that no join has taken yet.
    steps: usize,
    pieces: Vec<Piece>,
}

/// How often each kind of step ran, and where the replay ended.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Tally {
    pub equal: usize,
    pub cut_out: usize,
    pub cut_in: usize,
    pub loops: usize,
    pub left: usize,
}

#[derive(Debug)]
pub struct Loom {
    pub n: usize,
    pub m: usize,
    snapshots: Vec<Snapshot>,
    pub tally: Tally,
}

#[derive(Debug, Clone, Copy)]
pub struct Frame {
    pub x: f32,
    pub width: f32,
    pub top: f32,
    pub bottom: f32,
}

const SNAPSHOTS: usize = 240;

impl Loom {
    pub fn new(b: &Block) -> Self {
        let e = &b.exchange;
        let mut width = e.width.clone();
        // A strip's letter; joined words keep the first letter they are read with.
        let mut letter: Vec<u16> = vec![NONE; width.len()];
        for (i, s) in b.strips.iter().enumerate() {
            letter[i] = u16::from(s.2);
        }
        let (mut lands, mut leaves) = (e.lands.clone(), e.leaves.clone());
        let mut remaining = b.n;
        let mut tally = Tally::default();
        let mut snapshots = Vec::with_capacity(SNAPSHOTS + 1);
        let every = b.open.steps as f32 / SNAPSHOTS as f32;
        // Joins take the rows from the last one down
        let long = |rows: usize| b.strips.iter().map(|&(row, wide, _)| rows.saturating_sub(row).min(wide)).sum::<usize>();
        let mut step = 0;
        loop {
            if step as f32 >= every * snapshots.len() as f32 || remaining == 0 {
                let now = Self::snapshot(step, b.open.m + remaining, &lands, &leaves, &width, &letter);
                snapshots.push(Snapshot { steps: b.open.m + long(remaining), ..now });
            }
            if remaining == 0 {
                break;
            }
            let (x, y) = (*lands.last().expect("a row lands"), *leaves.last().expect("a row leaves"));
            let w = width[x].min(width[y]);
            if x == y {
                tally.loops += 1;
                lands.pop();
                leaves.pop();
            } else if width[x] <= width[y] {
                if letter[x] == NONE {
                    letter[x] = letter[y];
                }
                lands.pop();
                let at = lands.iter().rposition(|&i| i == y).expect("the ribbon lands somewhere");
                lands.insert(at + 1, x);
                if width[x] == width[y] {
                    tally.equal += 1;
                    lands.remove(at);
                    leaves.pop();
                } else {
                    tally.cut_out += 1;
                    width[y] -= w;
                }
            } else {
                tally.cut_in += 1;
                if letter[x] != NONE {
                    letter[y] = letter[x];
                }
                leaves.pop();
                let at = leaves.iter().rposition(|&i| i == x).expect("the ribbon leaves somewhere");
                leaves.insert(at + 1, y);
                width[x] -= w;
            }
            remaining -= w;
            step += 1;
        }
        tally.left = lands.len();
        Self { n: b.n, m: b.open.m, snapshots, tally }
    }

    fn snapshot(step: usize, size: usize, lands: &[usize], leaves: &[usize], width: &[usize], letter: &[u16]) -> Snapshot {
        let mut down = vec![0u32; width.len()];
        let mut at = 0u32;
        for &id in lands {
            down[id] = at;
            at += width[id] as u32;
        }
        let mut up = 0u32;
        let pieces = leaves
            .iter()
            .map(|&id| {
                let p = Piece { up, down: down[id], width: width[id] as u32, letter: letter[id] };
                up += width[id] as u32;
                p
            })
            .collect();
        Snapshot { step, size, steps: size, pieces }
    }

    /// The recorded state nearest to `progress` (0 to 1 of the joins): joins made, and steps left in the walk.
    pub fn counts(&self, progress: f32) -> (usize, usize) {
        let s = self.at(progress);
        (s.step, s.steps)
    }

    fn at(&self, progress: f32) -> &Snapshot {
        let last = self.snapshots.len() - 1;
        &self.snapshots[((progress.clamp(0.0, 1.0) * last as f32).round() as usize).min(last)]
    }

    /// Only the block's own rows and its thick ribbons, without a dock. `shown` unrolls them from
    /// the left, 0 to 1.
    pub fn strips<'a>(&self, b: &Block, f: Frame, shown: f32) -> Svgr<'a> {
        let scale = f.width / self.n as f32;
        let mut paths: BTreeMap<&'static str, String> = BTreeMap::new();
        for s in &b.strips {
            let (row, width, byte) = *s;
            let from = b.from(row, byte);
            if (row as f32) > shown * self.n as f32 {
                continue;
            }
            sash(paths.entry(tint(u16::from(byte))).or_default(), f, scale, from as f32, row as f32, width as f32);
        }
        fframes::svgr!(<g>{fills(paths, 0.8)}</g>)
    }

    /// The whole exchange with its dock, `progress` of the way through the steps.
    pub fn draw<'a>(&self, f: Frame, progress: f32) -> Svgr<'a> {
        let s = self.at(progress);
        let scale = f.width / (self.m + self.n) as f32;
        let mut paths: BTreeMap<&'static str, String> = BTreeMap::new();
        for p in &s.pieces {
            sash(paths.entry(tint(p.letter)).or_default(), f, scale, p.up as f32, p.down as f32, p.width as f32);
        }
        let gold = paths.remove(GOLD).unwrap_or_default();
        let (dock, edge) = (f.x + self.m as f32 * scale, f.x + s.size as f32 * scale);
        let bar = |y: f32| {
            fframes::svgr!(<g>
                <rect x={f.x} y={y} width={(dock - f.x).max(0.5)} height="12" fill={GOLD} />
                <rect x={dock} y={y} width={(edge - dock).max(0.5)} height="12" fill={INK2} />
            </g>)
        };
        fframes::svgr!(<g>
            <path d={gold} fill={GOLD} fill-opacity="0.5" />
            {fills(paths, 0.8)}
            {bar(f.top - 14.0)}{bar(f.bottom + 2.0)}
            <path d={format!("M{edge:.1} {:.1}V{:.1}", f.top - 22.0, f.bottom + 22.0)} stroke={INK} stroke-width="3" />
        </g>)
    }
}

/// Six cool hues stand for the block's 87 letters: enough to tell neighbours apart.
fn tint(letter: u16) -> &'static str {
    match u8::try_from(letter) {
        Err(_) => GOLD,
        Ok(b'"' | b'\'' | b'\\' | b' ') => GREY,
        Ok(b':' | b',' | b'{' | b'}' | b'[' | b']' | b'/' | b'-' | b'=') => SLATE,
        Ok(b'0'..=b'9' | b'b' | b'p' | b'r') => VIOLET,
        Ok(b'a' | b'e' | b'i' | b'u' | b'y' | b'A'..=b'Z') => BLUE,
        Ok(b't' | b'n' | b'l' | b'd' | b'm') => SEA,
        Ok(_) => GREEN,
    }
}

fn sash(d: &mut String, f: Frame, scale: f32, up: f32, down: f32, width: f32) {
    let (a0, a1) = (f.x + up * scale, f.x + (up + width) * scale);
    let (b0, b1) = (f.x + down * scale, f.x + (down + width) * scale);
    let (t, b) = (f.top, f.bottom);
    let m = (t + b) / 2.0;
    let _ = write!(
        d,
        "M{a0:.2} {t}C{a0:.2} {m} {b0:.2} {m} {b0:.2} {b}L{b1:.2} {b}C{b1:.2} {m} {a1:.2} {m} {a1:.2} {t}Z"
    );
}

fn fills<'a>(paths: BTreeMap<&'static str, String>, opacity: f32) -> Vec<Svgr<'a>> {
    paths.into_iter().map(|(fill, d)| fframes::svgr!(<path d={d} fill={fill} fill-opacity={opacity} />)).collect()
}
