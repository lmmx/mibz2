//! The finished text, its 34 letters, between the two walks that write it: 33 steps above, six hops
//! below. The film opens on this picture and comes back to it.

use super::line::LinePose;
use super::look::{INK, INK2, PAPER, hue, letter};
use super::rails::post;
use super::ribbon::stroke;
use super::time::lerp;
use crate::trace::Miniature;
use fframes::Svgr;

#[derive(Debug)]
pub struct Whole {
    pub letters: Vec<u8>,
    /// Where each step of the ordinary walk starts in the text, and the end. The step that reads
    /// the count writes the two letters it stands for.
    pub steps: Vec<usize>,
    /// The same for the hops from kept row to kept row.
    pub hops: Vec<usize>,
}

/// How much of each part is there.
#[derive(Debug, Clone, Copy)]
pub struct WholeLook {
    /// Opacity of the letters.
    pub letters: f32,
    /// Steps walked above the text, and hops below it. A fraction is the next one under way.
    pub above: f32,
    pub below: f32,
    /// Opacity of a dot at the head of each walk.
    pub dots: f32,
    /// How far the kept stops stand as gold posts.
    pub posts: f32,
}

impl WholeLook {
    /// Both walks done.
    pub const DONE: Self = Self { letters: 1.0, above: 1000.0, below: 1000.0, dots: 0.0, posts: 1.0 };

    /// The letters alone.
    pub const LETTERS: Self = Self { letters: 1.0, above: 0.0, below: 0.0, dots: 0.0, posts: 0.0 };
}

impl Whole {
    pub fn new(t: &Miniature) -> Self {
        // Each byte of the block, and the letters of the text it stands for
        let mut at = 0;
        let mut starts = Vec::with_capacity(t.n + 1);
        for k in 0..t.n {
            starts.push(at);
            at += match t.rle1.iter().find(|r| k == r.block_at + 4) {
                Some(r) => r.length - 4,
                None => 1,
            };
        }
        starts.push(at);
        assert_eq!(at, t.text.len(), "the block's bytes stand for the whole text");
        let kept = |row: &usize| t.open.retained.binary_search(row).is_ok();
        let hops = (0..t.n).filter(|&k| kept(&t.walk[k])).chain([t.n]).map(|k| starts[k]).collect();
        Self { letters: t.text.bytes().collect(), steps: starts, hops }
    }

    /// Across the middle of the picture.
    pub fn middle(&self) -> LinePose {
        let col = 50.0;
        LinePose { x: 960.0 - col * self.letters.len() as f32 / 2.0, col, y: 540.0 }
    }

    /// Higher, with room below for what each walk took.
    pub fn raised(&self) -> LinePose {
        LinePose { y: 430.0, ..self.middle() }
    }

    /// At the top, margin to margin.
    pub fn top(&self) -> LinePose {
        LinePose { x: 92.0, col: 1736.0 / self.letters.len() as f32, y: 156.0 }
    }

    pub fn draw<'a>(&self, pose: LinePose, look: WholeLook) -> Svgr<'a> {
        let letters: Vec<Svgr<'a>> = self
            .letters
            .iter()
            .enumerate()
            .map(|(k, &b)| letter(pose.at(k) + pose.col / 2.0, pose.y, 40.0, hue(b), b))
            .collect();
        let ticks: Vec<Svgr<'a>> = self.hops[..self.hops.len() - 1]
            .iter()
            .map(|&k| post(pose.at(k), pose.y - 36.0, pose.y + 36.0, look.posts))
            .collect();
        let (above, head) = arcs(pose, &self.steps, look.above, -1.0);
        let (below, foot) = arcs(pose, &self.hops, look.below, 1.0);
        let dot = |(x, y): (f32, f32), r: f32, on: f32| {
            fframes::svgr!(<circle cx={x} cy={y} r={r} fill={INK} stroke={PAPER} stroke-width="3" opacity={on} />)
        };
        fframes::svgr!(<g>
            <path d={above} fill="none" stroke={INK2} stroke-width="3" stroke-linejoin="round" />
            <path d={below} fill="none" stroke={INK} stroke-width="5" stroke-linejoin="round" />
            <g opacity={look.letters}>{ticks}{letters}</g>
            {(look.above > 0.0).then(|| dot(head, 9.0, look.dots))}
            {(look.below > 0.0).then(|| dot(foot, 12.0, look.dots))}
        </g>)
    }
}

/// The arcs between `stops`, `done` of them, on one side of the letters; and where the last one ends.
fn arcs(pose: LinePose, stops: &[usize], done: f32, side: f32) -> (String, (f32, f32)) {
    let done = done.min((stops.len() - 1) as f32);
    let mut d = String::new();
    let mut head = (pose.at(stops[0]), pose.y + side * 42.0);
    for (k, w) in stops.windows(2).enumerate().take_while(|(k, _)| (*k as f32) < done) {
        let (a, b) = (pose.at(w[0]), pose.at(w[1]));
        let depth = (16.0 + 7.0 * (w[1] - w[0]) as f32).min(96.0);
        let part = (done - k as f32).min(1.0);
        let arc = |u: f32| (lerp(a, b, u), pose.y + side * (42.0 + 4.0 * u * (1.0 - u) * depth));
        d.push_str(&stroke(arc, 0.0, part, &[]));
        head = arc(part);
    }
    (d, head)
}
