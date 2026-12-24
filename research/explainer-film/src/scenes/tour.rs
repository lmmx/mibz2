//! The links between the kept rows and the short walk over them; then a real block's walk, shared by twelve walkers.

use crate::kit::act::Act;
use crate::kit::caption::Cue;
use crate::kit::exchange::{Moment, Standing};
use crate::kit::frame::{BLOCK, MINIATURE, heading, source, tag, thousands};
use crate::kit::lane::waits;
use crate::kit::line::LineLook;
use crate::kit::look::{Anchor, CELL, HAIR, INK, INK2, PAPER, RED, SLATE, hue, letter, mono, rich};
use crate::kit::rails::{PLATE, Rails, post};
use crate::kit::ribbon::{Point, curve, stroke, threads};
use crate::kit::stage::World;
use crate::kit::time::{arrive, ease, lerp, linear, window};
use crate::trace::Parts;
use fframes::Svgr;
use std::fmt::Write;
use std::sync::Arc;

#[derive(Debug)]
pub struct Tour(pub Arc<World>);

const SECONDS: f32 = 22.0;

const CUES: &[Cue] = &[
    Cue {
        from: 0.5,
        to: 4.3,
        text: "Match the letters once more, now only six.",
        say: "Each word arrives at a letter. Match the letters to the kept rows.",
    },
    Cue {
        from: 4.8,
        to: 8.6,
        text: "Then take the same walk, word by word.",
        say: "Then the walk is the old one: down, write, straight up, and on.",
    },
    Cue {
        from: 10.0,
        to: 13.4,
        text: "Six hops instead of 33 steps.",
        say: "Six hops, and the text is whole.",
    },
    Cue {
        from: 14.2,
        to: 21.2,
        text: "On the real block, 89,874 hops:\ntwelve walkers take turns on one thread.",
        say: "The real block takes almost ninety thousand hops. They still wait, so twelve walkers take turns on one thread.",
    },
];

/// The rows' own last letters stand below the rail; two of them are matched; the words move to their letters.
const PLACES: (f32, f32) = (0.3, 4.5);
const PAIR: (f32, f32) = (0.9, 3.9);
const SLIDE: (f32, f32) = (1.6, 3.6);
/// How far below the rail those letters stand.
const BELOW: f32 = 28.0;
/// When each of the six hops starts, and when the last one ends.
const HOPS: [f32; 7] = [4.8, 7.1, 8.2, 8.62, 8.97, 9.38, 9.7];
/// The written tiles become text again; then the diagram steps back behind the two walks.
const SET: (f32, f32) = (10.0, 10.5);
/// The picture pulls back to the real block, and returns.
const OUT: (f32, f32) = (13.2, 14.2);
const BACK: (f32, f32) = (21.0, 21.9);
/// The walkers' first two turns, hop by hop, and all the others.
const TURNS: (f32, f32) = (14.7, 16.9);
const ALL: (f32, f32) = (17.0, 20.0);

/// The shipped loop, `src/open/out_tail_tour.rs`: twelve walkers make one hop each in turn; after a round of 32 turns
/// those that have finished their part take the next one.
const WALKERS: usize = 12;
const QUANTUM: usize = 32;
const TOLD: &str = "mibz2 0.5.36, `src/open/out_tail_tour.rs`";
/// Single hops in the first two turns.
const TWO: f32 = 2.0 * WALKERS as f32;

impl Act for Tour {
    const NAME: &'static str = "Tour";
    const CHAPTER: Option<&'static str> = Some("Six hops");

    fn seconds(&self) -> f32 {
        SECONDS
    }

    fn cues(&self) -> &[Cue] {
        CUES
    }

    fn draw<'a>(&'a self, t: f32) -> Svgr<'a> {
        let away = ease(t, OUT.0, OUT.1) - ease(t, BACK.0, BACK.1);
        let near = (away < 1.0).then(|| self.miniature(t, away));
        let far = (away > 0.0).then(|| self.real(t, away));
        fframes::svgr!(<g>{heading(t, "Six hops")}{near}{far}</g>)
    }
}

/// How a hop's time is divided: down the line, one letter, round the foot, straight up.
const DOWN: f32 = 0.62;
const LETTER: f32 = 0.11;
const FOOT: f32 = 0.14;
const UP: f32 = 0.56;

/// One hop: from the kept row of rank `from` down its line and its word, and up to rank `to`.
#[derive(Debug, Clone, Copy)]
struct Hop {
    from: usize,
    to: usize,
    letters: usize,
    /// Place of its word in the text.
    at: usize,
    start: f32,
    /// Seconds for one unit of the parts above.
    pace: f32,
}

impl Hop {
    /// How far the walker is, in the parts of `Tour::route`.
    fn part(&self, t: f32) -> f32 {
        let v = (t - self.start) / self.pace;
        let word = DOWN + LETTER * self.letters as f32;
        ease(v, 0.0, DOWN) + linear(v, DOWN, word) + linear(v, word, word + FOOT) + ease(v, word + FOOT, word + FOOT + UP)
    }

    /// The flight of letter `i` to the text: from the moment the walker reads it.
    fn flight(&self, i: usize, t: f32) -> f32 {
        let start = self.start + self.pace * (DOWN + LETTER * (i as f32 + 0.5));
        linear(t, start, start + (0.7 * self.pace).max(0.36))
    }
}

impl Tour {
    /// The word that starts at the kept row of rank `k`, and the rank of the row it arrives at.
    fn link(&self, k: usize) -> (&[u8], usize) {
        let o = &self.0.trace.mini.open;
        let (to, band) = o.links[k];
        (&o.bands[band].word, to)
    }

    /// The last letter of the kept row of rank `k`.
    fn last(&self, k: usize) -> u8 {
        let mini = &self.0.trace.mini;
        mini.last[mini.open.retained[k]]
    }

    /// The six hops, in the order of the tour.
    fn hops(&self) -> Vec<Hop> {
        let tour = &self.0.trace.mini.open.tour;
        let mut at = 0;
        tour.iter()
            .zip(HOPS.windows(2))
            .map(|(&(from, _), w)| {
                let (word, to) = self.link(from);
                let letters = word.len();
                let pace = (w[1] - w[0]) / (DOWN + LETTER * letters as f32 + FOOT + UP);
                at += letters;
                Hop { from, to, letters, at: at - letters, start: w[0], pace }
            })
            .collect()
    }

    /// The miniature, from further and further away. Its text is seen longest, and comes back alone.
    fn miniature<'a>(&'a self, t: f32, away: f32) -> Svgr<'a> {
        let s = &self.0.stage;
        let y = s.pose.y;
        let line = if t < BACK.0 { self.line(t) } else { s.line_kept() };
        let diagram = (t < OUT.1).then(|| {
            let close = 1.0 - linear(away, 0.0, 0.3);
            let behind = lerp(1.0, 0.3, ease(t, SET.1, SET.1 + 0.6));
            fframes::svgr!(<g opacity={close}>
                {tag(MINIATURE, 1.0)}
                <g opacity={behind}>{self.diagram(t)}</g>
                {self.copies(t)}
            </g>)
        });
        fframes::svgr!(<g>
            <g opacity={1.0 - linear(away, 0.3, 0.7)}
                transform={format!("translate(92 {y}) scale({:.4}) translate(-92 -{y})", 0.05_f32.powf(away))}>{line}</g>
            {diagram}
        </g>)
    }

    /// The text, its six stops, and below it the arcs of the hops: pale until they are made.
    fn line<'a>(&'a self, t: f32) -> Svgr<'a> {
        let s = &self.0.stage;
        let done = s.exchange.steps.len();
        let below = lerp(1.0, 0.18, ease(t, 4.2, 4.7));
        let look = LineLook { stop: &|row| s.exchange.stop(done, Moment::default(), row), below, ..LineLook::FULL };
        // An arc grows as its letters land. It is the one that `TextLine` draws between the same stops
        let mut d = String::new();
        for h in self.hops() {
            let landed = (0..h.letters).map(|i| linear(h.flight(i, t), 0.6, 1.0)).sum::<f32>();
            let long = h.letters as f32;
            let deep = (13.0 + 4.6 * long).min(35.0);
            let arc = |x: f32| (s.pose.at(h.at) + x * s.pose.col, s.pose.y + 42.0 + 4.0 * x / long * (1.0 - x / long) * deep);
            d.push_str(&stroke(arc, 0.0, landed, &[]));
        }
        fframes::svgr!(<g>
            {s.text.draw(s.pose, look)}
            <path d={d} fill="none" stroke={INK} stroke-width="3.6" stroke-linejoin="round" />
        </g>)
    }

    /// The rails under the six heads. The towers give way a little to the letters below them.
    fn rails(&self, t: f32) -> Rails {
        let r = self.0.stage.spread;
        let p = ease(t, 0.3, 0.9);
        Rails { tile: lerp(r.tile, 34.0, p), floor: lerp(r.floor, 853.0, p), ..r }
    }

    /// Centre of tower `k`, `u` of the way to its row. The tall words move as a group, and the short ones pass
    /// behind them, the last one last.
    fn place(&self, rails: &Rails, u: f32, k: usize) -> f32 {
        let (word, to) = self.link(k);
        let (a, b) = (rails.mid(k, 1), rails.mid(to, 1));
        let part = if word.len() > 1 {
            ease(u, 0.12, 0.8)
        } else if to < self.0.stage.exchange.m - 1 {
            ease(u, 0.14, 0.52)
        } else {
            ease(u, 0.36, 0.96)
        };
        lerp(a, b, part)
    }

    /// Six heads, six lines, six words.
    fn diagram<'a>(&'a self, t: f32) -> Svgr<'a> {
        let rails = self.rails(t);
        let m = self.0.stage.exchange.m;
        let u = linear(t, SLIDE.0, SLIDE.1);
        let w = rails.tile_w();
        let (mut short, mut tall, mut words) = (Vec::new(), Vec::new(), Vec::new());
        for k in 0..m {
            let (word, _) = self.link(k);
            let h = word.len();
            let x = self.place(&rails, u, k);
            let top = rails.lower_edge(h) - PLATE;
            let line = threads((rails.mid(k, 1), rails.upper_edge()), (x, top), rails.col, w, 1, 1.0, 0.12);
            let tiles: Vec<Svgr<'a>> = word.iter().rev().enumerate().map(|(i, &b)| rails.stand(x, i as f32, b)).collect();
            let tower = fframes::svgr!(<g>{tiles}{rails.plate(x, h as f32)}</g>);
            if h > 1 {
                // Whatever passes a tall word passes behind it
                let left = x - w / 2.0 - 7.0;
                let rim = |o: f32| {
                    fframes::svgr!(<rect x={left} y={top - 5.0} width={w + 14.0} height={rails.floor - top + 5.0} fill={PAPER} opacity={o} />)
                };
                tall.push(fframes::svgr!(<g>{rim(1.0)}{line}</g>));
                words.push(fframes::svgr!(<g>{rim(f32::from(u < 1.0))}{tower}</g>));
            } else {
                short.push(line);
                words.insert(0, tower);
            }
        }
        fframes::svgr!(<g>
            {short}{tall}{self.trail(t, &rails)}
            {self.0.stage.exchange.heads(&rails, 0..m)}
            {self.places(t, &rails)}{words}{self.pair(t, &rails, u)}{self.walker(t, &rails)}
        </g>)
    }

    /// The kept rows' last letters, each below its row's column: the letters at which the words arrive.
    fn places<'a>(&'a self, t: f32, rails: &Rails) -> Svgr<'a> {
        let w = rails.tile_w();
        let each: Vec<Svgr<'a>> = (0..self.0.stage.exchange.m)
            .map(|k| {
                let (x, y, b) = (rails.mid(k, 1), rails.floor + BELOW, self.last(k));
                fframes::svgr!(<g>
                    <rect x={x - w / 2.0} y={y - 16.0} width={w} height="32" fill={CELL} stroke={INK2} stroke-width="1.2" />
                    {letter(x, y, 28.0, hue(b), b)}
                </g>)
            })
            .collect();
        fframes::svgr!(<g opacity={window(t, PLACES.0, PLACES.1, 0.4)}>{each}</g>)
    }

    /// The letter that ends the first word of the walk, outlined wherever a word ends in it and wherever a row does.
    fn pair<'a>(&'a self, t: f32, rails: &Rails, u: f32) -> Svgr<'a> {
        let shown = window(t, PAIR.0, PAIR.1, 0.35);
        if shown <= 0.0 {
            return Svgr::empty();
        }
        let foot = |k: usize| *self.link(k).0.last().expect("a word has letters");
        let b = foot(self.0.trace.mini.open.tour[0].0);
        let w = rails.tile_w() + 12.0;
        let frame = |x: f32, y: f32| {
            fframes::svgr!(<rect x={x - w / 2.0} y={y - 21.0} width={w} height="42" rx="7" fill="none" stroke={RED}
                stroke-width="4.5" />)
        };
        let m = self.0.stage.exchange.m;
        let feet: Vec<Svgr<'a>> = (0..m)
            .filter(|&k| foot(k) == b)
            .map(|k| frame(self.place(rails, u, k), rails.floor - rails.tile / 2.0))
            .collect();
        let rows: Vec<Svgr<'a>> =
            (0..m).filter(|&k| self.last(k) == b).map(|k| frame(rails.mid(k, 1), rails.floor + BELOW)).collect();
        fframes::svgr!(<g opacity={shown}>{feet}{rows}</g>)
    }

    /// Where the walker is in part `u` of a hop: until 1 down the line, until 2 down the word, until 3 round its foot,
    /// until 4 straight up to the next row.
    fn route(&self, rails: &Rails, hop: &Hop, u: f32) -> Point {
        let (a, c) = (rails.mid(hop.from, 1), rails.mid(hop.to, 1));
        let (head, top, floor) = (rails.upper_edge(), rails.lower_edge(hop.letters) - PLATE, rails.floor);
        // Up on the side away from where it came
        let side = c + (rails.tile_w() / 2.0 + 15.0) * (c - a).signum();
        let turn = head + 64.0;
        if u <= 1.0 {
            curve((a, head), (c, top), u)
        } else if u <= 2.0 {
            (c, lerp(top, floor, u - 1.0))
        } else if u <= 3.0 {
            let s = u - 2.0;
            (lerp(c, side, s * s * (3.0 - 2.0 * s)), floor + 100.0 * s * (1.0 - s))
        } else if u <= 3.85 {
            (side, lerp(floor, turn, (u - 3.0) / 0.85))
        } else {
            curve((c, head), (side, turn), (4.0 - u) / 0.15)
        }
    }

    /// The walk so far, in ink. Within a word the tiles stand for it.
    fn trail<'a>(&'a self, t: f32, rails: &Rails) -> Svgr<'a> {
        let mut d = String::new();
        for h in self.hops().iter().filter(|h| t > h.start) {
            let (end, route) = (h.part(t), |u: f32| self.route(rails, h, u));
            d.push_str(&stroke(route, 0.0, end.min(1.0), &[]));
            if end > 2.0 {
                d.push_str(&stroke(route, 2.0, end, &[3.0, 3.85]));
            }
        }
        if d.is_empty() {
            return Svgr::empty();
        }
        fframes::svgr!(<g>
            <path d={d.clone()} fill="none" stroke="#FFFFFF" stroke-width="8" stroke-linejoin="round" />
            <path d={d} fill="none" stroke={INK} stroke-width="4" stroke-linejoin="round" />
        </g>)
    }

    /// The walker, at the end of its walk so far.
    fn walker<'a>(&'a self, t: f32, rails: &Rails) -> Svgr<'a> {
        let hops = self.hops();
        let h = hops.iter().rfind(|h| t >= h.start).unwrap_or(&hops[0]);
        let ((x, y), shown) = (self.route(rails, h, h.part(t)), ease(t, 4.4, 4.7));
        fframes::svgr!(<circle cx={x} cy={y} r="11" fill={INK} stroke="#FFFFFF" stroke-width="3" opacity={shown} />)
    }

    /// Each letter's copy, from the walker to its place in the text.
    fn copies<'a>(&'a self, t: f32) -> Svgr<'a> {
        let s = &self.0.stage;
        let (rails, set) = (self.rails(t), ease(t, SET.0, SET.1));
        if set >= 1.0 {
            return Svgr::empty();
        }
        let letters = s.exchange.standing(&s.text);
        let mut each: Vec<Svgr<'a>> = Vec::new();
        for h in self.hops() {
            for (i, q) in letters[h.at..h.at + h.letters].iter().enumerate() {
                let p = h.flight(i, t);
                if p > 0.0 {
                    each.push(s.copied(&rails, &Standing { slot: h.to, ..*q }, p));
                }
            }
        }
        fframes::svgr!(<g opacity={1.0 - set}>{each}</g>)
    }
}

/// One part of the real walk in one walker's hands: from the end of round `from` to the end of round `to`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Stint {
    walker: usize,
    part: usize,
    from: usize,
    to: usize,
}

/// Who walks which part, and when.
fn stints(hops: &[usize]) -> Vec<Stint> {
    let mut all = Vec::with_capacity(hops.len());
    let mut hands: Vec<Option<(usize, usize)>> = (0..WALKERS).map(|k| (k < hops.len()).then_some((k, 0))).collect();
    let (mut next, mut round) = (WALKERS, 0);
    while hands.iter().any(Option::is_some) {
        round += 1;
        for (walker, hand) in hands.iter_mut().enumerate() {
            let Some((part, from)) = *hand else { continue };
            if (round - from) * QUANTUM >= hops[part] {
                all.push(Stint { walker, part, from, to: round });
                *hand = (next < hops.len()).then_some((next, round));
                next += 1;
            }
        }
    }
    all
}

/// The page's lines: how many, where the first is, and how far apart. Below them, the thread.
const LINES: usize = 8;
const FIRST: f32 = 142.0;
const PITCH: f32 = 63.0;
const LANE: f32 = 706.0;

/// The real walk as a page: every hop in its place in the text, true to scale.
struct Page<'p> {
    hops: &'p [usize],
    plan: Vec<Stint>,
    /// Where each part starts, in hops from the start of the text.
    start: Vec<usize>,
    /// Hops on a line, and how wide a line is drawn.
    per: f32,
    width: f32,
}

/// What a walker walks without a break: a part, or as much of it as one line holds. In hops from the start of the text.
struct Leg {
    line: usize,
    from: f32,
    to: f32,
    /// The hop of the thread at which it begins.
    slot: f32,
}

impl<'p> Page<'p> {
    fn new(parts: &'p Parts, width: f32) -> Self {
        let mut start = vec![0; parts.hops.len()];
        let mut at = 0;
        for &p in &parts.order {
            start[p] = at;
            at += parts.hops[p];
        }
        Self { hops: &parts.hops, plan: stints(&parts.hops), start, per: at as f32 / LINES as f32, width }
    }

    /// Where hop number `hop` of the text stands, on line `line`.
    fn at(&self, line: usize, hop: f32) -> Point {
        (92.0 + (hop / self.per - line as f32) * self.width, FIRST + line as f32 * PITCH)
    }

    /// Hops `from..to` of the text, line by line.
    fn lines(&self, from: f32, to: f32) -> impl Iterator<Item = (usize, f32, f32)> {
        let per = self.per;
        (0..LINES).map(move |l| (l, from.max(l as f32 * per), to.min((l + 1) as f32 * per))).filter(|(_, a, b)| a < b)
    }

    /// Single hops on the thread, from the first round to the end of the last.
    fn all(&self) -> f32 {
        (self.plan.iter().map(|s| s.to).max().expect("the tour has parts") * QUANTUM * WALKERS) as f32
    }

    /// Hops made of a part when the thread has come to its hop number `slot`.
    fn done(&self, s: &Stint, slot: f32) -> f32 {
        let turns = ((slot - s.walker as f32) / WALKERS as f32).ceil();
        (turns - (s.from * QUANTUM) as f32).clamp(0.0, self.hops[s.part] as f32)
    }

    /// The way of walker `k`: part after part, and within a part line after line.
    fn legs(&self, k: usize) -> Vec<Leg> {
        let mut legs = Vec::new();
        for s in self.plan.iter().filter(|s| s.walker == k) {
            let start = self.start[s.part] as f32;
            for (line, from, to) in self.lines(start, start + self.hops[s.part] as f32) {
                let turns = (s.from * QUANTUM) as f32 + from - start;
                legs.push(Leg { line, from, to, slot: turns * WALKERS as f32 });
            }
        }
        legs
    }

    /// Where walker `k` stands. It sets out for the next part when that is its own, and is there a moment later.
    fn walker(&self, k: usize, t: f32) -> Point {
        let legs = self.legs(k);
        let mut at = (0.0, 0.0);
        for (i, leg) in legs.iter().enumerate() {
            let begin = if i == 0 { 0.0 } else { self.when(leg.slot) };
            if t < begin {
                break;
            }
            // Up to the next leg: a short one is over while the walker is still on its way there
            let u = legs.get(i + 1).map_or(t, |next| t.min(self.when(next.slot)));
            let hop = (leg.from + (self.slot(u) - leg.slot) / WALKERS as f32).clamp(leg.from, leg.to);
            let (x, y) = self.at(leg.line, hop);
            let p = if i == 0 { 1.0 } else { arrive(u, begin, begin + 0.07) };
            at = (lerp(at.0, x, p), lerp(at.1, y, p));
        }
        at
    }

    /// The hop the thread is at: the first two turns one by one, then all the others, faster and faster.
    fn slot(&self, t: f32) -> f32 {
        let u = linear(t, ALL.0, ALL.1);
        let run = if u < 0.5 { 2.0 * u * u * u } else { 1.5 * u - 0.5 };
        TWO * linear(t, TURNS.0, TURNS.1).powf(1.6) + (self.all() - TWO) * run
    }

    /// When the thread comes to hop number `slot`, after the first two turns.
    fn when(&self, slot: f32) -> f32 {
        let run = (slot - TWO) / (self.all() - TWO);
        lerp(ALL.0, ALL.1, if run < 0.25 { (run.max(0.0) / 2.0).cbrt() } else { (run + 0.5) / 1.5 })
    }

    /// The hops made so far, as bars on the lines.
    fn filled(&self, slot: f32) -> String {
        let mut d = String::new();
        for s in &self.plan {
            let start = self.start[s.part] as f32;
            for (line, from, to) in self.lines(start, start + self.done(s, slot)) {
                let ((a, y), b) = (self.at(line, from), self.at(line, to).0.min(1828.0));
                if a < b {
                    let _ = write!(d, "M{a:.1} {:.1}H{b:.1}V{:.1}H{a:.1}Z", y - 11.0, y + 11.0);
                }
            }
        }
        d
    }
}

impl Tour {
    /// The real block's walk on its page, and the one thread that makes it.
    fn real<'a>(&'a self, t: f32, away: f32) -> Svgr<'a> {
        let page = Page::new(&self.0.trace.block.parts, 1736.0 * 30.0_f32.powf(1.0 - away));
        let lines: Vec<Svgr<'a>> = (0..LINES)
            .map(|l| fframes::svgr!(<rect x="92" y={FIRST + l as f32 * PITCH - 2.0} width="1736" height="4" fill={HAIR} />))
            .collect();
        // A kept row's post where a part starts: there the part before it ends
        let stops = page.start.iter().map(|&hop| page.at((hop as f32 / page.per) as usize, hop as f32));
        let posts: Vec<Svgr<'a>> = stops.filter(|p| p.0 < 1829.0).map(|(x, y)| post(x, y - 20.0, y + 20.0, 1.0)).collect();
        let parts = page.hops.len();
        let whole = format!("the whole walk, from the text’s first word to its last, in `{parts}` parts");
        let told = format!("Each part starts at a kept row. In the end the parts are put in the text’s order. {TOLD}");
        fframes::svgr!(<g opacity={linear(away, 0.35, 0.8)}>
            {tag(BLOCK, 1.0)}
            {rich(92.0, 62.0, 36.0, Anchor::Start, &whole)}
            {rich(1828.0, FIRST + 48.0, 30.0, Anchor::End, &format!("a line: `{}` hops", thousands(page.per as usize)))}
            {source(&told, 1.0)}
            {lines}<path d={page.filled(page.slot(t))} fill={SLATE} />{posts}
            {walkers(t, &page)}
            {thread(t, &page)}
        </g>)
    }
}

/// Twelve walkers. In the first turns a red ring says whose hop it is.
fn walkers<'a>(t: f32, page: &Page) -> Svgr<'a> {
    let now = (t > TURNS.0 && t < TURNS.1).then(|| page.slot(t) as usize % WALKERS);
    let each: Vec<Svgr<'a>> = (0..WALKERS)
        .map(|k| {
            let (x, y) = page.walker(k, t);
            let ring = if now == Some(k) { (RED, "6") } else { (PAPER, "2.5") };
            let shown = window(t, OUT.1 + 0.03 * k as f32, BACK.0 - 0.02, 0.3);
            // At full pace nobody can read a number: a small dot stays clear of its neighbours
            let small = ease(t, TURNS.1, ALL.0 + 0.35);
            fframes::svgr!(<g opacity={shown}>
                <circle cx={x} cy={y} r={lerp(20.0, 9.0, small)} fill={INK} stroke={ring.0} stroke-width={ring.1} />
                <g opacity={1.0 - linear(small, 0.0, 0.4)}>
                    {mono(x, y + 10.0, 28.0, true, "#FFFFFF", Anchor::Middle, (k + 1).to_string())}
                </g>
            </g>)
        })
        .collect();
    fframes::svgr!(<g>{each}</g>)
}

/// One thread's time, all of it from the first hop on: a single hop of one walker after a single hop of another.
fn thread<'a>(t: f32, page: &Page) -> Svgr<'a> {
    let slot = page.slot(t);
    let w = 1736.0 / slot.max(TWO);
    let x = |j: usize| 92.0 + j as f32 * w;
    // Seen from far enough away, the hops are one bar
    let (seams, names) = (linear(w, 4.0, 20.0), linear(w, 44.0, 60.0));
    let cells = if seams > 0.0 { slot.ceil() as usize } else { 0 };
    let single: Vec<Svgr<'a>> = (0..cells)
        .map(|j| {
            let name = (names > 0.0 && x(j + 1) < 1829.0).then(|| {
                let name = (j % WALKERS + 1).to_string();
                mono(x(j) + w / 2.0, LANE + 34.0, 30.0, true, "#FFFFFF", Anchor::Middle, name)
            });
            fframes::svgr!(<g>
                <rect x={x(j + 1) - 2.0} y={LANE} width="2" height="48" fill={PAPER} opacity={seams} />
                <g opacity={names}>{name}</g>
            </g>)
        })
        .collect();
    let bar = (slot > 0.0).then(|| {
        let long = (slot.ceil() * w).min(1736.0);
        fframes::svgr!(<rect x="92" y={LANE} width={long} height="48" rx="3" fill={INK2} />)
    });
    let now = (t > TURNS.0 && t < TURNS.1).then(|| {
        fframes::svgr!(<rect x={x(slot as usize) - 3.0} y={LANE - 4.0} width={w + 4.0} height="56" rx="6" fill="none"
            stroke={RED} stroke-width="4.5" />)
    });
    let made = page.plan.iter().map(|s| page.done(s, slot)).sum::<f32>() as usize;
    let count = format!("`{}` {}", thousands(made), if made == 1 { "hop" } else { "hops" });
    fframes::svgr!(<g opacity={window(t, 14.4, BACK.0 + 0.2, 0.4)}>
        {rich(92.0, LANE - 18.0, 36.0, Anchor::Start, "one thread")}
        <g opacity={ease(t, ALL.0 - 0.1, ALL.0 + 0.3)}>{rich(1828.0, LANE - 18.0, 36.0, Anchor::End, &count)}</g>
        {bar}{single}{now}
        // After its hop walker 1 waits until it is its turn again
        <g opacity={window(t, TURNS.0 + 0.2, ALL.0 + 0.2, 0.3)}>
            {waits(x(1), 92.0 + w * slot.clamp(1.0, WALKERS as f32), LANE + 58.0, 28.0)}
            {rich(92.0 + 1736.0 / TWO, LANE + 124.0, 36.0, Anchor::Start, "`1` waits, the others go")}
        </g>
    </g>)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trace::Trace;

    #[test]
    fn the_hops_write_the_block() {
        let world = World::new(Trace::load());
        let mini = &world.trace.mini;
        let tour = Tour(Arc::clone(&world));
        let hops = tour.hops();
        let written: Vec<u8> = hops.iter().flat_map(|h| tour.link(h.from).0.to_vec()).collect();
        assert_eq!(written, mini.block);
        // Each word ends in its row's last letter, and the walk closes
        assert!((0..hops.len()).all(|k| tour.link(k).0.last() == Some(&tour.last(tour.link(k).1))));
        assert!((0..hops.len()).all(|i| hops[i].to == hops[(i + 1) % hops.len()].from));
    }

    #[test]
    fn twelve_walkers_fill_every_part_once() {
        let block = Trace::load().block;
        let page = Page::new(&block.parts, 1736.0);
        let mut parts: Vec<usize> = page.plan.iter().map(|s| s.part).collect();
        parts.sort_unstable();
        assert_eq!(parts, (0..block.parts.hops.len()).collect::<Vec<_>>());
        assert!(page.plan.iter().all(|s| s.to - s.from == block.parts.hops[s.part].div_ceil(QUANTUM)));
        // They take the parts in order, and none is idle while parts are left
        let mut taken = page.plan.clone();
        taken.sort_by_key(|s| (s.from, s.walker));
        assert!(taken.iter().enumerate().all(|(i, s)| s.part == i));
        let made: f32 = page.plan.iter().map(|s| page.done(s, page.all())).sum();
        assert_eq!(made as usize, block.open.hops);
        // Laid end to end they fill the page
        assert_eq!(page.per * LINES as f32, block.open.hops as f32);
        // A walker sets out exactly when its next part begins
        for k in 0..WALKERS {
            assert!(page.legs(k).iter().skip(1).all(|leg| (page.slot(page.when(leg.slot)) - leg.slot).abs() < 2.0));
        }
    }
}
