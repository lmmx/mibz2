//! Each part of the joined front end against the shipped stage whose place it takes.
use super::dense::Way;
use super::quick::Quick;
use super::tree::{Build, Canon, Plain, Tree, NO_END};
use super::{all_bytes, Front, Job, Place, Read};
use crate::bits::Bits;
use crate::block::{self, CompactItem, CompactSymbols, ScanScratch, SymBuf};
use crate::runs::ranks::{self, Ranks};
use crate::Kernels;

pub(super) struct Rng(pub(super) u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 11
    }
    pub(super) fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

pub(super) fn on() -> Option<Kernels> {
    Some(Kernels::detect()).filter(|&k| Front::able(k))
}

/// Code lengths of a set that a writer could have made, or of any other
fn lengths(rng: &mut Rng, alpha: usize) -> Vec<u8> {
    let (kind, mid) = (rng.below(5), 1 + rng.below(20));
    let mut l: Vec<u8> = (0..alpha)
        .map(|_| match kind {
            0 => 1 + rng.below(20),
            1 => (mid + rng.below(4)).min(20),
            2 => mid,
            3 => 1 + rng.below(10),
            _ => 8 + rng.below(13),
        } as u8)
        .collect();
    if rng.below(3) == 0 {
        // complete: the first codes short, the rest as long as it takes
        let most = alpha.next_power_of_two().trailing_zeros() as u8;
        let spare = (1 << most) - alpha;
        l.iter_mut()
            .enumerate()
            .for_each(|(i, x)| *x = most - u8::from(i < spare));
    }
    l
}

#[test]
fn quick_tables_are_the_plain_ones() {
    if on().is_none() {
        return;
    }
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    let (mut quick, mut plain) = (Quick::default(), Plain);
    let (mut a, mut b) = (Box::new(Tree::default()), Box::new(Tree::default()));
    for case in 0..4_000 {
        let alpha = match case % 3 {
            0 => 3 + rng.below(8),
            1 => 250 + rng.below(9),
            _ => 3 + rng.below(256),
        };
        let l = lengths(&mut rng, alpha);
        quick.build(&l, &mut a);
        plain.build(&l, &mut b);
        assert!((a.alpha, a.len) == (b.alpha, b.len), "case {case}: {l:?}");
        assert!(
            (a.end, a.end_len) == (b.end, b.end_len) || (a.end, b.end) == (NO_END, NO_END),
            "case {case}: {l:?}"
        );
        // the loops' tables read one symbol at a time, against libbzip2's arrays: about every length's first and last code
        let c = Canon::new(&l).0;
        for k in 1..=20 {
            for near in -2..3 {
                for low in [0, (1 << (20 - k)) >> 1, (1 << (20 - k)) - 1] {
                    let bits = ((i64::from(c.limit[k]) + near) << (20 - k)) as u32 & 0xf_ffff | low;
                    assert_eq!(a.walk(bits), c.walk(bits), "case {case}, {bits:#x}: {l:?}");
                }
            }
        }
        for (i, (x, y)) in a.root.iter().zip(&b.root).enumerate() {
            assert_eq!(*x as u8, *y as u8, "case {case}, entry {i}: {l:?}");
            let symbols = |e: u32| e >> 8 & ((1u64 << (8 * (e >> 6 & 3))) - 1) as u32;
            if *x as u8 != 0 {
                assert_eq!(symbols(*x), symbols(*y), "case {case}, entry {i}: {l:?}");
                continue;
            }
            // the cells, wherever each builder put them
            let (dx, dy) = (64 - (x >> 8 & 255), 64 - (y >> 8 & 255));
            let d = dx.max(dy);
            for bits in 0..1usize << d {
                let cell =
                    |t: &Tree, e: u32, dd: u32| t.sub[(e >> 16) as usize + (bits >> (d - dd))];
                assert_eq!(
                    cell(&a, *x, dx),
                    cell(&b, *y, dy),
                    "case {case}, entry {i}, {bits}: {l:?}"
                );
            }
        }
    }
}

pub(super) fn shipped(data: &[u8], bit: u64, level: u32) -> Option<Read> {
    let mut br = Bits::at(data, bit);
    let (CompactItem::Block(b), _) = block::read_item_compact_with_scratch(
        &mut br,
        level,
        SymBuf::default(),
        &mut ScanScratch::default(),
    )
    .ok()?
    else {
        return None;
    };
    (!br.overran()).then(|| (b, br.bit_pos()))
}

/// The block by the lane alone: without a buffer for queues no front is begun
pub(super) fn alone(front: &mut Front, job: Job<'_>, syms: SymBuf) -> Result<Read, SymBuf> {
    let to = Place {
        queues: &mut Vec::new(),
        ranks: &mut Ranks::default(),
    };
    front.read(job, syms, to)
}

/// The buffer again, whoever has it
pub(super) fn buffer(got: Result<Read, SymBuf>) -> SymBuf {
    got.map_or_else(|syms| syms, |g| g.0.syms)
}

/// Whether a block is whole only by the zeros that the readers see past the input
fn past_the_end(data: &[u8], bit: u64, level: u32) -> bool {
    let mut br = Bits::at(data, bit);
    let item = block::read_item_compact_with_scratch(
        &mut br,
        level,
        SymBuf::default(),
        &mut ScanScratch::default(),
    );
    matches!(item, Ok((CompactItem::Block(_), _))) && br.overran()
}

pub(super) fn same(got: &Result<Read, SymBuf>, want: &Option<Read>, what: &str) -> bool {
    let (Ok((g, a)), Some((w, b))) = (got, want) else {
        assert!(
            got.is_err(),
            "{what}: taken, and the shipped stage refuses it"
        );
        return false;
    };
    assert!(g.syms == w.syms, "{what}: symbols");
    assert_eq!(
        (g.crc, g.orig_ptr, g.seq_to_unseq, g.eob, g.max_len, a),
        (w.crc, w.orig_ptr, w.seq_to_unseq, w.eob, w.max_len, b),
        "{what}"
    );
    true
}

/// Two streams of one block each, one behind the other; the second starts at an odd place
fn two(rng: &mut Rng) -> (Vec<u8>, [(u64, u32); 2]) {
    let mut out = Vec::new();
    let mut at = [(0, 0); 2];
    for x in &mut at {
        let (kinds, n) = (1 + rng.below(256), 1 + rng.below(60_000));
        let raw: Vec<u8> = (0..n)
            .map(|i| {
                if rng.below(3) == 0 {
                    rng.below(kinds) as u8
                } else {
                    (i / 97) as u8
                }
            })
            .collect();
        let level = 1 + rng.below(9) as u32;
        *x = (out.len() as u64 * 8 + 32, level);
        out.extend(crate::placed::tests::bzip2(&raw, &format!("-{level}")));
    }
    (out, at)
}

#[test]
fn the_lane_reads_as_the_shipped_stage() {
    let Some(k) = on() else { return };
    let mut rng = Rng(0x0dd_ba11);
    let mut front = Front::new(k).expect("able");
    let mut syms = SymBuf::default();
    let (mut taken, mut refused, mut wide) = (0, 0, 0);
    for case in 0..60 {
        let (enc, at) = two(&mut rng);
        for turn in 0..30 {
            let mut d = enc.clone();
            if turn > 0 {
                for _ in 0..1 + rng.below(3) {
                    // half in the headers and tables, where most of the rules are
                    let from = (at[rng.below(2)].0 / 8) as usize;
                    let i = if rng.below(2) == 0 {
                        from + rng.below(200)
                    } else {
                        rng.below(d.len())
                    };
                    let i = i.min(d.len() - 1);
                    d[i] ^= 1 << rng.below(8);
                }
                if turn % 4 == 0 {
                    d.truncate(rng.below(enc.len()).max((at[1].0 / 8) as usize));
                }
            }
            if turn == 29 {
                // the last bits of the last block missing
                d = enc[..(shipped(&enc, at[1].0, at[1].1).unwrap().1 as usize - 1) / 8].to_vec();
            }
            let eof = d.len() as u64 * 8;
            let jobs = [(at[0], at[1].0), (at[1], eof)].map(|((bit, level), until)| Job {
                data: &d[..],
                bit,
                until,
                level,
            });
            let want = at.map(|(bit, level)| shipped(&d, bit, level));
            for n in [0, 1] {
                let got = alone(&mut front, jobs[n], syms);
                if same(&got, &want[n], &format!("case {case}.{turn}, block {n}")) {
                    taken += 1;
                    wide += usize::from(all_bytes(&d, jobs[n].bit));
                } else {
                    // (one refused ends the attempt of the whole file)
                    refused += 1;
                    assert!(
                        want[n].is_none(),
                        "case {case}.{turn}: a sound block not taken"
                    );
                }
                syms = buffer(got);
                assert!(syms.bytes.capacity() > 0, "the buffer is lost");
            }
        }
    }
    assert!(
        taken > 500 && refused > 500,
        "{taken} taken, {refused} refused"
    );
    assert!(wide > 50, "{wide} with all bytes");
}

#[test]
fn a_block_of_all_bytes_is_known_by_its_header() {
    let mut rng = Rng(3);
    for kinds in [1, 16, 200, 255, 256, 256] {
        for lead in 0..8 {
            let raw: Vec<u8> = (0..4_000).map(|i| (i % kinds) as u8).collect();
            let enc = crate::placed::tests::bzip2(&raw, "-1");
            // moved by `lead` bits
            let mut d = vec![0; enc.len() + 1];
            for (i, &x) in enc.iter().enumerate() {
                let w = u16::from(x) << (8 - lead);
                d[i] |= (w >> 8) as u8;
                d[i + 1] |= w as u8;
            }
            let bit = 32 + lead as u64;
            assert_eq!(all_bytes(&d, bit), kinds == 256, "{kinds} values, {lead}");
            if kinds == 256 {
                // each of the 272 bits counts, and the end of the input is seen
                let i = (bit + 105) as usize + rng.below(272);
                d[i / 8] ^= 128 >> (i % 8);
                assert!(!all_bytes(&d, bit), "bit {i}");
                d[i / 8] ^= 128 >> (i % 8);
                d.truncate((bit as usize + 105 + 271) / 8);
                assert!(!all_bytes(&d, bit), "cut");
            }
        }
    }
}

/// The zeros that both readers see past the input end a block whose end symbol has the code 0. No writer makes one
#[test]
fn a_block_ended_by_the_zeros_past_the_input_is_refused() {
    let Some(k) = on() else { return };
    let mut bits = String::new();
    let mut put = |v: u64, n: usize| bits += &format!("{v:0n$b}");
    put(0x3141_5926_5359, 48);
    put(0, 32 + 25);
    // one byte, two tables, one selector
    put(0x8000_8000, 32);
    put(2, 3);
    put(1, 15);
    put(0, 1);
    for _ in 0..2 {
        // lengths 2, 2 and, for the end, 1
        put(2, 5);
        put(0b00110, 5);
    }
    // eight times the first run symbol; then the end is due
    (0..8).for_each(|_| put(0b10, 2));
    let mut d: Vec<u8> = bits
        .as_bytes()
        .chunks(8)
        .map(|b| b.iter().fold(0, |v, x| v << 1 | (x & 1)))
        .collect();
    assert_eq!(bits.len() % 8, 0);
    assert!(past_the_end(&d, 0, 1));
    let mut front = Front::new(k).expect("able");
    for whole in [false, true] {
        let want = shipped(&d, 0, 1);
        assert_eq!(want.is_some(), whole);
        let job = Job {
            data: &d,
            bit: 0,
            until: d.len() as u64 * 8,
            level: 1,
        };
        assert_eq!(
            same(
                &alone(&mut front, job, SymBuf::default()),
                &want,
                "ended by zeros"
            ),
            whole
        );
        d.push(0);
    }
}

/// Symbols of a block that the rank front may take: maximal runs over `kinds` bytes
fn runs(rng: &mut Rng, kinds: usize, thick: usize) -> CompactSymbols {
    let mut bytes = Vec::new();
    let (mut rows, max_len) = (0, 100_000 * (1 + rng.below(9)));
    while rows < max_len {
        let w = match rng.below(100) {
            x if x < 100 - 30 - thick => 1,
            x if x < 100 - thick => 1 + rng.below(16),
            _ => {
                let long = rng.below(20) == 0;
                14 + rng.below(if long { 9_000 } else { 60 })
            }
        };
        let w = w.min(max_len - rows);
        if bytes.is_empty() && rng.below(2) == 0 {
            // a run of the list's first byte comes before any literal
            digits(&mut bytes, w);
        } else {
            let deep = if rng.below(4) == 0 {
                kinds
            } else {
                kinds.min(12)
            };
            bytes.push(2 + rng.below(deep.max(2) - 1) as u8);
            digits(&mut bytes, w - 1);
        }
        rows += w;
    }
    CompactSymbols {
        syms: SymBuf {
            bytes,
            pos256: Vec::new(),
        },
        eob: kinds as u16 + 1,
        seq_to_unseq: std::array::from_fn(|i| (i * 7) as u8),
        orig_ptr: rng.below(rows) as u32,
        crc: 0,
        max_len,
    }
}

fn digits(to: &mut Vec<u8>, mut left: usize) {
    while left > 0 {
        let d = 2 - left % 2;
        to.push(d as u8 - 1);
        left = (left - d) / 2;
    }
}

/// What the constructor reads of a block: the totals, the strips, each byte's ranks through the shipped reader; and the links as
/// far as they are followed, with every chunk but a byte's last one full
pub(super) fn read_back(r: &Ranks, out: &[u8]) -> impl PartialEq + std::fmt::Debug {
    let ranks: Vec<_> = (0..256)
        .map(|a| r.queues.ranks(out, a, r.thin.0[a] as usize))
        .collect();
    (
        (r.m, r.n, r.mark, r.runs),
        (r.rows.0.to_vec(), r.thin.0.to_vec(), r.thick.0.to_vec()),
        r.strips.clone(),
        ranks,
    )
}

#[test]
fn dense_front_leaves_what_the_rank_front_leaves() {
    let Some(k) = on() else { return };
    let mut rng = Rng(0x5eed);
    let mut front = Front::new(k).expect("able");
    let (mut a, mut b) = (Ranks::default(), Ranks::default());
    let (mut out, mut shipped_out) = (Vec::new(), Vec::new());
    let (mut taken, mut refused) = (0, 0);
    for case in 0..400 {
        let kinds = if case % 7 == 0 {
            2 + rng.below(6)
        } else {
            2 + rng.below(253)
        };
        let thick = rng.below(12);
        let s = runs(&mut rng, kinds, thick);
        let want = ranks::try_front(&s, &mut b, &mut shipped_out, k, false);
        front.dense_way(
            [
                Way::Own,
                Way::Plain,
                Way::Own,
                Way::Wide(0),
                Way::Wide(2048),
            ][case % 5],
        );
        let got = front.front(&s, &mut a, &mut out, k);
        assert_eq!(got, want, "case {case}");
        if got.is_some() {
            taken += 1;
            assert_eq!(out.len(), shipped_out.len(), "case {case}");
            assert!(
                read_back(&a, &out) == read_back(&b, &shipped_out),
                "case {case}"
            );
        } else {
            refused += 1;
        }
    }
    assert!(
        taken > 50 && refused > 50,
        "{taken} taken, {refused} refused"
    );
    // the list of strips that the shipped front has made is a little small for this one, which wants no more than that
    front.dense_way(Way::Own);
    let mut both = 0;
    while both < 5 {
        let (mut r, mut out, s) = (Ranks::default(), Vec::new(), runs(&mut rng, 40, 2));
        if ranks::try_front(&s, &mut r, &mut out, k, false).is_some() {
            assert!(front.front(&s, &mut r, &mut out, k).is_some());
            assert!(
                r.strips.capacity() <= 3 * (s.max_len / 17) + 1_600,
                "{} for {}",
                r.strips.capacity(),
                s.max_len
            );
            both += 1;
        }
    }
}

// ---- the front beside the lane (`fused.rs`), against the same kernels apart

/// Lengths of a complete code for symbols of random weights, some codes much longer than the ten bits of a lookup; at most 20
fn uneven(rng: &mut Rng, alpha: usize) -> Vec<u8> {
    loop {
        let mut w: Vec<(u64, Vec<usize>)> = (0..alpha)
            .map(|s| (1 + (rng.below(1 << 10) as u64 >> rng.below(10)), vec![s]))
            .collect();
        // (the run symbols and the first ranks are common)
        w.iter_mut().take(5).for_each(|x| x.0 += 2_000);
        let mut l = vec![0; alpha];
        while w.len() > 1 {
            w.sort_unstable_by_key(|x| std::cmp::Reverse(x.0));
            let (a, b) = (w.pop().unwrap(), w.pop().unwrap());
            let both = [a.1, b.1].concat();
            both.iter().for_each(|&s| l[s] += 1);
            w.push((a.0 + b.0, both));
        }
        if l.iter().all(|&x| x <= 20) {
            return l;
        }
    }
}

/// How many rows symbols stand for
fn rows_of(syms: &[u16]) -> usize {
    let (mut n, mut k) = (0, 0);
    for &s in syms {
        (n, k) = match s {
            0 | 1 => (n + ((1 + usize::from(s)) << k), k + 1),
            _ => (n + 1, 0),
        };
    }
    n
}

/// `n` symbols, and some 90% of `most` rows, that the front takes if it takes their number: of 100 ranks `deep` are any of `kinds`, the
/// others among the first twelve. A block has strips for most of its rows, since the constructor wants under one run for ten rows
pub(super) fn some_runs(
    rng: &mut Rng,
    kinds: usize,
    deep: usize,
    n: usize,
    most: usize,
) -> Vec<u16> {
    // (a third of the symbols are literals)
    let strip = (5 * most * 27 / 10 / n).clamp(38, 6_000) - 18;
    widths(rng, kinds, deep, n, most, |rng| match rng.below(1_000) {
        x if x < 350 => 1,
        x if x < 600 => 2 + rng.below(5),
        x if x < 800 => 7 + rng.below(10),
        x if x < 999 => 17 + rng.below(2 * (strip - 17)),
        _ => 500 + rng.below(1_500),
    })
}

/// The same with runs of these widths
fn widths(
    rng: &mut Rng,
    kinds: usize,
    deep: usize,
    n: usize,
    most: usize,
    width: impl Fn(&mut Rng) -> usize,
) -> Vec<u16> {
    let mut out: Vec<u8> = Vec::new();
    let mut rows = 0;
    while out.len() < n {
        let w = width(rng).min((most - rows).saturating_sub(n - out.len()).max(1));
        let of = if rng.below(100) < deep {
            kinds
        } else {
            kinds.min(12)
        };
        if !out.is_empty() || rng.below(2) == 0 {
            out.push(2 + rng.below(of.max(2) - 1) as u8);
            digits(&mut out, w - 1);
        } else {
            digits(&mut out, w);
        }
        rows += w;
    }
    out.truncate(n);
    out.iter().map(|&x| x.into()).collect()
}

/// Which table each group has: runs of groups, one on average or five
fn choice(rng: &mut Rng, tables: usize, groups: usize) -> Vec<usize> {
    let stay = [1, 5][rng.below(2)];
    let mut t = 0;
    (0..groups)
        .map(|_| {
            if rng.below(stay) == 0 {
                t = rng.below(tables);
            }
            t
        })
        .collect()
}

/// Two workers' scratch: one makes the front beside the lane, the other after it. And the shipped front's
pub(super) struct Pair {
    k: Kernels,
    level: u32,
    fronts: [Front; 2],
    pub(super) syms: [SymBuf; 2],
    /// whether chunks ran out for the last block that `check` had begun
    pub(super) spent: bool,
    ranks: [Ranks; 3],
    queues: [Vec<u8>; 3],
}

impl Pair {
    pub(super) fn new(k: Kernels) -> Pair {
        Pair::of(k, 1)
    }

    /// For blocks of this level
    pub(super) fn of(k: Kernels, level: u32) -> Pair {
        let mut fronts = [0, 1].map(|_| Front::new(k).expect("able"));
        fronts[1].dense_way(Way::Apart);
        // (a buffer as a block of this level leaves it, and nothing of it is right)
        let queues = [0, 1, 2].map(|_| vec![0x5A; 100_000 * level as usize + 16 + (1 << 19)]);
        let syms = [0, 1].map(|_| SymBuf {
            bytes: Vec::with_capacity(40_000),
            ..SymBuf::default()
        });
        Pair {
            k,
            level,
            fronts,
            syms,
            spent: false,
            ranks: [0, 1, 2].map(|_| {
                let mut r = Ranks::default();
                r.strips
                    .reserve_exact(super::dense::Dense::strip_words(100_000 * level as usize));
                r
            }),
            queues,
        }
    }

    fn read(&mut self, i: usize, d: &[u8]) -> Result<Read, SymBuf> {
        let mut syms = std::mem::take(&mut self.syms[i]);
        // what is not written yet is no symbol of any alphabet here
        syms.bytes.clear();
        syms.bytes.resize(syms.bytes.capacity(), 0xFF);
        let job = Job {
            data: d,
            bit: 0,
            until: 1 << 40,
            level: self.level,
        };
        let to = Place {
            queues: &mut self.queues[i],
            ranks: &mut self.ranks[i],
        };
        self.fronts[i].read(job, syms, to)
    }

    /// The block at the start of `d` read both ways and by the shipped reader; its fronts, and the shipped one.
    /// Whether it was read; whether its front was made beside the lane; whether it was taken
    pub(super) fn check(&mut self, what: &str, d: &[u8]) -> [bool; 3] {
        let want = shipped(d, 0, self.level);
        let got = [0, 1].map(|i| self.read(i, d));
        self.spent = self.fronts[0].spent();
        assert!(!self.fronts[1].has_made());
        let read = [0, 1].map(|i| same(&got[i], &want, what))[0];
        assert!(read || want.is_none(), "{what}: not taken");
        let made = self.fronts[0].has_made();
        assert!(read || !made, "{what}: a front of a bad block");
        let mut taken = false;
        if read {
            let b = [0, 1].map(|i| &got[i].as_ref().unwrap().0);
            let rows = [0, 1].map(|i| {
                self.fronts[i].front(b[i], &mut self.ranks[i], &mut self.queues[i], self.k)
            });
            let (r, q) = (&mut self.ranks[2], &mut self.queues[2]);
            assert_eq!(rows[0], rows[1], "{what}");
            assert_eq!(
                rows[0],
                ranks::try_front(b[0], r, q, self.k, false),
                "{what}"
            );
            taken = rows[0].is_some();
            assert!(!made || taken || !ranks::admits(b[0], self.k), "{what}");
            if taken {
                let [a, b, c] = [0, 1, 2].map(|i| read_back(&self.ranks[i], &self.queues[i]));
                assert!(a == b && b == c, "{what}");
            }
            assert!(!self.fronts[0].has_made());
        }
        self.syms = got.map(buffer);
        [read, made, taken]
    }

    /// A sound block after another: its front is made beside the lane, whatever the one before has left
    fn sound(&mut self, what: &str, d: &[u8]) {
        assert_eq!(self.check(what, d), [true; 3], "{what}: the sound block");
    }
}

/// A block of these symbols and the end, with tables and selectors at random
pub(super) fn encoded(rng: &mut Rng, p: usize, kinds: usize, syms: &[u16]) -> Vec<u8> {
    let tables: Vec<_> = (0..2 + rng.below(5))
        .map(|_| {
            if rng.below(3) == 0 {
                super::made::balanced(kinds + 2)
            } else {
                uneven(rng, kinds + 2)
            }
        })
        .collect();
    let of = choice(rng, tables.len(), syms.len() / 50 + 1);
    let all = [syms, &[kinds as u16 + 1]].concat();
    super::made::coded(p as u64, kinds, &tables, &of, &all).done()
}

#[test]
fn a_front_beside_the_lane_is_the_one_after_it() {
    let Some(k) = on() else { return };
    let mut rng = Rng(0xbe51de);
    let mut x = Pair::new(k);
    let (mut made, mut late, mut second, mut cut) = (0, 0, 0, 0);
    let (mut symbols, _) = (0, super::fused::seen::symbols());
    for case in 0..240 {
        let kinds = [2 + rng.below(6), 2 + rng.below(253), 200 + rng.below(50)][case % 3];
        let n = 4_000 + rng.below([6_000, 27_900][case % 2]);
        let deep = [0, 3, 10, 60][rng.below(4)];
        let syms = if case % 8 == 7 {
            // nearly every row retained
            let n = 23_000 + rng.below(8_000);
            widths(&mut rng, kinds, deep, n, 100_000, |rng| {
                [9 + rng.below(8), 1 + rng.below(8), 40]
                    [[0, 0, 0, 0, 0, 0, 0, 0, 1, 2][rng.below(10)]]
            })
        } else {
            some_runs(&mut rng, kinds, deep, n, 100_000)
        };
        let n = syms.len();
        let rows = rows_of(&syms);
        let p = rng.below(rows + usize::from(case % 40 == 0) * 200);
        let d = encoded(&mut rng, p, kinds, &syms);
        x.fronts[0].dense_way(match case % 10 {
            // 64 slots from some batch on: the lane reads to the end first
            0 => Way::Wide(0),
            5 => Way::Wide(2048 * rng.below(n / 2048)),
            _ => Way::Own,
        });
        let before = x.fronts[0].begun;
        let [_, m, taken] = x.check(
            &format!("case {case}: {n} symbols of {kinds}, {rows} rows"),
            &d,
        );
        assert!(m || !taken, "case {case}: only made after the lane");
        made += usize::from(m);
        symbols += n;
        late += x.fronts[0].begun - before - usize::from(m);
        if taken {
            let r = &x.ranks[0];
            second += usize::from(r.m > 1 << 16);
            let p = p as u32;
            cut +=
                usize::from((r.strips.chunks(3)).any(|s| s[0] + (s[2] >> 8) == p || s[0] == p + 1));
        }
    }
    assert!(made > 100, "{made} made");
    assert!(late > 5, "{late} begun and dropped");
    // (blocks are short here: the lane is alone for the first two batches, and where few literals are left of one)
    let beside = super::fused::seen::symbols();
    assert!(
        beside * 4 > symbols,
        "{beside} of {symbols} symbols read beside literals"
    );
    assert!(
        second > 5 && cut > 20,
        "{second} with two epochs, {cut} with the primary row in a strip"
    );
}

/// Blocks of every length about the borders of batches, of what is read past a batch, and of what is read before the first; and those whose
/// last batch has any number of literals about one, two and three turns
#[test]
fn sizes_about_a_batch_and_a_turn() {
    let Some(k) = on() else { return };
    let mut rng = Rng(0x2048);
    let mut x = Pair::new(k);
    let long = some_runs(&mut rng, 120, 5, 14_600, 80_000);
    let sizes = [4_096, 4_224, 6_144, 6_272, 8_192, 8_320, 10_240, 14_336]
        .into_iter()
        .flat_map(|n| n - 3..n + 4);
    for n in sizes {
        let d = encoded(&mut rng, 77, 120, &long[..n]);
        x.sound(&format!("{n} symbols"), &d);
    }
    for full in [4_096, 6_144] {
        for literals in 0..52 {
            let mut syms = long[..full].to_vec();
            syms.extend((0..literals).map(|_| 2 + rng.below(119) as u16));
            let d = encoded(&mut rng, 5_000, 120, &syms);
            x.sound(&format!("{literals} literals after {full} symbols"), &d);
        }
    }
    // a batch of nothing else, and one with a few
    for all in [2_048, 0] {
        let mut syms = long[..4_096].to_vec();
        syms.extend((0..4_096).map(|i| match i {
            _ if i < all => 2 + i % 90,
            _ if all == 0 && i / 2_048 == 0 => [5, 0, 0, 0, 0, 1][usize::from(i % 6)],
            _ => [3, 0, 0, 1, 1][usize::from(i % 5)],
        }));
        syms.extend(&long[..6_000]);
        let d = encoded(&mut rng, 5_000, 120, &syms);
        x.sound("literals alone, or few", &d);
    }
}

/// The end, or something bad, in every batch and at each of a turn's lookups; a sound block after every bad one. A lookup that finds
/// nothing leaves the turn from the fourth of its batch, so after 4, 9 or 14 literals; one that stops at its guard, at once
#[test]
fn blocks_end_or_go_bad_at_every_lookup() {
    let Some(k) = on() else { return };
    let mut rng = Rng(0xdead_c0de);
    let mut x = Pair::new(k);
    let kinds = 90;
    let long = some_runs(&mut rng, kinds, 5, 13_000, 80_000);
    let good = encoded(&mut rng, 9_999, kinds, &long[..7_000]);
    // a code with a hole: the longest ones are left out
    let mut lens = uneven(&mut rng, kinds + 2);
    let most = *lens.iter().max().unwrap();
    let hole = lens.iter().position(|&l| l == most && most < 20).unwrap();
    lens[hole] += 1;
    let tables = [lens, uneven(&mut rng, kinds + 2)];
    let missing = u64::from(super::made::codes(&tables[0])[hole]) + 1;
    let end = [kinds as u16 + 1];
    let _ = super::fused::seen::take(0);
    let mut dropped = 0;
    for n in (4_100..12_800).step_by(61).chain(9_000..9_120) {
        let of = choice(&mut rng, 2, n / 50 + 1);
        let whole = super::made::coded(33, kinds, &tables, &of, &[&long[..n], &end].concat());
        x.sound(&format!("{n} symbols"), &whole.done());
        let begun = x.fronts[0].begun;
        for bad in 0..3 {
            let mut of = of.clone();
            let mut b = match bad {
                // no such code
                0 => {
                    of[n / 50] = 0;
                    let mut b = super::made::coded(33, kinds, &tables, &of, &long[..n]);
                    b.push(missing, tables[0][hole].into());
                    b
                }
                // more symbols than selectors
                1 => super::made::coded(33, kinds, &tables, &of, &long[..of.len() * 50]),
                // the input ends
                _ => super::made::coded(33, kinds, &tables, &of, &long[..n]),
            };
            if bad < 2 {
                (0..200).for_each(|i| b.push(i * 37 % 256, 8));
            }
            let what = format!("{n} symbols, and then what is wrong by way {bad}");
            assert_eq!(x.check(&what, &b.bytes), [false; 3], "{what}");
            x.sound(&what, &good);
        }
        dropped += x.fronts[0].begun - begun - 3;
    }
    assert!(dropped > 700, "{dropped} begun");
    let (odd, guard) = (super::fused::seen::take(0), super::fused::seen::take(4));
    for literals in [4, 9, 14] {
        assert!(odd[literals] > 20, "{odd:?}");
    }
    for literals in [0, 1, 2, 4, 5, 6, 8, 9, 10, 12, 13, 14] {
        assert!(guard[literals] > 0, "{guard:?}");
    }
}

/// Bits put wrong anywhere, and inputs cut anywhere: whatever the shipped reader says of the block, and a sound one after it
#[test]
fn damage_beside_the_front() {
    let Some(k) = on() else { return };
    let mut rng = Rng(0x0bad);
    let mut x = Pair::new(k);
    let (mut bad, mut still) = (0, 0);
    for case in 0..12 {
        let kinds = 20 + rng.below(200);
        let syms = some_runs(&mut rng, kinds, 8, 9_000, 90_000);
        let good = encoded(&mut rng, 1_000, kinds, &syms);
        for turn in 0..25 {
            let mut d = good.clone();
            if turn % 5 == 0 {
                d.truncate(1_000 + rng.below(d.len() - 1_000));
            } else {
                for _ in 0..1 + rng.below(2) {
                    let i = [60, 1_000][rng.below(2)] + rng.below(d.len() - 1_100);
                    d[i] ^= 1 << rng.below(8);
                }
            }
            let what = format!("case {case}.{turn}");
            let [read, ..] = x.check(&what, &d);
            bad += usize::from(!read);
            still += usize::from(read);
            x.sound(&what, &good);
        }
    }
    // (most of them are still blocks, of symbols that nobody has chosen)
    assert!(bad > 50 && still > 100, "{bad} bad, {still} still whole");
}

/// What the front finds out late is as if it had never begun: the front after the lane is asked, and says what it says of such a block; and
/// the next block is as any
#[test]
fn a_late_refusal_leaves_nothing_behind() {
    let Some(k) = on() else { return };
    let mut rng = Rng(0x1a7e);
    let mut x = Pair::new(k);
    let kinds = 250;
    let syms = some_runs(&mut rng, kinds, 5, 20_000, 100_000);
    let good = encoded(&mut rng, 4_321, kinds, &syms[..12_000]);
    x.sound("first", &good);
    // (every case begins in the middle of a batch far behind the first)
    let with = |at: usize, put: &[u16]| [&syms[..at], put, &syms[at..]].concat();
    let literals = |n: usize| -> Vec<u16> { (0..n).map(|i| 2 + (i % 200) as u16).collect() };
    for (what, p, taken, s) in [
        ("a run of 21 digits", 0, false, with(9_000, &[0; 21])),
        ("a run of 22 digits", 0, false, with(9_000, &[1; 22])),
        ("a run of 60 digits", 0, false, with(9_000, &[0; 60])),
        (
            "such a run past a batch's end",
            0,
            false,
            with(6_130, &[0; 40]),
        ),
        (
            "more rows than the level has",
            0,
            false,
            with(15_000, &[1; 15]),
        ),
        ("a row past the block's", 99_000, false, syms.clone()),
        (
            "the primary row beyond it by one",
            rows_of(&syms),
            false,
            syms.clone(),
        ),
        ("the last row", rows_of(&syms) - 1, true, syms.clone()),
        (
            "too many literals early",
            0,
            false,
            with(0, &literals(12_000)[..11_000]),
        ),
        (
            "too many literals late",
            0,
            false,
            with(19_000, &literals(12_000)[..11_000]),
        ),
        ("too many runs for the rows", 0, false, literals(9_000)),
        (
            "a run of 90 rows and nothing else",
            0,
            true,
            with(3, &[1, 1, 1, 1, 1]),
        ),
    ] {
        let d = encoded(&mut rng, p, kinds, &s);
        let begun = x.fronts[0].begun;
        let [read, made, took] = x.check(what, &d);
        assert!(
            read && made == taken && took == taken,
            "{what}: {made}, {took}"
        );
        assert_eq!(x.fronts[0].begun, begun + 1, "{what}: not begun");
        assert!(!x.spent, "{what}: for want of a chunk");
        x.sound(what, &good);
    }
}

/// Two bytes in turn, of 16 rows each, where 250 bytes have a chunk: they want more than are left. The front beside the lane drops the
/// block, and the one after the lane takes it, as the shipped one does. The next block has all chunks again
#[test]
fn chunks_run_out_beside_the_lane() {
    let Some(k) = on() else { return };
    let mut rng = Rng(0xc4a);
    let mut x = Pair::new(k);
    let syms = some_runs(&mut rng, 250, 5, 12_000, 100_000);
    let good = encoded(&mut rng, 4_321, 250, &syms);
    x.sound("first", &good);
    for turns in [3_700, 4_300] {
        let d = encoded(&mut rng, 77, 250, &in_turn(&syms[..4_100], turns));
        let begun = x.fronts[0].begun;
        let what = format!("{turns} times 16 rows");
        assert_eq!(x.check(&what, &d), [true, false, true], "{what}");
        assert!(x.fronts[0].begun == begun + 1 && x.spent, "{what}");
        x.sound("the next", &good);
    }
}

/// `head`, and `n` times 16 rows, of two bytes in turn
pub(super) fn in_turn(head: &[u16], n: usize) -> Vec<u16> {
    let two = [2, 0, 0, 0, 0].into_iter().cycle().take(5 * n);
    head.iter().copied().chain(two).collect()
}

/// A literal of a rank past 95 is done by `far`, which asks itself whether its ranks fit the chunk
#[test]
fn a_literal_past_95_fills_its_chunk_to_the_last_place_and_one_more() {
    let Some(k) = on() else { return };
    let mut rng = Rng(0x95);
    let mut x = Pair::new(k);
    for last in 1..=16 {
        // 97 bytes in turn, always the list's last. One of them has 1,009 - `last` ranks when `last` more come: a chunk has 1,008
        let mut syms: Vec<u8> = Vec::new();
        for visit in 0..64 {
            let w = match visit {
                0 => 17 - last,
                63 => last,
                _ => 16,
            };
            for i in 0..97 {
                syms.push(97);
                digits(&mut syms, if i == 0 { w - 1 } else { 0 });
            }
        }
        // (more to read, so that the lane is at work all the while; and the rows that the constructor wants)
        syms.extend((0..9_000).map(|i| 2 + (i * 7 % 90) as u8));
        for _ in 0..12 {
            syms.push(2);
            digits(&mut syms, 5_000);
        }
        let syms: Vec<u16> = syms.iter().map(|&s| s.into()).collect();
        x.sound(&format!("{last} ranks"), &encoded(&mut rng, 77, 97, &syms));
    }
}

/// After a code of 17 bits or more in the fourth lookup of a batch the next three may use ten bits each, and a run may end in the third of
/// them, which leaves only the bits that `inp` vouches for: too few without the refill behind that code. In `made.rs` the lane's own loop
/// is asked the same
#[test]
fn long_codes_before_lookups_of_ten_bits() {
    let Some(k) = on() else { return };
    let mut x = Pair::new(k);
    // (the lengths from symbol 7 on are such that the codes of 19 bits begin with ten ones)
    let mut lens = vec![19; 42];
    (lens[2], lens[3], lens[4], lens[5], lens[6]) = (3, 3, 3, 4, 4);
    (lens[7..16].iter_mut().zip(2..)).for_each(|(x, l)| *x = l);
    let mut syms: Vec<u8> = [30, 2, 3, 5, 3, 4, 6, 2, 3, 6].repeat(700);
    for _ in 0..16 {
        syms.push(2);
        digits(&mut syms, 5_000);
    }
    let mut syms: Vec<u16> = syms.iter().map(|&s| s.into()).collect();
    syms.push(41);
    // (two equal tables in turn: a run ends right before every fifth long code)
    let of: Vec<usize> = (0..syms.len().div_ceil(50)).map(|i| i % 2).collect();
    let d = super::made::coded(77, 40, &[lens.clone(), lens], &of, &syms).done();
    x.sound("long codes", &d);
}

/// Blocks of higher levels: ranks past several multiples of 2^16
#[test]
fn fronts_beside_the_lane_at_higher_levels() {
    let Some(k) = on() else { return };
    let mut rng = Rng(0x9_0002);
    for (level, blocks) in [(2, 6), (3, 4), (5, 4), (9, 6)] {
        let mut x = Pair::of(k, level);
        let most = 100_000 * level as usize;
        let mut epochs = 0;
        for case in 0..blocks {
            let kinds = [250, 60, 2 + rng.below(253)][case % 3];
            let n = most * (22 + rng.below(6)) / 100;
            // (half of all rows retained, or few)
            let syms = if case % 2 == 0 {
                widths(&mut rng, kinds, 3, n, most, |rng| match rng.below(20) {
                    0 => 80 + rng.below(100),
                    y => y % 16 + 1,
                })
            } else {
                some_runs(&mut rng, kinds, 5, n, most)
            };
            let what = format!("level {level}, case {case}: {n} symbols of {kinds}");
            let p = rng.below(rows_of(&syms));
            x.sound(&what, &encoded(&mut rng, p, kinds, &syms));
            epochs = epochs.max(x.ranks[0].m >> 16);
        }
        assert!(epochs >= level * 2 / 3, "level {level}: {epochs} epochs");
    }
}

/// Beside the lane as after it, a block goes on with 64 slots where enough of its ranks are 32 to 63. Those of the first batches are not
/// counted
#[test]
fn a_block_of_deep_ranks_goes_on_with_64_slots() {
    let Some(k) = on() else { return };
    let mut rng = Rng(0x40);
    let mut x = Pair::of(k, 2);
    // (of the first kind three ranks in ten are 32 to 63, of the second none)
    let deep = some_runs(&mut rng, 64, 60, 27_000, 190_000);
    let flat = some_runs(&mut rng, 64, 0, 27_000, 190_000);
    for (what, slots, syms) in [
        ("deep ranks", 64, deep.clone()),
        ("none", 32, flat.clone()),
        (
            "only at first",
            32,
            [&deep[..8_192], &flat[8_192..]].concat(),
        ),
        (
            "all but at first",
            64,
            [&flat[..8_192], &deep[8_192..]].concat(),
        ),
    ] {
        x.sound(what, &encoded(&mut rng, 5, 64, &syms));
        assert_eq!([0, 1].map(|i| x.fronts[i].slots()), [slots; 2], "{what}");
    }
}

/// A panic in what the assembly calls ends the program there, by `far`'s own guard: only from 1.81 on does the compiler do as much, and it
/// says so. In a program of its own
#[test]
fn a_panic_below_the_assembly_ends_the_program() {
    use std::os::unix::process::ExitStatusExt;
    let Some(k) = on() else { return };
    let name = "a_panic_below_the_assembly_ends_the_program";
    if std::env::var_os("MIBZ2_PANIC_BELOW").is_some() {
        let mut rng = Rng(0xfa2);
        let mut x = Pair::new(k);
        // (every tenth rank is any of 200: many past 95)
        let syms = some_runs(&mut rng, 200, 10, 12_000, 90_000);
        let d = encoded(&mut rng, 5, 200, &syms);
        super::fused::seen::panic_after(20);
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| x.check(name, &d)));
        println!("the panic went through the assembly");
        return;
    }
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", &format!("joined::tests::{name}"), "--nocapture"])
        .env("MIBZ2_PANIC_BELOW", "1")
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&out.stderr);
    // (6: SIGABRT)
    assert_eq!(out.status.signal(), Some(6), "{:?}\n{said}", out.status);
    assert!(said.contains("a panic below the assembly"), "{said}");
    assert!(!said.contains("cannot unwind"), "not by the guard: {said}");
}

/// The header alone sends a block to the lane and then the front: too few or too many symbols by its selectors, all bytes, one byte, no
/// room for the queues, or near the next candidate
#[test]
fn blocks_for_the_front_after_the_lane() {
    let Some(k) = on() else { return };
    let mut rng = Rng(0xa9a7);
    let mut front = Front::new(k).expect("able");
    let (mut ranks, mut queues) = (Ranks::default(), Vec::new());
    let tables = |kinds: usize| [0, 1].map(|_| super::made::balanced(kinds + 2));
    ranks
        .strips
        .reserve_exact(super::dense::Dense::strip_words(100_000));
    let mut begins =
        |what: &str, kinds: usize, groups: usize, until: u64, room: usize, begun: bool| {
            // (as many symbols as the selectors allow, and the end the last)
            let n = groups * 50 - 1;
            let mut syms = some_runs(&mut rng, kinds, 0, n, 200_000);
            syms.push(kinds as u16 + 1);
            let of = choice(&mut rng, 2, groups);
            let d = super::made::coded(0, kinds, &tables(kinds), &of, &syms).done();
            let before = front.begun;
            queues.resize(room, 0);
            let job = Job {
                data: &d,
                bit: 0,
                until,
                level: 1,
            };
            let to = Place {
                queues: &mut queues,
                ranks: &mut ranks,
            };
            let _ = super::fused::seen::alones();
            let got = front.read(job, SymBuf::default(), to);
            assert!(same(&got, &shipped(&d, 0, 1), what), "{what}");
            assert_eq!(front.begun - before, usize::from(begun), "{what}");
            // (the front asks for no symbol of a block that may have a symbol 256: `fused.s` has no way for it)
            let asked = super::fused::seen::alones() != [0; 9];
            assert_eq!(asked, begun && kinds < 256, "{what}");
        };
    let (far, room) = (1 << 30, 100_016 + (1 << 19));
    begins("any", 100, 200, far, room, true);
    begins("the fewest symbols", 100, 80, far, room, true);
    begins("fewer", 100, 79, far, room, false);
    begins("the most symbols", 100, 639, far, room, true);
    begins("more", 100, 640, far, room, false);
    begins("255 bytes", 255, 200, far, room, true);
    begins("256 bytes", 256, 200, far, room, true);
    begins("two bytes", 2, 200, far, room, true);
    begins("room for less", 100, 200, far, room - 1, false);
    begins("no room", 100, 200, far, 0, false);
    begins("near the next", 100, 200, super::FULL - 1, room, false);
    begins("just far enough", 100, 200, super::FULL, room, true);
}

/// `front` hands over what was made for the block it is asked for, in the places it is given, and once; and nothing once another block has
/// been read, though that was a bad one
#[test]
fn a_front_is_for_its_block_alone() {
    let Some(k) = on() else { return };
    let mut rng = Rng(0x0f0f);
    let blocks = [0, 1].map(|_| {
        let syms = some_runs(&mut rng, 60, 5, 8_000, 90_000);
        encoded(&mut rng, 5, 60, &syms)
    });
    let sound = blocks.each_ref().map(|d| shipped(d, 0, 1).unwrap().0);
    let want = sound.each_ref().map(|b| {
        let (mut r, mut out) = (Ranks::default(), Vec::new());
        let rows = ranks::try_front(b, &mut r, &mut out, k, false);
        (rows, read_back(&r, &out))
    });
    assert!(want[0].0.is_some() && want[1].0.is_some() && want[0].1 != want[1].1);
    for ask in 0..7 {
        // (places that no front has filled yet)
        let mut x = Pair::new(k);
        let (b, _) = x.read(0, &blocks[0]).expect("sound");
        assert!(x.fronts[0].has_made());
        if ask == 5 {
            // (into other symbols, for this block still has its own)
            assert!(x.read(0, &blocks[1][..blocks[1].len() * 3 / 4]).is_err());
            assert!(!x.fronts[0].has_made());
        }
        let handed = x.fronts[0].handed;
        let (f, r) = (&mut x.fronts[0], &mut x.ranks);
        let mut ask_for = |b: &CompactSymbols, (to, queues): (usize, usize), n: usize| {
            let rows = f.front(b, &mut r[to], &mut x.queues[queues], k);
            assert!(!f.has_made());
            assert!(rows == want[n].0, "{ask}");
            assert!(read_back(&r[to], &x.queues[queues]) == want[n].1, "{ask}");
            f.handed - handed
        };
        match ask {
            0 => assert_eq!([0; 3].map(|_| ask_for(&b, (0, 0), 0)), [1; 3]),
            1 => assert_eq!(ask_for(&sound[1], (0, 0), 1), 0),
            // (either place alone is another)
            2 => assert_eq!(ask_for(&b, (1, 1), 0), 0),
            3 => assert_eq!(ask_for(&b, (1, 0), 0), 0),
            4 => assert_eq!(ask_for(&b, (0, 1), 0), 0),
            5 => assert_eq!(ask_for(&b, (0, 0), 0), 0),
            _ => {
                x.syms[0] = b.syms;
                let (b, _) = x.read(0, &blocks[1]).expect("sound");
                let rows = x.fronts[0].front(&b, &mut x.ranks[0], &mut x.queues[0], k);
                assert!((rows, read_back(&x.ranks[0], &x.queues[0])) == want[1]);
            }
        }
    }
}

/// A long records buffer and a short strip list are independent. Use an
/// admitted block whose literal count rejects it before either should grow.
#[test]
fn strips_must_fit_before_speculation() {
    let Some(k) = on() else { return };
    let mut rng = Rng(203);
    let mut front = Front::new(k).unwrap();
    let mut queues = vec![0; 900_016 + (1 << 19)];
    for level in 1..=9 {
        let rows = level as usize * 100_000;
        let words = super::dense::Dense::strip_words(rows);
        let d = encoded(&mut rng, 0, 3, &vec![2; rows / 5]);
        let job = Job {
            data: &d,
            bit: 0,
            until: 1 << 40,
            level,
        };
        for capacity in [0, words - 1, words] {
            let mut ranks = Ranks::default();
            ranks.strips.reserve_exact(capacity);
            let before = front.begun;
            let (b, _) = front
                .read(
                    job,
                    SymBuf::default(),
                    Place {
                        ranks: &mut ranks,
                        queues: &mut queues,
                    },
                )
                .ok()
                .unwrap();
            assert!(ranks::admits(&b, k));
            assert_eq!(front.begun - before, usize::from(capacity == words));
            assert_eq!(ranks.strips.capacity(), capacity);
            assert_eq!(front.front(&b, &mut ranks, &mut queues, k), None);
            assert_eq!(ranks.strips.capacity(), capacity);
        }
    }
}
