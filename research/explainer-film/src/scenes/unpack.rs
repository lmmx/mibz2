//! From the bits back to the last column. Only the table says where a code ends, so the codes are read
//! one after another, and each does one thing: it picks a letter from a list, or repeats the front one.

use crate::kit::act::Act;
use crate::kit::bits::{BitLook, BitPose, CODE_HEIGHT, CodeLook, code_cell};
use crate::kit::caption::Cue;
use crate::kit::frame::{BLOCK, SMALL, numbered, tag, thousands};
use crate::kit::look::{Anchor, CELL, HAIR, INK, INK2, RED, mono, rich, serif};
use crate::kit::rails::tile;
use crate::kit::ribbon::Point;
use crate::kit::stage::World;
use crate::kit::time::{depart, ease, lerp, linear, window};
use crate::kit::weave::WeaveLook;
use crate::trace::Symbol;
use fframes::Svgr;
use std::sync::Arc;

#[derive(Debug)]
pub struct Unpack(pub Arc<World>);

const SECONDS: f32 = 29.0;

const CUES: &[Cue] = &[
    Cue {
        from: 0.5,
        to: 4.5,
        text: "To decode, read one code at a time.",
        say: "Decoding begins with those bits. A table says where each code ends.",
    },
    Cue {
        from: 5.0,
        to: 10.75,
        text: "A code picks a letter from the list.\nThe letter moves to the front.",
        say: "Most codes name a place in a list. Its letter is written, and moves to the front.",
    },
    Cue {
        from: 10.95,
        to: 15.25,
        text: "Codes `A` and `B` count repeats of the front letter.",
        say: "Two codes, A and B, are digits of a count: write the front letter again, that many times.",
    },
    Cue {
        from: 15.6,
        to: 19.0,
        text: "",
        say: "The next digit counts double, so this B stands for four.",
    },
    Cue {
        from: 19.3,
        to: 24.3,
        text: "In a real block, the code table can change every 50 codes.",
        say: "A real block has several code tables. A list says which one serves each fifty codes.",
    },
    Cue {
        from: 24.5,
        to: 28.9,
        text: "This is the last column again, not yet the text.",
        say: "And here is the last column again. It is not the text yet.",
    },
];

type Span = (f32, f32);

/// The walls between the codes go, the table arrives, and then the list.
const WALLS: Span = (0.2, 0.8);
const TABLE_IN: Span = (0.35, 0.95);
const LIST_IN: Span = (2.45, 2.85);
/// From the sixth code on they hurry, each a little faster than the one before, but for the first count
/// of two digits. The last code stays.
const HURRY: f32 = 14.7;
const PACE: [f32; 17] = [0.24, 0.21, 0.19, 0.17, 0.15, 0.14, 0.13, 0.3, 0.5, 1.0, 0.2, 0.18, 0.16, 0.14, 0.13, 0.12, 0.12];
const LAST: f32 = 0.5;
/// Table and list go, and a real block takes their place for a while.
const REAL: Span = (19.5, 24.4);
/// The bits leave, and the rows get their numbers. One of them is the text's own row.
const HOME: Span = (24.4, 25.8);
const OWN: Span = (25.4, 28.7);

/// Left edge of the digits in the table, centre of its first line, and from one line to the next.
const TABLE: (f32, f32, f32) = (102.0, 316.0, 47.0);
/// Where the words of a line start, and where a line ends.
const WORDS: f32 = 240.0;
const LINE_END: f32 = 458.0;
/// Centre of the list's front place, from one place to the next, and the centre of the letters.
const LIST: (f32, f32, f32) = (918.0, 140.0, 440.0);
/// A letter of the list: width, height, letter size. It comes out of the row this far.
const BIG: (f32, f32, f32) = (100.0, 110.0, 74.0);
const OUT: f32 = 124.0;
/// Base lines of the places' numbers and of the two titles.
const PLACES: f32 = 360.0;
const TITLES: f32 = 262.0;
/// Letters on their way to the column cross just above it.
const LANE: f32 = 742.0;
/// Centre of the real block's codes.
const STRIP: f32 = 474.0;

/// One code's turn. Each part runs from the first time to the second.
#[derive(Debug, Clone, Copy)]
struct Turn {
    /// The outline takes in one digit after another, and the lines that begin otherwise step back.
    read: Span,
    /// The code goes down to the one line that is left.
    look: Span,
    /// What the line says goes over to the list.
    tell: Span,
    /// The letter comes out of the row, a copy of it goes to the column, and it moves to the front.
    out: Span,
    write: Span,
    front: Span,
    /// The outlines are gone, and the code steps back.
    done: f32,
    /// How long they take to go. Without it they hop to the next code.
    fade: f32,
}

impl Turn {
    /// One part after another, each as long as it says, and a rest at the end.
    fn slow(start: f32, [read, look, tell, out, write, front, rest]: [f32; 7]) -> Self {
        let mut at = start;
        let mut next = |seconds: f32| {
            at += seconds;
            (at - seconds, at)
        };
        let (read, look, tell, out, write, front) = (next(read), next(look), next(tell), next(out), next(write), next(front));
        Self { read, look, tell, out, write, front, done: front.1 + rest, fade: 0.12 }
    }

    /// All parts nearly at once. The copies are still on their way when the next codes are read.
    fn quick(start: f32, seconds: f32) -> Self {
        let now = (start, start);
        Self {
            read: now,
            look: now,
            tell: now,
            out: (start, start + 0.45 * seconds),
            write: (start + 0.15 * seconds, start + 0.15 * seconds + 0.5),
            front: (start + 0.1 * seconds, start + 1.1 * seconds),
            done: start + seconds,
            fade: 0.0,
        }
    }

    /// When digit `i` of `len` is taken in.
    fn digit(&self, i: usize, len: usize) -> f32 {
        lerp(self.read.0, self.read.1, i as f32 / len as f32)
    }

    /// How many of `len` digits the outline has taken in. A quick one has them all.
    fn taken(&self, t: f32, len: usize) -> f32 {
        let grow = if self.is_quick() { 0.0 } else { 0.14 };
        1.0 + (1..len).map(|i| ease(t, self.digit(i, len), self.digit(i, len) + grow)).sum::<f32>()
    }

    fn is_quick(&self) -> bool {
        self.read.1 <= self.read.0
    }

    /// How present an outline is that belongs to this turn from `from` on. It is gone when the next
    /// code has its turn: never are two codes read at once.
    fn outlined(&self, t: f32, from: f32) -> f32 {
        let come = if self.is_quick() { 0.0 } else { self.fade };
        ease(t, from, from + come) * (1.0 - ease(t, self.done - self.fade, self.done))
    }

    /// How far the line of `code` has stepped back, because the code that is read begins otherwise.
    fn passed_over(&self, t: f32, code: &str, read: &str) -> f32 {
        if self.is_quick() || t < self.read.0 {
            return 0.0;
        }
        let differs = code.chars().zip(read.chars()).position(|(a, b)| a != b);
        differs.map_or(0.0, |i| {
            let at = self.digit(i, read.len());
            ease(t, at, at + 0.2) * (1.0 - ease(t, self.done, self.done + 0.3))
        })
    }
}

/// What moves during a part of a turn arrives a little early, and rests until the next part.
fn landing(part: Span) -> f32 {
    lerp(part.0, part.1, 0.82)
}

/// How far it has come, 0 to 1.
fn along(t: f32, part: Span) -> f32 {
    linear(t, part.0, landing(part))
}

/// When each code has its turn. The first five show something new, part by part.
fn turns(codes: usize) -> Vec<Turn> {
    let mut all = vec![
        Turn::slow(1.0, [1.0, 0.7, 0.6, 0.2, 0.6, 0.6, 0.1]),
        Turn::slow(5.1, [0.75, 0.5, 0.7, 0.4, 0.8, 1.1, 0.3]),
        Turn::slow(10.65, [0.35, 0.4, 0.45, 0.0, 0.5, 0.0, 0.0]),
        Turn::slow(12.35, [0.15, 0.25, 0.3, 0.1, 0.25, 0.25, 0.0]),
        Turn::slow(13.65, [0.1, 0.2, 0.25, 0.0, 0.45, 0.0, 0.0]),
    ];
    let mut at = HURRY;
    for seconds in PACE {
        all.push(Turn::quick(at, seconds));
        at += seconds;
    }
    all.push(Turn { fade: 0.12, ..Turn::quick(at, LAST) });
    assert_eq!(all.len(), codes, "a turn for every code");
    all
}

/// bzip2's rule for code words, from their lengths alone: the shorter first, and equal lengths in the
/// order of their symbols. Each symbol with its code, in that order.
fn canonical(lengths: &[u8]) -> Vec<(usize, String)> {
    let mut order: Vec<usize> = (0..lengths.len()).collect();
    order.sort_by_key(|&symbol| lengths[symbol]);
    let (mut code, mut length) = (0_u32, 0);
    order
        .into_iter()
        .map(|symbol| {
            let longer = usize::from(lengths[symbol]);
            code <<= longer - length;
            length = longer;
            code += 1;
            (symbol, format!("{:0length$b}", code - 1))
        })
        .collect()
}

/// What a line of the table says: a digit's name, what the decoder does, and half the width of these
/// words when they are set.
fn meaning(symbol: usize, symbols: usize) -> (&'static str, String, f32) {
    match symbol {
        0 => ("A", "once more".to_owned(), 79.0),
        1 => ("B", "twice more".to_owned(), 85.0),
        s if s + 1 == symbols => ("", "end".to_owned(), 28.0),
        s => ("", format!("place `{}`", s - 1), 52.0),
    }
}

/// Words on their way from the table to the list, and above the place they name.
struct Told<'a> {
    middle: f32,
    y: f32,
    half: f32,
    shown: f32,
    words: Svgr<'a>,
}

impl Told<'_> {
    /// How far they cover the number of a place whose centre is `x`.
    fn covers(&self, x: f32) -> f32 {
        let (beside, below) = ((self.middle - x).abs() - self.half, (self.y - PLACES).abs());
        linear(self.shown, 0.0, 0.4) * (1.0 - linear(beside, 4.0, 26.0)) * (1.0 - linear(below, 12.0, 36.0))
    }
}

impl Act for Unpack {
    const NAME: &'static str = "Unpack";
    const CHAPTER: Option<&'static str> = None;

    fn seconds(&self) -> f32 {
        SECONDS
    }

    fn cues(&self) -> &[Cue] {
        CUES
    }

    fn draw<'a>(&'a self, t: f32) -> Svgr<'a> {
        let turns = turns(self.symbols().len());
        // The code that has its turn: there is only ever one
        let k = turns.iter().take_while(|u| t >= u.read.0).count().saturating_sub(1);
        let small = (1.0 - ease(t, REAL.0, REAL.0 + 0.4)).max(ease(t, REAL.1 + 0.1, REAL.1 + 0.5));
        fframes::svgr!(<g>
            {tag(SMALL, small)}
            {self.strip(t, &turns, k)}
            {self.table(t, &turns, k)}
            {self.column(t, &turns)}
            {self.list(t, &turns, k)}
            {self.counted(t, &turns)}
            {self.real(t)}
            {self.own(t)}
        </g>)
    }
}

impl Unpack {
    fn symbols(&self) -> &[Symbol] {
        &self.0.stage.bits.symbols
    }

    /// The bits. Nothing in them shows where a code ends: the walls between the codes go, and come
    /// back one at a time.
    fn strip<'a>(&'a self, t: f32, turns: &[Turn], k: usize) -> Svgr<'a> {
        let gone = depart(t, HOME.0, HOME.0 + 0.5);
        if gone >= 1.0 {
            return Svgr::empty();
        }
        let (symbols, pose) = (self.symbols(), BitPose::TOP);
        let closed = turns.iter().take_while(|u| t >= u.read.1).count();
        let walls = 1.0 - ease(t, WALLS.0 + 0.15, WALLS.1);
        let look = BitLook {
            shown: &|k| if k < closed { 1.0 } else { walls },
            tint: &|k| ease(t, turns[k].write.0, turns[k].write.1),
            read: &|k| 0.7 * ease(t, turns[k].done, turns[k].done + 0.3),
            now: &|_| 0.0,
        };
        let unread = symbols.get(closed).filter(|_| t > WALLS.0).map(|s| {
            let digits: String = symbols[closed..].iter().map(|s| s.code.as_str()).collect();
            let look = CodeLook { tint: 0.0, now: 0.0, opacity: ease(t, WALLS.0, WALLS.0 + 0.15) };
            code_cell(pose.at(s.at), pose.at(s.at + digits.len()), pose.y, &digits, None, look)
        });
        let (s, u) = (&symbols[k], &turns[k]);
        let (w, h) = (u.taken(t, s.code.len()) * pose.bit + 2.0, CODE_HEIGHT + 6.0);
        let now = outline(pose.at(s.at) - 1.0, pose.y - h / 2.0, w, h, u.outlined(t, u.read.0));
        let present = lerp(1.0, 0.24, aside(t)) * (1.0 - gone);
        fframes::svgr!(<g opacity={present} transform={format!("translate(0 {:.1})", -50.0 * gone)}>
            {unread}{self.0.stage.bits.draw(pose, look)}{now}
        </g>)
    }

    /// The code table, shorter codes first. While a code is read, only the lines that begin like it
    /// stay; the code comes down to the last of them, and the line is framed.
    fn table<'a>(&'a self, t: f32, turns: &[Turn], k: usize) -> Svgr<'a> {
        let here = ease(t, TABLE_IN.0, TABLE_IN.1) * (1.0 - aside(t));
        if here <= 0.0 {
            return Svgr::empty();
        }
        let lines = canonical(&self.0.trace.mini.codebooks[0]);
        let y = |i: usize| TABLE.1 + i as f32 * TABLE.2;
        let each: Vec<Svgr<'a>> = lines
            .iter()
            .enumerate()
            .map(|(i, (symbol, code))| {
                let back = self.symbols().iter().zip(turns).map(|(s, u)| u.passed_over(t, code, &s.code)).fold(0.0, f32::max);
                let (name, words, _) = meaning(*symbol, lines.len());
                fframes::svgr!(<g opacity={lerp(1.0, 0.25, back)}>
                    {digits(TABLE.0, y(i), code)}
                    {mono(WORDS, y(i) + 12.0, 31.0, true, INK, Anchor::Start, name)}
                    {rich(words_at(name), y(i) + 12.0, 38.0, Anchor::Start, &words)}
                </g>)
            })
            .collect();
        let (s, u) = (&self.symbols()[k], &turns[k]);
        let line = lines.iter().position(|(symbol, _)| *symbol == s.symbol).expect("a line for every code");
        let now = (t >= u.look.0).then(|| found(t, u, s, y(line)));
        fframes::svgr!(<g opacity={here} transform={format!("translate({:.1} 0)", -90.0 * (1.0 - here))}>
            {serif(TABLE.0, TITLES, 38.0, INK2, Anchor::Start, "Huffman codes")}
            {each}{now}
        </g>)
    }

    /// The list. A picked letter comes out of the row, moves to the front, and the others make room.
    fn list<'a>(&'a self, t: f32, turns: &[Turn], k: usize) -> Svgr<'a> {
        let here = ease(t, LIST_IN.0, LIST_IN.1) * (1.0 - aside(t));
        if here <= 0.0 {
            return Svgr::empty();
        }
        // The list as the present code finds it, and as the next one does
        let (symbols, u) = (self.symbols(), &turns[k]);
        let (before, after) = (&symbols[k].front, &symbols.get(k + 1).unwrap_or(&symbols[k]).front);
        let (come, p) = (ease(along(t, u.out), 0.0, 1.0), along(t, u.front));
        let picked = symbols[k].byte.filter(|&b| before[0] != b);
        let place = |letters: &[u8], b: u8| letters.iter().position(|&l| l == b).expect("every letter stays in the list");
        let spot = |b: u8| {
            let (from, to) = (place(before, b) as f32, place(after, b) as f32);
            if picked == Some(b) {
                (LIST.0 + LIST.1 * lerp(from, to, ease(p, 0.0, 0.75)), LIST.2 + OUT * come * (1.0 - ease(p, 0.65, 1.0)))
            } else {
                (LIST.0 + LIST.1 * lerp(from, to, ease(p, 0.2, 0.9)), LIST.2)
            }
        };
        // The picked letter goes over the others
        let mut order = before.clone();
        order.sort_by_key(|&b| picked == Some(b));
        let letter = |b: u8| {
            let (x, y) = spot(b);
            tile(x, y, BIG.0, BIG.1, BIG.2, b)
        };
        let letters: Vec<Svgr<'a>> = order.into_iter().map(letter).collect();
        let now = symbols[k].byte.map(|b| {
            let (x, y) = spot(b);
            outline(x - BIG.0 / 2.0 - 7.0, y - BIG.1 / 2.0 - 7.0, BIG.0 + 14.0, BIG.1 + 14.0, u.outlined(t, u.tell.1))
        });
        let told: Vec<Told<'a>> = symbols.iter().zip(turns).filter_map(|(s, u)| self.told(t, s, u)).collect();
        let numbers: Vec<Svgr<'a>> = (0..before.len())
            .map(|i| {
                let x = LIST.0 + LIST.1 * i as f32;
                let covered = told.iter().map(|q| q.covers(x)).fold(0.0, f32::max);
                let number = mono(x, PLACES, 32.0, false, INK2, Anchor::Middle, i.to_string());
                fframes::svgr!(<g opacity={1.0 - covered}>{number}</g>)
            })
            .collect();
        let told: Vec<Svgr<'a>> = told.into_iter().map(|q| q.words).collect();
        fframes::svgr!(<g opacity={here} transform={format!("translate({:.1} 0)", 90.0 * (1.0 - here))}>
            {serif(LIST.0 - BIG.0 / 2.0, TITLES, 38.0, INK2, Anchor::Start, "Move-to-front list")}
            {numbers}{letters}{now}{told}
        </g>)
    }

    /// The words of a line leave the table to the right, go up to the row of numbers and along it, until
    /// they stand over the place they name. They leave when its letter does.
    fn told<'a>(&'a self, t: f32, s: &Symbol, u: &Turn) -> Option<Told<'a>> {
        let leave = if u.front.1 > u.front.0 { u.front.0 } else { u.done };
        if u.is_quick() || t < u.tell.0 || t >= leave + 0.25 {
            return None;
        }
        let lines = canonical(&self.0.trace.mini.codebooks[0]);
        let i = lines.iter().position(|(symbol, _)| *symbol == s.symbol).expect("a line for every code");
        let (name, words, half) = meaning(s.symbol, lines.len());
        let p = along(t, u.tell);
        let to = LIST.0 + LIST.1 * s.symbol.saturating_sub(1) as f32 - half;
        let x = lerp(words_at(name), to, ease(p, 0.0, 1.0));
        // The copy is not seen before it is clear of the line it comes from
        let shown = linear(x - words_at(name), 1.7 * half, 2.3 * half) * (1.0 - ease(t, leave, leave + 0.25));
        let y = lerp(TABLE.1 + i as f32 * TABLE.2 + 12.0, PLACES, ease(p, 0.28, 0.62));
        let words = rich(x, y, 38.0, Anchor::Start, &words);
        Some(Told { middle: x + half, y, half, shown, words: fframes::svgr!(<g opacity={shown}>{words}</g>) })
    }

    /// The column on the lower rail: the letters that have been written, and those on their way.
    fn column<'a>(&'a self, t: f32, turns: &[Turn]) -> Svgr<'a> {
        let s = &self.0.stage;
        let rails = &s.plain;
        // It is complete: the column of the last still, stepped back while the real block is here
        if t >= REAL.0 {
            let back = aside(t) * (1.0 - ease(t, REAL.1 - 0.1, REAL.1 + 0.4));
            let (lower, numbers) = (lerp(1.0, 0.15, back), ease(t, HOME.0 + 0.5, HOME.1));
            return s.weave.draw(rails, WeaveLook { line: &|_| 0.0, upper: 0.0, lower, numbers, ..WeaveLook::LINES });
        }
        let x = |row: usize| rails.row(row) + rails.col / 2.0;
        let w = rails.tile_w();
        let floor: Vec<Svgr<'a>> = (0..s.weave.n).map(|row| mark(x(row) - w / 2.0, rails.floor + 2.0, w)).collect();
        let (mut standing, mut flying): (Vec<Svgr<'a>>, Vec<Svgr<'a>>) = (Vec::new(), Vec::new());
        for (s, u) in self.symbols().iter().zip(turns) {
            let Some(byte) = s.byte else { continue };
            // A picked letter sets out from its place, a repeated one from the front
            let place = s.symbol.saturating_sub(1);
            let from = (LIST.0 + LIST.1 * place as f32, LIST.2 + if place > 0 && !u.is_quick() { OUT } else { 0.0 });
            for i in 0..s.rows {
                let late = i as f32 * if u.is_quick() { 0.035 } else { 0.18 };
                let p = ease(along(t - late, u.write), 0.0, 1.0);
                let to = (x(s.row + i), rails.floor - rails.tile / 2.0);
                if p >= 1.0 {
                    standing.push(rails.stand(to.0, 0.0, byte));
                } else if p > 0.0 {
                    let (x, y) = drop(from, to, p);
                    let (w, h) = (lerp(BIG.0, w, p), lerp(BIG.1, rails.tile - 2.0, p));
                    flying.push(tile(x, y, w, h, lerp(BIG.2, rails.letter(), p), byte));
                }
            }
        }
        fframes::svgr!(<g><g opacity={ease(t, TABLE_IN.0, TABLE_IN.1)}>{floor}</g>{standing}{flying}</g>)
    }

    /// The text's own row: its number is in the block's header, before the codes.
    fn own<'a>(&'a self, t: f32) -> Svgr<'a> {
        let shown = window(t, OWN.0, OWN.1, 0.4);
        if shown <= 0.0 {
            return Svgr::empty();
        }
        let (r, row) = (&self.0.stage.plain, self.0.trace.mini.primary);
        let (x, y) = (r.row(row) + r.col / 2.0, r.above());
        fframes::svgr!(<g opacity={shown}>
            {numbered(x, y, 30.0, 1.0)}{mono(x, y, 30.0, true, INK, Anchor::Middle, row.to_string())}
            {rich(x, y + 60.0, 36.0, Anchor::Middle, "the text’s own row, from the header")}
        </g>)
    }

    /// In a run of digits the second counts double: under the first such run, what each digit wrote, as
    /// it is written. It leaves before the real block's caption comes.
    fn counted<'a>(&'a self, t: f32, turns: &[Turn]) -> Svgr<'a> {
        let symbols = self.symbols();
        let k = (1..symbols.len()).find(|&k| symbols[k - 1].symbol < 2 && symbols[k].symbol < 2).expect("a run of two digits");
        let left = 1.0 - ease(t, CUES[4].from - 0.25, CUES[4].from);
        let (first, second) = (ease(t, turns[k - 1].write.1, turns[k - 1].write.1 + 0.25), ease(t, turns[k].write.1, turns[k].write.1 + 0.25));
        if first * left <= 0.0 {
            return Svgr::empty();
        }
        let r = &self.0.stage.plain;
        let y = r.floor + 27.0;
        let foot = |s: &Symbol| {
            let (a, b) = (r.row(s.row) + 3.0, r.row(s.row + s.rows) - 3.0);
            (format!("M{a:.1} {:.1}V{y:.1}H{b:.1}V{:.1}", y - 11.0, y - 11.0), (a + b) / 2.0)
        };
        let (one, two) = (foot(&symbols[k - 1]), foot(&symbols[k]));
        let set = |x: f32, text: String| mono(x, y + 41.0, 36.0, true, INK, Anchor::Middle, text);
        let under = |d: String| fframes::svgr!(<path d={d} fill="none" stroke={INK} stroke-width="3.5" />);
        // Digits `A` and `B` are one and two; this is the second place of the count, where each weighs double
        let digit = symbols[k].symbol + 1;
        assert_eq!(symbols[k].rows, 2 * digit);
        let end = r.row(symbols[k].row + symbols[k].rows);
        let words = ease(t, turns[k].read.0 + 0.1, turns[k].read.0 + 0.4);
        fframes::svgr!(<g opacity={left}>
            <g opacity={first}>{under(one.0)}{set(one.1, symbols[k - 1].rows.to_string())}</g>
            <g opacity={second}>
                {under(two.0)}{set((one.1 + two.1) / 2.0 - 20.0, "+".to_owned())}{set(two.1, format!("2×{digit}"))}
            </g>
            <g opacity={words}>{rich(end + 26.0, y + 40.0, 40.0, Anchor::Start, "the second digit counts double")}</g>
        </g>)
    }

    /// Thirty codes of a real block, to scale, across the first change of table: the list of table
    /// numbers says which one serves the next fifty codes, and `A` has another code in it.
    fn real<'a>(&'a self, t: f32) -> Svgr<'a> {
        let shown = window(t, REAL.0 + 0.35, REAL.1, 0.4);
        if shown <= 0.0 {
            return Svgr::empty();
        }
        let codes = &self.0.trace.block.symbols;
        let cut = codes.iter().position(|s| s.table != codes[0].table).expect("the table changes");
        let (roll, slit) = ((REAL.0 + 0.4, REAL.0 + 1.2), (REAL.0 + 1.75, REAL.0 + 2.05));
        let apart = 16.0 * ease(t, slit.0 + 0.15, slit.1 + 0.1);
        // Ten pixels a bit, with the cut opened
        let left = |k: usize| 117.0 + (codes[k].at - codes[0].at) as f32 * 10.0 + if k >= cut { apart } else { 0.0 };
        let span = |k: usize| (left(k), left(k) + codes[k].code.len() as f32 * 10.0);
        let strip: Vec<Svgr<'a>> = (0..codes.len())
            .map(|k| {
                let (a, b) = span(k);
                let small = cell((a + b) / 2.0, STRIP, b - a, CODE_HEIGHT, 12.5, &codes[k].code, codes[k].symbol == 0);
                fframes::svgr!(<g opacity={swept(t, roll, b)}>{small}</g>)
            })
            .collect();
        let edge = span(cut).0 - apart / 2.0;
        let slash = (t > slit.0).then(|| {
            let (top, foot) = (STRIP - 62.0, lerp(STRIP - 62.0, STRIP + 62.0, ease(t, slit.0, slit.1)));
            fframes::svgr!(<path d={format!("M{edge:.1} {top:.1}V{foot:.1}")} fill="none" stroke={RED} stroke-width="5" />)
        });
        // The same symbol, large, on both sides
        let repeats = |k: &usize| codes[*k].symbol == 0;
        let before = (0..cut).rev().find(repeats).expect("the digit in the first table");
        let after = (cut..codes.len()).find(repeats).expect("the digit in the second table");
        let again = |k: usize, from: f32| enlarged(span(k), &codes[k].code, ease(t, from, from + 0.55));
        fframes::svgr!(<g opacity={shown}>
            {tag(BLOCK, 1.0)}
            {self.tables(t, roll, [(119.0, slit.0 - 0.5), (edge + 14.0, slit.1)])}
            {open_end(92.0, span(0).0, swept(t, roll, 92.0))}
            {open_end(span(codes.len() - 1).1, 1828.0, swept(t, roll, 1828.0))}
            {strip}{slash}
            {again(before, REAL.0 + 2.55)}{again(after, REAL.0 + 2.9)}
        </g>)
    }

    /// The numbers of the tables, one for every fifty codes. The first two come down to the parts they
    /// serve, each to its place at its time.
    fn tables<'a>(&'a self, t: f32, roll: Span, serve: [(f32, f32); 2]) -> Svgr<'a> {
        let b = &self.0.trace.block;
        let (y, down) = (312.0, 428.0);
        let (at, room) = (|i: usize| 118.0 + 52.0 * i as f32, 24);
        let each: Vec<Svgr<'a>> = b
            .selectors_first
            .iter()
            .take(room)
            .enumerate()
            .map(|(i, n)| {
                let number = mono(at(i), y, 32.0, i < 2, if i < 2 { INK } else { INK2 }, Anchor::Middle, n.to_string());
                fframes::svgr!(<g opacity={swept(t, roll, at(i))}>{number}</g>)
            })
            .collect();
        let serving: Vec<Svgr<'a>> = serve
            .into_iter()
            .enumerate()
            .filter(|&(_, (_, from))| t > from)
            .map(|(i, (x, from))| {
                // Out of the row, across under it, and down to its place
                let p = linear(t, from, from + 0.5);
                let across = lerp(at(i), x + 98.0, ease(p, 0.1, 0.85));
                let height = lerp(lerp(y, 368.0, ease(p, 0.0, 0.35)), down, ease(p, 0.7, 1.0));
                let number = mono(across, height, 32.0, true, INK, Anchor::Middle, b.selectors_first[i].to_string());
                fframes::svgr!(<g>
                    <g opacity={ease(p, 0.4, 1.0)}>{serif(x, down, 40.0, INK, Anchor::Start, "table")}</g>
                    {number}
                </g>)
            })
            .collect();
        let all = format!("… {} in all, from {} tables", thousands(b.selectors), b.codebooks.len());
        fframes::svgr!(<g>
            {serif(TABLE.0, TITLES - 4.0, 38.0, INK2, Anchor::Start, "Table for each 50 codes")}
            {each}{serving}
            <g opacity={swept(t, roll, 1828.0)}>{rich(1828.0, y, 38.0, Anchor::End, &all)}</g>
        </g>)
    }
}

/// How present the real block is at `x`, while it comes in from left to right.
fn swept(t: f32, roll: Span, x: f32) -> f32 {
    let at = lerp(roll.0, roll.1 - 0.15, (x - 92.0) / 1736.0);
    linear(t, at, at + 0.15)
}

/// How far the miniature has made room for the real block.
fn aside(t: f32) -> f32 {
    ease(t, REAL.0, REAL.0 + 0.5)
}

/// Where a line's words start: after the digit's name, if it has one.
fn words_at(name: &str) -> f32 {
    if name.is_empty() { WORDS } else { WORDS + 30.0 }
}

/// A code of the real block: a cell like those of the miniature, at any size. `A` is shaded.
fn cell<'a>(x: f32, y: f32, w: f32, h: f32, size: f32, code: &str, shaded: bool) -> Svgr<'a> {
    let (bit, edge) = (w / code.len() as f32, h / CODE_HEIGHT);
    let digits: Vec<Svgr<'a>> = code
        .chars()
        .enumerate()
        .map(|(i, c)| mono(x - w / 2.0 + (i as f32 + 0.5) * bit, y + 0.36 * size, size, true, INK, Anchor::Middle, c.to_string()))
        .collect();
    let (x, y, w) = (x - w / 2.0 + 2.0 * edge, y - h / 2.0, w - 4.0 * edge);
    let (fill, line) = if shaded { (HAIR, INK2) } else { (CELL, HAIR) };
    fframes::svgr!(<g>
        <rect x={x} y={y} width={w} height={h} rx={4.0 * edge} fill={fill} stroke={line} stroke-width={1.6 * edge} />
        {digits}
    </g>)
}

/// The codes before and after those that are shown: the strip goes on.
fn open_end<'a>(a: f32, b: f32, opacity: f32) -> Svgr<'a> {
    let (top, foot) = (STRIP - CODE_HEIGHT / 2.0, STRIP + CODE_HEIGHT / 2.0);
    fframes::svgr!(<g opacity={opacity}>
        <rect x={a} y={top} width={b - a} height={CODE_HEIGHT} fill={CELL} />
        <path d={format!("M{a:.1} {top}H{b:.1}M{a:.1} {foot}H{b:.1}")} fill="none" stroke={HAIR} stroke-width="1.6" />
    </g>)
}

/// A code of the strip between `a` and `b`, `p` of the way to a large copy below, still joined to its place.
fn enlarged<'a>((a, b): (f32, f32), code: &str, p: f32) -> Svgr<'a> {
    if p <= 0.0 {
        return Svgr::empty();
    }
    let (x, y) = ((a + b) / 2.0, lerp(STRIP, 654.0, p));
    let (w, h) = (lerp(b - a, 66.0 * code.len() as f32, p), lerp(CODE_HEIGHT, 130.0, p));
    let (foot, top, half) = (STRIP + CODE_HEIGHT / 2.0, y - h / 2.0, w / 2.0 - 7.0 * p - 2.0);
    let lens = format!("M{:.1} {foot:.1}L{:.1} {top:.1}M{:.1} {foot:.1}L{:.1} {top:.1}", a + 3.0, x - half, b - 3.0, x + half);
    fframes::svgr!(<g>
        <path d={lens} fill="none" stroke={INK2} stroke-width="2.5" opacity={linear(p, 0.3, 0.6)} />
        {cell(x, y, w, h, lerp(12.5, 76.0, p), code, true)}
        <g opacity={ease(p, 0.75, 1.0)}>{rich(x - w / 2.0 - 18.0, y + 13.0, 40.0, Anchor::End, "`A` once more")}</g>
    </g>)
}

/// A code's digits from `x`, spaced as they are in the strip.
fn digits<'a>(x: f32, y: f32, code: &str) -> Svgr<'a> {
    let bit = BitPose::TOP.bit;
    let each: Vec<Svgr<'a>> = code
        .chars()
        .enumerate()
        .map(|(i, c)| mono(x + (i as f32 + 0.5) * bit, y + 11.0, 30.0, true, INK, Anchor::Middle, c.to_string()))
        .collect();
    fframes::svgr!(<g>{each}</g>)
}

/// The code `s`, outlined as it is in the strip, on its way down to its line of the table at `y`, and
/// the frame around that line.
fn found<'a>(t: f32, u: &Turn, s: &Symbol, y: f32) -> Svgr<'a> {
    let (pose, landed) = (BitPose::TOP, landing(u.look));
    let p = ease(along(t, u.look), 0.0, 1.0);
    let wide = if u.is_quick() { 1.0 } else { ease(t, landed, landed + 0.12) };
    let (x, y) = (lerp(pose.at(s.at), TABLE.0, p), lerp(pose.y, y, p));
    let (width, h) = (s.code.len() as f32 * pose.bit, lerp(CODE_HEIGHT + 6.0, TABLE.2, p));
    // On its line the frame sits a little lower, to clear the tails of the words
    let top = y - h / 2.0 + 3.0 * p;
    let code = (p < 1.0).then(|| {
        fframes::svgr!(<g>
            <rect x={x} y={top} width={width} height={h} rx="4" fill={CELL} />
            {digits(x, y, &s.code)}
        </g>)
    });
    let (left, right) = (x - lerp(1.0, 10.0, wide), lerp(x + width + 1.0, LINE_END + 10.0, wide));
    fframes::svgr!(<g>{code}{outline(left, top, right - left, h, u.outlined(t, u.read.0))}</g>)
}

/// The mark of an empty row, as the column has them.
fn mark<'a>(x: f32, y: f32, w: f32) -> Svgr<'a> {
    fframes::svgr!(<rect x={x} y={y} width={w} height="2" fill={INK} opacity="0.55" />)
}

/// What is happening now.
fn outline<'a>(x: f32, y: f32, w: f32, h: f32, opacity: f32) -> Svgr<'a> {
    if opacity <= 0.0 {
        return Svgr::empty();
    }
    fframes::svgr!(<rect x={x} y={y} width={w} height={h} rx="7" fill="none" stroke={RED} stroke-width="4.5" opacity={opacity} />)
}

/// Down out of the list, across just above the column, and down into place.
fn drop(from: Point, to: Point, s: f32) -> Point {
    let u = 1.0 - s;
    let (b0, b1, b2, b3) = (u * u * u, 3.0 * u * u * s, 3.0 * u * s * s, s * s * s);
    ((b0 + b1) * from.0 + (b2 + b3) * to.0, b0 * from.1 + (b1 + b2) * LANE + b3 * to.1)
}

#[cfg(test)]
mod tests {
    use super::canonical;
    use crate::trace::{Symbol, Trace};

    /// The table's code words, worked out from the lengths alone, are the ones in the recorded bits.
    #[test]
    fn code_words_follow_from_their_lengths() {
        let t = Trace::load();
        let same = |books: &[Vec<u8>], symbols: &[Symbol]| {
            for s in symbols {
                let lines = canonical(&books[s.table]);
                let code = lines.iter().find(|(symbol, _)| *symbol == s.symbol).map(|(_, code)| code.as_str());
                assert_eq!(code, Some(s.code.as_str()));
            }
        };
        same(&t.mini.codebooks, &t.mini.symbols);
        same(&t.block.codebooks, &t.block.symbols);
    }

    /// What the picture says the codes do, done by the rule, writes the recorded column: a letter from
    /// its place, which moves to the front, or the front letter again, each digit of a run counting
    /// twice as much as the one before.
    #[test]
    fn the_codes_write_the_last_column() {
        let t = Trace::load().mini;
        let (mut list, mut column, mut digit) = (t.alphabet.clone(), Vec::new(), 1);
        let end = t.codebooks[0].len() - 1;
        for s in &t.symbols {
            assert_eq!((&list, column.len()), (&s.front, s.row));
            let written = match s.symbol {
                0 | 1 => {
                    let rows = (s.symbol + 1) * digit;
                    digit *= 2;
                    vec![list[0]; rows]
                }
                symbol if symbol == end => Vec::new(),
                symbol => {
                    digit = 1;
                    let letter = list.remove(symbol - 1);
                    list.insert(0, letter);
                    vec![letter]
                }
            };
            assert_eq!((written.first().copied(), written.len()), (s.byte, s.rows));
            column.extend(written);
        }
        assert_eq!(column, t.last);
    }

    /// The table changes with code number 50, as the picture's caption says, and to the second table of
    /// the list.
    #[test]
    fn the_table_changes_after_fifty_codes() {
        let b = Trace::load().block;
        for (k, s) in b.symbols.iter().enumerate() {
            assert_eq!(s.table, b.selectors_first[(b.symbols_first + k) / 50]);
        }
    }
}
