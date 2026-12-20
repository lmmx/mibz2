//! An online counterexample to "a non-adjacent use requires a DAG walk".
//! Keep at most two FLAT views. A later join with a pair always emits a
//! flat result. A pair surviving to assign_bottom gets one cached flat copy.
//! Differential checks and the LF oracle are observers, never policy inputs.
use super::{Column, Counts, Strip};
use std::ops::Range;

const SPACE: u32 = 1 << 19;
const ESC: usize = 8191;
const THRESHOLDS: [usize; 6] = [usize::MAX, 2, 9, 17, 33, 65];

// Keep A1's length:13/offset:19 handle. Length zero is empty (value 0)
// or a positive one-based index into a table of two flat handles.
fn pair(h: u32) -> bool {
    h > 0 && h < SPACE
}

struct Model {
    threshold: usize,
    word: Vec<u32>,
    flat: Vec<u8>,
    pairs: Vec<[u32; 2]>,
    counts: Counts,
}

impl Model {
    fn new(c: &Column<'_>, strips: &[Strip], nodes: usize, threshold: usize) -> Self {
        let mut word = vec![0; nodes];
        for (w, s) in word.iter_mut().zip(strips) {
            *w = SPACE + c.bytes[s.start] as u32;
        }
        Self {
            threshold,
            word,
            flat: (0..=255).collect(),
            pairs: vec![],
            counts: Counts::from([
                ("deferred", 0),
                ("deferred_bytes", 0),
                ("flat_puts", 0),
                ("flat_bytes", 0),
                ("pair_reads", 0),
                ("seal_hits", 0),
                ("seal_copies", 0),
                ("seal_bytes", 0),
                ("headers", 0),
            ]),
        }
    }

    fn range(&self, h: u32) -> Range<usize> {
        assert!(!pair(h));
        let p = (h % SPACE) as usize;
        let n = (h / SPACE) as usize;
        let n = if n == ESC {
            u32::from_le_bytes(self.flat[p - 4..p].try_into().unwrap()) as usize
        } else {
            n
        };
        p..p + n
    }

    fn parts(&self, h: u32) -> [u32; 2] {
        if pair(h) {
            self.pairs[h as usize - 1]
        } else {
            [h, 0]
        }
    }

    // One append, with no intermediate bytes for pair operands. Include
    // escape prefixes. Logical payload counts exclude SIMD overstores.
    fn emit(&mut self, src: &[u32]) -> u32 {
        let n: usize = src.iter().map(|&h| self.range(h).len()).sum();
        assert!(n > 0);
        if n >= ESC {
            self.flat
                .extend_from_slice(&u32::try_from(n).unwrap().to_le_bytes());
            *self.counts.get_mut("headers").unwrap() += 4;
        }
        let p = self.flat.len();
        assert!(p + n <= SPACE as usize);
        for &h in src {
            self.flat.extend_from_within(self.range(h));
        }
        ((n.min(ESC) as u32) << 19) | p as u32
    }

    fn join(&mut self, x: u32, y: u32) -> u32 {
        if x == 0 || y == 0 {
            return x.max(y);
        }
        let n = (x / SPACE + y / SPACE) as usize;
        if !pair(x) && !pair(y) && n >= self.threshold {
            // All finite thresholds are below ESC. Only the observer needs
            // the full length of an escaped operand on this branch.
            self.pairs.push([x, y]);
            assert!(self.pairs.len() < SPACE as usize);
            *self.counts.get_mut("deferred").unwrap() += 1;
            *self.counts.get_mut("deferred_bytes").unwrap() +=
                self.range(x).len() + self.range(y).len();
            return self.pairs.len() as u32;
        }
        *self.counts.get_mut("pair_reads").unwrap() += usize::from(pair(x)) + usize::from(pair(y));
        let [a, b] = self.parts(x);
        let [c, d] = self.parts(y);
        let h = self.emit(&[a, b, c, d]);
        *self.counts.get_mut("flat_puts").unwrap() += 1;
        *self.counts.get_mut("flat_bytes").unwrap() += self.range(h).len();
        h
    }

    fn seal(&mut self, i: usize) {
        let h = self.word[i];
        if !pair(h) {
            return;
        }
        let [a, b] = self.parts(h);
        *self.counts.get_mut("seal_hits").unwrap() += 1;
        self.word[i] = if b == 0 {
            a
        } else {
            let u = self.emit(&[a, b]);
            *self.counts.get_mut("seal_copies").unwrap() += 1;
            *self.counts.get_mut("seal_bytes").unwrap() += self.range(u).len();
            self.pairs[h as usize - 1] = [u, 0];
            u
        };
    }

    fn check(&self, i: usize, expected: &[u8]) {
        let [a, b] = self.parts(self.word[i]);
        assert!(self.flat[self.range(a)]
            .iter()
            .chain(&self.flat[self.range(b)])
            .eq(expected));
    }

    fn stats(&self, active: usize) -> Counts {
        let mut s = self.counts.clone();
        let payload = s["flat_bytes"] + s["seal_bytes"];
        assert_eq!(self.flat.len(), 256 + payload + s["headers"]);
        let table = self.pairs.len() * 8;
        s.extend([
            ("payload", payload),
            ("saved", s["deferred_bytes"] - s["seal_bytes"]),
            ("descriptor_reads", 8 * (s["pair_reads"] + s["seal_hits"])),
            ("descriptor_writes", table + 8 * s["seal_copies"]),
            // assign_bottom gains a tag check for each active name and
            // writes its word slot when the handle denotes a pair.
            (
                "node_reads",
                if self.threshold == usize::MAX {
                    0
                } else {
                    4 * active
                },
            ),
            ("node_writes", 4 * s["seal_hits"]),
            ("peak_table", table),
            ("peak_total", self.flat.len() + table),
        ]);
        s
    }
}

#[derive(Default)]
pub struct Audit {
    totals: [Counts; THRESHOLDS.len()],
    models: Vec<Model>,
}

impl Audit {
    pub fn init(&mut self, c: &Column<'_>, strips: &[Strip], nodes: usize) {
        self.models = THRESHOLDS
            .into_iter()
            .map(|t| Model::new(c, strips, nodes, t))
            .collect();
    }

    pub fn step(&mut self, x: usize, y: usize, d: usize) {
        let (base, variants) = self.models.split_first_mut().unwrap();
        let w = base.join(base.word[x], base.word[y]);
        base.word[d] = w;
        let expected = &base.flat[base.range(w)];
        for m in variants {
            m.word[d] = m.join(m.word[x], m.word[y]);
            m.check(d, expected);
        }
    }

    pub fn finish(
        &mut self,
        c: &Column<'_>,
        strips: &[Strip],
        top: &[usize],
        bot: &[usize],
        width: &[usize],
    ) {
        let mut dst = vec![0; width.len()];
        let mut j = 0;
        // This is A1's assign_bottom visit. No future reference census.
        for &id in bot {
            dst[id] = j;
            j += width[id];
            for m in &mut self.models {
                m.seal(id);
            }
        }
        let (base, variants) = self.models.split_first().unwrap();
        for &id in top {
            let expected = &base.flat[base.range(base.word[id])];
            for m in variants {
                assert!(!pair(m.word[id]));
                m.check(id, expected);
            }
        }
        // Validation ONLY. Check every final successor and word against
        // the unreduced LF, independently of both tape implementations.
        oracle(c, strips, top, &dst, width, base);
        for (m, total) in self.models.iter().zip(&mut self.totals) {
            let s = m.stats(bot.len());
            assert_eq!(s["flat_puts"] + s["deferred"], c.census["puts"]);
            assert_eq!(s["payload"] + s["saved"], c.census["put_bytes"]);
            for (name, value) in s {
                let entry = total.entry(name).or_default();
                if name.starts_with("peak") {
                    *entry = (*entry).max(value);
                } else {
                    *entry += value;
                }
            }
        }
    }

    pub fn report(&self) {
        println!("metric\tflat\t2\t9\t17\t33\t65");
        for key in self.totals[0].keys() {
            print!("{key}");
            for s in &self.totals {
                print!("\t{}", s[key]);
            }
            println!();
        }
    }
}

fn oracle(
    c: &Column<'_>,
    strips: &[Strip],
    top: &[usize],
    dst: &[usize],
    width: &[usize],
    base: &Model,
) {
    let mut thick = vec![false; c.bytes.len()];
    for s in strips {
        thick[s.start..s.start + s.width].fill(true);
    }
    let rows: Vec<_> = (0..c.bytes.len()).filter(|&i| !thick[i]).collect();
    let mut starts = (0..c.bytes.len()).filter(|&i| !thick[c.psi[i]]);
    let mut visited = 0;
    for &id in top {
        let word = &base.flat[base.range(base.word[id])];
        for &end in &rows[dst[id]..dst[id] + width[id]] {
            let mut p = starts.next().unwrap();
            for &b in word.iter().rev() {
                assert!(thick[p]);
                assert_eq!(b, c.bytes[p]);
                p = c.lf[p];
            }
            assert_eq!(p, end);
            visited += word.len() + 1;
        }
    }
    assert!(starts.next().is_none());
    assert_eq!(visited, c.bytes.len());
}
