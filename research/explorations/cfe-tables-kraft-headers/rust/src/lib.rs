//! Rust semantic twin tests connecting the Lean 4 proofs in `../lean/` directly to:
//! - `mibz2::cfe::Table` (shipped `src/huff.rs` / `src/block.rs`)
//! - `cfe_tables::fast::Maker` & `cfe_tables::slow::build` (`Wide`, `Lean`, `Flip`)
//! - `cfe_lanes::tree::{Plain, Tree}` & `cfe_tables_with_lanes::Quick`
//! - `cfe_lanes::head::read`

#[cfg(test)]
use cfe_lanes::tree::{Build, Plain, Tree};
#[cfg(test)]
use cfe_lanes::{Block, Decoder};
#[cfg(test)]
use cfe_tables::fast::Maker;
#[cfg(test)]
use cfe_tables::sets::{cells, kraft, random, Rng};
#[cfg(test)]
use cfe_tables::{slow, Flip, Layout, Lean, Lens, Tab, Wide};
#[cfg(test)]
use cfe_tables_with_lanes::Quick;
#[cfg(test)]
use mibz2::cfe::Table;

pub const MAX_LEN: usize = 20;

/// Lean `CfeTables.Kraft.canonAt`
pub fn canon_at(counts: &[u32; MAX_LEN + 1]) -> ([u32; MAX_LEN + 1], [u32; MAX_LEN + 1]) {
    let mut at = [0u32; MAX_LEN + 1];
    let mut past = [0u32; MAX_LEN + 1];
    let (mut places, mut code) = (0u32, 0u32);
    for l in 1..=MAX_LEN {
        at[l] = places;
        places += counts[l];
        code = 2 * code + counts[l];
        past[l] = code;
    }
    (at, past)
}

/// Lean `CfeTables.Kraft.cutAt` / `cutCount`
pub fn cut_counts(counts: &[u32; MAX_LEN + 1]) -> ([u32; MAX_LEN + 1], [u32; MAX_LEN + 1], [u32; MAX_LEN + 1]) {
    let mut cut_n = [0u32; MAX_LEN + 1];
    let mut at = [0u32; MAX_LEN + 1];
    let mut past = [0u32; MAX_LEN + 1];
    let (mut places, mut code) = (0u32, 0u32);
    for l in 1..=MAX_LEN {
        let cap = (1u32 << l) - 2 * code;
        let n = counts[l].min(cap);
        cut_n[l] = n;
        at[l] = places;
        places += n;
        code = 2 * code + n;
        past[l] = code;
    }
    (cut_n, at, past)
}

/// Lean `CfeTables.Kraft.shippedAt`
pub fn shipped_at(counts: &[u32; MAX_LEN + 1]) -> ([u32; MAX_LEN + 1], [u32; MAX_LEN + 1]) {
    let mut raw = [0u32; MAX_LEN + 1];
    let mut next_a = [0u32; MAX_LEN + 1];
    for l in 1..=MAX_LEN {
        raw[l] = 2 * raw[l - 1] + counts[l];
        next_a[l] = 2 * next_a[l - 1].max(raw[l].min(1u32 << l));
    }
    (raw, next_a)
}

pub fn count_lens(lens: &[u8]) -> [u32; MAX_LEN + 1] {
    let mut counts = [0u32; MAX_LEN + 1];
    for &l in lens {
        assert!((1..=MAX_LEN as u8).contains(&l));
        counts[l as usize] += 1;
    }
    counts
}

/// Lean `CfeTables.Tables.leanOfWide`
pub fn lean_of_wide(w: u32) -> u32 {
    let n = w >> 30;
    let bits = w & 15;
    let s1 = (w >> 6) & 255;
    let s2 = (w >> 14) & 255;
    let s3 = (w >> 22) & 255;
    bits | (n << 6) | (s1 << 8) | (s2 << 16) | (s3 << 24)
}

/// Lean `CfeTables.Tables.flipBareMask`
pub fn flip_bare_mask(x: u16) -> u16 {
    let s = ((x << 9) as i16 >> 15) as u16;
    x & (s | 0xff00)
}

/// Sharp 258-symbol witness from `Tables.lean::sharpWitness_exact` achieving exactly 2,294 cells.
pub fn sharp_witness_2294() -> Vec<u8> {
    let mut lens = Vec::with_capacity(258);
    for (pd, de) in [(1u32, 1u32), (1, 2), (2, 4), (4, 5), (5, 6), (6, 7), (7, 10)] {
        let mut rem = 1024u32 - (1 << (10 - de));
        for dd in pd..=de {
            let u = 1 << (10 - dd);
            let take = rem / u;
            lens.extend(std::iter::repeat_n((10 + dd) as u8, take as usize));
            rem -= take * u;
        }
        assert_eq!(rem, 0);
        lens.push((10 + de) as u8);
    }
    lens.push(20);
    assert_eq!(lens.len(), 258);
    lens
}

/// Minimal 12-symbol witness achieving 2,048 cells (exceeding `Wide::CELLS = 1024`).
pub fn witness_12sym_2048() -> Vec<u8> {
    vec![11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 20, 20]
}

/// Bit-writer MSB-first for constructing synthetic bzip2 blocks.
#[derive(Default)]
pub struct BitWriter {
    pub bytes: Vec<u8>,
    cur: u8,
    nbits: u8,
}

impl BitWriter {
    pub fn push_bit(&mut self, b: bool) {
        self.cur = (self.cur << 1) | u8::from(b);
        self.nbits += 1;
        if self.nbits == 8 {
            self.bytes.push(self.cur);
            self.cur = 0;
            self.nbits = 0;
        }
    }

    pub fn push_bits(&mut self, val: u64, n: u32) {
        for i in (0..n).rev() {
            self.push_bit(((val >> i) & 1) != 0);
        }
    }

    pub fn finish(mut self, pad_bytes: usize) -> Vec<u8> {
        if self.nbits > 0 {
            self.bytes.push(self.cur << (8 - self.nbits));
        }
        self.bytes.extend(std::iter::repeat_n(0u8, pad_bytes));
        self.bytes
    }
}

/// Build a synthetic block header with custom tables, selectors, and code-length bitstreams.
pub fn build_header(
    orig_ptr_25: u32,
    in_use_bytes: &[u8],
    n_groups: u32,
    sel_bits: &[bool],
    len_bits: &[bool],
    pad_bytes: usize,
) -> Vec<u8> {
    let mut bw = BitWriter::default();
    bw.push_bits(0x3141_5926_5359, 48); // block magic
    bw.push_bits(0x1234_5678, 32); // crc
    bw.push_bits(orig_ptr_25 as u64, 25); // randomised (bit 24) + orig_ptr (24 bits)
    let mut rows = 0u16;
    let mut row_masks = [0u16; 16];
    for &b in in_use_bytes {
        rows |= 0x8000 >> (b >> 4);
        row_masks[(b >> 4) as usize] |= 0x8000 >> (b & 15);
    }
    bw.push_bits(rows as u64, 16);
    for r in 0..16 {
        if rows & (0x8000 >> r) != 0 {
            bw.push_bits(row_masks[r] as u64, 16);
        }
    }
    bw.push_bits(n_groups as u64, 3);
    let n_sel = sel_bits.iter().filter(|&&b| !b).count() as u64;
    bw.push_bits(n_sel, 15);
    for &b in sel_bits {
        bw.push_bit(b);
    }
    for &b in len_bits {
        bw.push_bit(b);
    }
    bw.finish(pad_bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_lean_kraft_twins(lens: &[u8]) {
        let counts = count_lens(lens);
        let (_, past) = canon_at(&counts);
        let (cut_n, cut_at, cut_past) = cut_counts(&counts);
        let (raw, next_a) = shipped_at(&counts);

        let mut saturated = false;
        for l in 1..=MAX_LEN {
            // Lean: shipped_eq_cut
            assert_eq!(raw[l], past[l]);
            assert_eq!(raw[l].min(1u32 << l), cut_past[l]);
            assert_eq!(next_a[l], 2 * cut_past[l]);
            // Lean: cut_never_oversubscribed
            assert!(cut_past[l] <= 1u32 << l);
            // Lean: cut_exact_interval_agreement
            let first_cut = 2 * cut_past[l - 1];
            assert_eq!(next_a[l - 1], first_cut);
            // Lean: cut_preserves_prefix_places
            assert!(cut_n[l] <= counts[l]);
            if saturated {
                assert_eq!(cut_n[l], 0);
                assert_eq!(cut_past[l], 1u32 << l);
            }
            if cut_n[l] < counts[l] {
                saturated = true;
            }
            let _ = cut_at[l];
        }
        // Lean: cut_identity_when_valid
        if kraft(lens) <= 1 << MAX_LEN {
            assert_eq!(cut_n, counts);
            assert_eq!(cut_past, past);
        }
    }

    #[test]
    fn lean_kraft_and_cut_twins_edge_and_random() {
        let edge_cases: Vec<Vec<u8>> = vec![
            vec![1, 2, 2],
            vec![1, 2, 2, 2], // over-subscribed at l=2
            vec![1; 258], // maximally over-subscribed at l=1
            vec![20; 258], // incomplete at max length
            [vec![1u8, 1], vec![20; 256]].concat(), // over-subscribed at l=20
            [vec![1u8, 2, 2, 2], vec![3; 254]].concat(), // over-subscribed early, long tail
            [vec![1u8], vec![2; 3], vec![4; 254]].concat(), // 256/257 cut
            [vec![9u8; 511.min(255)], vec![10; 3]].concat(), // boundary at root=10
            [vec![10u8; 255], vec![11; 3]].concat(), // crossing root boundary
            [vec![1u8; 1], vec![2; 1], vec![3; 1], vec![4; 1], vec![5; 1], vec![6; 1], vec![7; 1], vec![8; 1], vec![9; 1], vec![10; 2]].concat(),
            sharp_witness_2294(),
            witness_12sym_2048(),
        ];
        for l in &edge_cases {
            assert_lean_kraft_twins(l);
        }

        let mut rng = Rng(0xc0fe_babe_1234_5678);
        let mut over = 0usize;
        let mut complete = 0usize;
        let mut incomplete = 0usize;
        for i in 0..50_000u64 {
            let l = random(&mut rng, i % 8);
            let k = kraft(&l);
            if k > 1 << 20 {
                over += 1;
            } else if k == 1 << 20 {
                complete += 1;
            } else {
                incomplete += 1;
            }
            assert_lean_kraft_twins(&l);
        }
        eprintln!("kraft_twins: 50000 random ({incomplete} incomplete, {complete} complete, {over} over-subscribed) + {} edge cases OK", edge_cases.len());
    }

    #[test]
    fn lean_tables_layout_bare_wrap_twins() {
        // Lean: wide_cell_no_wrap, lean_cell_no_wrap_lit, lean_cell_wraps_special
        for l in 1..=20u32 {
            for s in 0..=257u16 {
                let w = u32::from(s) * 64 + l;
                assert!(w < 65536);
                assert_eq!(Wide::cell(s, l), w as u16);
                let lf = u32::from(s) * 256 + 64 + l;
                if s <= 255 {
                    assert!(lf < 65536);
                    assert_eq!(Lean::cell(s, l), lf as u16);
                    assert_eq!(Flip::cell(s, l), lf as u16);
                } else {
                    // Proves MARKED overwrite of odd[0]/odd[1] in fast.rs:461-467 is mandatory!
                    assert!(lf >= 65536);
                    assert_ne!(u32::from(Lean::cell(s, l)), lf);
                }
            }
            // Lean: flipBare_literal_id, flipBare_special_end, flipBare_special_256
            for s in 0..=255u16 {
                let c = Flip::cell(s, l);
                assert_eq!(flip_bare_mask(c), c);
            }
            assert_eq!(flip_bare_mask(Flip::special(true, l)), 0);
            assert_eq!(flip_bare_mask(Flip::special(false, l)), (l << 8) as u16);
        }
        assert_eq!(flip_bare_mask(0), 0);
    }

    #[test]
    fn sharp_2294_and_12sym_2048_witnesses_in_all_builders() {
        let mut maker = Maker::new().expect("AVX2/BMI1/BMI2/LZCNT");
        let mut shipped = Table::default();
        let mut wide = Box::<Tab<Wide>>::default();
        let mut lean = Box::<Tab<Lean>>::default();
        let mut slow_wide = Box::<Tab<Wide>>::default();
        let mut flip_tree = Box::<Tree>::default();
        let mut plain_tree = Box::<Tree>::default();
        let mut quick = Quick::default();

        // Witness 1: 12 symbols -> 2,048 cells (exceeds Wide::CELLS = 1024)
        let w1 = witness_12sym_2048();
        assert_eq!(cells(&w1), 2048);
        assert!(kraft(&w1) < 1 << 20);
        let mut lens1 = Lens([0; 288]);
        lens1.0[..w1.len()].copy_from_slice(&w1);
        shipped.build(&w1, true, true);
        maker.build(&mut wide, &lens1, w1.len(), true, true);
        maker.build(&mut lean, &lens1, w1.len(), true, true);
        slow::build(&mut slow_wide, &w1, true, true);
        quick.build(&w1, &mut flip_tree);
        Plain.build(&w1, &mut plain_tree);
        assert!(wide.sound() && lean.sound() && maker.sound());
        assert_eq!(wide.cells, 1024); // truncated at root 0!
        assert_eq!(wide.root[1], 0); // Wide::NONE -> falls back to decode_slow
        assert_eq!(shipped.root()[1], 0);
        assert_eq!(wide.root, shipped.root());
        assert_eq!(slow_wide.root, shipped.root());
        assert_eq!(flip_tree.root, plain_tree.root);

        // Witness 2: 258 symbols -> EXACTLY 2,294 cells (sharp Lean bound!)
        let w2 = sharp_witness_2294();
        assert_eq!(w2.len(), 258);
        assert_eq!(kraft(&w2), 7169);
        assert_eq!(cells(&w2), 2294);
        let mut lens2 = Lens([0; 288]);
        lens2.0[..w2.len()].copy_from_slice(&w2);
        shipped.build(&w2, true, true);
        maker.build(&mut wide, &lens2, w2.len(), true, true);
        maker.build(&mut lean, &lens2, w2.len(), true, true);
        quick.build(&w2, &mut flip_tree);
        Plain.build(&w2, &mut plain_tree);
        assert!(wide.sound() && lean.sound() && maker.sound());
        assert_eq!(wide.cells, 246); // roots 0..=5 fit (2+4+16+32+64+128 = 246), roots 6 and 7 (1024 each) dropped!
        assert_eq!(shipped.root()[6], 0);
        assert_eq!(shipped.root()[7], 0);
        assert_eq!(wide.root, shipped.root());
        assert_eq!(flip_tree.root, plain_tree.root);
        let flip_used_cells: usize = flip_tree
            .root
            .iter()
            .filter(|&&e| e & 255 == 0 && (e.swap_bytes() >> 8) >= 4)
            .map(|&e| 1usize << (64 - (e.swap_bytes() & 255)))
            .sum();
        // Exact match with Lean theorem `sharpWitness_exact`!
        assert_eq!(flip_used_cells, 2294);
    }

    #[test]
    fn doc_vs_code_parts_does_not_refuse_oversubscribed_or_over1024() {
        // tables/README.md:72 claims: "`parts` refuses (returns `None`) over-subscribed sets,
        // lengths outside 1 to 20 and sets with more than `CELLS` second-level cells (1,024 as shipped)."
        // Actual fast.rs:134-142, 469-473, 575-579: returns `Some(...)` for BOTH!
        let mut maker = Maker::new().unwrap();
        let mut wide = Box::<Tab<Wide>>::default();

        // 1. Over-subscribed set: returns Some!
        let over = [vec![1u8, 1], vec![20; 256]].concat();
        let mut lens = Lens([0; 288]);
        lens.0[..over.len()].copy_from_slice(&over);
        let res_over = unsafe { maker.parts::<Wide>(wide.parts(), &lens, over.len(), true, true) };
        assert!(res_over.is_some(), "Maker::parts unexpectedly returned None on over-subscribed set");
        assert!(wide.sound() && maker.sound());

        // 2. >1024 second-level cells set: returns Some!
        let w1 = witness_12sym_2048();
        let mut lens2 = Lens([0; 288]);
        lens2.0[..w1.len()].copy_from_slice(&w1);
        let res_full = unsafe { maker.parts::<Wide>(wide.parts(), &lens2, w1.len(), true, true) };
        assert!(res_full.is_some(), "Maker::parts unexpectedly returned None on >1024 cells set");
        assert_eq!(res_full.unwrap().cells, 1024);
        assert!(wide.sound() && maker.sound());

        // 3. Length outside 1..=20: returns None!
        let mut lens_zero = Lens([0; 288]);
        lens_zero.0[..3].copy_from_slice(&[0, 1, 1]);
        assert!(unsafe { maker.parts::<Wide>(wide.parts(), &lens_zero, 3, true, true) }.is_none());
        let mut lens_21 = Lens([0; 288]);
        lens_21.0[..3].copy_from_slice(&[1, 1, 21]);
        assert!(unsafe { maker.parts::<Wide>(wide.parts(), &lens_21, 3, true, true) }.is_none());
    }

    #[test]
    fn head_rs_lengths_tail_live_underflow_repro() {
        // Reproduces the exact Lean counterexample `CfeTables.Headers.lengths_tail_live_underflow_witness`
        // in `lanes/src/head.rs` lines 60, 65, 363, 370!
        // With 1 byte in use (alpha = 3), 2 tables, 1 selector:
        // Header bits before code lengths:
        //   48 (magic) + 32 (crc) + 25 (rand+orig_ptr) + 16 (rows=1) + 16 (row0=1)
        //   + 3 (n_groups=2) + 15 (n_sel=1) + 1 (sel=0) = 156 bits (not byte aligned).
        // After reading 5 bits of initial length in table 0 (`now = 1`), bit = 161.
        // We craft `len_bits` with 28 consecutive `10` pairs (`two = 56`) so `Rd::fill()` at
        // the start of the tail loop sets `live = 56` (wait: `Rd::at` skips 4 bits after `selectors`,
        // so we tune selector length with 1s to align `r.live == 56` at the tail loop!).
        // Check: we need `r.live == 0` right before `r.fill()` in the tail loop, OR
        // `r.live == 56` directly after `r.fill()`. Since `fill()` does `pos += (live ^ 63) >> 3; live |= 56;`,
        // `live` becomes 56 iff `live & 7 == 0` (i.e. byte-aligned right before `fill()`!).
        // Total bits before table 0's `lengths()` tail loop = 48+32+25+32+3+15+sel_len+5 = 160 + sel_len.
        // With `sel_len = 1` (Wait: `160` is already divisible by 8! With 2 tables, we can have `n_sel = 1`, `sel = [0]`,
        //Wait: after `r.bits(5)` (`161` bits), `r.pos = 21`, `r.live = 7`. Wait: `n_in_use = 1` => `alpha = 3`.
        // `n + 4 <= alpha` (0 + 4 <= 3) is FALSE, so tail loop starts IMMEDIATELY at bit 161!
        // To make `bit % 8 == 0` right before `r.fill()` in tail loop:
        // Use `n_sel = 2`, selector 0 = `10` (2 bits, valid for tables=2!), selector 1 = `0` (1 bit) -> sel_len = 3!
        // Total bits before `r.bits(5)` = 155 + 3 = 158; after `r.bits(5)` = 163.
        // Wait: `155 + sel_len + 5 = 160 + sel_len`. We want `sel_len = 8`!
        // With `tables = 6`, use `n_sel = 3`, selectors `[1,1,0, 1,1,0, 1,0]` = 8 bits!
        // Then `155 + 8 + 5 = 168 = 21 * 8` (EXACTLY byte-aligned, `live = 0` right before `fill()`!).
        let sel_bits = [true, true, false, true, true, false, true, false];
        // Wait: for `table 0`, `r.bits(5)` = `00001` (now = 1).
        // Followed by 28 pairs of `10` (56 bits) -> `two = 56`, `skip(57)` on `live = 56`!
        let mut len_bits = vec![false, false, false, false, true]; // now = 1 (5 bits)
        for _ in 0..28 {
            len_bits.push(true);
            len_bits.push(false);
        }
        // Pad with zeros for remaining symbols/tables (header read fails later or falls back to one_by_one).
        len_bits.extend(std::iter::repeat_n(false, 64));
        let data = build_header(0, &[0], 6, &sel_bits, &len_bits, 32);

        let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut dec = Decoder::<Plain>::default();
            let mut blk = Block::default();
            dec.one(&data, 0, 9, &mut blk);
            blk.head.is_some()
        }));

        if cfg!(debug_assertions) {
            assert!(
                res.is_err(),
                "Expected debug-mode u32 subtraction underflow panic in lanes/src/head.rs:65,370!"
            );
            let msg = res
                .unwrap_err()
                .downcast_ref::<&str>()
                .map(|s| (*s).to_string())
                .unwrap_or_else(|| "panic".to_string());
            eprintln!("CONFIRMED head.rs:65,370 panic in debug build: {msg}");
        } else {
            // In release mode without overflow checks, `live` wraps to u32::MAX and `one_by_one` rescues it.
            assert!(res.is_ok());
        }
    }

    #[test]
    fn head_rs_malformed_headers_and_randomised() {
        let mut dec = Decoder::<Plain>::default();
        let mut blk = Block::default();
        let mut check_rejected = |data: &[u8], level: u32| {
            dec.one(data, 0, level, &mut blk);
            assert!(blk.head.is_none(), "head::read should reject malformed header");
            assert!(blk.shipped.is_some(), "Decoder should fall back to shipped stage");
        };

        // Randomised bit set (bit 24 = 1, orig_ptr = 0)
        let d_rand = build_header(1 << 24, &[0], 2, &[false], &[false; 32], 32);
        check_rejected(&d_rand, 9);

        // orig_ptr out of bounds for level 1 (10 + 100_000 = 100_010)
        let d_orig = build_header(100_011, &[0], 2, &[false], &[false; 32], 32);
        check_rejected(&d_orig, 1);

        // No symbols in use
        let d_nosym = build_header(0, &[], 2, &[false], &[false; 32], 32);
        check_rejected(&d_nosym, 9);

        // Bad group counts: 0, 1, 7
        for g in [0, 1, 7] {
            let d = build_header(0, &[0], g, &[false], &[false; 32], 32);
            check_rejected(&d, 9);
        }

        // Bad selector value (j >= tables) in SIMD path
        let d_badsel = build_header(0, &[0], 2, &[true, true, false], &[false; 32], 32);
        check_rejected(&d_badsel, 9);

        // Bad selector value in `many` fallback (near end of input, pad_bytes = 0)
        let d_badsel_end = build_header(0, &[0], 2, &[true, true, false], &[false; 8], 0);
        check_rejected(&d_badsel_end, 9);

        // Code length 0 and 21 rejected (goes to one_by_one -> None)
        let d_len0 = build_header(0, &[0], 2, &[false], &[false; 32], 32);
        check_rejected(&d_len0, 9);
        let mut l21 = vec![true, false, true, false, true]; // 21
        l21.extend(std::iter::repeat_n(false, 32));
        let d_len21 = build_header(0, &[0], 2, &[false], &l21, 32);
        check_rejected(&d_len21, 9);
    }
}
