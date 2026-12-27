//! Each part of the joined front end against the shipped stage whose place it takes.
use super::dense::Way;
use super::front::able;
use super::quick::Quick;
use super::tree::{Build, Canon, Plain, Tree, NO_END};
use super::{all_bytes, Front, Job, LANES};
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
    Some(Kernels::detect()).filter(|&k| able(k))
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
        l.iter_mut().enumerate().for_each(|(i, x)| *x = most - u8::from(i < spare));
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
        assert!((a.end, a.end_len) == (b.end, b.end_len) || (a.end, b.end) == (NO_END, NO_END), "case {case}: {l:?}");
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
                let cell = |t: &Tree, e: u32, dd: u32| t.sub[(e >> 16) as usize + (bits >> (d - dd))];
                assert_eq!(cell(&a, *x, dx), cell(&b, *y, dy), "case {case}, entry {i}, {bits}: {l:?}");
            }
        }
    }
}

pub(super) fn shipped(data: &[u8], bit: u64, level: u32) -> Option<(CompactSymbols, u64)> {
    let mut br = Bits::at(data, bit);
    let (CompactItem::Block(b), _) =
        block::read_item_compact_with_scratch(&mut br, level, SymBuf::default(), &mut ScanScratch::default()).ok()?
    else {
        return None;
    };
    (!br.overran()).then(|| (b, br.bit_pos()))
}

/// Whether a block is whole only by the zeros that the readers see past the input
fn past_the_end(data: &[u8], bit: u64, level: u32) -> bool {
    let mut br = Bits::at(data, bit);
    let item = block::read_item_compact_with_scratch(&mut br, level, SymBuf::default(), &mut ScanScratch::default());
    matches!(item, Ok((CompactItem::Block(_), _))) && br.overran()
}

pub(super) fn same(got: &Option<(CompactSymbols, u64)>, want: &Option<(CompactSymbols, u64)>, what: &str) -> bool {
    let (Some((g, a)), Some((w, b))) = (got, want) else {
        assert!(got.is_none(), "{what}: taken, and the shipped stage refuses it");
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
            .map(|i| if rng.below(3) == 0 { rng.below(kinds) as u8 } else { (i / 97) as u8 })
            .collect();
        let level = 1 + rng.below(9) as u32;
        *x = (out.len() as u64 * 8 + 32, level);
        out.extend(crate::placed::tests::bzip2(&raw, &format!("-{level}")));
    }
    (out, at)
}

#[test]
fn lanes_read_as_the_shipped_stage_one_and_two_at_a_time() {
    let Some(k) = on() else { return };
    let mut rng = Rng(0x0dd_ba11);
    let mut front = Front::new(k).expect("able");
    let mut pool = Vec::new();
    let (mut taken, mut refused, mut wide) = (0, 0, 0);
    for case in 0..60 {
        let (enc, at) = two(&mut rng);
        for turn in 0..30 {
            let mut d = enc.clone();
            if turn > 0 {
                for _ in 0..1 + rng.below(3) {
                    // half in the headers and tables, where most of the rules are
                    let from = (at[rng.below(2)].0 / 8) as usize;
                    let i = if rng.below(2) == 0 { from + rng.below(200) } else { rng.below(d.len()) };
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
            let jobs = [(at[0], at[1].0), (at[1], eof)].map(|((bit, level), until)| Job { data: &d[..], bit, until, level });
            let want = at.map(|(bit, level)| shipped(&d, bit, level));
            for (order, jobs) in [&jobs[..1], &jobs[1..], &jobs[..], &[jobs[1], jobs[0]][..]].into_iter().enumerate() {
                if jobs.len() > LANES {
                    continue;
                }
                let got = front.read(jobs, &mut pool);
                for (n, job) in jobs.iter().enumerate() {
                    let want = &want[usize::from(job.bit != at[0].0)];
                    if same(&got[n], want, &format!("case {case}.{turn}, order {order}, job {n}")) {
                        taken += 1;
                        wide += usize::from(all_bytes(&d, job.bit));
                    } else {
                        // (a sound block that the lanes leave to the shipped stage is allowed, and rare)
                        refused += usize::from(want.is_none());
                        assert!(want.is_none() || turn > 0, "case {case}: a whole block not taken");
                    }
                }
                pool.extend(got.into_iter().flatten().map(|g| g.0.syms));
                assert!(pool.len() <= LANES, "a buffer lost or made");
            }
        }
    }
    assert!(taken > 1_000 && refused > 1_000, "{taken} taken, {refused} refused");
    assert!(wide > 100, "{wide} with all bytes");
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
    let mut d: Vec<u8> = bits.as_bytes().chunks(8).map(|b| b.iter().fold(0, |v, x| v << 1 | (x & 1))).collect();
    assert_eq!(bits.len() % 8, 0);
    assert!(past_the_end(&d, 0, 1));
    let mut front = Front::new(k).expect("able");
    for whole in [false, true] {
        let want = shipped(&d, 0, 1);
        assert_eq!(want.is_some(), whole);
        let job = Job { data: &d, bit: 0, until: d.len() as u64 * 8, level: 1 };
        for jobs in [&[job][..], &[job, job][..LANES]] {
            for got in front.read(jobs, &mut Vec::new()).iter().take(jobs.len()) {
                assert_eq!(same(got, &want, "ended by zeros"), whole);
            }
        }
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
            let deep = if rng.below(4) == 0 { kinds } else { kinds.min(12) };
            bytes.push(2 + rng.below(deep.max(2) - 1) as u8);
            digits(&mut bytes, w - 1);
        }
        rows += w;
    }
    CompactSymbols {
        syms: SymBuf { bytes, pos256: Vec::new() },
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
    let ranks: Vec<_> = (0..256).map(|a| r.queues.ranks(out, a, r.thin.0[a] as usize)).collect();
    ((r.m, r.n, r.mark, r.runs), (r.rows.0.to_vec(), r.thin.0.to_vec(), r.thick.0.to_vec()), r.strips.clone(), ranks)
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
        let kinds = if case % 7 == 0 { 2 + rng.below(6) } else { 2 + rng.below(253) };
        let thick = rng.below(12);
        let s = runs(&mut rng, kinds, thick);
        let want = ranks::try_front(&s, &mut b, &mut shipped_out, k, false);
        front.dense_way([Way::Own, Way::Plain, Way::Own, Way::Wide(0), Way::Wide(2048)][case % 5]);
        let got = front.front(&s, &mut a, &mut out, k);
        assert_eq!(got, want, "case {case}");
        if got.is_some() {
            taken += 1;
            assert_eq!(out.len(), shipped_out.len(), "case {case}");
            assert!(read_back(&a, &out) == read_back(&b, &shipped_out), "case {case}");
        } else {
            refused += 1;
        }
    }
    assert!(taken > 50 && refused > 50, "{taken} taken, {refused} refused");
    // the list of strips that the shipped front has made is a little small for this one, which wants no more than that
    front.dense_way(Way::Own);
    let mut both = 0;
    while both < 5 {
        let (mut r, mut out, s) = (Ranks::default(), Vec::new(), runs(&mut rng, 40, 2));
        if ranks::try_front(&s, &mut r, &mut out, k, false).is_some() {
            assert!(front.front(&s, &mut r, &mut out, k).is_some());
            assert!(r.strips.capacity() <= 3 * (s.max_len / 17) + 1_600, "{} for {}", r.strips.capacity(), s.max_len);
            both += 1;
        }
    }
}
