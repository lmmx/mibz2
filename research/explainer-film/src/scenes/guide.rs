//! Which call to use, and what it costs in memory and waiting.

use crate::kit::act::Act;
use crate::kit::caption::Cue;
use crate::kit::frame::source;
use crate::kit::look::{Anchor, INK, INK2, mono, rich, serif};
use crate::kit::stage::{CALLS, World, calls};
use crate::kit::time::{arrive, ease, lerp};
use fframes::Svgr;
use std::sync::Arc;

#[derive(Debug)]
pub struct Guide(pub Arc<World>);

const SECONDS: f32 = 16.0;

/// The table is up soon, and stands. The narrator goes through it. Nothing is on screen but the table.
const CUES: &[Cue] = &[
    Cue { from: 1.0, to: 3.9, text: "", say: "A pipe or a file: BzReader parallel." },
    Cue { from: 4.0, to: 6.5, text: "", say: "A file in memory: parallel in memory." },
    Cue { from: 6.6, to: 10.5, text: "", say: "One result, in one piece: decode parallel, all at the end." },
    Cue { from: 10.6, to: 12.5, text: "", say: "One thread: BzReader new." },
    Cue { from: 12.6, to: 15.9, text: "", say: "If your program pushes the data in: StreamDecoder." },
];

/// The names come down from the top into their column; at the end the whole table leaves.
const MOVE: (f32, f32) = (0.1, 1.1);
const GONE: (f32, f32) = (15.4, 15.9);

/// Where each column starts, and its head.
const COLUMNS: [(f32, &str); 5] =
    [(92.0, "you have"), (471.0, "the call"), (1044.0, "memory"), (1265.0, "first bytes"), (1626.0, "limited by")];

/// The rule under the heads, and the heights of the large and of the small rows.
const TOP: f32 = 140.0;
const LARGE: f32 = 172.0;
const SMALL: f32 = 92.0;

/// One of the three calls. The cells beside its name, and when each of the five arrives.
struct Row {
    have: &'static str,
    memory: &'static str,
    first: &'static str,
    limit: &'static str,
    at: [f32; 5],
}

/// In the order of [`CALLS`]. The first reader fills one chunk, `CHUNK` in the decoder's `src/read.rs`, before
/// it looks for a block.
const ROWS: [Row; 3] = [
    Row {
        have: "a pipe, a socket,\nor a file",
        memory: "a few blocks\nper thread",
        first: "after 4 MiB of input,\nor at its end",
        limit: "one thread,\nin order",
        at: [1.1, 1.25, 1.4, 1.6, 1.8],
    },
    Row {
        have: "a whole .bz2, read\nor mapped to memory",
        memory: "a few blocks\nper thread",
        first: "after a search\nfor block marks",
        limit: "your cores",
        at: [2.5, 2.65, 2.8, 3.0, 3.2],
    },
    Row {
        have: "the whole .bz2, and\nroom for the result",
        memory: "the whole\nresult",
        first: "when all\nis done",
        limit: "cores and\nnew memory",
        at: [3.9, 4.05, 4.2, 4.4, 4.6],
    },
];

/// The two rows below: what you have, the calls, and when they arrive.
const OTHERS: [(&str, &str, f32); 2] = [
    ("one thread", "`BzReader::new`, or `decode`", 5.4),
    ("data you push in", "`StreamDecoder`, whose `next_block` lends you each block", 6.0),
];

/// Where the second and the third call search for blocks; and the calls' names in Python.
const WHERE: f32 = 3.2;
const PYTHON: f32 = 6.8;

impl Act for Guide {
    const NAME: &'static str = "Guide";
    const CHAPTER: Option<&'static str> = None;

    fn seconds(&self) -> f32 {
        SECONDS
    }

    fn cues(&self) -> &[Cue] {
        CUES
    }

    fn draw<'a>(&'a self, t: f32) -> Svgr<'a> {
        if t <= MOVE.0 {
            return calls([1.0; 3]);
        }
        if t >= GONE.1 {
            return Svgr::empty();
        }
        let rows: Vec<Svgr<'a>> = (0..ROWS.len()).map(|i| row(t, i)).collect();
        let others: Vec<Svgr<'a>> = (0..OTHERS.len()).map(|i| other(t, i)).collect();
        fframes::svgr!(<g opacity={1.0 - ease(t, GONE.0, GONE.1)}>
            {heads(t)}{rows}{others}
            <g opacity={arrive(t, PYTHON, PYTHON + 0.4)}>
                {rich(COLUMNS[0].0, 908.0, 36.0, Anchor::Start,
                    "In Python: `mibz2.open` is the first, `mibz2.decompress` the third. The second is for Rust only.")}
            </g>
            <g opacity={arrive(t, WHERE, WHERE + 0.4)}>
                {rich(COLUMNS[0].0, 966.0, 32.0, Anchor::Start,
                    "Only on x86-64 Linux, as a rule with eight or more cores, do the second and third search; elsewhere they read in order, like the first.")}
            </g>
            {source("mibz2 0.5.36", arrive(t, WHERE, WHERE + 0.4))}
        </g>)
    }
}

/// The names of the columns, over the first rule.
fn heads<'a>(t: f32) -> Svgr<'a> {
    let shown = arrive(t, MOVE.1 - 0.4, MOVE.1);
    let names: Vec<Svgr<'a>> =
        COLUMNS.iter().map(|&(x, name)| serif(x, TOP - 24.0, 34.0, INK2, Anchor::Start, name)).collect();
    fframes::svgr!(<g><g opacity={shown}>{names}</g>{rule(TOP, arrive(t, MOVE.1 - 0.5, MOVE.1 + 0.2), 1.0)}</g>)
}

/// A hairline from margin to margin, drawn from the left.
fn rule<'a>(y: f32, grown: f32, strength: f32) -> Option<Svgr<'a>> {
    (grown > 0.0)
        .then(|| fframes::svgr!(<rect x="92" y={y} width={1736.0 * grown} height="1.6" fill={INK2} opacity={strength} />))
}

/// One call's row: its name comes down from the top, the other cells appear beside it from left to right.
fn row<'a>(t: f32, i: usize) -> Svgr<'a> {
    let r = &ROWS[i];
    let y = TOP + LARGE * (i as f32 + 0.5);
    let shown = |k: usize| arrive(t, r.at[k], r.at[k] + 0.4);
    let (name, from) = CALLS[i];
    let down = ease(t, MOVE.0, MOVE.1);
    let (at_x, at_y) = (lerp(from, COLUMNS[1].0, down), lerp(156.0, y + 11.0, down));
    // Until its row's turn a name waits in pale ink
    let ink = if i == 0 { 1.0 } else { lerp(1.0, 0.3, down).max(shown(1)) };
    fframes::svgr!(<g>
        {cell(COLUMNS[0].0, y, r.have, shown(0))}
        <g opacity={ink}>{mono(at_x, at_y, 32.0, true, INK, Anchor::Start, name)}</g>
        {cell(COLUMNS[2].0, y, r.memory, shown(2))}
        {cell(COLUMNS[3].0, y, r.first, shown(3))}
        {cell(COLUMNS[4].0, y, r.limit, shown(4))}
        {rule(TOP + LARGE * (i + 1) as f32, arrive(t, r.at[4], r.at[4] + 0.7), 0.4)}
    </g>)
}

/// A cell of one or two lines, centred on `y`.
fn cell<'a>(x: f32, y: f32, text: &str, shown: f32) -> Svgr<'a> {
    let lines: Vec<&str> = text.split('\n').collect();
    let first = y + 12.0 - 24.0 * (lines.len() - 1) as f32;
    let set: Vec<Svgr<'a>> =
        lines.iter().enumerate().map(|(k, l)| rich(x, first + 48.0 * k as f32, 38.0, Anchor::Start, l)).collect();
    fframes::svgr!(<g opacity={shown}>{set}</g>)
}

fn other<'a>(t: f32, i: usize) -> Svgr<'a> {
    let (have, call, at) = OTHERS[i];
    let y = TOP + 3.0 * LARGE + SMALL * (i as f32 + 0.5) + 12.0;
    fframes::svgr!(<g>
        <g opacity={arrive(t, at, at + 0.4)}>{rich(COLUMNS[0].0, y, 36.0, Anchor::Start, have)}</g>
        <g opacity={arrive(t, at + 0.4, at + 0.8)}>{rich(COLUMNS[1].0, y, 36.0, Anchor::Start, call)}</g>
        {rule(TOP + 3.0 * LARGE + SMALL * (i + 1) as f32, arrive(t, at + 0.4, at + 1.1), if i == 1 { 1.0 } else { 0.4 })}
    </g>)
}
