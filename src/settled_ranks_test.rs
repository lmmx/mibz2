//! `settled-ranks` against the shipped route: the same bytes, or the same error, for each block and
//! for the calling-thread decoder

use std::cell::Cell;
use std::io::Write;

use crate::block::{CompactItem, SymBuf};
use crate::bwt::OpenCells;
use crate::{block, decode, decode_owned, Kernels, Scratch};

thread_local! {
    /// This thread takes the shipped route
    pub(crate) static OFF: Cell<bool> = const { Cell::new(false) };
    /// This thread's blocks built from the front's queues, and those built twice (the settling
    /// walk gave up)
    static BUILT: Cell<[usize; 2]> = const { Cell::new([0; 2]) };
}

/// The decoders of `same` that reach the front: `decode`, and a worker's unless the research build
/// `mtf-fold` takes its blocks first
const ROUTES: usize = 1 + !cfg!(feature = "mtf-fold") as usize;

pub(crate) fn count(i: usize) {
    let mut c = BUILT.get();
    c[i] += 1;
    BUILT.set(c);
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

/// Records much alike, as a dump's are; some with the long runs RLE1 shortens
fn records(rng: &mut Rng, len: usize, long_runs: bool) -> Vec<u8> {
    let mut v = Vec::with_capacity(len + 512);
    while v.len() < len {
        let (id, prop) = (rng.below(1 << 20), rng.below(40));
        write!(
            v,
            "{{\"mainsnak\":{{\"snaktype\":\"value\",\"property\":\"P{prop}\",\"datavalue\":{{\"value\":\
             {{\"entity-type\":\"item\",\"numeric-id\":{id},\"id\":\"Q{id}\"}},\"type\":\
             \"wikibase-entityid\"}},\"datatype\":\"wikibase-item\"}},\"type\":\"statement\"}},"
        )
        .unwrap();
        if long_runs && rng.below(3) == 0 {
            v.extend(std::iter::repeat(b' ').take(4 + rng.below(300)));
        }
    }
    v.truncate(len);
    v
}

fn bz2(data: &[u8], level: u32) -> Vec<u8> {
    let mut e = bzip2::write::BzEncoder::new(Vec::new(), bzip2::Compression::new(level));
    e.write_all(data).unwrap();
    e.finish().unwrap()
}

/// What the worker's decoder gives for each block, up to the first that cannot be read
fn blocks(data: &[u8], level: u32, k: Kernels) -> Vec<Result<Vec<u8>, crate::ErrorKind>> {
    let mut br = crate::bits::Bits::at(data, 32);
    let mut s = Scratch::<OpenCells>::default();
    let mut got = Vec::new();
    while let Ok((CompactItem::Block(mut b), _)) =
        block::read_item_compact(&mut br, level, SymBuf::default())
    {
        let mut taken = 0;
        got.push(decode_owned(&mut b, k, &mut s, |n, syms| {
            taken += 1;
            assert!(!syms.bytes.is_empty(), "the symbols come back");
            // a recycled buffer: its old bytes, and a length of its own
            vec![0xA5; n / 2]
        }));
        assert!(taken <= 1);
    }
    got
}

/// Both routes over `data`; the blocks built from the queues, and those built twice
fn same(data: &[u8], level: u32, k: Kernels) -> [usize; 2] {
    BUILT.set([0; 2]);
    let on = (blocks(data, level, k), decode(data));
    let built = BUILT.get();
    OFF.set(true);
    let off = (blocks(data, level, k), decode(data));
    OFF.set(false);
    assert_eq!(BUILT.get(), built, "the shipped route builds nothing here");
    assert!(on.0 == off.0, "a worker's blocks differ");
    assert_eq!(
        on.1.as_ref().map_err(|e| format!("{e:?}")),
        off.1.as_ref().map_err(|e| format!("{e:?}"))
    );
    built
}

fn ready() -> bool {
    Kernels::detect().avx2 && std::is_x86_feature_detected!("bmi2")
}

#[test]
fn settled_ranks_give_the_shipped_bytes() {
    let k = Kernels::detect();
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    for (level, len, long_runs, large) in [
        (9, 2_500_000, false, 3),
        (9, 1_500_000, true, 1),
        (1, 400_000, true, 3),
    ] {
        let data = records(&mut rng, len, long_runs);
        let packed = bz2(&data, level);
        let built = same(&packed, level, k);
        assert_eq!(decode(&packed).unwrap(), data);
        if ready() {
            // (each large block by each of the decoders)
            assert!(built[0] >= ROUTES * large, "{built:?}");
        }
        // (the scalar worker builds none; `decode` chooses its own kernels)
        assert_eq!(
            same(&packed, level, Kernels::scalar())[0],
            built[0] / ROUTES
        );
    }
}

/// A short last block whose literals are few for its bound and many for its rows is declined from
/// its bitmaps, with the queues' buffer never made. (CI's `runs` ends in one of 254,432 rows, its
/// literals 5% of the bound, that was read whole and then refused: 6% to 8% of that file's time.)
#[test]
fn settled_ranks_decline_a_short_block_before_reading_it() {
    let k = Kernels::detect();
    let mut rng = Rng(0x2545_f491_4f6c_dd1d);
    let mut data = Vec::new();
    // `runs`' own shape: three letters in runs of up to 600
    while data.len() < 10_000_000 {
        let c = b"xyz"[rng.below(3)];
        data.extend(std::iter::repeat(c).take(1 + rng.below(600)));
    }
    let packed = bz2(&data, 9);
    let mut br = crate::bits::Bits::at(&packed, 32);
    let mut s = Scratch::<OpenCells>::default();
    let Ok((CompactItem::Block(b), _)) = block::read_item_compact(&mut br, 9, SymBuf::default())
    else {
        panic!("no block")
    };
    let literals = b.syms.bytes.iter().filter(|&&x| x > 1).count();
    assert!(literals * 100 < b.max_len * 8, "{literals}");
    assert!(!crate::queue_ranks(&b, k, &mut s));
    if ready() && crate::runs::ranks::admits(&b, k) {
        let q = s.settled.as_ref().expect("asked");
        assert_eq!(
            (q.refused, q.queues.len()),
            (1, 0),
            "read before it was declined"
        );
    } else {
        assert!(!ready(), "the block no longer reaches the check");
    }
    same(&packed, 9, k);
}

/// The footprint ledger (src/trace.rs) accounts for the buffers of a worker whose blocks the front
/// queued, as CI's occupancy run requires. (`mtf-fold` takes a worker's blocks before the front is
/// asked, and swaps buffers the ledger does not follow.)
#[cfg(not(feature = "mtf-fold"))]
#[test]
fn settled_ranks_keep_the_footprint_ledger() {
    if !ready() {
        return;
    }
    let k = Kernels::detect();
    let packed = bz2(&records(&mut Rng(0x51_7cc1_b727_220a), 2_500_000, false), 9);
    BUILT.set([0; 2]);
    let mut br = crate::bits::Bits::at(&packed, 32);
    let mut s = Scratch::<OpenCells>::default();
    while let Ok((CompactItem::Block(mut b), _)) =
        block::read_item_compact(&mut br, 9, SymBuf::default())
    {
        decode_owned(&mut b, k, &mut s, |n, _| Vec::with_capacity(n)).unwrap();
    }
    assert!(BUILT.get()[0] >= 2, "{:?}", BUILT.get());
    let errors = crate::trace::validate_worker(s.allocation_history(), &s.buffers(), false);
    assert!(errors.is_empty(), "{errors:?}");
}

/// `n` short records, the ids of seven digits, each followed by `spaces` spaces
fn short_records(rng: &mut Rng, n: usize, spaces: usize) -> Vec<u8> {
    let mut v = Vec::new();
    for _ in 0..n {
        let id = 1_000_000 + rng.below(9_000_000);
        write!(v, "{{\"numeric-id\":{id},\"type\":\"item\"}},").unwrap();
        v.extend(std::iter::repeat(b' ').take(spaces));
    }
    v
}

/// A block of whole periods has a permutation of short cycles: the settling walk does not apply
#[test]
fn settled_ranks_walk_short_cycles() {
    let data = short_records(&mut Rng(7), 3_000, 0).repeat(8);
    let packed = bz2(&data, 9);
    let built = same(&packed, 9, Kernels::detect());
    assert_eq!(decode(&packed).unwrap(), data);
    if ready() {
        assert_eq!(built, [ROUTES, 0]);
    }
}

/// A block whose RLE1 more than doubles it: the settling walk gives up part way, its table spent,
/// and the table is built again from the same queues
#[test]
fn settled_ranks_build_again_after_a_spent_walk() {
    // (enough fixed text that the block's literals are few for its rows)
    let data = String::from_utf8(short_records(&mut Rng(9), 15_000, 259))
        .unwrap()
        .replace("type", "snaktype\":\"value\",\"type")
        .into_bytes();
    let packed = bz2(&data, 9);
    let built = same(&packed, 9, Kernels::detect());
    assert_eq!(decode(&packed).unwrap(), data);
    if ready() {
        // (only the worker's decoder settles as it walks)
        assert_eq!(built, [ROUTES, ROUTES - 1]);
    }
}

/// A worker whose blocks the open kernel keeps refusing late asks for one block in 14
#[test]
fn settled_ranks_pause_after_refusals() {
    if !ready() {
        return;
    }
    let k = Kernels::detect();
    let packed = bz2(&records(&mut Rng(3), 180_000, false), 2);
    let mut br = crate::bits::Bits::at(&packed, 32);
    let Ok((CompactItem::Block(mut b), _)) =
        block::read_item_compact(&mut br, 2, SymBuf::default())
    else {
        panic!("a block");
    };
    let mut s = Scratch::<OpenCells>::default();
    assert!(crate::queue_ranks(&b, k, &mut s));
    // a primary index past every row: the front reads the whole block, then declines it
    let p = std::mem::replace(&mut b.orig_ptr, u32::MAX);
    assert!(!crate::queue_ranks(&b, k, &mut s));
    assert!(!crate::queue_ranks(&b, k, &mut s));
    b.orig_ptr = p;
    let asked: Vec<bool> = (0..15).map(|_| crate::queue_ranks(&b, k, &mut s)).collect();
    assert_eq!(asked.iter().filter(|&&x| x).count(), 2, "{asked:?}");
    assert!(asked[13] && asked[14], "{asked:?}");
}

/// Blocks of more strips than a construction holds are refused by the front, and one the
/// constructor declines after all counts as a refusal too: two in a row start the pause
#[test]
fn settled_ranks_pause_on_too_many_strips() {
    if !ready() {
        return;
    }
    let k = Kernels::detect();
    let block = |packed: &[u8], level: u32| {
        let mut br = crate::bits::Bits::at(packed, 32);
        match block::read_item_compact(&mut br, level, SymBuf::default()) {
            Ok((CompactItem::Block(b), _)) => b,
            _ => panic!("a block"),
        }
    };
    let mut rng = Rng(5);
    let lines: Vec<Vec<u8>> = (0..700)
        .map(|_| (0..40).map(|_| b' ' + rng.below(90) as u8).collect())
        .collect();
    let data: Vec<u8> = (0..22_000)
        .flat_map(|_| lines[rng.below(700)].clone())
        .collect();
    let packed = bz2(&data, 9);
    let mut s = Scratch::<OpenCells>::default();
    let b = block(&packed, 9);
    for refused in 1..5 {
        assert!(!crate::queue_ranks(&b, k, &mut s));
        assert_eq!(s.settled.as_ref().unwrap().refused, refused);
    }
    assert_eq!(same(&packed, 9, k), [0, 0]);

    let b = block(&bz2(&records(&mut Rng(3), 180_000, false), 2), 2);
    let mut s = Scratch::<OpenCells>::default();
    for refused in 1..3 {
        assert!(crate::queue_ranks(&b, k, &mut s));
        // as if the front had let through more strips than the constructor's links can name
        let q = s.settled.as_mut().unwrap();
        q.ranks.strips.resize(3 * 70_000, 0);
        let mut take = |_| -> Vec<u8> { panic!("declined before it takes a buffer") };
        assert!(crate::invert_queued(&mut s, k, true, &mut take).is_none());
        assert_eq!(s.settled.as_ref().unwrap().refused, refused);
    }
    assert!(!crate::queue_ranks(&b, k, &mut s));
}

#[test]
fn settled_ranks_give_the_shipped_errors() {
    let k = Kernels::detect();
    let mut rng = Rng(11);
    let packed = bz2(&records(&mut rng, 180_000, true), 2);
    let cases = std::env::var("SETTLED_DAMAGE").map_or(60, |n| n.parse().unwrap());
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
        built += same(&bad, 2, k)[0];
    }
    if ready() {
        assert!(built > cases / 4, "{built} of {cases}");
    }
}
