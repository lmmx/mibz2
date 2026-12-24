//! From the text to the bits: counts, rotations, the sort, the last column.

use crate::kit::act::Act;
use crate::kit::bits::{BitLook, BitPose, CODE_HEIGHT};
use crate::kit::caption::Cue;
use crate::kit::frame::{SMALL, bracket, counter, heading, numbered, tag};
use crate::kit::line::LinePose;
use crate::kit::look::{Anchor, INK, INK2, MONO, RED, SERIF, hue, letter, mono, rich};
use crate::kit::rails::tile;
use crate::kit::ribbon::{Point, stroke};
use crate::kit::stage::World;
use crate::kit::time::{depart, ease, lerp, linear, window};
use fframes::Svgr;
use std::collections::BTreeMap;
use std::f32::consts::FRAC_PI_2;
use std::fmt::Write;
use std::ops::Range;
use std::sync::Arc;

#[derive(Debug)]
pub struct Arrange(pub Arc<World>);

const SECONDS: f32 = 27.0;

const CUES: &[Cue] = &[
    Cue {
        from: 0.5,
        to: 4.9,
        text: "First, long repeats: four equal letters, then a count.",
        say: "bzip2 shortens long repeats first: six exclamation marks become four, and a count.",
    },
    Cue {
        from: 5.3,
        to: 9.8,
        text: "Take every rotation, and sort them.",
        say: "Then it sorts every rotation of the text, like words in a dictionary. It stores only where each one starts.",
    },
    Cue {
        from: 12.3,
        to: 17.0,
        text: "Rows that begin alike often end in the same letter.",
        say: "Rows that begin alike stand together. These six begin with n, and in the text each follows an a.",
    },
    Cue {
        from: 17.4,
        to: 21.6,
        text: "Store only the last column, and the number 14.",
        say: "Only the last column is stored, and the number of the text's own row: fourteen.",
    },
    Cue {
        from: 22.0,
        to: 26.8,
        text: "Runs of equal letters pack into 66 bits.",
        say: "Runs of equal letters are cheap to write: sixty-six bits. The fourteen goes into the block's header.",
    },
];

/// The bracket lets go of two letters, they become a count, and the line closes up.
const BRACKET: f32 = 0.8;
const LET_GO: (f32, f32) = (1.7, 2.1);
const MERGE: (f32, f32) = (2.1, 2.7);
const CLOSE: (f32, f32) = (2.95, 3.65);
/// The letters become tiles, the first row of the plate.
const TILES: (f32, f32) = (4.95, 5.35);
/// The second and the third row: a copy comes out, and its first letter goes round. Then the rest.
const SECOND: [(f32, f32); 2] = [(5.45, 5.8), (5.85, 7.0)];
const THIRD: [(f32, f32); 2] = [(7.0, 7.2), (7.2, 7.7)];
const REST: (f32, f32) = (7.7, 8.8);
/// The text's own row is outlined, and all rows go to their sorted places.
const OWN: f32 = 8.85;
const SORT: (f32, f32) = (9.4, 11.4);
/// Six rows that begin alike: their first letters, their last. One of them is lifted out, and its
/// end goes round to its front.
const STEP_BACK: (f32, f32) = (12.4, 12.9);
const BEGIN: f32 = 12.7;
const END: f32 = 13.15;
const LIFT: (f32, f32) = (13.7, 14.5);
const ROUND: (f32, f32) = (14.6, 15.5);
/// The last column steps forward, the others leave, and it falls over onto the lower rail.
const FORWARD: (f32, f32) = (17.0, 17.4);
const LEAVE: f32 = 17.4;
const FALL: (f32, f32) = (18.7, 20.8);
/// The codes take their tiles, one code after another. Then the whole file is named, and the number of
/// the text's own row goes to its place in those words: it is in the file too.
const PACK: f32 = 21.9;
const FLIGHT: f32 = 0.7;
const FILE: (f32, f32) = (23.3, 26.8);
const FILED: (f32, f32) = (23.15, 23.9);
/// The middle of its place there, measured in the words' type, and their base line.
const HEADER: (f32, f32) = (399.0, 246.0);

/// A group's letter stands this far to the left of its first cells.
const TAB: f32 = 50.0;

/// How present the rows are that step back.
const QUIET: f32 = 0.25;

/// Between `linear` and `ease`: a long way at a pace the eye can follow.
fn steady(t: f32, a: f32, b: f32) -> f32 {
    0.5 * (linear(t, a, b) + ease(t, a, b))
}

/// Row `r` of `n` at `t`: how far it has come out from under the row above, and how far its first
/// letter has gone round to the end. The second row takes its time, the third less, and the rest
/// follow in one go, four of them under way at once.
fn written(t: f32, r: usize, n: usize) -> (f32, f32) {
    match r {
        0 => (1.0, 1.0),
        1 => (ease(t, SECOND[0].0, SECOND[0].1), linear(t, SECOND[1].0, SECOND[1].1)),
        2 => (ease(t, THIRD[0].0, THIRD[0].1), linear(t, THIRD[1].0, THIRD[1].1)),
        _ => {
            let front = lerp(3.0, n as f32 + 3.0, steady(t, REST.0, REST.1));
            (((front - r as f32) / 4.0).clamp(0.0, 1.0), 1.0)
        }
    }
}

/// All rotations, 33 cells by 33: the left and upper edge, and the side of a cell.
#[derive(Debug, Clone, Copy)]
struct Plate {
    x: f32,
    y: f32,
    cell: f32,
}

impl Plate {
    /// A few rows are as large as the text line and start in its place. For all `n` the picture pulls back.
    fn holding(line: LinePose, rows: f32, n: usize) -> Self {
        let few = 6.0;
        let left = 1.0 - ((rows - few) / (n as f32 - few)).clamp(0.0, 1.0);
        let p = 1.0 - left.powf(1.6);
        let cell = lerp(line.col, 20.0, p);
        Self { x: line.at(0) + n as f32 * (line.col - cell) / 2.0, y: lerp(line.y - line.col / 2.0, 204.0, p), cell }
    }

    /// Centre of the cell in a column and a row. Both may lie between two places.
    fn mid(&self, column: f32, row: f32) -> Point {
        (self.x + (column + 0.5) * self.cell, self.y + (row + 0.5) * self.cell)
    }

    /// An outline around columns and rows.
    fn frame<'a>(&self, columns: Range<f32>, rows: Range<f32>, opacity: f32) -> Svgr<'a> {
        let (x, y) = (self.x + columns.start * self.cell - 3.0, self.y + rows.start * self.cell - 3.0);
        let (w, h) = ((columns.end - columns.start) * self.cell + 6.0, (rows.end - rows.start) * self.cell + 6.0);
        fframes::svgr!(<rect x={x} y={y} width={w} height={h} rx="5" fill="none" stroke={RED} stroke-width="4.5"
            opacity={opacity} />)
    }

    /// Cells at the given places, column and row: flat colour, the letter in white.
    fn cells<'a>(&self, each: impl Iterator<Item = (Point, u8)>, opacity: f32) -> Svgr<'a> {
        if opacity <= 0.0 {
            return Svgr::empty();
        }
        let (side, r) = (self.cell * 0.93, self.cell * 0.06);
        let (flat, turn) = (side - 2.0 * r, format!("a{r:.2} {r:.2} 0 0 1"));
        let mut paths: BTreeMap<&'static str, String> = BTreeMap::new();
        let letters: Vec<Svgr<'a>> = each
            .map(|((column, row), b)| {
                let (x, y) = self.mid(column, row);
                let (left, top) = (x - side / 2.0 + r, y - side / 2.0);
                let d = paths.entry(hue(b)).or_default();
                let _ = write!(d, "M{left:.2} {top:.2}h{flat:.2}{turn} {r:.2} {r:.2}v{flat:.2}{turn} -{r:.2} {r:.2}");
                let _ = write!(d, "h-{flat:.2}{turn} -{r:.2} -{r:.2}v-{flat:.2}{turn} {r:.2} -{r:.2}Z");
                letter(x, y, self.cell * 0.73, "#FFFFFF", b)
            })
            .collect();
        let fields: Vec<Svgr<'a>> = paths.into_iter().map(|(fill, d)| fframes::svgr!(<path d={d} fill={fill} />)).collect();
        fframes::svgr!(<g opacity={opacity}>{fields}{letters}</g>)
    }
}

/// The way from one end of a row to the other: straight out of it, round a corner, and along.
const OUT: f32 = 1.3;
const BEND: f32 = 0.6;

/// Its two straight ends and its corners, and all of it, `across` columns wide.
fn lengths(across: f32) -> (f32, f32, f32) {
    let (straight, corner) = (OUT - BEND, BEND * FRAC_PI_2);
    (straight, corner, 2.0 * (straight + corner - BEND) + across)
}

/// Where it bends, as parts of the way.
fn bends(across: f32) -> [f32; 5] {
    let (straight, corner, total) = lengths(across);
    let (a, b) = (straight / total, (straight + corner) / total);
    [a, b, 0.5, 1.0 - b, 1.0 - a]
}

/// From one end of a row to the other, `v` of the way: out of the row, along it, and in again.
fn around(across: f32, v: f32) -> Point {
    let (out, r) = (OUT, BEND);
    let (straight, corner, total) = lengths(across);
    let near = (v * total).min(total - v * total);
    let (x, y) = if near < straight {
        (0.0, near)
    } else if near < straight + corner {
        let (sin, cos) = ((near - straight) / r).sin_cos();
        (r - r * cos, straight + r * sin)
    } else {
        (near - straight - corner + r, out)
    };
    (if v > 0.5 { across - x } else { x }, y)
}

/// Words about letters: what stands between backticks has the letter's own colour.
fn about<'a>(x: f32, y: f32, text: &str) -> Svgr<'a> {
    let spans: Vec<Svgr<'a>> = text
        .split('`')
        .enumerate()
        .filter(|(_, part)| !part.is_empty())
        .map(|(i, part)| {
            let part = part.to_owned();
            if i % 2 == 0 {
                return fframes::svgr!(<tspan>{part}</tspan>);
            }
            let fill = hue(part.as_bytes()[0]);
            fframes::svgr!(<tspan font-family={MONO} font-size="32" font-weight="700" fill={fill}>{part}</tspan>)
        })
        .collect();
    fframes::svgr!(<text x={x} y={y} font-family={SERIF} font-size="36" font-weight="600" fill={INK}>{spans}</text>)
}

impl Act for Arrange {
    const NAME: &'static str = "Arrange";
    const CHAPTER: Option<&'static str> = Some("How bzip2 arranges a text");

    fn seconds(&self) -> f32 {
        SECONDS
    }

    fn cues(&self) -> &[Cue] {
        CUES
    }

    fn draw<'a>(&'a self, t: f32) -> Svgr<'a> {
        let picture = if t < TILES.0 {
            self.shorten(t)
        } else if t < SORT.0 {
            self.rotations(t)
        } else if t < LEAVE {
            fframes::svgr!(<g>{self.sorted(t)}{self.tabs(t)}</g>)
        } else if t < FALL.0 {
            self.last_column(t)
        } else if t < PACK {
            self.fall(t)
        } else {
            self.pack(t)
        };
        fframes::svgr!(<g>
            {heading(t, "How bzip2 arranges a text")}{tag(SMALL, ease(t, CUES[1].from, CUES[1].from + 0.4))}
            {self.length(t)}{picture}{self.own_row(t)}{self.alike(t)}
        </g>)
    }
}

impl Arrange {
    /// Letter `j` of the rotation that starts at letter `k`.
    fn rotation(&self, k: usize, j: usize) -> u8 {
        let b = &self.0.trace.mini.block;
        b[(k + j) % b.len()]
    }

    /// The rows of each first letter, from the top.
    fn groups(&self) -> Vec<Range<usize>> {
        let mut end = 0;
        let same = self.0.trace.mini.first.chunk_by(|a, b| a == b);
        same.map(|rows| {
            end += rows.len();
            end - rows.len()..end
        })
        .collect()
    }

    /// The six rows that are looked at: the last group.
    fn six(&self) -> Range<usize> {
        self.groups().pop().expect("at least one row")
    }

    /// The plate with all its rows.
    fn plate(&self) -> Plate {
        let n = self.0.trace.mini.n;
        Plate::holding(self.0.stage.pose, n as f32, n)
    }

    /// Six equal letters become four and a count.
    fn shorten<'a>(&'a self, t: f32) -> Svgr<'a> {
        let (s, repeat) = (&self.0.stage, &self.0.trace.mini.rle1[0]);
        let (typed, line, text) = (s.whole.top(), s.pose, &s.whole.letters);
        let (merge, close) = (ease(t, MERGE.0, MERGE.1), ease(t, CLOSE.0, CLOSE.1));
        // The first of the letters that the count stands for, and the middle of them
        let count = repeat.text_at + repeat.length - repeat.count as usize;
        let middle = (typed.at(count) + typed.at(text.len())) / 2.0;
        let turned = linear(merge, 0.75, 1.0);
        let mark = |x: f32, b: u8, opacity: f32| {
            let drawn = letter(x, typed.y, lerp(40.0, 38.0, close), hue(b), b);
            fframes::svgr!(<g opacity={opacity}>{drawn}</g>)
        };
        let letters: Vec<Svgr<'a>> = text
            .iter()
            .enumerate()
            .map(|(k, &b)| {
                let from = typed.at(k) + typed.col / 2.0;
                if k < count {
                    mark(lerp(from, line.at(k) + line.col / 2.0, close), b, 1.0)
                } else {
                    mark(lerp(from, middle, merge), b, 1.0 - turned)
                }
            })
            .collect();
        let edge = |k: usize| lerp(typed.at(k), line.at(k), close);
        let held = ease(t, LET_GO.0, LET_GO.1);
        let end = lerp(edge(text.len()), edge(count), held);
        let times = lerp(repeat.length as f32, (count - repeat.text_at) as f32, held).round();
        fframes::svgr!(<g>
            {letters}
            {(turned > 0.0).then(|| mark(lerp(middle, line.at(count) + line.col / 2.0, close), repeat.count, turned))}
            {bracket(edge(repeat.text_at) + 6.0, end - 6.0, 114.0, &format!("{times} times"), window(t, BRACKET, 4.9, 0.35))}
        </g>)
    }

    /// A rule under the line, and its length: 34 letters, then 33 bytes.
    fn length<'a>(&self, t: f32) -> Svgr<'a> {
        let shown = window(t, 0.5, TILES.1, 0.35);
        if shown <= 0.0 {
            return Svgr::empty();
        }
        let s = &self.0.stage;
        let (typed, line, letters, bytes) = (s.whole.top(), s.pose, s.whole.letters.len(), s.text.len());
        let close = ease(t, CLOSE.0, CLOSE.1);
        let (x0, x1) = (lerp(typed.at(0), line.at(0), close), lerp(typed.at(letters), line.at(bytes), close));
        let (mid, gap) = ((x0 + x1) / 2.0, lerp(104.0, 200.0, linear(close, 0.0, 0.6)));
        let d = format!("M{x0:.1} 226V246M{x0:.1} 236H{:.1}M{:.1} 236H{x1:.1}M{x1:.1} 226V246", mid - gap, mid + gap);
        fframes::svgr!(<g opacity={shown}>
            <path d={d} fill="none" stroke={INK2} stroke-width="2.5" />
            {counter(mid, 247.0, &letters.to_string(), "letters", 1.0 - linear(close, 0.0, 0.4))}
            {counter(mid, 247.0, &bytes.to_string(), "bytes, with the count", linear(close, 0.6, 1.0))}
        </g>)
    }

    /// Every rotation, one under the other. Each is a copy of the row above, with the first letter
    /// gone round to the end.
    fn rotations<'a>(&'a self, t: f32) -> Svgr<'a> {
        let (n, line) = (self.0.trace.mini.n, self.0.stage.pose);
        let rows: Vec<(f32, f32)> = (0..n).map(|r| written(t, r, n)).take_while(|w| w.0 > 0.0).collect();
        let plate = Plate::holding(line, rows.iter().map(|w| w.0).sum(), n);
        let (mut at, mut lying, mut way, mut going) = (-1.0, Vec::new(), None, None);
        for (r, &(out, gone)) in rows.iter().enumerate() {
            at += out;
            let k = if gone < 1.0 { r - 1 } else { r };
            if gone <= 0.0 || gone >= 1.0 {
                lying.push(plate.cells((0..n).map(|j| ((j as f32, at), self.rotation(k, j))), 1.0));
                continue;
            }
            let shift = ease(gone, 0.2, 0.8);
            lying.push(plate.cells((1..n).map(|j| ((j as f32 - shift, at), self.rotation(k, j))), 1.0));
            let place = |v: f32| {
                let (x, y) = around((n - 1) as f32, v);
                (x, at + y)
            };
            let (v, marked) = (steady(gone, 0.0, 1.0), window(gone, 0.0, 1.0, 0.08));
            let (x, y) = place(v);
            let trail = |v: f32| plate.mid(place(v).0, place(v).1);
            let d = stroke(trail, 0.0, v, &bends((n - 1) as f32));
            way = Some(fframes::svgr!(<path d={d} fill="none" stroke={RED} stroke-width="3" opacity={marked} />));
            going = Some(fframes::svgr!(<g>
                {plate.cells(std::iter::once(((x, y), self.rotation(k, 0))), 1.0)}{plate.frame(x..x + 1.0, y..y + 1.0, marked)}
            </g>));
        }
        // A row comes out from under the one above
        lying.reverse();
        // The first row is the line of letters itself
        let plain = (t < TILES.1).then(|| {
            let mark = |(k, &b)| letter(line.at(k) + line.col / 2.0, line.y, 38.0, hue(b), b);
            let each: Vec<Svgr<'a>> = self.0.trace.mini.block.iter().enumerate().map(mark).collect();
            fframes::svgr!(<g>{each}</g>)
        });
        fframes::svgr!(<g>{plain}{way}<g opacity={linear(t, TILES.0, TILES.1)}>{lying}</g>{going}</g>)
    }

    /// When the row that belongs in place `r` sets out, and when it lands: the upper places first.
    fn moving(&self, r: usize) -> (f32, f32) {
        let late = 0.7;
        let start = SORT.0 + late * r as f32 / (self.0.trace.mini.n - 1) as f32;
        (start, start + SORT.1 - SORT.0 - late)
    }

    /// Where rotation `k` is while the rows are sorted: how far left of its place, and its row.
    fn travel(&self, t: f32, k: usize) -> Point {
        let r = self.0.trace.mini.walk[k];
        let (from, to, (start, lands)) = (k as f32, r as f32, self.moving(r));
        let p = ease(t, start, lands);
        // Rows on their way up pass outside
        let aside = if to < from { 0.28 * (from - to) * 4.0 * p * (1.0 - p) } else { 0.0 };
        (-aside, lerp(from, to, p))
    }

    /// All rows go to their sorted places in one movement. Afterwards six of them are meant, and
    /// then the last column.
    fn sorted<'a>(&'a self, t: f32) -> Svgr<'a> {
        let (m, plate, six) = (&self.0.trace.mini, self.plate(), self.six());
        let (back, forward) = (ease(t, STEP_BACK.0, STEP_BACK.1), ease(t, FORWARD.0, FORWARD.1));
        // From back to front: rows on their way up, rows on their way down, the text's own row
        let mut order: Vec<usize> = (0..m.n).collect();
        order.sort_by_key(|&k| (k == 0, m.walk[k] > k, m.walk[k]));
        let rows: Vec<Svgr<'a>> = order
            .iter()
            .map(|&k| {
                let (dx, y) = self.travel(t, k);
                let light = lerp(1.0, QUIET, if six.contains(&m.walk[k]) { forward } else { back });
                let place = |j: usize| ((j as f32 + dx, y), self.rotation(k, j));
                fframes::svgr!(<g>
                    {plate.cells((0..m.n - 1).map(place), light)}
                    {plate.cells(std::iter::once(place(m.n - 1)), light.max(forward))}
                </g>)
            })
            .collect();
        fframes::svgr!(<g>{rows}</g>)
    }

    /// Rows that begin alike stand together now. Each group gets its letter as soon as it is complete.
    fn tabs<'a>(&'a self, t: f32) -> Svgr<'a> {
        let (first, plate, six) = (&self.0.trace.mini.first, self.plate(), self.six());
        let back = ease(t, STEP_BACK.0, STEP_BACK.1);
        let each = self.groups().into_iter().map(|g| {
            let (_, lands) = self.moving(g.end - 1);
            let leaves = if g == six { depart(t, FORWARD.0, FORWARD.1) } else { back };
            let ((x, top), (_, bottom)) = (plate.mid(0.0, g.start as f32), plate.mid(0.0, (g.end - 1) as f32));
            fframes::svgr!(<g opacity={ease(t, lands - 0.05, lands + 0.2) * (1.0 - leaves)}>
                <rect x={x - 23.0} y={top - 8.0} width="3" height={bottom - top + 16.0} fill={INK} opacity={1.0 - back} />
                {letter(x - TAB, (top + bottom) / 2.0, 34.0, hue(first[g.start]), first[g.start])}
            </g>)
        });
        fframes::svgr!(<g>{each.collect::<Vec<Svgr<'a>>>()}</g>)
    }

    /// The text's own row, outlined, and its number, which stays with the last column and goes into the
    /// file.
    fn own_row<'a>(&'a self, t: f32) -> Svgr<'a> {
        let shown = window(t, OWN, FILE.1, 0.35);
        if shown <= 0.0 {
            return Svgr::empty();
        }
        let (m, rails, plate) = (&self.0.trace.mini, &self.0.stage.plain, self.plate());
        let (_, row) = self.travel(t, 0);
        let (x, y) = plate.mid(m.n as f32, row);
        let (back, forward) = (ease(t, STEP_BACK.0, STEP_BACK.1), ease(t, FORWARD.0, FORWARD.1));
        let own = shown * (1.0 - back);
        // On the rails the numbers stand above. It goes up first, clear of the falling column
        let (up, across) = (ease(t, FALL.0 + 0.55, FALL.0 + 1.2), ease(t, FALL.0 + 0.6, FALL.0 + 1.35));
        let over = (rails.row(m.primary) + rails.col / 2.0, rails.above());
        let filed = ease(t, FILED.0, FILED.1);
        let at = (lerp(x + 24.0, over.0, across), lerp(y + 13.0, over.1, up));
        let at = (lerp(at.0, HEADER.0, filed), lerp(at.1, HEADER.1, filed));
        let size = lerp(36.0, 30.0, across);
        fframes::svgr!(<g>
            {plate.frame(0.0..m.n as f32, row..row + 1.0, own)}
            <g opacity={own}>{rich(x + 56.0, y + 12.0, 36.0, Anchor::Start, "the text’s own row")}</g>
            {numbered(at.0, at.1, size, shown * forward)}
            <g opacity={shown * lerp(1.0, 0.4, back * (1.0 - forward))}>
                {mono(at.0, at.1, size, true, INK, Anchor::Middle, (row.round() as usize).to_string())}
            </g>
            <g opacity={window(t, FALL.1 - 0.3, PACK + 0.3, 0.35)}>
                {rich(over.0, over.1 + 60.0, 36.0, Anchor::Middle, "the text’s own row")}
            </g>
        </g>)
    }

    /// Six rows that begin alike, and the letter that comes before each of them.
    fn alike<'a>(&'a self, t: f32) -> Svgr<'a> {
        if !(BEGIN..FORWARD.1).contains(&t) {
            return Svgr::empty();
        }
        let (m, plate, six) = (&self.0.trace.mini, self.plate(), self.six());
        let (rows, n) = (six.start as f32..six.end as f32, m.n as f32);
        let (begin, end) = (window(t, BEGIN, FORWARD.1, 0.4), window(t, END, FORWARD.1, 0.4));
        let (left, y) = plate.mid(0.0, (rows.start + rows.end - 1.0) / 2.0);
        let (right, _) = plate.mid(n - 1.0, 0.0);
        fframes::svgr!(<g>
            {plate.frame(0.0..1.0, rows.clone(), begin)}
            <g opacity={begin}>{rich(left - TAB - 21.0, y + 11.0, 36.0, Anchor::End, "they begin with")}</g>
            {plate.frame(n - 1.0..n, rows, end)}
            <g opacity={end}>{about(right + 32.0, y + 11.0, &format!("and end in `{}`", m.last[six.start] as char))}</g>
            {self.lifted(t)}
        </g>)
    }

    /// One of them, put back into the text: its last letter comes just before its first.
    fn lifted<'a>(&'a self, t: f32) -> Svgr<'a> {
        let up = ease(t, LIFT.0, LIFT.1);
        if up <= 0.0 {
            return Svgr::empty();
        }
        let (m, s, plate) = (&self.0.trace.mini, &self.0.stage, self.plate());
        let (n, row, line) = (m.n, self.six().end - 1, s.pose);
        let place = s.text.rows.iter().position(|&r| r == row).expect("a row of the walk");
        let gone = linear(t, ROUND.0, ROUND.1);
        let (across, over) = around((n - place) as f32, ease(gone, 0.0, 1.0));
        let shift = place as f32 * ease(gone, 0.2, 0.8);
        // It grows once it has passed the labels
        let wide = linear(up, 0.15, 1.0);
        let grown = |small: f32, large: f32| lerp(small * plate.cell, large, wide);
        let (w, h, size) = (grown(0.93, line.col - 7.0), grown(0.93, 54.0), grown(0.73, 38.0));
        let quiet = ease(t, ROUND.1, ROUND.1 + 0.4);
        // Around the tiles that stand at `x0` to `x1`: first the two ends, then the pair
        let ring = |x0: f32, x1: f32, y: f32, opacity: f32| {
            fframes::svgr!(<rect x={x0 - w / 2.0 - 3.0} y={y - h / 2.0 - 3.0} width={x1 - x0 + w + 6.0} height={h + 6.0} rx="6"
                fill="none" stroke={RED} stroke-width="4.5" opacity={opacity} />)
        };
        let middle = |k: usize| line.at(k) + line.col / 2.0;
        let each: Vec<Svgr<'a>> = (0..n)
            .map(|j| {
                // The last letters go over the others to the front
                let (slot, high) = if j + place >= n { (j as f32 - across, over) } else { (j as f32 + shift, 0.0) };
                let from = plate.mid(j as f32, row as f32);
                let to = (line.at(0) + (slot + 0.5) * line.col, line.y - high * line.col);
                let (x, y) = (lerp(from.0, to.0, wide), lerp(from.1, to.1, up));
                let (b, end) = (self.rotation(place, j), j == 0 || j + 1 == n);
                let ringed = end.then(|| ring(x, x, y, ease(t, LIFT.0, LIFT.0 + 0.2) * (1.0 - quiet)));
                let plain = (!end && quiet > 0.0).then(|| letter(x, y, size, hue(b), b));
                let solid = if end { 1.0 } else { 1.0 - quiet };
                fframes::svgr!(<g>{plain}<g opacity={solid}>{tile(x, y, w, h, size, b)}</g>{ringed}</g>)
            })
            .collect();
        let (begins, ends) = (m.first[row] as char, m.last[row] as char);
        fframes::svgr!(<g opacity={1.0 - depart(t, FORWARD.0, FORWARD.1)}>
            {each}
            {ring(middle(place - 1), middle(place), line.y, quiet)}
            <g opacity={quiet}>{about(line.x, 240.0, &format!("`{ends}` comes just before `{begins}`"))}</g>
        </g>)
    }

    /// The other columns leave, from the left.
    fn last_column<'a>(&'a self, t: f32) -> Svgr<'a> {
        let (m, plate) = (&self.0.trace.mini, self.plate());
        let columns: Vec<Svgr<'a>> = (0..m.n)
            .map(|j| {
                let start = LEAVE + 0.012 * j as f32;
                let light = if j + 1 == m.n { 1.0 } else { QUIET * (1.0 - ease(t, start, start + 0.28)) };
                plate.cells((0..m.n).map(|k| ((j as f32, m.walk[k] as f32), self.rotation(k, j))), light)
            })
            .collect();
        fframes::svgr!(<g>{columns}</g>)
    }

    /// The last column falls over onto the lower rail, its top first.
    fn fall<'a>(&'a self, t: f32) -> Svgr<'a> {
        let (s, m, plate) = (&self.0.stage, &self.0.trace.mini, self.plate());
        if t >= FALL.1 {
            return s.column();
        }
        let r = &s.plain;
        let late = 1.0;
        let each: Vec<Svgr<'a>> = (0..m.n)
            .map(|row| {
                let start = FALL.0 + late * row as f32 / m.n as f32;
                let p = ease(t, start, start + FALL.1 - FALL.0 - late);
                let (sin, cos) = (p * FRAC_PI_2).sin_cos();
                let from = plate.mid((m.n - 1) as f32, row as f32);
                let x = r.row(row) + r.col / 2.0;
                let at = (lerp(from.0, x, sin), lerp(r.floor - r.tile / 2.0, from.1, cos));
                let grown = |small: f32, large: f32| lerp(small * plate.cell, large, p);
                fframes::svgr!(<g>
                    <g opacity={ease(p, 0.85, 1.0)}>{(row != m.primary).then(|| r.number(x, row, false))}{self.foot(row)}</g>
                    {tile(at.0, at.1, grown(0.93, r.tile_w()), grown(0.93, r.tile - 2.0), grown(0.73, r.letter()), m.last[row])}
                </g>)
            })
            .collect();
        fframes::svgr!(<g>{each}</g>)
    }

    /// The lower rail under one row.
    fn foot<'a>(&self, row: usize) -> Svgr<'a> {
        let r = &self.0.stage.plain;
        let x = r.row(row) + (r.col - r.tile_w()) / 2.0;
        fframes::svgr!(<rect x={x} y={r.floor + 2.0} width={r.tile_w()} height="2" fill={INK} opacity="0.55" />)
    }

    /// Each code takes the tiles of the rows it writes. The last one writes none: it ends the block.
    fn pack<'a>(&'a self, t: f32) -> Svgr<'a> {
        let (s, m, pose) = (&self.0.stage, &self.0.trace.mini, BitPose::TOP);
        let r = &s.plain;
        // The first sets out alone, the others follow faster and faster
        let start = |k: usize| PACK + 0.036 * k as f32 + 0.4 * k as f32 / (k as f32 + 1.0);
        let lands = |k: usize| start(k) + FLIGHT;
        let shown = |k: usize| ease(t, lands(k) - 0.1, lands(k) + 0.1);
        let tint = |k: usize| if s.bits.symbols[k].rows > 0 { 1.0 - ease(t, lands(k) + 0.1, lands(k) + 0.5) } else { 0.0 };
        let codes = s.bits.draw(pose, BitLook { shown: &shown, tint: &tint, ..BitLook::PLAIN });
        let mut tiles: Vec<Svgr<'a>> = Vec::new();
        for (k, c) in s.bits.symbols.iter().enumerate() {
            let p = ease(t, start(k), lands(k));
            let (a, b) = s.bits.span(pose, k);
            for i in 0..c.rows {
                let (row, part) = (c.row + i, (b - a) / c.rows as f32);
                let (from, to) = (r.row(row) + r.col / 2.0, a + (i as f32 + 0.5) * part);
                let close = ease(p, 0.3, 1.0);
                let (w, h) = (lerp(r.tile_w(), part - 2.0, close), lerp(r.tile - 2.0, CODE_HEIGHT, close));
                let size = lerp(r.letter(), (part * 0.9).min(30.0), close);
                let at = (lerp(from, to, p), lerp(r.floor - r.tile / 2.0, pose.y, p));
                tiles.push(fframes::svgr!(<g>
                    <g opacity={1.0 - ease(p, 0.0, 0.2)}>{self.foot(row)}</g>
                    <g opacity={1.0 - shown(k)}>{tile(at.0, at.1, w, h, size, m.last[row])}</g>
                </g>));
            }
        }
        let numbers: Vec<Svgr<'a>> =
            (0..m.n).filter(|&q| q != m.primary).map(|q| r.number(r.row(q) + r.col / 2.0, q, false)).collect();
        let words = format!(", headers and tables: {} bytes", m.stream.len() / 2);
        fframes::svgr!(<g>
            <g opacity={1.0 - ease(t, PACK, PACK + 0.35)}>{numbers}</g>
            {codes}{tiles}
            <g opacity={window(t, FILE.0, FILE.1, 0.35)}>
                {rich(pose.x, HEADER.1, 36.0, Anchor::Start, "with row number")}
                <g opacity={ease(t, FILED.1 - 0.15, FILED.1 + 0.2)}>
                    {rich(HEADER.0 + 30.0, HEADER.1, 36.0, Anchor::Start, &words)}
                </g>
            </g>
        </g>)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trace::Trace;

    fn scene() -> Arrange {
        Arrange(World::new(Trace::load()))
    }

    /// The plate as it is sorted here is the block's rotations in order, and the trace's rows.
    #[test]
    fn rows_are_the_sorted_rotations() {
        let scene = scene();
        let m = &scene.0.trace.mini;
        let mut rows = vec![Vec::new(); m.n];
        for k in 0..m.n {
            rows[m.walk[k]] = (0..m.n).map(|j| scene.rotation(k, j)).collect();
            assert_eq!(scene.travel(SORT.1, k), (0.0, m.walk[k] as f32));
        }
        assert!(rows.windows(2).all(|w| w[0] <= w[1]));
        let column = |j: usize| rows.iter().map(|r| r[j]).collect::<Vec<u8>>();
        assert_eq!((column(0), column(m.n - 1)), (m.first.clone(), m.last.clone()));
        assert_eq!(rows[m.primary], m.block);
    }

    /// What the captions say in words is what the trace holds.
    #[test]
    fn captions_agree_with_the_trace() {
        let scene = scene();
        let (m, six) = (&scene.0.trace.mini, scene.six());
        // One long repeat, at the end of the text, so that every letter before it keeps its place
        assert_eq!(m.rle1.len(), 1);
        let repeat = &m.rle1[0];
        assert_eq!((repeat.length, repeat.count, m.block[m.n - 1]), (6, 2, 2));
        assert_eq!((repeat.text_at, repeat.text_at + repeat.length), (repeat.block_at, m.text.len()));
        assert_eq!(six.len(), 6);
        assert!(six.into_iter().all(|r| (m.first[r], m.last[r]) == (b'n', b'a')));
        assert_eq!((m.primary, m.payload_bits), (14, 66));
        assert_eq!(m.symbols.iter().map(|c| c.code.len()).sum::<usize>(), m.payload_bits);
        assert_eq!(m.symbols.iter().map(|c| c.rows).sum::<usize>(), m.n);
    }
}
