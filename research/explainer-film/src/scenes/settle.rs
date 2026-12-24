//! Words become bytes: copies that overlap, a count across a seam, the checksum; and both walks once more.

use crate::kit::act::Act;
use crate::kit::caption::Cue;
use crate::kit::frame::{SMALL, bracket, tag};
use crate::kit::lane::waits;
use crate::kit::line::{LineLook, LinePose};
use crate::kit::look::{Anchor, CELL, GOLD, HAIR, INK, INK2, PAPER, RED, hue, letter, mono, rich};
use crate::kit::rails::{post, tile};
use crate::kit::stage::World;
use crate::kit::time::{arrive, ease, lerp, linear, window};
use crate::kit::whole::WholeLook;
use fframes::Svgr;
use std::sync::Arc;

#[derive(Debug)]
pub struct Settle(pub Arc<World>);

const SECONDS: f32 = 24.0;

const CUES: &[Cue] = &[
    Cue {
        from: 0.4,
        to: 6.0,
        text: "A short word takes a 16-byte copy.\nThe next one covers the spare bytes.",
        say: "A short word is copied as a full sixteen bytes. The next copy covers the spare ones.",
    },
    Cue {
        from: 6.2,
        to: 11.7,
        text: "The last word is a count: two more of the letter before it.",
        say: "The last word is a count: two more exclamation marks. It belongs to the letter before it.",
    },
    Cue {
        from: 12.0,
        to: 16.0,
        text: "The finished text must have the stored checksum.",
        say: "A checksum of the finished text must equal the stored one. It does.",
    },
    Cue {
        from: 16.4,
        to: 23.7,
        text: "The same bytes, by another path:\n14 joins, then six waits instead of 33.",
        say: "Both decoders give the same bytes. One waited thirty-three times. The other made fourteen joins, and waited six times.",
    },
];

/// What a copy writes for every word that is not longer: `INLINE` in `src/open.rs`.
const COPY: usize = 16;
/// The walk leaves the text; six copies, each with its start and its length; the spare places go.
const BARE: (f32, f32) = (0.3, 0.8);
const COPIES: [(f32, f32); 6] = [(0.8, 2.05), (2.95, 1.0), (4.2, 0.4), (4.56, 0.38), (4.9, 0.36), (5.22, 0.36)];
const SPARE: (f32, f32) = (6.1, 6.35);
/// The row takes the size of the text; four equal bytes are counted; the count is reached, and opens.
const GROW: (f32, f32) = (6.35, 7.0);
const FOUR: (f32, f32) = (7.4, 8.0);
const NEXT: (f32, f32) = (8.5, 8.9);
const OPENS: (f32, f32) = (9.5, 10.35);
/// The checksum runs along the letters; then the tiles become text again.
const SUM: (f32, f32) = (12.6, 15.1);
const SET: (f32, f32) = (16.1, 16.7);
/// The text goes up, to make room for what each walk took.
const RISE: (f32, f32) = (16.2, 17.0);
/// Both walks, once more, one after the other: side by side they would look like a race. The joins come
/// before the hops.
const STEPS: (f32, f32) = (17.0, 19.3);
const JOINS: (f32, f32) = (19.5, 20.9);
const HOPS: (f32, f32) = (21.0, 22.4);
/// The share of waiting in a step and in a hop: drawn alike for all, because the scene counts and does not measure.
const WAIT: f32 = 0.4;
const GONE: f32 = 23.5;

/// The row of bytes while it is written: 48 places from margin to margin.
const BYTES: LinePose = LinePose { x: 96.0, col: 36.0, y: 540.0 };
/// Where a copy takes its full width, on its way down.
const HOVER: f32 = 410.0;
/// Width, height and letter of a tile: in the text at the top, in the row of bytes, in the finished text.
const TOP: [f32; 3] = [45.0, 54.0, 38.0];
const BYTE: [f32; 3] = [33.0, 46.0, 30.0];
const TEXT: [f32; 3] = [45.0, 54.0, 40.0];

impl Act for Settle {
    const NAME: &'static str = "Settle";
    const CHAPTER: Option<&'static str> = None;

    fn seconds(&self) -> f32 {
        SECONDS
    }

    fn cues(&self) -> &[Cue] {
        CUES
    }

    fn draw<'a>(&'a self, t: f32) -> Svgr<'a> {
        let drawn = if t < OPENS.0 {
            fframes::svgr!(<g>{self.places(t)}{self.line(t)}{self.copies(t)}{self.run(t)}</g>)
        } else {
            fframes::svgr!(<g>{self.text(t)}{self.run(t)}{self.checksum(t)}{self.paths(t)}</g>)
        };
        fframes::svgr!(<g>{tag(SMALL, ease(t, 0.2, 0.6))}{drawn}</g>)
    }
}

/// bzip2's CRC-32: most significant bit first, all ones at the start, inverted at the end.
fn crc32(text: &[u8]) -> u32 {
    !text.iter().fold(!0, |sum, &b| {
        (0..8).fold(sum ^ (u32::from(b) << 24), |s: u32, _| if s >> 31 == 1 { (s << 1) ^ 0x04C1_1DB7 } else { s << 1 })
    })
}

/// A checksum as the trace writes it.
fn hex(sum: u32) -> String {
    format!("{sum:08x}")
}

/// How far copy `i` is.
fn copy(i: usize, t: f32) -> f32 {
    let (start, long) = COPIES[i];
    linear(t, start, start + long)
}

/// How far copy `i` has landed on the row, and how much of the last copy's spare places it covers by then.
fn landed(i: usize, t: f32) -> (f32, f32) {
    let down = ease(copy(i, t), 0.62, 0.84);
    (down, ease(down, 0.6, 1.0))
}

/// A tile of the given width, height and letter size.
fn sized<'a>(x: f32, y: f32, [w, h, size]: [f32; 3], byte: u8) -> Svgr<'a> {
    tile(x, y, w, h, size, byte)
}

/// What copy `i` writes, `u` of the way through: the outline of its places and, over the first two, how many they are.
fn outlined<'a>(i: usize, u: f32, (x, y): (f32, f32), width: f32) -> Svgr<'a> {
    let end = x + COPY as f32 * BYTES.col;
    let size = (i < 2).then(|| bracket(x, end, y - 54.0, &format!("`{COPY}` bytes"), window(u, 0.5, 1.0, 0.1)));
    fframes::svgr!(<g>
        <rect x={x - 5.0} y={y - 32.0} width={width + 10.0} height="64" rx="7" fill="none" stroke={RED} stroke-width="4.5"
            opacity={window(u, 0.36, 0.97, 0.1)} />
        {size}
    </g>)
}

impl Settle {
    /// Where each word of the tour starts in the block, and its length.
    fn words(&self) -> Vec<(usize, usize)> {
        let o = &self.0.trace.mini.open;
        let mut at = 0;
        o.tour
            .iter()
            .map(|&(_, band)| {
                let len = o.bands[band].word.len();
                at += len;
                (at - len, len)
            })
            .collect()
    }

    /// The row of bytes at time `t`.
    fn row(&self, t: f32) -> LinePose {
        let (to, p) = (self.0.stage.whole.middle(), ease(t, GROW.0, GROW.1));
        LinePose { x: lerp(BYTES.x, to.x, p), col: lerp(BYTES.col, to.col, p), y: lerp(BYTES.y, to.y, p) }
    }

    /// The text at the top: first its walk goes, then word after word.
    fn line<'a>(&'a self, t: f32) -> Svgr<'a> {
        let s = &self.0.stage;
        if t < BARE.1 {
            let p = 1.0 - ease(t, BARE.0, BARE.1);
            return s.text.draw(s.pose, LineLook { above: p, numbers: p, stop: &|_| p, ..LineLook::FULL });
        }
        let y = s.pose.y;
        let mut left: Vec<Svgr<'a>> = Vec::new();
        for (_, &(at, len)) in self.words().iter().enumerate().filter(|(i, _)| copy(*i, t) <= 0.0) {
            for (k, &b) in s.text.letters.iter().enumerate().skip(at).take(len) {
                left.push(letter(s.pose.at(k) + s.pose.col / 2.0, y, TOP[2], hue(b), b));
            }
            left.push(post(s.pose.at(at), y - 38.0, y + 38.0, 1.0));
        }
        let (end, shown) = (s.pose.at(s.text.len()), 1.0 - ease(t, BARE.1, BARE.1 + 0.3));
        fframes::svgr!(<g>
            {left}
            <rect x={end - 3.0} y={y - 38.0} width="6" height="76" fill="none" stroke={GOLD} stroke-width="2" opacity={shown} />
        </g>)
    }

    /// The places for the bytes, and the write mark: it moves on by a word's length, not by a copy's.
    fn places<'a>(&'a self, t: f32) -> Svgr<'a> {
        if t >= SPARE.1 {
            return Svgr::empty();
        }
        let places: Vec<Svgr<'a>> = (0..self.0.stage.text.len() + COPY - 1)
            .map(|k| {
                let shown = ease(t, 0.3 + 0.007 * k as f32, 0.6 + 0.007 * k as f32);
                fframes::svgr!(<rect x={BYTES.at(k)} y={BYTES.y - 24.0} width={BYTES.col} height="48" fill={CELL}
                    stroke={HAIR} stroke-width="1.6" opacity={shown} />)
            })
            .collect();
        let at: f32 = self.words().iter().enumerate().map(|(i, w)| w.1 as f32 * ease(copy(i, t), 0.86, 1.0)).sum();
        let (x, shown) = (BYTES.x + at * BYTES.col, ease(t, 0.6, 0.85));
        fframes::svgr!(<g opacity={1.0 - ease(t, SPARE.0, SPARE.1)}>
            {places}
            <rect x={x - 3.0} y={BYTES.y - 46.0} width="6" height="92" fill={RED} opacity={shown} />
        </g>)
    }

    /// Six copies of sixteen bytes. Each starts where the last word ended, on the spare places of the last copy.
    fn copies<'a>(&'a self, t: f32) -> Svgr<'a> {
        let s = &self.0.stage;
        let (row, grown) = (self.row(t), ease(t, GROW.0, GROW.1));
        let mut each: Vec<Svgr<'a>> = Vec::new();
        for (i, &(at, len)) in self.words().iter().enumerate().filter(|(i, _)| copy(*i, t) > 0.0) {
            let u = copy(i, t);
            let (go, wide) = (ease(u, 0.0, 0.42), ease(u, 0.34, 0.58));
            let y = lerp(lerp(s.pose.y, HOVER, go), row.y, landed(i, t).0);
            let covered = if i + 1 < COPIES.len() { landed(i + 1, t).1 } else { ease(t, SPARE.0, SPARE.1) };
            if wide > 0.0 && covered < 1.0 {
                let spare: Vec<Svgr<'a>> = (at + len..at + COPY)
                    .map(|k| {
                        let x = lerp(row.at(at + len - 1), row.at(k), wide);
                        fframes::svgr!(<rect x={x + 1.8} y={y - 22.0} width={row.col - 3.6} height="44" rx="3" fill={PAPER}
                            stroke={INK2} stroke-width="1.8" stroke-dasharray="5 4" />)
                    })
                    .collect();
                each.push(fframes::svgr!(<g opacity={1.0 - covered}>{spare}</g>));
            }
            let size: [f32; 3] = std::array::from_fn(|j| lerp(lerp(TOP[j], BYTE[j], go), TEXT[j], grown));
            let solid = ease(u, 0.0, 0.14);
            for (k, &b) in s.text.letters.iter().enumerate().skip(at).take(len) {
                let x = lerp(s.pose.at(k) + s.pose.col / 2.0, row.at(k) + row.col / 2.0, go);
                each.push(fframes::svgr!(<g>
                    {(solid < 1.0).then(|| letter(x, y, size[2], hue(b), b))}
                    <g opacity={solid}>{sized(x, y, size, b)}</g>
                </g>));
            }
            let half = lerp(lerp(38.0, 31.0, go), 36.0, grown);
            each.push(post(lerp(s.pose.at(at), row.at(at), go), y - half, y + half, 1.0));
            each.push(outlined(i, u, (row.at(at), y), lerp(len as f32, COPY as f32, wide) * row.col));
        }
        let (_, len) = self.words()[0];
        let spare = (BYTES.at(len) + BYTES.at(COPY)) / 2.0;
        let label = format!("`{}` spare", COPY - len);
        fframes::svgr!(<g>
            {each}
            <g opacity={window(t, 2.45, 3.8, 0.25)}>{rich(spare, BYTES.y + 72.0, 36.0, Anchor::Middle, &label)}</g>
        </g>)
    }

    /// After four equal bytes the next one is a count. It stands in another word, and the run goes on.
    fn run<'a>(&'a self, t: f32) -> Svgr<'a> {
        let shown = window(t, FOUR.0 - 0.35, 11.8, 0.35);
        if shown <= 0.0 {
            return Svgr::empty();
        }
        let s = &self.0.stage;
        let run = &self.0.trace.mini.rle1[0];
        let p = s.whole.middle();
        let open = ease(t, OPENS.0, OPENS.1);
        let counted = 4.0 * linear(t, FOUR.0, FOUR.1);
        // Around the bytes counted so far, then the count, then what it stands for
        let long = counted + ease(t, NEXT.0, NEXT.1) + (run.length - 5) as f32 * open;
        let outline = (long > 0.0).then(|| {
            fframes::svgr!(<rect x={p.at(run.block_at) - 5.0} y={p.y - 42.0} width={long * p.col + 10.0} height="84" rx="8"
                fill="none" stroke={RED} stroke-width="4.5" />)
        });
        let numbers: Vec<Svgr<'a>> = (0..run.length)
            .map(|k| {
                let on = if k < 4 { ease(counted, k as f32 + 0.5, k as f32 + 1.0) } else { ease(open, 0.5, 1.0) };
                let x = p.at(run.block_at + k) + p.col / 2.0;
                let number = mono(x, p.y + 78.0, 32.0, true, INK, Anchor::Middle, (k + 1).to_string());
                fframes::svgr!(<g opacity={on}>{number}</g>)
            })
            .collect();
        let whole = |n: usize, of: &str, on: f32| bracket(p.at(0), p.at(n), 446.0, &format!("`{n}` {of}"), on);
        fframes::svgr!(<g opacity={shown}>
            {outline}{numbers}
            {whole(s.text.len(), "bytes of the block", 1.0 - ease(t, OPENS.0, OPENS.0 + 0.3))}
            {whole(s.whole.letters.len(), "letters of the text", ease(t, OPENS.1, OPENS.1 + 0.3))}
        </g>)
    }

    /// The finished text: as tiles while the count opens and the checksum runs, then as letters between both walks.
    fn text<'a>(&'a self, t: f32) -> Svgr<'a> {
        let w = &self.0.stage.whole;
        let p = LinePose { y: lerp(w.middle().y, w.raised().y, ease(t, RISE.0, RISE.1)), ..w.middle() };
        let middle = |k: usize| p.at(k) + p.col / 2.0;
        let run = &self.0.trace.mini.rle1[0];
        let count = run.block_at + 4;
        let open = ease(t, OPENS.0, OPENS.1);
        let mut tiles: Vec<Svgr<'a>> = Vec::new();
        for (k, &b) in w.letters.iter().enumerate() {
            // What the count stands for comes out of its place
            let x = if k > count { lerp(middle(count), middle(k), open) } else { middle(k) };
            tiles.push(sized(x, p.y, TEXT, b));
        }
        let shut = 1.0 - ease(open, 0.0, 0.3);
        tiles.push(fframes::svgr!(<g opacity={shut}>{sized(middle(count), p.y, TEXT, run.count)}</g>));
        tiles.extend(w.hops[..w.hops.len() - 1].iter().map(|&k| post(p.at(k), p.y - 36.0, p.y + 36.0, 1.0)));
        let walks = (open >= 1.0).then(|| {
            // Each walker stands at the start before it sets out
            let dots = |(from, to): (f32, f32)| window(t, from - 0.4, to + 0.5, 0.3);
            let ready = |done: f32, dots: f32| if dots > 0.0 { done.max(0.001) } else { done };
            let (up, down) = (dots(STEPS), dots(HOPS));
            let none = WholeLook { letters: 0.0, ..WholeLook::LETTERS };
            fframes::svgr!(<g>
                {w.draw(p, WholeLook { above: ready(self.steps(t).0, up), dots: up, ..none })}
                {w.draw(p, WholeLook { below: ready(self.hops(t).0, down), dots: down, ..none })}
                {w.draw(p, WholeLook { posts: 1.0, ..WholeLook::LETTERS })}
            </g>)
        });
        fframes::svgr!(<g>{walks}<g opacity={1.0 - ease(t, SET.0, SET.1)}>{tiles}</g></g>)
    }

    /// The checksum of the letters so far, below the last of them. The stored one stands where it will end.
    fn checksum<'a>(&'a self, t: f32) -> Svgr<'a> {
        let shown = window(t, 11.9, 16.3, 0.4);
        if shown <= 0.0 {
            return Svgr::empty();
        }
        let w = &self.0.stage.whole;
        let p = w.middle();
        let n = w.letters.len();
        // The first letters slowly, the others faster and faster
        let read = n as f32 * linear(t, SUM.0, SUM.1).powf(1.7);
        let head = p.x + read * p.col;
        let stored = p.at(n) - 100.0;
        let x = head.clamp(p.x + 272.0, stored);
        let value = |x: f32, y: f32, name: &str, sum: String| {
            fframes::svgr!(<g>
                {rich(x - 116.0, y, 38.0, Anchor::End, name)}
                {mono(x, y, 42.0, true, INK, Anchor::Middle, sum)}
            </g>)
        };
        let mark = window(t, SUM.0 - 0.3, SUM.1 + 0.4, 0.3);
        fframes::svgr!(<g opacity={shown}>
            <rect x={p.x} y={p.y + 42.0} width={(head - p.x).max(0.5)} height="5" fill={INK} />
            <rect x={head - 3.0} y={p.y - 46.0} width="6" height="93" fill={RED} opacity={mark} />
            {value(x, p.y + 104.0, "computed", hex(crc32(&w.letters[..read as usize])))}
            {value(stored, p.y + 170.0, "stored", self.0.trace.mini.crc.clone())}
            <g opacity={arrive(t, SUM.1, SUM.1 + 0.25)}>
                <path d={format!("M{x0:.1} {:.1}h34m-34 13h34", p.y + 116.0, x0 = p.at(n) + 22.0)} stroke={INK} stroke-width="5" />
            </g>
        </g>)
    }

    /// The ordinary walk: steps made so far, the next one's arc under way; and how much of its wait is over.
    fn steps(&self, t: f32) -> (f32, f32) {
        let n = self.0.stage.whole.steps.len() - 1;
        waited(n as f32 * linear(t, STEPS.0, STEPS.1))
    }

    /// The same for the hops, when the joins are done.
    fn hops(&self, t: f32) -> (f32, f32) {
        let n = self.0.stage.whole.hops.len() - 1;
        waited(n as f32 * linear(t, HOPS.0, HOPS.1))
    }

    /// What each path took: above, the steps with their waits; below, the joins, then the hops with their waits.
    fn paths<'a>(&'a self, t: f32) -> Svgr<'a> {
        let shown = window(t, STEPS.0 - 0.4, GONE, 0.4);
        if shown <= 0.0 {
            return Svgr::empty();
        }
        let w = &self.0.stage.whole;
        let p = w.raised();
        // A wait of one length for each step and each hop, where it sets out
        let boxes = |stops: &[usize], over: f32, y: f32| -> Vec<Svgr<'a>> {
            let each = stops[..stops.len() - 1].iter().enumerate();
            each.map(|(k, &at)| waits(p.at(at), p.at(at) + p.col * (over - k as f32).clamp(0.0, 1.0), y, 30.0)).collect()
        };
        let joins = &self.0.trace.mini.open.steps;
        let joined = joins.len() as f32 * linear(t, JOINS.0, JOINS.1);
        let floor = p.y + 306.0;
        let marks: Vec<Svgr<'a>> = joins
            .iter()
            .enumerate()
            .filter(|(i, _)| joined > *i as f32)
            .map(|(i, join)| {
                let x = p.at(i);
                let row = |y: f32| fframes::svgr!(<rect x={x + 4.0} y={y} width={p.col - 8.0} height="13" rx="2" fill={INK2} />);
                let rows: Vec<Svgr<'a>> = (1..=join.rows).map(|r| row(floor - 15.0 * r as f32)).collect();
                fframes::svgr!(<g opacity={arrive(joined, i as f32, i as f32 + 1.0)}>
                    {rows}<rect x={x + 4.0} y={floor} width={p.col - 8.0} height="4" fill={INK} />
                </g>)
            })
            .collect();
        let above = format!("`{}` steps, one after another", w.steps.len() - 1);
        let below = format!("`{}` joins, then `{}` hops", joins.len(), w.hops.len() - 1);
        fframes::svgr!(<g opacity={shown}>
            {boxes(&w.steps, self.steps(t).1, p.y - 116.0)}{boxes(&w.hops, self.hops(t).1, p.y + 148.0)}{marks}
            {rich(p.x, p.y - 138.0, 38.0, Anchor::Start, &above)}
            <g opacity={ease(t, JOINS.0 - 0.2, JOINS.0 + 0.2)}>
                {rich(p.at(joins.len()) + 24.0, floor + 2.0, 38.0, Anchor::Start, &below)}
            </g>
        </g>)
    }
}

/// A walk `x` steps long: each step first waits, then goes. Steps gone, and waits over.
fn waited(x: f32) -> (f32, f32) {
    let (whole, part) = (x.floor(), x.fract());
    (whole + ease(part, WAIT, 1.0), whole + linear(part, 0.0, WAIT))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trace::Trace;

    #[test]
    fn the_checksum_is_the_stored_one() {
        let mini = Trace::load().mini;
        assert_eq!(hex(crc32(mini.text.as_bytes())), mini.crc);
    }

    #[test]
    fn the_words_are_the_block_and_the_block_is_the_text() {
        let settle = Settle(World::new(Trace::load()));
        let mini = &settle.0.trace.mini;
        let words: Vec<u8> = mini.open.tour.iter().flat_map(|&(_, band)| mini.open.bands[band].word.clone()).collect();
        assert_eq!(words, mini.block);
        assert_eq!(settle.words().iter().map(|w| w.1).sum::<usize>(), mini.n);
        assert!(settle.words().iter().all(|w| w.1 <= COPY));
        let mut text = Vec::new();
        let mut equal = 0;
        for &b in &mini.block {
            if equal == 4 {
                let last = *text.last().expect("four bytes went before");
                text.extend(std::iter::repeat_n(last, b as usize));
                equal = 0;
            } else {
                equal = if text.last() == Some(&b) { equal + 1 } else { 1 };
                text.push(b);
            }
        }
        assert_eq!(text, mini.text.as_bytes());
    }
}
