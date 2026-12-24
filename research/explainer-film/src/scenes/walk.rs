//! The conventional inverse: sort the column again, then follow it from row 14.

use crate::kit::act::Act;
use crate::kit::caption::{Cue, FADE as FADE_IN};
use crate::kit::exchange::Standing;
use crate::kit::frame::{SMALL, heading, tag};
use crate::kit::line::LineLook;
use crate::kit::look::{Anchor, CAPTION, CELL, HAIR, INK, INK2, PAPER, RED, hue, letter, mono, rich};
use crate::kit::rails::{Rails, tile};
use crate::kit::ribbon::{Point, curve, stroke};
use crate::kit::stage::World;
use crate::kit::time::{arrive, ease, lerp, linear, window};
use crate::kit::weave::WeaveLook;
use crate::trace::Miniature;
use fframes::Svgr;
use std::sync::Arc;

#[derive(Debug)]
pub struct Walk(pub Arc<World>);

const SECONDS: f32 = 35.5;

const CUES: &[Cue] = &[
    Cue {
        from: 0.5,
        to: 5.0,
        text: "Sort these letters. Equal letters keep their order.",
        say: "Sort the column's letters once more and you have the first letter of every row. Equal letters keep their order.",
    },
    Cue {
        from: 6.0,
        to: 10.1,
        text: "These rows end in `b`, and are in order.",
        say: "These three rows end in b. Where they first differ decides their order.",
    },
    Cue {
        from: 10.4,
        to: 14.5,
        text: "Put `b` in front: the same letters still decide.",
        say: "Put the b in front, and the same letters still decide. So they stay in order.",
    },
    Cue {
        from: 15.7,
        to: 20.7,
        text: "Start at row 14. Follow the line down, and write the letter.",
        say: "Start at row fourteen, the text's own row. Follow its line down to the same letter.",
    },
    Cue {
        from: 21.2,
        to: 25.2,
        text: "Straight above stands the next letter of the text.",
        say: "Above each letter stands the one that follows it in the text. Go straight up, and down the next line. Every step writes one letter.",
    },
    Cue {
        from: 31.1,
        to: 35.3,
        text: "33 steps write all 33 bytes, in order.",
        say: "Thirty-three steps visit every row once, and write the text in reading order.",
    },
];

/// The copies rise to their sorted places, and how long one of them is on its way.
const SORT: (f32, f32) = (0.6, 5.1);
const RISE: f32 = 0.95;

/// The letter whose three rows show why equal letters keep their order.
const LETTER: u8 = b'b';
/// The other lines step back, and come back.
const ASIDE: (f32, f32) = (6.0, 6.6);
const RETURN: (f32, f32) = (14.4, 15.0);
/// The strips come out of their tiles, the last letter of each goes to the front, and that letter
/// goes on to its upper cell.
const COME: f32 = 6.2;
const LATER: f32 = 0.14;
const TURN: [(f32, f32); 3] = [(10.7, 11.55), (11.5, 12.2), (11.5, 12.2)];
const LEAVE: f32 = 13.85;

/// The start: row 14 is outlined, the walker appears.
const START: f32 = 15.7;
/// The trail fades, and the lines are as bright as before.
const FADE: (f32, f32) = (33.2, 34.3);

/// One step of the walk: down the line, the letter's flight to the text, and straight up.
#[derive(Debug, Clone, Copy)]
struct Step {
    down: (f32, f32),
    write: (f32, f32),
    up: (f32, f32),
}

/// The first three, each part by itself, then with fewer pauses.
const SLOW: [Step; 3] = [
    Step { down: (16.8, 18.3), write: (18.7, 19.9), up: (21.2, 21.7) },
    Step { down: (21.7, 22.4), write: (22.4, 23.1), up: (22.75, 23.15) },
    Step { down: (23.15, 23.75), write: (23.75, 24.45), up: (25.9, 26.15) },
];
/// The other thirty.
const FAST: (f32, f32) = (26.15, 30.7);
/// Where their number ends and "steps" begins, and how far to the left the last caption has the same
/// two words: measured in the caption's type.
const COUNT: (f32, f32) = (930.0, 941.3);
const ASIDE_BY: f32 = 276.8;

fn steps(n: usize) -> Vec<Step> {
    // Each a little shorter than the one before, down to a tenth of a second; the last one takes its time
    let count = n - SLOW.len();
    let mut lengths: Vec<f32> = (0..count).map(|i| (0.36 * 0.92_f32.powi(i as i32)).max(0.1)).collect();
    lengths[count - 1] = 0.36;
    let scale = (FAST.1 - FAST.0) / lengths.iter().sum::<f32>();
    let mut all = SLOW.to_vec();
    let mut at = FAST.0;
    for d in lengths.iter().map(|d| d * scale) {
        let (touch, end) = (at + 0.72 * d, at + d);
        all.push(Step { down: (at, touch), write: (touch, touch + (2.4 * d).clamp(0.4, 0.55)), up: (touch, end) });
        at = end;
    }
    all
}

impl Act for Walk {
    const NAME: &'static str = "Walk";
    const CHAPTER: Option<&'static str> = Some("The ordinary way back");

    fn seconds(&self) -> f32 {
        SECONDS
    }

    fn cues(&self) -> &[Cue] {
        CUES
    }

    fn draw<'a>(&'a self, t: f32) -> Svgr<'a> {
        fframes::svgr!(<g>
            {heading(t, "The ordinary way back")}{tag(SMALL, 1.0)}
            {self.diagram(t)}
            {self.rising(t)}
            {self.strips(t)}
            {self.walk(t)}
        </g>)
    }
}

impl Walk {
    /// Both rails, and the lines that are drawn so far.
    fn diagram<'a>(&'a self, t: f32) -> Svgr<'a> {
        let s = &self.0.stage;
        let w = &s.weave;
        let set_out = departures(&w.first);
        let aside = ease(t, ASIDE.0, ASIDE.1) * (1.0 - ease(t, RETURN.0, RETURN.1));
        let under = ease(t, START, START + 0.7) * (1.0 - ease(t, FADE.0, FADE.1));
        let light = |row: usize| {
            let alone = if w.first[row] == LETTER { 1.0 } else { lerp(1.0, 0.13, aside) };
            alone * lerp(1.0, 0.42, under)
        };
        let look = WeaveLook {
            line: &|row| f32::from(t >= set_out[row] + RISE),
            light: &light,
            upper: f32::from(t >= SORT.1),
            ..WeaveLook::LINES
        };
        w.draw(&s.plain, look)
    }

    /// A copy of each tile on its way up. Its way stays behind as its line; it becomes the upper cell.
    fn rising<'a>(&'a self, t: f32) -> Svgr<'a> {
        if t <= SORT.0 || t >= SORT.1 + 0.3 {
            return Svgr::empty();
        }
        let s = &self.0.stage;
        let (w, r) = (&s.weave, &s.plain);
        let (mut lines, mut cells, mut copies) = (Vec::new(), Vec::new(), Vec::new());
        for (row, start) in departures(&w.first).into_iter().enumerate().filter(|&(_, start)| t > start) {
            let p = ease(t, start, start + RISE);
            let (top, foot) = w.ends(r, row, 0.0);
            let ((x, y), drawn) = climb(r, (top, foot), p);
            let byte = w.first[row];
            if p < 1.0 && drawn > 0.0 {
                let d = stroke(|q| curve(top, foot, q), 1.0 - drawn, 1.0, &[]);
                lines.push(fframes::svgr!(<path d={d} fill="none" stroke={hue(byte)} stroke-width="3" />));
            }
            if p >= 1.0 {
                cells.push(r.socket(top.0, byte, false));
            }
            let solid = 1.0 - ease(t, start + RISE, start + RISE + 0.3);
            if solid > 0.0 {
                let height = lerp(r.tile - 2.0, r.head, ease(p, 0.6, 1.0));
                copies.push(fframes::svgr!(<g opacity={solid}>{flying((x, y), r.tile_w(), height, r.letter(), byte)}</g>));
            }
        }
        fframes::svgr!(<g>{lines}{cells}{copies}</g>)
    }
}

/// When the copy for each upper cell sets out: in sorted order, with a breath before each new letter.
fn departures(first: &[u8]) -> Vec<f32> {
    let mut at = vec![0.0];
    for f in 1..first.len() {
        let gap = if first[f] == first[f - 1] { 1.0 } else { 3.0 };
        at.push(at[f - 1] + gap * lerp(1.0, 0.45, f as f32 / first.len() as f32));
    }
    let scale = (SORT.1 - SORT.0 - RISE) / at[at.len() - 1];
    at.iter().map(|a| SORT.0 + a * scale).collect()
}

/// A copy's way from its tile up its line into the upper cell: where it is, and how much of the line is drawn.
pub(super) fn climb(r: &Rails, (top, foot): (Point, Point), p: f32) -> (Point, f32) {
    // At both ends a line runs upright, one and a half times its height for a unit of its parameter
    let speed = 1.5 * (foot.1 - top.1);
    let (below, above) = (r.tile / 2.0 / speed, r.head / 2.0 / speed);
    let drawn = p * (below + 1.0 + above) - below;
    let at = if drawn < 0.0 {
        (foot.0, foot.1 - drawn * speed)
    } else if drawn > 1.0 {
        (top.0, top.1 - (drawn - 1.0) * speed)
    } else {
        curve(top, foot, 1.0 - drawn)
    };
    (at, drawn.clamp(0.0, 1.0))
}

/// A tile in flight: a thin edge of paper keeps it apart from what it passes.
pub(super) fn flying<'a>((x, y): Point, w: f32, h: f32, size: f32, byte: u8) -> Svgr<'a> {
    fframes::svgr!(<g>
        <rect x={x - w / 2.0 - 2.0} y={y - h / 2.0 - 2.0} width={w + 4.0} height={h + 4.0} rx="4" fill={PAPER} />
        {tile(x, y, w, h, size, byte)}
    </g>)
}

/// Where the strips lie: the left edge of the first letter, the letters' pitch, the middle strip and the next.
const PITCH: f32 = 32.0;
const LEFT: f32 = 146.0;
const MIDDLE: f32 = 588.0;
const APART: f32 = 78.0;

/// Centre of place `j` on a strip.
fn place(j: f32) -> f32 {
    LEFT + (j + 0.5) * PITCH
}

/// Where the letter of place `j` is while the strip's last letter is at place `at`: it moves one
/// place on as that letter passes it.
fn shifted(j: usize, at: f32) -> f32 {
    place(j as f32 + (j as f32 + 1.0 - at).clamp(0.0, 1.0))
}

/// The height of strip `i`.
fn strip_at(i: usize) -> f32 {
    MIDDLE + (i as f32 - 1.0) * APART
}

/// How far the copy of the tile is on its way to strip `i`.
fn come(t: f32, i: usize) -> f32 {
    ease(t, COME + LATER * i as f32, COME + LATER * i as f32 + 0.75)
}

/// The text of a row: the block, read round from the letter that the row stands before.
fn reading(t: &Miniature, row: usize) -> Vec<u8> {
    let k = t.walk.iter().position(|&r| r == row).expect("the walk visits every row");
    [&t.block[k..], &t.block[..k]].concat()
}

impl Walk {
    /// Three neighbouring rows that end in the same letter, as strips of paper. The letter goes from
    /// the end to the front of each, and they are three neighbouring rows again.
    fn strips<'a>(&'a self, t: f32) -> Svgr<'a> {
        if t <= ASIDE.0 || t >= RETURN.1 {
            return Svgr::empty();
        }
        let m = &self.0.trace.mini;
        let r = &self.0.stage.plain;
        let rows: Vec<usize> = (0..m.n).filter(|&r| m.last[r] == LETTER).collect();
        let papers: Vec<Svgr<'a>> = rows.iter().enumerate().map(|(i, &row)| self.paper(t, i, row)).collect();
        let movers: Vec<Svgr<'a>> = rows.iter().enumerate().map(|(i, &row)| self.mover(t, i, row)).collect();
        let around = |row: usize, y: f32, high: f32, shown: f32| {
            let (x, wide) = (r.row(row) - 3.0, rows.len() as f32 * r.col + 6.0);
            fframes::svgr!(<rect x={x} y={y} width={wide} height={high} rx="7" fill="none" stroke={RED} stroke-width="5"
                opacity={shown} />)
        };
        fframes::svgr!(<g>
            {papers}{movers}{self.decided(t, &rows)}
            {around(rows[0], r.lower_edge(1) - 6.0, r.tile + 12.0, window(t, ASIDE.0 + 0.2, TURN[0].0 + 0.3, 0.4))}
            {around(m.lf[rows[0]], r.top - r.head / 2.0 - 7.0, r.head + 14.0, window(t, LEAVE + 0.65, LEAVE + 1.25, 0.3))}
        </g>)
    }

    /// Strip `i`: the letters of a row, and the row's number.
    fn paper<'a>(&'a self, t: f32, i: usize, row: usize) -> Svgr<'a> {
        let m = &self.0.trace.mini;
        let word = reading(m, row);
        let end = (word.len() - 1) as f32;
        let y = strip_at(i);
        let start = COME + 0.5 + LATER * i as f32;
        let (open, close) = (ease(t, start, start + 0.85), ease(t, LEAVE, LEAVE + 0.5));

        // The paper is pulled out to the left of its last letter, and in the end drawn in to the first
        let left = lerp(place(end) - PITCH / 2.0, LEFT - 8.0, open);
        let right = lerp(place(end) + PITCH / 2.0 + 8.0, place(0.0) + PITCH / 2.0, close);
        let at = end * (1.0 - ease(t, TURN[i].0, TURN[i].1));
        let letters: Vec<Svgr<'a>> = (0..word.len() - 1)
            .filter_map(|j| {
                let x = shifted(j, at);
                let seen = linear(x, left + 4.0, left + 26.0) * (1.0 - linear(x, right - 26.0, right - 4.0));
                (seen > 0.0).then(|| fframes::svgr!(<g opacity={seen}>{letter(x, y, 31.0, hue(word[j]), word[j])}</g>))
            })
            .collect();

        // They become three other rows, together, when every last letter has arrived in front
        let number = |r: usize, shown: f32| {
            let text = mono(left - 26.0, y + 12.0, 34.0, true, INK, Anchor::Middle, r.to_string());
            fframes::svgr!(<g opacity={shown}>{text}</g>)
        };
        let turned = TURN[TURN.len() - 1].1;
        let before = linear(open, 0.05, 0.3) * (1.0 - ease(t, turned - 0.25, turned - 0.05));
        let after = ease(t, turned, turned + 0.25) * (1.0 - linear(close, 0.4, 0.9));
        fframes::svgr!(<g>
            <g opacity={linear(come(t, i), 0.7, 1.0) * (1.0 - linear(close, 0.8, 1.0))}>
                <rect x={left} y={y - 30.0} width={right - left} height="60" fill={CELL} stroke={HAIR} stroke-width="1.6" />
                {letters}
            </g>
            {number(row, before)}{number(m.lf[row], after)}
        </g>)
    }

    /// The last letter of strip `i`: a copy of the row's tile, then the strip's first letter, and in the
    /// end the upper cell of the row that the strip has become.
    fn mover<'a>(&'a self, t: f32, i: usize, row: usize) -> Svgr<'a> {
        let m = &self.0.trace.mini;
        let r = &self.0.stage.plain;
        let y = strip_at(i);
        let (come, turn) = (come(t, i), ease(t, TURN[i].0, TURN[i].1));
        let (go, solid) = (ease(t, LEAVE + 0.25, LEAVE + 0.95), 1.0 - ease(t, LEAVE + 0.95, LEAVE + 1.2));
        if come <= 0.0 || solid <= 0.0 {
            return Svgr::empty();
        }
        let (tile, cell) = (r.row(row) + r.col / 2.0, r.row(m.lf[row]) + r.col / 2.0);
        let (x, high) = if go > 0.0 {
            curve((cell, r.top), (place(0.0), y), 1.0 - go)
        } else {
            let end = place((m.n - 1) as f32);
            (lerp(lerp(tile, end, come), place(0.0), turn), lerp(r.floor - r.tile / 2.0, y, come))
        };
        let small = come * (1.0 - go);
        let (w, h) = (lerp(r.tile_w(), 26.0, small), lerp(lerp(r.tile - 2.0, 46.0, come), r.head, go));
        let copy = flying((x, high), w, h, lerp(r.letter(), 31.0, small), LETTER);
        fframes::svgr!(<g>
            <g opacity={solid}>{copy}</g>
            <rect x={x - w / 2.0 - 3.5} y={high - h / 2.0 - 3.5} width={w + 7.0} height={h + 7.0} rx="6" fill="none"
                stroke={RED} stroke-width="4.5" opacity={window(t, COME + 1.4, LEAVE + 0.4, 0.3)} />
        </g>)
    }

    /// Where two neighbouring strips first differ: these letters decide their order, before and after.
    fn decided<'a>(&'a self, t: f32, rows: &[usize]) -> Svgr<'a> {
        let m = &self.0.trace.mini;
        let shown = window(t, COME + 1.6, LEAVE + 0.1, 0.35);
        let each: Vec<Svgr<'a>> = rows
            .windows(2)
            .enumerate()
            .map(|(i, pair)| {
                let (a, b) = (reading(m, pair[0]), reading(m, pair[1]));
                let j = (0..m.n).find(|&j| a[j] != b[j]).expect("no two rows are the same");
                let end = (m.n - 1) as f32;
                let x = |i: usize| shifted(j, end * (1.0 - ease(t, TURN[i].0, TURN[i].1)));
                let (x0, x1) = (x(i), x(i + 1));
                let (y0, y1) = (strip_at(i), strip_at(i + 1));
                let d = format!("M{x0:.1} {:.1}L{x1:.1} {:.1}", y0 + 24.0, y1 - 24.0);
                let ring = |x: f32, y: f32| fframes::svgr!(<rect x={x - 14.0} y={y - 24.0} width="28" height="48" rx="6" />);
                // The first pair says what the rings are about
                let named = (i == 0).then(|| {
                    fframes::svgr!(<g>
                        <path d={format!("M{x0:.1} {:.1}V{:.1}", y0 - 42.0, y0 - 24.0)} />
                        <g stroke="none">{rich(x0, y0 - 54.0, 36.0, Anchor::Middle, "first difference")}</g>
                    </g>)
                });
                fframes::svgr!(<g>{ring(x0, y0)}{ring(x1, y1)}<path d={d} />{named}</g>)
            })
            .collect();
        fframes::svgr!(<g fill="none" stroke={INK} stroke-width="2.6" opacity={shown}>{each}</g>)
    }

    /// The walk from row 14: the walker with its trail, and the text it writes.
    fn walk<'a>(&'a self, t: f32) -> Svgr<'a> {
        if t <= START {
            return Svgr::empty();
        }
        let s = &self.0.stage;
        let n = s.text.len();
        let steps = steps(n);
        let written = steps.iter().take_while(|q| t >= q.write.1).count();
        let line = LineLook { letters: written as f32, gold: 0.0, numbers: 0.0, ..LineLook::FULL };

        // How far the walker is: three quarters of a step go down, one goes up
        let k = steps.iter().take_while(|q| t >= q.down.0).count().max(1) - 1;
        let hops = k as f32 + 0.75 * ease(t, steps[k].down.0, steps[k].down.1) + 0.25 * ease(t, steps[k].up.0, steps[k].up.1);
        let copies: Vec<Svgr<'a>> = (0..n).map(|k| self.written(t, k, steps[k])).collect();
        fframes::svgr!(<g>
            <g opacity={ease(t, SLOW[0].write.0, SLOW[0].write.0 + 0.4)}>{s.text.draw(s.pose, line)}</g>
            {self.now(t, &steps)}
            {self.trail(t, hops)}
            {counted(t, hops)}
            {copies}
        </g>)
    }

    /// The way so far, with the walker at its head: the last steps in full ink, the older ones quieter.
    fn trail<'a>(&'a self, t: f32, hops: f32) -> Svgr<'a> {
        let s = &self.0.stage;
        let shown = arrive(t, START + 0.6, START + 0.9) * (1.0 - ease(t, FADE.0, FADE.1));
        let quiet = (hops - 3.0 * (1.0 - ease(t, FAST.1, FAST.1 + 0.6))).max(0.0);
        let older = (quiet > 0.0).then(|| {
            let (d, _) = s.weave.walked(&s.plain, 0.0, quiet);
            fframes::svgr!(<path d={d} fill="none" stroke={INK} stroke-width="2.6" stroke-linejoin="round" opacity="0.35" />)
        });
        fframes::svgr!(<g opacity={shown}>
            {older}
            {s.weave.trail(&s.plain, quiet.min(hops.max(0.001) - 0.001), hops.max(0.001), 1.0)}
        </g>)
    }

    /// The letter that step `k` writes: a copy of its tile flies to its place in the text. The arc over
    /// it and the stop after it are drawn as it lands.
    fn written<'a>(&'a self, t: f32, k: usize, step: Step) -> Svgr<'a> {
        let s = &self.0.stage;
        let (a, b) = step.write;
        let solid = 1.0 - ease(t, b + 0.1, b + 0.45);
        if t <= a || solid <= 0.0 {
            return Svgr::empty();
        }
        let row = s.weave.psi[s.weave.walk[k]];
        let from = Standing { at: k, slot: s.plain.slots + row, high: 0, rank: 0 };
        let copy = s.copied(&s.plain, &from, linear(t, a, b));
        let near = linear(t, b - 0.35 * (b - a), b);
        let arc = stroke(|u| s.text.above_at(s.pose, k as f32 + u * 0.9999), 0.0, linear(near, 0.0, 0.7).max(0.001), &[]);
        let stop = (k + 1 < s.text.len() && near > 0.7).then(|| {
            let half = (25.0 * linear(near, 0.7, 1.0)).max(0.5);
            fframes::svgr!(<rect x={s.pose.at(k + 1) - 1.5} y={s.pose.y - half} width="3" height={2.0 * half} fill={INK2} />)
        });
        fframes::svgr!(<g>
            <g opacity={f32::from(near > 0.0 && near < 1.0)}>
                <path d={arc} fill="none" stroke={INK2} stroke-width="2.2" />
                {stop}
            </g>
            <g opacity={solid}>{copy}</g>
        </g>)
    }

    /// What the first steps are about to use, outlined: a row's upper cell, or the tile its line leads to.
    fn now<'a>(&'a self, t: f32, steps: &[Step]) -> Svgr<'a> {
        let s = &self.0.stage;
        let (r, w) = (&s.plain, &s.weave);
        let mut each: Vec<Svgr<'a>> = Vec::new();
        for (k, step) in steps.iter().enumerate().take(SLOW.len()) {
            let start = if k == 0 { START } else { steps[k - 1].up.1 - 0.2 };
            let cell = window(t, start, step.down.1, 0.3);
            let tile = window(t, step.down.1 - 0.1, step.up.0, 0.3);
            let (row, next) = (w.walk[k], w.psi[w.walk[k]]);
            let x = r.row(row) + r.col / 2.0;
            let (left, wide, top) = (r.row(row) - 3.0, r.col + 6.0, r.top - r.head / 2.0);
            each.push(fframes::svgr!(<g opacity={cell}>
                <rect x={x - 26.0} y={top - 46.0} width="52" height="40" fill={PAPER} />
                {mono(x, r.above(), 34.0, true, INK, Anchor::Middle, row.to_string())}
                <rect x={left} y={top - 5.0} width={wide} height={r.head + 10.0} rx="7" fill="none" stroke={RED}
                    stroke-width="5" />
            </g>));
            each.push(fframes::svgr!(<rect x={r.row(next) - 3.0} y={r.lower_edge(1) - 5.0} width={wide} height={r.tile + 10.0}
                rx="7" fill="none" stroke={RED} stroke-width="5" opacity={tile} />));
        }
        fframes::svgr!(<g>{each}</g>)
    }
}

/// The steps taken. In the end "33 steps" makes room for the rest of the sentence, and the caption takes over.
fn counted<'a>(t: f32, hops: f32) -> Svgr<'a> {
    let said = CUES[5].from;
    let shown = ease(t, SLOW[2].up.0, SLOW[2].up.0 + 0.3) * f32::from(t < said + FADE_IN);
    let aside = ASIDE_BY * ease(t, said - 0.45, said);
    let steps = (hops + 0.25).floor() as usize;
    fframes::svgr!(<g opacity={shown}>
        {rich(COUNT.0 - aside, 964.0, CAPTION, Anchor::End, &steps.to_string())}
        {rich(COUNT.1 - aside, 964.0, CAPTION, Anchor::Start, "steps")}
    </g>)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trace::Trace;

    /// Moving the last letter to the front turns a row into the row its letter goes to when sorted,
    /// for every row; and rows that end alike stay in order.
    #[test]
    fn the_last_letter_goes_to_the_front() {
        let m = Trace::load().mini;
        for row in 0..m.n {
            let mut word = reading(&m, row);
            assert_eq!((word[0], word[m.n - 1]), (m.first[row], m.last[row]));
            word.rotate_right(1);
            assert_eq!(word, reading(&m, m.lf[row]));
        }
        let rows: Vec<usize> = (0..m.n).filter(|&r| m.last[r] == LETTER).collect();
        assert_eq!(rows, [21, 22, 23]);
        assert_eq!(rows.iter().map(|&r| m.lf[r]).collect::<Vec<_>>(), [24, 25, 26]);
        assert!(rows.windows(2).all(|p| reading(&m, p[0]) < reading(&m, p[1])));
        assert!(rows.windows(2).all(|p| reading(&m, m.lf[p[0]]) < reading(&m, m.lf[p[1]])));
    }

    /// The copies arrive in sorted order, and the walk writes the block.
    #[test]
    fn letters_arrive_in_order() {
        let m = Trace::load().mini;
        let at = departures(&m.first);
        assert!(at.windows(2).all(|p| p[0] < p[1]));
        assert!((at[m.n - 1] + RISE - SORT.1).abs() < 1e-3);
        let steps = steps(m.n);
        assert!(steps.windows(2).all(|p| p[0].up.1 <= p[1].down.0 + 1e-3 && p[0].write.1 < p[1].write.1));
        assert!((steps[m.n - 1].up.1 - FAST.1).abs() < 1e-3);
        let text: Vec<u8> = (0..m.n).map(|k| m.last[m.psi[m.walk[k]]]).collect();
        assert_eq!(text, m.block);
    }
}
