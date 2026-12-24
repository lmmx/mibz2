//! The centrepiece: fourteen joins, until only the kept rows are left.

use crate::kit::act::Act;
use crate::kit::caption::Cue;
use crate::kit::exchange::{Play, playing};
use crate::kit::frame::{MINIATURE, counter, tag};
use crate::kit::look::{Anchor, INK, INK2, RED, SLATE, mono, rich};
use crate::kit::rails::Rails;
use crate::kit::stage::World;
use crate::kit::time::{arrive, ease, window};
use fframes::Svgr;
use std::sync::Arc;

#[derive(Debug)]
pub struct Joins(pub Arc<World>);

const SECONDS: f32 = 65.5;

const CUES: &[Cue] = &[
    Cue {
        from: 1.2,
        to: 5.6,
        text: "Six times, `a` is followed by `n`.",
        say: "The last six rows all end in a. The letter above, the next in the text, is an n.",
    },
    Cue {
        from: 8.0,
        to: 12.2,
        text: "One join. Six places in the text.",
        say: "All six a's moved at once. In the text, that closes six steps, far apart.",
    },
    Cue {
        from: 12.6,
        to: 17.0,
        text: "",
        say: "Again: this space is always followed by b.",
    },
    Cue {
        from: 18.2,
        to: 21.9,
        text: "Three rows meet a ribbon of six.",
        say: "Now three rows meet a ribbon of six. Only half of it is theirs, so it is cut.",
    },
    Cue {
        from: 25.2,
        to: 30.6,
        text: "Three of the six `an` follow a `b`, and three follow an `n`.",
        say: "The text gives the reason: three of the an's come after a b, and three after an n.",
    },
    Cue {
        from: 32.4,
        to: 36.0,
        text: "Equal widths: nothing is left over.",
        say: "When the widths agree, both are used up.",
    },
    Cue {
        from: 36.1,
        to: 39.4,
        text: "",
        say: "Each block carries its word along, and the words grow.",
    },
    Cue {
        from: 39.5,
        to: 42.4,
        text: "",
        say: "These three rows are kept, so their steps stay.",
    },
    Cue {
        from: 43.2,
        to: 48.2,
        text: "Two bananas are followed by a comma, one by an exclamation mark.",
        say: "Now the block is wider. Two bananas are followed by a comma, one by an exclamation mark.",
    },
    Cue {
        from: 49.6,
        to: 54.9,
        text: "",
        say: "The rest go the same way. A ribbon is one entry, however many rows it has.",
    },
    Cue {
        from: 55.2,
        to: 59.7,
        text: "Six rows or one: each join costs the same.",
        say: "So each join costs the same. That is why long runs are joined, and short ones kept.",
    },
    Cue {
        from: 61.0,
        to: 65.3,
        text: "14 joins make this map: six hops, not 33.",
        say: "Fourteen joins, and this is the map: six kept rows, each with its word.",
    },
];

/// The fourteen joins. The first of each kind takes its time; the rest keep an even pace.
fn plays() -> [Play; 14] {
    [
        Play { start: 0.3, look: 0.6, wait: 0.3, guide: 3.9, lead: true, cut: 0.6, go: 2.1, leave: 0.5 },
        Play { start: 12.6, look: 0.6, wait: 0.2, guide: 1.5, lead: false, cut: 0.2, go: 1.7, leave: 0.4 },
        Play { start: 17.3, look: 0.6, wait: 2.9, guide: 1.0, lead: false, cut: 0.9, go: 2.0, leave: 0.4 },
        Play { start: 31.6, look: 0.5, wait: 0.7, guide: 0.8, lead: false, cut: 0.2, go: 1.7, leave: 0.4 },
        Play { start: 36.3, look: 0.4, wait: 0.2, guide: 0.6, lead: false, cut: 0.0, go: 1.5, leave: 0.3 },
        Play { start: 39.5, look: 0.4, wait: 0.2, guide: 0.6, lead: false, cut: 0.0, go: 1.3, leave: 0.3 },
        Play { start: 42.5, look: 0.5, wait: 2.7, guide: 0.8, lead: false, cut: 0.7, go: 1.8, leave: 0.4 },
        Play::quick(49.7, 1.0),
        Play::quick(50.8, 1.0),
        Play::quick(51.9, 1.0),
        Play::quick(53.0, 1.6),
        Play::quick(54.7, 1.2),
        Play::quick(56.0, 1.0),
        Play::quick(57.1, 1.2),
    ]
}

/// The chart of all joins comes with the last quick ones, and gets its second row when the caption says why.
const CHART: f32 = 48.7;
const COST: f32 = 55.4;
const SPREAD: (f32, f32) = (59.8, 61.3);

impl Act for Joins {
    const NAME: &'static str = "Joins";
    const CHAPTER: Option<&'static str> = None;

    fn seconds(&self) -> f32 {
        SECONDS
    }

    fn cues(&self) -> &[Cue] {
        CUES
    }

    fn draw<'a>(&'a self, t: f32) -> Svgr<'a> {
        let s = &self.0.stage;
        let x = &s.exchange;
        let (k, now) = playing(&plays(), 0, t);
        let rails = Rails::between(s.docked, s.spread, ease(t, SPREAD.0, SPREAD.1));
        let done = k + usize::from(now.closed() > 0.5);
        let joins = if done == 1 { "join" } else { "joins" };
        let shown = window(t, 0.6, SECONDS - 0.1, 0.5);
        fframes::svgr!(<g>
            {tag(MINIATURE, 1.0)}
            {s.line_during(k, now)}
            {counter(156.0, 61.0, &done.to_string(), joins, shown)}
            {counter(396.0, 61.0, &x.stops(k, now).to_string(), "steps left", shown)}
            {counter(732.0, 61.0, &x.n.to_string(), "bytes, none lost", shown)}
            {x.draw(&rails, k, now)}
            {self.places(t)}{self.widths(t)}{self.reason(t)}{self.stay(t)}{self.followed(t)}{self.tally(t)}
        </g>)
    }
}

impl Joins {
    /// Join 1: the six places it closed.
    fn places<'a>(&'a self, t: f32) -> Svgr<'a> {
        let s = &self.0.stage;
        let each: Vec<Svgr<'a>> = s
            .text
            .find(b"an")
            .into_iter()
            .enumerate()
            .map(|(i, at)| s.text.frame(s.pose, at, at + 2, false, window(t, 8.1 + 0.18 * i as f32, 12.4, 0.3)))
            .collect();
        fframes::svgr!(<g>{each}</g>)
    }

    /// Join 3: three rows against a ribbon of six.
    fn widths<'a>(&'a self, t: f32) -> Svgr<'a> {
        let shown = window(t, 18.0, 22.4, 0.35);
        if shown <= 0.0 {
            return Svgr::empty();
        }
        let (r, x) = (&self.0.stage.docked, &self.0.stage.exchange);
        let (step, state) = (&x.steps[2], &x.states[2]);
        let out = state.ribbons.iter().find(|q| q.id == step.out).expect("the ribbon that leaves");
        let y = r.floor + 27.0;
        let foot = |from: usize, width: usize| {
            let (a, b) = (r.column(from) + 3.0, r.column(from + width - 1) + r.col - 3.0);
            (a, b, format!("M{a:.1} {:.1}V{y:.1}H{b:.1}V{:.1}", y - 11.0, y - 11.0))
        };
        let (rows, ribbon) = (foot(state.size - step.rows, step.rows), foot(out.down, out.width));
        let wide = window(t, 19.0, 22.4, 0.35);
        fframes::svgr!(<g>
            <g opacity={shown}>
                <path d={rows.2} fill="none" stroke={RED} stroke-width="4" />
                {rich(rows.1 + 16.0, y + 7.0, 38.0, Anchor::Start, &format!("{} rows", step.rows))}
            </g>
            <g opacity={wide}>
                <path d={ribbon.2} fill="none" stroke={RED} stroke-width="4" />
                {rich(ribbon.0 - 16.0, y + 7.0, 38.0, Anchor::End, &format!("a ribbon of {}", out.width))}
            </g>
        </g>)
    }

    /// Join 3, afterwards: the same two letters after a `b`, and after an `n`.
    fn reason<'a>(&'a self, t: f32) -> Svgr<'a> {
        if t < 25.0 || t > 31.2 {
            return Svgr::empty();
        }
        let s = &self.0.stage;
        let (x, step) = (&s.exchange, &s.exchange.steps[2]);
        let mut each: Vec<Svgr<'a>> = Vec::new();
        for (before, start, end, id) in [(b'b', 25.3, 28.1, step.into), (b'n', 28.2, 31.1, step.out)] {
            let dashed = before == b'n';
            each.push(x.frame(&s.docked, 3, id, dashed, window(t, start, end, 0.3)));
            for (i, at) in s.text.find(b"an").into_iter().filter(|&at| s.text.letters[at - 1] == before).enumerate() {
                let shown = window(t, start + 0.3 * i as f32, end, 0.3);
                each.push(s.text.tiles(s.pose, at - 1, at, shown));
                each.push(s.text.frame(s.pose, at, at + 2, dashed, shown));
            }
        }
        fframes::svgr!(<g>{each}</g>)
    }

    /// Joins 6 and 14 take kept rows from the diagram, and nothing from the text.
    fn stay<'a>(&'a self, t: f32) -> Svgr<'a> {
        let (r, x) = (&self.0.stage.docked, &self.0.stage.exchange);
        let y = r.floor + 27.0;
        let each: Vec<Svgr<'a>> = plays()
            .iter()
            .zip(&x.steps)
            .enumerate()
            .filter(|(k, (_, step))| (0..step.rows).all(|j| x.is_kept(x.states[*k].size - step.rows + j - x.m)))
            .enumerate()
            .map(|(again, (k, (play, step)))| {
                let from = x.states[k].size - step.rows;
                let (a, b) = (r.column(from) + 3.0, r.column(from + step.rows - 1) + r.col - 3.0);
                let words = if again == 0 { "kept rows: their steps stay" } else { "kept rows again" };
                let foot = format!("M{a:.1} {:.1}V{y:.1}H{b:.1}V{:.1}", y - 11.0, y - 11.0);
                fframes::svgr!(<g opacity={window(t, play.start + 0.1, play.ends(), 0.25)}>
                    <path d={foot} fill="none" stroke={RED} stroke-width="4" />
                    {rich(b + 16.0, y + 7.0, 38.0, Anchor::Start, words)}
                </g>)
            })
            .collect();
        fframes::svgr!(<g>{each}</g>)
    }

    /// All joins in a row: how many rows each has moved, and then what it has cost.
    fn tally<'a>(&'a self, t: f32) -> Svgr<'a> {
        let shown = window(t, CHART, SPREAD.0 + 0.1, 0.5);
        if shown <= 0.0 {
            return Svgr::empty();
        }
        let (x0, col, floor) = (1040.0, 56.0, 742.0);
        let each: Vec<Svgr<'a>> = plays()
            .iter()
            .zip(&self.0.stage.exchange.steps)
            .enumerate()
            .map(|(i, (play, step))| {
                let x = x0 + i as f32 * col;
                let from = play.lands().max(CHART + 0.1 + 0.09 * i as f32);
                let landed = arrive(t, from, from + 0.35);
                let rows: Vec<Svgr<'a>> = (0..step.rows)
                    .map(|j| {
                        let y = floor - 38.0 * (j + 1) as f32 - 14.0 * (1.0 - landed);
                        fframes::svgr!(<rect x={x + 5.0} y={y} width={col - 10.0} height="34" rx="3" fill={INK2} />)
                    })
                    .collect();
                // A piece of work, as in the waits of the ordinary walk
                let paid = play.lands().max(COST + 0.07 * i as f32);
                let side = 28.0 * arrive(t, paid, paid + 0.3);
                let work = (side > 0.5).then(|| {
                    let (x, y) = (x + (col - side) / 2.0, floor + 36.0 - side / 2.0);
                    fframes::svgr!(<rect x={x} y={y} width={side} height={side} rx="3" fill={SLATE} />)
                });
                fframes::svgr!(<g>
                    <g opacity={landed}>{rows}</g>{work}
                    {mono(x + col / 2.0, floor + 98.0, 28.0, true, INK, Anchor::Middle, (i + 1).to_string())}
                </g>)
            })
            .collect();
        let name = |y: f32, words: &str, shown: f32| {
            fframes::svgr!(<g opacity={shown}>{rich(x0 - 16.0, y, 38.0, Anchor::End, words)}</g>)
        };
        fframes::svgr!(<g opacity={shown}>
            {name(floor - 10.0, "rows moved", 1.0)}
            {name(floor + 48.0, "cost", ease(t, COST - 0.2, COST + 0.2))}
            {name(floor + 98.0, "join", 1.0)}
            {each}
        </g>)
    }

    /// Join 7: what follows each of the three words.
    fn followed<'a>(&'a self, t: f32) -> Svgr<'a> {
        if t < 43.0 || t > 47.0 {
            return Svgr::empty();
        }
        let s = &self.0.stage;
        let word = &s.exchange.steps[6].into_word;
        let each: Vec<Svgr<'a>> = s
            .text
            .find(word)
            .into_iter()
            .enumerate()
            .map(|(i, at)| {
                let shown = window(t, 43.3 + 0.7 * i as f32, 46.9, 0.3);
                let end = at + word.len();
                fframes::svgr!(<g>{s.text.frame(s.pose, at, end, false, shown)}{s.text.tiles(s.pose, end, end + 1, shown)}</g>)
            })
            .collect();
        fframes::svgr!(<g>{each}</g>)
    }
}
