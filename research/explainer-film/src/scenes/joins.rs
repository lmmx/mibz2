//! The centrepiece: fourteen joins, until only the kept rows are left.

use crate::kit::act::Act;
use crate::kit::exchange::{Play, playing};
use crate::kit::frame::{MINIATURE, counter, tag};
use crate::kit::look::{Anchor, RED, rich};
use crate::kit::rails::Rails;
use crate::kit::ribbon::{curve, stroke};
use crate::kit::stage::World;
use crate::kit::time::{ease, linear, window};
use fframes::Svgr;
use std::sync::Arc;

#[derive(Debug)]
pub struct Joins(pub Arc<World>);

const SECONDS: f32 = 65.5;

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

/// The kept rows move apart for their finished words.
const SPREAD: (f32, f32) = (59.8, 61.3);
/// Join 1: the line that is followed down.
const DOWN: (f32, f32) = (0.9, 1.2);
/// Three rows and the ribbon of six stand side by side, just before the cut.
pub const MET: f32 = 21.4;

impl Act for Joins {
    const NAME: &'static str = "Joins";

    fn seconds(&self) -> f32 {
        SECONDS
    }

    fn draw<'a>(&'a self, t: f32) -> Svgr<'a> {
        let s = &self.0.stage;
        let x = &s.exchange;
        let (k, now) = playing(&plays(), 0, t);
        let rails = Rails::between(s.docked, s.spread, ease(t, SPREAD.0, SPREAD.1));
        let done = k + usize::from(now.closed() > 0.5);
        let joins = if done == 1 { "join" } else { "joins" };
        // The tally comes with the first join
        let shown = window(t, 5.4, SECONDS - 0.1, 0.5);
        fframes::svgr!(<g>
            {tag(MINIATURE, 1.0)}
            <g opacity={1.0 - 0.72 * window(t, 0.1, 7.9, 0.5)}>{s.line_during(k, now)}</g>
            {counter(156.0, 61.0, &done.to_string(), joins, shown)}
            {counter(396.0, 61.0, &x.stops(k, now).to_string(), "steps left", shown)}
            {counter(732.0, 61.0, &x.n.to_string(), "bytes, none lost", shown)}
            {x.draw(&rails, k, now)}
            {self.places(t)}{self.widths(t)}{self.reason(t)}{self.stay(t)}{self.arrives(t)}{self.down(t)}
        </g>)
    }
}

impl Joins {
    /// The picture at `t`, for a scene that goes on from it.
    pub fn still(&self, t: f32) -> Svgr<'_> {
        self.draw(t)
    }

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
                {rich(rows.1 + 16.0, y + 7.0, 38.0, Anchor::Start, &format!("`{}` paths", step.rows))}
            </g>
            <g opacity={wide}>
                <path d={ribbon.2} fill="none" stroke={RED} stroke-width="4" />
                {rich(ribbon.0 - 16.0, y + 7.0, 38.0, Anchor::End, &format!("`{}` paths", out.width))}
            </g>
        </g>)
    }

    /// Join 3, afterwards: what its three paths write, in the diagram and in the text.
    fn reason<'a>(&'a self, t: f32) -> Svgr<'a> {
        if !(25.0..31.2).contains(&t) {
            return Svgr::empty();
        }
        let s = &self.0.stage;
        let (x, step) = (&s.exchange, &s.exchange.steps[2]);
        let word = b" ban";
        let each: Vec<Svgr<'a>> = s
            .text
            .find(word)
            .into_iter()
            .enumerate()
            .map(|(i, at)| {
                let shown = window(t, 26.0 + 0.5 * i as f32, 31.1, 0.3);
                fframes::svgr!(<g>{s.text.tiles(s.pose, at, at + word.len(), shown)}{s.text.frame(s.pose, at, at + word.len(), false, shown)}</g>)
            })
            .collect();
        fframes::svgr!(<g>{x.frame(&s.docked, 3, step.into, false, window(t, 25.3, 31.1, 0.3))}{each}</g>)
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
                let words = if again == 0 { "[kept rows]: hops start here" } else { "[kept rows] again" };
                let foot = format!("M{a:.1} {:.1}V{y:.1}H{b:.1}V{:.1}", y - 11.0, y - 11.0);
                fframes::svgr!(<g opacity={window(t, play.start + 0.1, play.ends(), 0.25)}>
                    <path d={foot} fill="none" stroke={RED} stroke-width="4" />
                    {rich(b + 16.0, y + 7.0, 38.0, Anchor::Start, words)}
                </g>)
            })
            .collect();
        fframes::svgr!(<g>{each}</g>)
    }

    /// Join 7: its paths reach kept rows, which are outlined under the diagram.
    fn arrives<'a>(&'a self, t: f32) -> Svgr<'a> {
        let shown = window(t, 43.3, 48.6, 0.3);
        if shown <= 0.0 {
            return Svgr::empty();
        }
        let (r, x) = (&self.0.stage.docked, &self.0.stage.exchange);
        let y = r.floor + 27.0;
        let (a, b) = (r.column(0) + 3.0, r.column(x.m - 1) + r.col - 3.0);
        let foot = format!("M{a:.1} {:.1}V{y:.1}H{b:.1}V{:.1}", y - 11.0, y - 11.0);
        fframes::svgr!(<g opacity={shown}>
            <path d={foot} fill="none" stroke={RED} stroke-width="4" />
            {rich(b + 16.0, y + 7.0, 38.0, Anchor::Start, "[kept rows]: hops end here")}
        </g>)
    }

    /// Join 1: one line of the first ribbon, followed down to its letter. The guide goes on from there.
    fn down<'a>(&'a self, t: f32) -> Svgr<'a> {
        let shown = window(t, DOWN.0, 5.7, 0.2);
        if shown <= 0.0 {
            return Svgr::empty();
        }
        let (r, x) = (&self.0.stage.docked, &self.0.stage.exchange);
        let into = x.states[0].ribbons.iter().find(|q| q.id == x.steps[0].into).expect("the ribbon that comes in");
        let at = |column: usize| r.column(column) + r.col / 2.0;
        let (a, b) = ((at(into.up + into.width - 1), r.upper_edge()), (at(into.down + into.width - 1), r.lower_edge(1)));
        let d = stroke(|p| curve(a, b, p), 0.0, linear(t, DOWN.0, DOWN.1), &[]);
        fframes::svgr!(<path d={d} fill="none" stroke={RED} stroke-width="5.5" stroke-linejoin="round" opacity={shown} />)
    }
}
