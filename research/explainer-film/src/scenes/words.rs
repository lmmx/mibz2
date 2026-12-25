//! The first-return word: nine letters, the entry that holds them, and the next hop, whose word is a single space.

use super::bundle::{Part, ring};
use crate::kit::act::Act;
use crate::kit::entry::Entry;
use crate::kit::frame::{MINIATURE, tag};
use crate::kit::look::{Anchor, PAPER, RED, rich};
use crate::kit::stage::World;
use crate::kit::time::{ease, window};
use crate::kit::weave::WeaveLook;
use fframes::Svgr;
use std::sync::Arc;

#[derive(Debug)]
pub struct Words(pub Arc<World>);

/// The nine letters are outlined and counted; the two gold rows; the name.
const NINE: f32 = 0.4;
const COUNTED: f32 = 1.4;
const ROWS: f32 = 2.4;
const NAMED: f32 = 3.8;
/// The entry: its letters, then where it leads.
const ENTRY: f32 = 5.2;
const NEXT: f32 = 6.2;
/// The place after them is empty. Then the second hop fills it.
const EMPTY: f32 = 7.4;
const HOP: (f32, f32) = (8.6, 9.6);
const ONE: f32 = 10.2;
/// All of this goes, and the nine steps are back.
const BACK: f32 = 11.6;
const HUNG: f32 = 102.0;

impl Act for Words {
    const NAME: &'static str = "Words";

    fn seconds(&self) -> f32 {
        13.0
    }

    fn draw<'a>(&'a self, t: f32) -> Svgr<'a> {
        let s = &self.0.stage;
        let stops: Vec<usize> = (0..s.text.len()).filter(|&k| s.text.is_kept(k)).collect();
        let (nine, ten) = (stops[1], stops[2]);
        let row = |k: usize| s.text.rows[k];
        let here = 1.0 - ease(t, BACK, BACK + 0.5);
        // The nine steps stay until the entry comes, and are back at the end
        let back = (1.0 - ease(t, ENTRY - 0.5, ENTRY)).max(ease(t, BACK, BACK + 0.5));
        // The numbers of the gold rows hang under their stops: those that are spoken of are outlined
        let gold = |k: usize, shown: f32| {
            let (x, y) = (s.pose.at(k), s.pose.y + HUNG);
            fframes::svgr!(<rect x={x - 25.0} y={y - 23.0} width="50" height="46" rx="7" fill="none" stroke={RED} stroke-width="4.5" opacity={shown} />)
        };
        let half = |a: usize, b: usize| (s.pose.at(a) + s.pose.at(b)) / 2.0;
        let label = |x: f32, words: &str, o: f32| fframes::svgr!(<g opacity={o}>{rich(x, 64.0, 42.0, Anchor::Middle, words)}</g>);
        let (first, second) = (Entry::centred(nine, 520.0), Entry { y: 730.0, ..Entry::centred(nine, 0.0) });
        let hop = ease(t, HOP.0, HOP.1);
        let empty = window(t, EMPTY, HOP.0 + 0.5, 0.3);
        fframes::svgr!(<g>
            {tag(MINIATURE, 1.0)}
            {s.line_kept()}
            <g opacity={back}>
                {s.weave.draw(&s.plain, WeaveLook { light: &|_| 0.4, ..WeaveLook::RIBBONS })}{s.weave.trail(&s.plain, 0.0, nine as f32, 1.0)}
            </g>
            <rect x={s.pose.at(nine) + 4.0} y={s.pose.y - 31.0} width={s.pose.col - 8.0} height="62" fill={PAPER} opacity={here * (1.0 - hop)} />
            {s.text.walker(s.pose, 0.0, nine as f32, 1.0)}
            {s.text.tiles(s.pose, 0, nine, 1.0)}
            {s.text.span(s.pose, 0, nine, 1.0, 1.0)}
            {s.text.span(s.pose, nine, ten, hop, 1.0)}
            {s.text.tiles(s.pose, nine, ten, ease(hop, 0.4, 0.9))}
            {s.text.frame(s.pose, 0, nine, false, window(t, NINE, ENTRY, 0.3))}
            {s.text.frame(s.pose, nine, ten, true, empty)}
            {ring(&s.plain, Part::First, row(0), 1, RED, window(t, ROWS, ENTRY - 0.2, 0.3))}
            {ring(&s.plain, Part::First, row(nine), 1, RED, window(t, ROWS + 0.5, ENTRY - 0.2, 0.3))}
            {gold(0, window(t, ROWS, EMPTY, 0.3))}{gold(nine, window(t, ROWS + 0.5, EMPTY, 0.3))}
            {gold(nine, window(t, HOP.0, ONE + 0.2, 0.3))}{gold(ten, window(t, HOP.1, ONE + 0.2, 0.3))}
            {label(half(0, nine), &format!("`{nine}` characters"), window(t, COUNTED, NAMED, 0.3))}
            <g opacity={window(t, NAMED, EMPTY, 0.3)}>{rich(92.0, 64.0, 42.0, Anchor::Start, "a _first-return word_")}</g>
            {label(half(0, nine), &format!("`{nine}` characters"), window(t, ONE, BACK + 0.4, 0.3))}
            {label(half(nine, ten) + 100.0, "`1` character", window(t, ONE, BACK + 0.4, 0.3))}
            <g opacity={here}>
                {first.draw(row(0), row(nine), &s.text.letters[..nine],
                    [ease(t, ENTRY, ENTRY + 0.4), ease(t, NEXT, NEXT + 0.4), ease(t, ENTRY + 0.4, ENTRY + 0.8)], 1.0)}
                {second.draw(row(nine), row(ten), &s.text.letters[nine..ten],
                    [ease(t, HOP.0, HOP.0 + 0.4), ease(t, HOP.1, HOP.1 + 0.4), hop], 0.0)}
            </g>
        </g>)
    }
}
