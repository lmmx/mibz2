//! `forward-fallback` against the ordinary table: the same bytes, or the same error

use std::cell::Cell;
use std::io::Write;

use super::load;
use super::{NMAX, NMIN, TILES, TOTAL_U32, WIDTH};
use crate::block::{self, CompactItem, CompactSymbols, SymBuf};
use crate::bwt::{InverseBwt, OpenCells, Segmented};
use crate::runs::{front_compact, front_scalar_compact_with_syms, Runs};
use crate::{decode, decode_owned, Kernels, Scratch};

thread_local! {
    /// This thread takes the ordinary table
    pub(crate) static OFF: Cell<bool> = const { Cell::new(false) };
    /// This thread's blocks inverted through the forward table
    pub(crate) static BUILT: Cell<usize> = const { Cell::new(0) };
}

struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % n
    }
}

/// Whether the front that counts the tiles runs here
fn ready() -> bool {
    Kernels::detect().avx2
        && std::is_x86_feature_detected!("bmi2")
        && std::is_x86_feature_detected!("lzcnt")
        && std::is_x86_feature_detected!("popcnt")
}

/// The symbols whose move-to-front and run decoding gives the column `ll`
fn symbols(ll: &[u8]) -> CompactSymbols {
    let mut list: Vec<u8> = (0..=255).filter(|c| ll.contains(c)).collect();
    let mut seq_to_unseq = [0; 256];
    seq_to_unseq[..list.len()].copy_from_slice(&list);
    let eob = list.len() as u16 + 1;
    let mut syms: Vec<u16> = Vec::new();
    let flush = |mut zeros: usize, syms: &mut Vec<u16>| {
        while zeros > 0 {
            syms.push(if zeros & 1 == 1 { 0 } else { 1 });
            zeros = (zeros - 1) / 2;
        }
    };
    let mut zeros = 0;
    for &c in ll {
        let j = list.iter().position(|&x| x == c).unwrap();
        if j == 0 {
            zeros += 1;
            continue;
        }
        flush(zeros, &mut syms);
        zeros = 0;
        list.copy_within(..j, 1);
        list[0] = c;
        syms.push(j as u16 + 1);
    }
    flush(zeros, &mut syms);
    syms.push(eob);
    CompactSymbols {
        crc: 0,
        orig_ptr: 0,
        seq_to_unseq,
        syms: SymBuf::from_u16_slice(&syms, eob),
        eob,
        max_len: 900_000,
    }
}

/// A column of `n` rows in runs of up to `run`, of `letters` byte values, those of each stretch
/// of rows drawn from a few (as a text's column is) or from all
fn column(rng: &mut Rng, n: usize, letters: usize, run: usize, few: bool) -> Vec<u8> {
    let mut ll = Vec::with_capacity(n + run);
    let mut base = 0;
    while ll.len() < n {
        if rng.below(200) == 0 {
            base = rng.below(letters);
        }
        let c = if few {
            base + rng.below(4)
        } else {
            rng.below(letters)
        } % letters;
        ll.extend(std::iter::repeat((c * 7 + 3) as u8).take(1 + rng.below(run)));
    }
    ll.truncate(n);
    ll
}

/// `ll` inverted by `seg` through the front's records, against the ordinary table's bytes in a
/// kernel of its own. Returns whether the forward table was used.
fn check(seg: &mut Segmented, r: &mut Runs, ll: &[u8], p: u32) -> bool {
    let k = Kernels::detect();
    let b = symbols(ll);
    assert_eq!(front_compact(&b, r, k), Ok(ll.len()));
    let (mut got, mut want) = (vec![7; 5], Vec::new());
    let before = BUILT.get();
    assert!(seg.invert_runs(r, ll.len(), p, &mut got, k));
    OFF.set(true);
    assert!(Segmented::default().invert_runs(r, ll.len(), p, &mut want, k));
    OFF.set(false);
    assert!(got == want, "{} rows from {p}", ll.len());
    BUILT.get() != before
}

/// Shapes, row counts about the tiles' edges and primary rows, with one kernel throughout
fn shapes(seed: u64, sizes: &[usize]) -> usize {
    let mut rng = Rng(seed);
    let (mut seg, mut r) = (Segmented::default(), Runs::default());
    let mut taken = 0;
    for &n in sizes {
        let kinds = [
            (60, 6, true),
            (30, 300, false),
            (256, 3, true),
            (3, 40, false),
        ];
        // (half of them under Miri, which takes seconds a block)
        for &(letters, run, few) in &kinds[..if cfg!(miri) { 2 } else { 4 }] {
            let ll = column(&mut rng, n, letters, run, few);
            for p in [0, rng.below(n), n - 1] {
                let used = check(&mut seg, &mut r, &ll, p as u32);
                taken += usize::from(used);
                assert!(!used || n >= NMIN);
            }
        }
    }
    taken
}

#[test]
fn miri_forward_fallback_is_the_ordinary_table() {
    let sizes: &[usize] = if cfg!(miri) {
        &[NMIN, 5 * WIDTH + 1]
    } else {
        &[
            NMIN - 1,
            NMIN,
            3 * WIDTH,
            3 * WIDTH + 1,
            500_003,
            NMAX - 1,
            NMAX,
        ]
    };
    let taken = shapes(0x9e37_79b9_7f4a_7c15, sizes);
    if ready() {
        assert!(taken >= 3 * (sizes.len() - 1), "{taken}");
    }
}

/// One buffer serves both tables, in any order, and grows to the larger one's size exactly. The
/// tags are right after the ordinary table has been written over them.
#[test]
fn miri_forward_fallback_shares_one_buffer() {
    let mut rng = Rng(0x2545_f491_4f6c_dd1d);
    let k = Kernels::detect();
    let (mut seg, mut r) = (Segmented::default(), Runs::default());
    let n = if cfg!(miri) { 5 * WIDTH } else { NMAX };
    let a = column(&mut rng, n, 60, 6, true);
    let b = column(&mut rng, n - 1, 60, 6, true);
    let small = column(&mut rng, NMIN / 2, 60, 6, true);
    let mut out = Vec::new();
    for step in 0..if cfg!(miri) { 4 } else { 8 } {
        let used = check(&mut seg, &mut r, if step % 2 == 0 { &a } else { &b }, 17);
        assert_eq!(used, ready());
        match step % 4 {
            0 => assert!(!check(&mut seg, &mut r, &small, 5)),
            1 => {
                // the ordinary table of the same block
                OFF.set(true);
                assert!(seg.invert_runs(&r, b.len(), 3, &mut out, k));
                OFF.set(false);
            }
            2 => {
                let mut counts = [0; 256];
                b.iter().for_each(|&c| counts[c as usize] += 1);
                seg.invert(&b, &counts, 3, &mut out);
            }
            _ => {
                let (mut counts, mut ll) = ([0; 256], b.clone());
                b.iter().for_each(|&c| counts[c as usize] += 1);
                assert!(seg.invert_in_place(&mut ll, &counts, 3));
            }
        }
        assert!(seg.tt.0.capacity() <= TOTAL_U32.max(n + 8));
    }
}

/// Two hundred rare low letters in every tile: their one-row pieces, a line each, share one tile of
/// the table, which passes the reach of 16-bit offsets (the shorter block) or fills the lines (the
/// longer). Both are declined, and the ordinary table gives the block.
#[test]
fn forward_fallback_declines_a_shape_it_cannot_hold() {
    let mut rng = Rng(5);
    let (mut seg, mut r) = (Segmented::default(), Runs::default());
    for n in [700_000, NMAX] {
        let mut ll = Vec::with_capacity(n + 40);
        while ll.len() < n {
            if rng.below(3) == 0 {
                ll.push(rng.below(200) as u8);
            }
            let c = 200 + rng.below(20) as u8;
            ll.extend(std::iter::repeat(c).take(1 + rng.below(40)));
        }
        ll.truncate(n);
        assert!(!check(&mut seg, &mut r, &ll, 9));
        // and the kernel is none the worse for it
        let next = column(&mut rng, n, 60, 6, true);
        assert_eq!(check(&mut seg, &mut r, &next, 9), ready());
    }
}

/// Records another front wrote, or a test changed, have no histogram: the last block's is not
/// read for them
#[test]
fn miri_forward_fallback_never_uses_another_blocks_histogram() {
    if !ready() {
        return;
    }
    let k = Kernels::detect();
    let mut rng = Rng(77);
    let n = NMIN + 5;
    let (one, two) = (
        symbols(&column(&mut rng, n, 60, 6, true)),
        symbols(&column(&mut rng, n, 60, 6, true)),
    );
    let mut r = Runs::default();
    front_compact(&one, &mut r, k).unwrap();
    assert!(r.tiles(n).is_some() && r.tiles(n - 1).is_none());
    front_scalar_compact_with_syms(&two, &two.syms.bytes, &two.syms.pos256, &mut r).unwrap();
    assert!(r.tiles(n).is_none());
    front_compact(&one, &mut r, k).unwrap();
    r.records_mut();
    assert!(r.tiles(n).is_none());
    front_compact(&one, &mut r, k).unwrap();
    // a block refused part way
    let mut long = symbols(&column(&mut rng, n, 60, 6, true));
    long.max_len = n - 1;
    assert!(front_compact(&long, &mut r, k).is_err());
    assert!(r.tiles(n).is_none());
}

/// The front's histogram: each tile's rows, from the records themselves
#[test]
fn miri_forward_fallback_histogram_is_the_records() {
    if !ready() {
        return;
    }
    let k = Kernels::detect();
    let mut rng = Rng(5);
    let mut r = Runs::default();
    for run in [1, 6, 127, 128, 1_000] {
        let n = if cfg!(miri) { 3 * WIDTH + 9 } else { NMAX };
        front_compact(&symbols(&column(&mut rng, n, 90, run, false)), &mut r, k).unwrap();
        let (t, counts) = r.tiles(n).unwrap();
        let (mut rows, mut hi) = (vec![[0u16; 256]], Vec::new());
        let mut pos = 0;
        for &x in r.records() {
            if pos >= rows.len() * WIDTH {
                hi.push(pos as u32);
                rows.push([0; 256]);
            }
            rows.last_mut().unwrap()[usize::from(x >> 8)] += x & 255;
            pos += usize::from(x & 255);
        }
        hi.push(pos as u32);
        assert_eq!((t.count, pos), (rows.len(), n));
        assert!(t.count <= TILES && t.hi[..t.count] == hi && t.rows[..t.count] == rows);
        for c in 0..256 {
            assert_eq!(counts[c], rows.iter().map(|h| u32::from(h[c])).sum::<u32>());
        }
    }
}

/// Prose of `words` different words: the open kernel declines its blocks. A short block needs
/// few words, or its symbols pass three quarters of its bound and it takes the column route
fn prose(rng: &mut Rng, words: usize, len: usize) -> Vec<u8> {
    let list: Vec<Vec<u8>> = (0..words)
        .map(|_| {
            (0..2 + rng.below(8))
                .map(|_| b'a' + rng.below(26).min(rng.below(26)) as u8)
                .collect()
        })
        .collect();
    let mut v = Vec::with_capacity(len + 16);
    while v.len() < len {
        v.extend(&list[rng.below(words).min(rng.below(words))]);
        v.push(b" .,\n"[rng.below(12).saturating_sub(8)]);
    }
    v.truncate(len);
    v
}

fn bz2(data: &[u8], level: u32) -> Vec<u8> {
    let mut e = bzip2::write::BzEncoder::new(Vec::new(), bzip2::Compression::new(level));
    e.write_all(data).unwrap();
    e.finish().unwrap()
}

type Block = Result<Vec<u8>, crate::ErrorKind>;

/// What a worker, the calling thread and the parallel reader give
fn all(data: &[u8], level: u32) -> (Vec<Block>, Result<Vec<u8>, String>) {
    let mut br = crate::bits::Bits::at(data, 32);
    let mut s = Scratch::<OpenCells>::default();
    let mut got = Vec::new();
    while let Ok((CompactItem::Block(mut b), _)) =
        block::read_item_compact(&mut br, level, SymBuf::default())
    {
        got.push(decode_owned(&mut b, Kernels::detect(), &mut s, |n, _| {
            Vec::with_capacity(n)
        }));
    }
    (got, decode(data).map_err(|e| format!("{e:?}")))
}

/// Both tables over a stream; the blocks the forward one took
fn same(data: &[u8], level: u32) -> usize {
    BUILT.set(0);
    let on = all(data, level);
    let built = BUILT.get();
    OFF.set(true);
    let off = all(data, level);
    OFF.set(false);
    assert_eq!(BUILT.get(), built);
    assert!(on == off, "the tables differ");
    built
}

#[test]
fn forward_fallback_decodes_streams() {
    let mut rng = Rng(3);
    let text = prose(&mut rng, 5_000, 2_300_000);
    let small = prose(&mut rng, 600, 700_000);
    let noise: Vec<u8> = (0..400_000).map(|_| rng.below(256) as u8).collect();
    let period: Vec<u8> = (0..179_990).map(|_| rng.below(256) as u8).collect();
    for (data, level, least) in [
        (text.clone(), 9, 4),
        (small, 2, 6),
        (noise, 9, 0),
        // whole periods: a permutation of several cycles, one of them the block's
        (period.repeat(5), 9, 2),
        (b"abc".repeat(300_000), 9, 0),
        (
            [&text[..1_200_000], &period.repeat(5), &text[..900_000]].concat(),
            9,
            4,
        ),
    ] {
        let packed = bz2(&data, level);
        let built = same(&packed, level);
        assert!(decode(&packed).unwrap() == data);
        assert!(!ready() || built >= least, "{built} of {least}");
    }
}

#[test]
fn forward_fallback_gives_the_ordinary_errors() {
    let mut rng = Rng(11);
    let packed = bz2(&prose(&mut rng, 600, 390_000), 2);
    let cases = std::env::var("FORWARD_DAMAGE").map_or(60, |n| n.parse().unwrap());
    let mut built = 0;
    for i in 0..cases {
        let mut bad = packed.clone();
        let at = 4 + rng.below(bad.len() - 40);
        match i % 5 {
            0 => bad.truncate(at),
            1 => bad[at] ^= 1 << rng.below(8),
            2 => bad[at..at + 32].fill_with(|| rng.below(256) as u8),
            // the primary index and the header just after it
            3 => bad[14 + rng.below(4)] ^= 1 << rng.below(8),
            // the block's CRC
            _ => bad[10 + rng.below(4)] ^= 1 << rng.below(8),
        }
        built += same(&bad, 2);
    }
    assert!(!ready() || built > cases / 2, "{built} of {cases}");
}

/// The sum decides, whoever holds it: this block alone is under the crossover, beside enough others
/// it is over, and an inversion that ends or unwinds takes its rows out
#[test]
fn forward_fallback_starts_at_the_crossover() {
    let mut rng = Rng(7);
    let k = Kernels::detect();
    let b = symbols(&column(&mut rng, NMAX, 60, 6, true));
    let mut r = Runs::default();
    let mut tiled = |b: &CompactSymbols| {
        assert_eq!(front_compact(b, &mut r, k), Ok(NMAX));
        r.tiles(NMAX).is_some()
    };
    // (far from the rows that other tests' threads hold just now)
    let far = 1 << 40;
    load::AT.set(Some(far + NMAX));
    assert!(!tiled(&b));
    let others = load::enter(far);
    assert_eq!(tiled(&b), ready());
    drop(others);
    assert!(!tiled(&b));
    let unwound = std::panic::catch_unwind(|| {
        let _others = load::enter(far);
        panic!("a worker's");
    });
    assert!(unwound.is_err() && !tiled(&b));
    // a stream of small blocks never asks for the tiles
    load::AT.set(Some(0));
    assert!(!load::crosses(NMIN - 1) && load::crosses(NMIN));
    load::AT.set(None);
    const { assert!(load::CROSSOVER_ROWS > 2 * NMAX) };
}
