#!/usr/bin/env python3
"""Isolated staged build & test tool for cross-stage-whole-output-survival.

Zero edits to root `src/`, `Cargo.toml`, `Cargo.lock`, or `bench/workstation-queue.txt`.
Stages clean copies of `src/` into `target/cross-stage-probe/<arm>[-jcc][-direct]/`
with separate zero-dispatch fat-LTO binaries per arm:

  - `stock`: unmodified master baseline (includes #3468 4-7T OpenCells)
  - `s`    : Stage S (#3475 D11g per-group gated Huffman + direct-window 1-lane !multi)
  - `c`    : Stage C (#3487 ord_regw_pre uniform branchless FlatSlice + regword + pre-copy LONG dedup)
  - `e`    : Stage E (#3492 B3_movups self-describing [u8; 16] OSF spelling + packed evac)
  - `ce`   : Stage C + Stage E (with pre-copy LONG dedup directly inside SelfDesc16 seal)
  - `sce`  : Stage S + Stage C + Stage E (all three disjoint safe-Rust stages composed)

Optional `--with-direct` overlays unmodified #3486 (`prefix-budget-placement`) under
`--features pooled-division` so the exact same worker binaries can be measured on
`seq`, `pool`, `bz`, `whole`, AND `direct`.
"""
import argparse
import os
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
OUT_ROOT = ROOT / "target" / "cross-stage-probe"
WS_B3MOVUPS = ROOT / "research" / "composition-probes" / "width-stratified-swar-osf-spell" / "ws_b3movups.rs"

PIN_LINEAR = "39bc105bb927e1b77f5f3afe54dcfa71df0b08bb"
PIN_PR3486 = "efc1abc5cc8e1ccfac9cface62e8a66d3ee22d96"

JCC32_FLAGS = "-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=jcc+jmp"


def replace_once(text: str, old: str, new: str, label: str) -> str:
    cnt = text.count(old)
    assert cnt == 1, f"{label}: expected 1 occurrence, found {cnt}"
    return text.replace(old, new, 1)


def git_show(spec: str) -> bytes:
    return subprocess.check_output(["git", "show", spec], cwd=ROOT)


# ---------------------------------------------------------------------------
# Stage S (#3475 D11g): per-group selector-usage gating + 1-lane direct window
# ---------------------------------------------------------------------------

def patch_s(src: Path) -> None:
    shutil.copy2(HERE / "huff_d11g.rs", src / "huff_d11g.rs")

    lib_rs = (src / "lib.rs").read_text()
    lib_rs = replace_once(
        lib_rs,
        "mod huff;",
        "mod huff;\nmod huff_d11g;",
        "lib.rs mod huff_d11g",
    )
    (src / "lib.rs").write_text(lib_rs)

    # Patch src/huff.rs
    huff_rs = (src / "huff.rs").read_text()
    huff_rs = replace_once(
        huff_rs,
        """    /// whether an entry may hold more than one symbol (pairs built and `2 * min_len <= 10`);
    /// if not, every fast entry holds exactly one
    multi: bool,
    alpha: i32,
    eob: u16,
}""",
        """    /// whether an entry may hold more than one symbol (pairs built and `2 * min_len <= 10`);
    /// if not, every fast entry holds exactly one
    pub(crate) multi: bool,
    /// 0 = none, 1 = Fixed7x4 (mass7 >= 900/1024), 2 = Fixed8x4 (mass8 >= 900/1024)
    pub(crate) quad_mode: u8,
    alpha: i32,
    eob: u16,
}""",
        "huff.rs struct Huff",
    )
    huff_rs = replace_once(
        huff_rs,
        """            min_len: 1,
            multi: false,
            alpha: 0,
            eob: 0,""",
        """            min_len: 1,
            multi: false,
            quad_mode: 0,
            alpha: 0,
            eob: 0,""",
        "huff.rs Huff::default",
    )
    huff_rs = replace_once(
        huff_rs,
        """    pub(crate) fn build_into(&mut self, lens: &[u8], build_pairs: bool, build_triples: bool) {""",
        """    #[inline(always)]
    pub(crate) fn eob_sym(&self) -> u16 {
        self.eob
    }

    pub(crate) fn build_into(&mut self, lens: &[u8], build_pairs: bool, build_triples: bool) {
        self.build_into_gated(lens, build_pairs, build_triples, true);
    }

    pub(crate) fn build_into_gated(
        &mut self,
        lens: &[u8],
        build_pairs: bool,
        build_triples: bool,
        build_sublut: bool,
    ) {""",
        "huff.rs build_into_gated",
    )
    huff_rs = replace_once(
        huff_rs,
        """        self.multi = build_pairs && 2 * min_l <= LUT_BITS as usize;
        self.fill_lut(min_l as u32, max_l, build_pairs);
        if build_pairs && build_triples {
            self.fill_triples(min_l as u32);
        }""",
        """        self.multi = build_pairs && 2 * min_l <= LUT_BITS as usize;
        self.quad_mode = if !self.multi {
            let mass7 = counts[7] * 8;
            let mass8 = counts[8] * 4;
            if mass7 >= 900 {
                1
            } else if mass8 >= 900 {
                2
            } else {
                0
            }
        } else {
            0
        };
        self.fill_lut(min_l as u32, max_l, build_pairs, build_sublut);
        if build_pairs && build_triples {
            self.fill_triples(min_l as u32);
        }""",
        "huff.rs quad_mode + fill_lut call",
    )
    huff_rs = replace_once(
        huff_rs,
        "    fn fill_lut(&mut self, min_len: u32, max_l: usize, build_pairs: bool) {",
        "    fn fill_lut(&mut self, min_len: u32, max_l: usize, build_pairs: bool, build_sublut: bool) {",
        "huff.rs fill_lut sig",
    )
    huff_rs = replace_once(
        huff_rs,
        """        if max_l <= LUT_BITS as usize {
            self.lut[filled_to..].fill(BAD);
            return;
        }
        self.lut[filled_to..].fill(0);""",
        """        if max_l <= LUT_BITS as usize {
            self.lut[filled_to..].fill(BAD);
            return;
        }
        self.lut[filled_to..].fill(0);
        if !build_sublut {
            return;
        }""",
        "huff.rs build_sublut gate",
    )
    huff_rs = replace_once(
        huff_rs,
        "    fn decode_entry_slow(",
        "    pub(crate) fn decode_entry_slow(",
        "huff.rs decode_entry_slow pub(crate)",
    )
    (src / "huff.rs").write_text(huff_rs)

    # Patch src/block.rs
    blk_rs = (src / "block.rs").read_text()
    blk_rs = replace_once(
        blk_rs,
        """fn read_selectors(
    r: &mut Reg,
    data: &[u8],
    n_groups: usize,
    n_sel: usize,
    runs: &mut [(u8, u16); MAX_SELECTORS],
) -> Result<(usize, u8), ErrorKind> {
    let data_len = data.len();
    let mut mtf: u64 = 0x0000_0504_0302_0100;
    let mut n_runs = 0usize;
    let mut used = 0u8;""",
        """fn read_selectors(
    r: &mut Reg,
    data: &[u8],
    n_groups: usize,
    n_sel: usize,
    runs: &mut [(u8, u16); MAX_SELECTORS],
) -> Result<(usize, u8, [u32; MAX_GROUPS]), ErrorKind> {
    let data_len = data.len();
    let mut mtf: u64 = 0x0000_0504_0302_0100;
    let mut n_runs = 0usize;
    let mut used = 0u8;
    let mut group_sel = [0u32; MAX_GROUPS];""",
        "block.rs read_selectors sig",
    )
    blk_rs = replace_once(
        blk_rs,
        """            runs[n_runs] = (g, run as u16);
            n_runs += 1;
            used |= 1u8 << g;
            g = mtf_take(&mut mtf, j);
            run = 1;
        }
        runs[n_runs] = (g, run as u16);
        n_runs += 1;
        used |= 1u8 << g;
        return Ok((n_runs, used));""",
        """            runs[n_runs] = (g, run as u16);
            n_runs += 1;
            used |= 1u8 << g;
            group_sel[g as usize] += run as u32;
            g = mtf_take(&mut mtf, j);
            run = 1;
        }
        runs[n_runs] = (g, run as u16);
        n_runs += 1;
        used |= 1u8 << g;
        group_sel[g as usize] += run as u32;
        return Ok((n_runs, used, group_sel));""",
        "block.rs read_selectors fast group_sel",
    )
    blk_rs = replace_once(
        blk_rs,
        """        if i < MAX_SELECTORS {
            let v = mtf_take(&mut mtf, j);
            used |= 1u8 << v;""",
        """        if i < MAX_SELECTORS {
            let v = mtf_take(&mut mtf, j);
            used |= 1u8 << v;
            group_sel[v as usize] += 1;""",
        "block.rs read_selectors slow group_sel",
    )
    blk_rs = replace_once(
        blk_rs,
        "    Ok((n_runs, used))\n}",
        "    Ok((n_runs, used, group_sel))\n}",
        "block.rs read_selectors slow ret",
    )
    blk_rs = replace_once(
        blk_rs,
        """enum ParsedHeader {
    End(u32),
    Block {
        crc: u32,
        orig_ptr: u32,
        seq_to_unseq: [u8; 256],
        eob: u16,
        max_len: usize,
        n_runs: usize,
        r: Reg,
    },
}""",
        """enum ParsedHeader {
    End(u32),
    Block {
        crc: u32,
        orig_ptr: u32,
        seq_to_unseq: [u8; 256],
        eob: u16,
        max_len: usize,
        n_runs: usize,
        n_sel_capped: usize,
        single_dom: bool,
        r: Reg,
    },
}""",
        "block.rs ParsedHeader",
    )
    blk_rs = replace_once(
        blk_rs,
        """    let (n_runs, used_groups) =
        match read_selectors(&mut r, data, n_groups, n_sel, &mut scratch.runs) {
            Ok(v) => v,
            Err(k) => {
                br.set(r);
                return Err(k);
            }
        };

    let build_pairs = n_sel >= PAIR_GATE_SEL;
    let build_triples = n_sel >= TRIPLE_GATE_SEL;
    let mut lens = [0u8; MAX_ALPHA];
    for g in 0..n_groups {
        if let Err(k) = read_lengths(&mut r, data, &mut lens[..alpha]) {
            br.set(r);
            return Err(k);
        }
        if (used_groups >> g) & 1 != 0 {
            scratch.tables[g].build_into(&lens[..alpha], build_pairs, build_triples);
        }
    }

    let eob = (alpha - 1) as u16;
    Ok(ParsedHeader::Block {
        crc,
        orig_ptr,
        seq_to_unseq,
        eob,
        max_len,
        n_runs,
        r,
    })""",
        """    let (n_runs, used_groups, group_sel) =
        match read_selectors(&mut r, data, n_groups, n_sel, &mut scratch.runs) {
            Ok(v) => v,
            Err(k) => {
                br.set(r);
                return Err(k);
            }
        };

    let n_sel_capped = n_sel.min(MAX_SELECTORS);
    let mut lens = [0u8; MAX_ALPHA];
    let mut single_sel = 0u32;
    for g in 0..n_groups {
        if let Err(k) = read_lengths(&mut r, data, &mut lens[..alpha]) {
            br.set(r);
            return Err(k);
        }
        if (used_groups >> g) & 1 != 0 {
            let gs = group_sel[g];
            let bp = gs >= 16;
            let bt = gs >= 128;
            let bs = gs >= 8;
            scratch.tables[g].build_into_gated(&lens[..alpha], bp, bt, bs);
            if !scratch.tables[g].multi {
                single_sel += gs;
            }
        }
    }
    let single_dom = single_sel * 2 >= (n_sel_capped as u32);

    let eob = (alpha - 1) as u16;
    Ok(ParsedHeader::Block {
        crc,
        orig_ptr,
        seq_to_unseq,
        eob,
        max_len,
        n_runs,
        n_sel_capped,
        single_dom,
        r,
    })""",
        "block.rs read_block_header per-group gate",
    )
    blk_rs = replace_once(
        blk_rs,
        """            Ok(ParsedHeader::End(stored)) => return Ok(Item::End(stored)),
            Ok(ParsedHeader::Block {
                crc,
                orig_ptr,
                seq_to_unseq,
                eob,
                max_len,
                n_runs,
                r,
            }) => (crc, orig_ptr, seq_to_unseq, eob, max_len, n_runs, r),""",
        """            Ok(ParsedHeader::End(stored)) => return Ok(Item::End(stored)),
            Ok(ParsedHeader::Block {
                crc,
                orig_ptr,
                seq_to_unseq,
                eob,
                max_len,
                n_runs,
                r,
                ..
            }) => (crc, orig_ptr, seq_to_unseq, eob, max_len, n_runs, r),""",
        "block.rs read_item_with_scratch match",
    )
    blk_rs = replace_once(
        blk_rs,
        """    let (crc, orig_ptr, seq_to_unseq, eob, max_len, n_runs, r) =
        match read_block_header(br, level, scratch) {
            Ok(ParsedHeader::End(stored)) => return Ok((CompactItem::End(stored), Some(syms))),
            Ok(ParsedHeader::Block {
                crc,
                orig_ptr,
                seq_to_unseq,
                eob,
                max_len,
                n_runs,
                r,
            }) => (crc, orig_ptr, seq_to_unseq, eob, max_len, n_runs, r),
            Err(k) => return Err((k, syms)),
        };

    syms.clear();
    if syms.bytes.capacity() < MAX_SYMS {
        syms.bytes.reserve(MAX_SYMS);
    }
    let data = br.parts().0;
    let (res, r) = decode_runs(
        &scratch.tables,
        &scratch.runs[..n_runs],
        r,
        data,
        &mut scratch.chunk,
        &mut scratch.patches,
        &mut syms,
    );""",
        """    let (crc, orig_ptr, seq_to_unseq, eob, max_len, n_runs, n_sel_capped, single_dom, r) =
        match read_block_header(br, level, scratch) {
            Ok(ParsedHeader::End(stored)) => return Ok((CompactItem::End(stored), Some(syms))),
            Ok(ParsedHeader::Block {
                crc,
                orig_ptr,
                seq_to_unseq,
                eob,
                max_len,
                n_runs,
                n_sel_capped,
                single_dom,
                r,
            }) => (
                crc,
                orig_ptr,
                seq_to_unseq,
                eob,
                max_len,
                n_runs,
                n_sel_capped,
                single_dom,
                r,
            ),
            Err(k) => return Err((k, syms)),
        };

    syms.clear();
    if syms.bytes.capacity() < MAX_SYMS {
        syms.bytes.reserve(MAX_SYMS);
    }
    let data = br.parts().0;
    let (res, r) = if single_dom {
        crate::huff_d11g::decode_runs_direct_1lane(
            &scratch.tables,
            &scratch.runs[..n_runs],
            r,
            data,
            &mut syms,
            n_sel_capped,
        )
    } else {
        decode_runs(
            &scratch.tables,
            &scratch.runs[..n_runs],
            r,
            data,
            &mut scratch.chunk,
            &mut scratch.patches,
            &mut syms,
        )
    };""",
        "block.rs read_item_compact_with_scratch dispatch",
    )
    # Silence dead_code on PAIR_GATE_SEL / TRIPLE_GATE_SEL when per-group gating is active
    blk_rs = replace_once(
        blk_rs,
        "const PAIR_GATE_SEL: usize = 64;",
        "#[allow(dead_code)]\nconst PAIR_GATE_SEL: usize = 64;",
        "block.rs allow PAIR_GATE_SEL",
    )
    blk_rs = replace_once(
        blk_rs,
        "const TRIPLE_GATE_SEL: usize = 1024;",
        "#[allow(dead_code)]\nconst TRIPLE_GATE_SEL: usize = 1024;",
        "block.rs allow TRIPLE_GATE_SEL",
    )
    blk_rs = replace_once(
        blk_rs,
        ".map(|(n, used)| (runs[..n].to_vec(), used));",
        ".map(|(n, used, _)| (runs[..n].to_vec(), used));",
        "block.rs test read_selectors tuple",
    )
    (src / "block.rs").write_text(blk_rs)


# ---------------------------------------------------------------------------
# Stage C (#3487 ord_regw_pre) & Stage E (#3492 B3_movups) + Composed C+E
# ---------------------------------------------------------------------------

STAGE_C_HELPERS = r"""
/// Pre-copy hash of `(prefix || a)` where `prefix.len() >= 15`, bit-identical to `long_hash`.
#[inline(always)]
fn long_hash_plus(prefix: &[u8], a: u8) -> u64 {
    let wlen = prefix.len();
    debug_assert!(wlen >= 15);
    let full_len = wlen + 1;
    let low = u64::from_le_bytes(prefix[0..8].try_into().unwrap());
    let tail8 = u64::from_le_bytes(prefix[wlen - 8..wlen].try_into().unwrap());
    let high = (tail8 >> 8) | (u64::from(a) << 56);
    let mid_off = full_len / 2 - 4;
    let middle = u64::from_le_bytes(prefix[mid_off..mid_off + 8].try_into().unwrap());
    let h = low.wrapping_mul(0xBF58_476D_1CE4_E5B9)
        ^ high.rotate_left(29).wrapping_mul(0x94D0_49BB_1331_11EB)
        ^ middle.wrapping_mul(0xD6E8_FEB8_6659_FD93)
        ^ (full_len as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    h ^ (h >> 30)
}

fn ordered_lists_narrow(
    raw: &[u32],
    order: &[u32],
    n: u32,
    arena: &mut [u32],
    most: usize,
) -> (u32, u32) {
    let (a, ids) = arena.split_at_mut(4 * most);
    let (mut t, mut prev, mut y, mut start, mut widest) = (0usize, 0u32, 0usize, 0, 0);
    macro_rules! node {
        ($w:expr,$word:expr) => {{
            t += 1;
            let w = $w;
            widest = widest.max(w);
            let here = 4 * t;
            let data = [((t as u32 + 1) << 16) | (t as u32 - 1), 0, w, $word];
            a[here..here + 4].copy_from_slice(&data);
        }};
    }
    macro_rules! bottom {
        ($b:expr) => {{
            let b = $b;
            a[4 * y + 1] = ((b as u32) << 16) | prev;
            prev = y as u32;
            y = b;
        }};
    }
    for (i, sw) in raw.chunks_exact(3).enumerate() {
        let s = Strip::unpack(sw);
        if start < s.from {
            node!(s.from - start, 0);
            bottom!(t);
        }
        node!(s.width, flat_atom(s.byte));
        ids[i] = t as u32;
        start = s.from + s.width;
    }
    if start < n {
        node!(n - start, 0);
        bottom!(t);
    }
    let x = t;
    start = 0;
    for &j in order {
        let i = j as usize;
        let s = Strip::unpack(&raw[3 * i..3 * i + 3]);
        if start < s.to {
            node!(s.to - start, 0);
            bottom!(t);
        }
        bottom!(ids[i] as usize);
        start = s.to + s.width;
    }
    if start < n {
        node!(n - start, 0);
        bottom!(t);
    }
    a[4 * y + 1] = prev;
    a[1] |= y as u32;
    a[4 * x] &= 65535;
    let mut first = 1;
    if x < t {
        a[4 * (x + 1)] &= 0xffff_0000;
        a[4 * t] = (a[4 * t] & 65535) | (1 << 16);
        a[4] |= t as u32;
        first = x + 1;
    }
    a[0] = ((first as u32) << 16) | x as u32;
    a[2] = 0;
    a[3] = 0;
    ((t + 1) as u32, widest)
}

impl FlatSlice<'_> {
    #[inline(always)]
    fn put_short(&mut self, x: u32, y: u32) -> u32 {
        let m = (x >> 19) as usize;
        let n = (y >> 19) as usize;
        let p = self.stop;
        let len = m + n;
        if (m | n) >= INLINE || p + len > self.limit {
            return self.put(x, y);
        }
        let a = (x & FLAT_MASK) as usize;
        let b = (y & FLAT_MASK) as usize;
        let u: [u8; INLINE] = self.v[a..a + INLINE].try_into().unwrap();
        let v: [u8; INLINE] = self.v[b..b + INLINE].try_into().unwrap();
        self.v[p..p + INLINE].copy_from_slice(&u);
        self.v[p + m..p + m + INLINE].copy_from_slice(&v);
        self.stop = p + len;
        if len == 0 {
            0
        } else {
            ((len as u32) << 19) | (p as u32)
        }
    }
}

impl<L: Links> FlatSliceElim<'_, '_, L> {
    #[inline(always)]
    fn shift_narrow(&mut self, i: u32, at: u32, side: usize) -> u32 {
        let p = Narrow::prev(self.a, i, side);
        let next = Narrow::next(self.a, at, side);
        self.a[4 * i as usize + side] = (next << 16) | at;
        Narrow::set_next(self.a, at, side, i);
        if p != at {
            Narrow::set_prev(self.a, next, side, i);
            p
        } else {
            i
        }
    }

    #[inline(always)]
    fn merge_narrow(&mut self, x: u32, y: u32) -> (u32, u32) {
        let p = Narrow::prev(self.a, x, 0);
        let q = Narrow::prev(self.a, y, 1);
        if x == y {
            return (p, q);
        }
        let ay = self.a[y as usize * 4];
        let b = ay & 65535;
        let d = ay >> 16;
        self.a[x as usize * 4] = ay;
        Narrow::set_next(self.a, b, 0, x);
        if p == y {
            (x, q)
        } else {
            Narrow::set_prev(self.a, d, 0, x);
            (p, q)
        }
    }

    #[inline(never)]
    fn ordered_reduce_regword(&mut self, left: &mut u32, steps: &mut usize) {
        debug_assert_eq!(L::STRIDE, Narrow::STRIDE);
        let mut x = Narrow::prev(self.a, 0, 0);
        let mut y = Narrow::prev(self.a, 0, 1);
        let mut wx = self.width(x);
        let mut wy = self.width(y);
        let mut word_x = self.word(x);
        let mut word_y = self.word(y);
        let mut n = *left;
        let mut s = 0;
        while n != 0 {
            let z = wx.min(wy);
            assert!(z > 0 && z <= n);
            n -= z;
            s += 1;
            let w = if x == y {
                0
            } else {
                self.tape.put_short(word_x, word_y)
            };
            if self.tape.failed {
                return;
            }
            let m = if wx <= wy { x } else { y };
            self.set_word(m, w);
            self.set_width(m, z);
            if wx < wy {
                let next_x = self.shift_narrow(x, y, 0);
                wy -= wx;
                if next_x == x {
                    word_x = w;
                } else {
                    x = next_x;
                    wx = self.width(x);
                    word_x = self.word(x);
                }
            } else if wx > wy {
                let next_y = self.shift_narrow(y, x, 1);
                wx -= wy;
                if next_y == y {
                    word_y = w;
                } else {
                    y = next_y;
                    wy = self.width(y);
                    word_y = self.word(y);
                }
            } else {
                (x, y) = self.merge_narrow(x, y);
                wx = self.width(x);
                wy = self.width(y);
                word_x = self.word(x);
                word_y = self.word(y);
            }
        }
        Narrow::set_next(self.a, x, 0, 0);
        Narrow::set_next(self.a, y, 1, 0);
        Narrow::set_prev(self.a, 0, 0, x);
        Narrow::set_prev(self.a, 0, 1, y);
        self.set_width(x, wx);
        self.set_width(y, wy);
        *left = n;
        *steps = s;
    }
}
"""


def patch_c_and_e(src: Path, with_c: bool, with_e: bool) -> None:
    if not with_c and not with_e:
        return

    osf_path = src / "open" / "endpoint" / "out_scratch_flat.rs"
    osf = osf_path.read_text()

    if with_c:
        old_form = """        e.node(0, 0);
        let mut widest = 0;
        for i in 0..ns {
            let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
            e.node(s.width, flat_atom(s.byte));
            widest = widest.max(s.width);
        }
        let (mut terminals, mut order) = ([(0, 0); 2], [(0, 0); 2]);
        let mut x = 0;
        for i in 0..ns {
            let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
            if x < s.from {
                widest = widest.max(s.from - x);
                let id = e.node(s.from - x, 0);
                e.append_to(&mut order[0], id, 0);
                e.append_to(&mut terminals[1], id, 1);
            }
            e.append_to(&mut order[0], i as u32 + 1, 0);
            x = s.from + s.width;
        }
        if x < n {
            widest = widest.max(n - x);
            let id = e.node(n - x, 0);
            e.append_to(&mut order[0], id, 0);
            e.append_to(&mut terminals[1], id, 1);
        }
        x = 0;
        for &i in image_order.iter() {
            let idx = i as usize;
            let s = Strip::unpack(&strips_raw[3 * idx..3 * idx + 3]);
            if x < s.to {
                widest = widest.max(s.to - x);
                let id = e.node(s.to - x, 0);
                e.append_to(&mut order[1], id, 1);
                e.append_to(&mut terminals[0], id, 0);
            }
            e.append_to(&mut order[1], i + 1, 1);
            x = s.to + s.width;
        }
        if x < n {
            widest = widest.max(n - x);
            let id = e.node(n - x, 0);
            e.append_to(&mut order[1], id, 1);
            e.append_to(&mut terminals[0], id, 0);
        }
        stats.open_nodes = e.nodes as usize - 1;
        for side in 0..2 {
            e.close(side, terminals[side], order[side]);
        }
        let (mut remaining, mut steps) = (n, 0);
        let spirals = widest > CERTIFIED_WIDTH;
        stats.spirals = spirals;
        if spirals {
            e.eliminate::<true>(&mut remaining, &mut steps);
        } else {
            e.eliminate::<false>(&mut remaining, &mut steps);
        }"""
        new_form = """        let ordered = L::STRIDE == Narrow::STRIDE && ns > 0 && n > 0 && e.a.len() >= 4 * most + ns;
        let widest = if ordered {
            let (nodes, w) = ordered_lists_narrow(strips_raw, image_order, n, e.a, most);
            e.nodes = nodes;
            stats.open_nodes = nodes as usize - 1;
            w
        } else {
            e.node(0, 0);
            let mut widest = 0;
            for i in 0..ns {
                let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
                e.node(s.width, flat_atom(s.byte));
                widest = widest.max(s.width);
            }
            let (mut terminals, mut order) = ([(0, 0); 2], [(0, 0); 2]);
            let mut x = 0;
            for i in 0..ns {
                let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
                if x < s.from {
                    widest = widest.max(s.from - x);
                    let id = e.node(s.from - x, 0);
                    e.append_to(&mut order[0], id, 0);
                    e.append_to(&mut terminals[1], id, 1);
                }
                e.append_to(&mut order[0], i as u32 + 1, 0);
                x = s.from + s.width;
            }
            if x < n {
                widest = widest.max(n - x);
                let id = e.node(n - x, 0);
                e.append_to(&mut order[0], id, 0);
                e.append_to(&mut terminals[1], id, 1);
            }
            x = 0;
            for &i in image_order.iter() {
                let idx = i as usize;
                let s = Strip::unpack(&strips_raw[3 * idx..3 * idx + 3]);
                if x < s.to {
                    widest = widest.max(s.to - x);
                    let id = e.node(s.to - x, 0);
                    e.append_to(&mut order[1], id, 1);
                    e.append_to(&mut terminals[0], id, 0);
                }
                e.append_to(&mut order[1], i + 1, 1);
                x = s.to + s.width;
            }
            if x < n {
                widest = widest.max(n - x);
                let id = e.node(n - x, 0);
                e.append_to(&mut order[1], id, 1);
                e.append_to(&mut terminals[0], id, 0);
            }
            stats.open_nodes = e.nodes as usize - 1;
            for side in 0..2 {
                e.close(side, terminals[side], order[side]);
            }
            widest
        };
        let (mut remaining, mut steps) = (n, 0);
        let spirals = widest > CERTIFIED_WIDTH;
        stats.spirals = spirals;
        if spirals {
            e.eliminate::<true>(&mut remaining, &mut steps);
        } else if ordered {
            e.ordered_reduce_regword(&mut remaining, &mut steps);
        } else {
            e.eliminate::<false>(&mut remaining, &mut steps);
        }"""
        osf = replace_once(osf, old_form, new_form, "osf Stage C form+reduce")

    if with_c and not with_e:
        # Pure Stage C pre-copy LONG dedup in stock seal
        old_long = """                } else {
                    let start = spelling.len();
                    spelling.extend_from_slice(tape.bytes(p, wlen));
                    spelling.push(a as u8);
                    if !long_table.is_empty() {
                        let bytes = &spelling[start..];
                        let idx = long_hash(bytes) as usize & (LONG_TABLE - 1);
                        let old = long_table[idx] as usize;
                        if old != 0
                            && lens[old] == LONG
                            && super::super::long_word(&inline16[old], spelling) == bytes
                        {
                            spelling.truncate(start);
                            old as u32
                        } else {
                            let code = lens.len() as u32;
                            inline16
                                .push(super::super::long_slot(start as u32, spelling.len() as u32));
                            lens.push(LONG);
                            long_table[idx] = code;
                            code
                        }
                    } else {
                        let code = lens.len() as u32;
                        inline16.push(super::super::long_slot(start as u32, spelling.len() as u32));
                        lens.push(LONG);
                        code
                    }
                };"""
        new_long = """                } else {
                    let prefix = tape.bytes(p, wlen);
                    if !long_table.is_empty() {
                        let idx = long_hash_plus(prefix, a as u8) as usize & (LONG_TABLE - 1);
                        let old = long_table[idx] as usize;
                        if old != 0 && lens[old] == LONG {
                            let ob = super::super::long_word(&inline16[old], spelling);
                            if ob.len() == wlen + 1 && ob[wlen] == a as u8 && &ob[..wlen] == prefix {
                                old as u32
                            } else {
                                let start = spelling.len();
                                spelling.extend_from_slice(prefix);
                                spelling.push(a as u8);
                                let code = lens.len() as u32;
                                inline16.push(super::super::long_slot(start as u32, spelling.len() as u32));
                                lens.push(LONG);
                                long_table[idx] = code;
                                code
                            }
                        } else {
                            let start = spelling.len();
                            spelling.extend_from_slice(prefix);
                            spelling.push(a as u8);
                            let code = lens.len() as u32;
                            inline16.push(super::super::long_slot(start as u32, spelling.len() as u32));
                            lens.push(LONG);
                            long_table[idx] = code;
                            code
                        }
                    } else {
                        let start = spelling.len();
                        spelling.extend_from_slice(prefix);
                        spelling.push(a as u8);
                        let code = lens.len() as u32;
                        inline16.push(super::super::long_slot(start as u32, spelling.len() as u32));
                        lens.push(LONG);
                        code
                    }
                };"""
        osf = replace_once(osf, old_long, new_long, "osf Stage C long_hash_plus")
        osf += "\n" + STAGE_C_HELPERS + "\n"
        osf_path.write_text(osf)
        return

    if with_e:
        shutil.copy2(WS_B3MOVUPS, src / "open" / "ws_b3movups.rs")

        # Patch src/open.rs
        op = (src / "open.rs").read_text()
        op = replace_once(
            op,
            '#[cfg(feature = "out-scratch-flat")]\nmod out_tail_tour;',
            '#[cfg(feature = "out-scratch-flat")]\nmod out_tail_tour;\nmod ws_b3movups;',
            "open.rs mod ws_b3movups",
        )
        op = replace_once(
            op,
            '    #[cfg(feature = "out-scratch-flat")]\n    tour: out_tail_tour::Arena,\n}',
            '    #[cfg(feature = "out-scratch-flat")]\n    tour: out_tail_tour::Arena,\n    strat: ws_b3movups::SelfDesc16,\n}',
            "open.rs Kernel.strat",
        )
        op = replace_once(
            op,
            "        self.bands.clear();\n        self.spelling.clear();",
            "        self.strat.reset_for_block();\n        self.bands.clear();\n        self.spelling.clear();",
            "open.rs reset strat",
        )
        op = replace_once(
            op,
            "        let wide = self.lens.len() - 1 > (u32::MAX >> bits) as usize;",
            "        let __num_codes = if self.strat.active { self.strat.total_codes } else { self.lens.len() };\n        let wide = __num_codes - 1 > (u32::MAX >> bits) as usize;",
            "open.rs wide check",
        )
        op = replace_once(
            op,
            "        let xor = !lanes::fits(wide, self.lens.len(), m, bits);",
            "        let xor = !lanes::fits(wide, __num_codes, m, bits);",
            "open.rs xor check",
        )
        op = replace_once(
            op,
            """        if self.tour.try_walk(
            &mut self.edges[..m],
            self.predecessor.is_none() && self.extra.is_empty(),
            mark,
            bits,
            &self.inline16,
            &self.lens,
            &self.spelling,
            n,
            out,
        ) {
            return;
        }""",
            """        if self.tour.try_walk_movups(
            &mut self.edges[..m],
            self.predecessor.is_none() && self.extra.is_empty(),
            mark,
            bits,
            &self.strat,
            &self.inline16,
            &self.lens,
            &self.spelling,
            n,
            out,
        ) {
            return;
        }
        if self.strat.active {
            self.strat.materialize_stock(&mut self.inline16, &mut self.lens);
        }""",
            "open.rs walk movups",
        )
        (src / "open.rs").write_text(op)

        # Patch out_scratch_flat.rs seal() for SelfDesc16 (with or without Stage C long_hash_plus!)
        osf = replace_once(
            osf,
            """        let Kernel {
            bands,
            spelling,
            edges,
            inline16,
            lens,
            ..
        } = self;""",
            """        let Kernel {
            bands,
            spelling,
            edges,
            strat,
            ..
        } = self;""",
            "osf Kernel destructure",
        )
        old_seal = """        // `hdr` (`edges[0..4*ns]`) is dead now that nodes are built; reuse for 4 KiB LONG dedup!
        const LONG_TABLE: usize = 1024;
        let (header, arena) = edges.split_at_mut(4 * ns);
        let (live, tail) = arena.split_at_mut(live_nodes_words);
        let long_table = if header.len() >= LONG_TABLE {
            header[..LONG_TABLE].fill(0);
            &mut header[..LONG_TABLE]
        } else if tail.len() >= LONG_TABLE {
            tail[..LONG_TABLE].fill(0);
            &mut tail[..LONG_TABLE]
        } else {
            &mut [][..]
        };

        begin_inline_reset(if n >= 65_536 { 2048 } else { 0 }, inline16, lens);
        let mut cursors = [0; 256];
        let mut id = L::next(live, 0, 0);
        let mut in_node = 0;
        let mut k = 0;
        for a in 0..256 {
            cursors[a] = bands.len();
            let end = k + thin[a];
            while k < end {
                let node_width = live[id as usize * L::STRIDE + L::STRIDE - 2];
                let node_word = live[id as usize * L::STRIDE + L::STRIDE - 1];
                let width = (end - k).min(node_width - in_node);
                assert!(width > 0);
                let dst = live[id as usize * L::STRIDE + L::BOTTOM] + in_node;
                let (p, wlen) = tape.get(node_word);
                let code = if wlen == 0 {
                    a as u32
                } else if wlen < INLINE {
                    let mut arr = tape.short_array(p);
                    arr[wlen] = a as u8;
                    let code = lens.len() as u32;
                    inline16.push(arr);
                    lens.push((wlen + 1) as u8);
                    code
                } else {
                    let start = spelling.len();
                    spelling.extend_from_slice(tape.bytes(p, wlen));
                    spelling.push(a as u8);
                    if !long_table.is_empty() {
                        let bytes = &spelling[start..];
                        let idx = long_hash(bytes) as usize & (LONG_TABLE - 1);
                        let old = long_table[idx] as usize;
                        if old != 0
                            && lens[old] == LONG
                            && super::super::long_word(&inline16[old], spelling) == bytes
                        {
                            spelling.truncate(start);
                            old as u32
                        } else {
                            let code = lens.len() as u32;
                            inline16
                                .push(super::super::long_slot(start as u32, spelling.len() as u32));
                            lens.push(LONG);
                            long_table[idx] = code;
                            code
                        }
                    } else {
                        let code = lens.len() as u32;
                        inline16.push(super::super::long_slot(start as u32, spelling.len() as u32));
                        lens.push(LONG);
                        code
                    }
                };
                bands.push(Band::new(k + width, dst, code));
                in_node += width;
                k += width;
                if in_node == node_width {
                    id = L::next(live, id, 0);
                    in_node = 0;
                }
            }
        }
        assert_eq!(id, 0);

        Some(cursors)"""

        if with_c:
            long_branch = """                } else {
                    let prefix = tape.bytes(p, wlen);
                    if !long_table.is_empty() {
                        let idx = long_hash_plus(prefix, a as u8) as usize & (LONG_TABLE - 1);
                        let old_p1 = long_table[idx] as usize;
                        if old_p1 != 0 {
                            let oi = old_p1 - 1;
                            let (os, oe) = long_spans[oi];
                            let ob = &spelling[os as usize..oe as usize];
                            if ob.len() == wlen + 1 && ob[wlen] == a as u8 && &ob[..wlen] == prefix {
                                TAG_LONG | (oi as u32)
                            } else {
                                let start = spelling.len();
                                spelling.extend_from_slice(prefix);
                                spelling.push(a as u8);
                                let end_sp = spelling.len();
                                let li = long_spans.len() as u32;
                                long_spans.push((start as u32, end_sp as u32));
                                long_table[idx] = li + 1;
                                TAG_LONG | li
                            }
                        } else {
                            let start = spelling.len();
                            spelling.extend_from_slice(prefix);
                            spelling.push(a as u8);
                            let end_sp = spelling.len();
                            let li = long_spans.len() as u32;
                            long_spans.push((start as u32, end_sp as u32));
                            long_table[idx] = li + 1;
                            TAG_LONG | li
                        }
                    } else {
                        let start = spelling.len();
                        spelling.extend_from_slice(prefix);
                        spelling.push(a as u8);
                        let end_sp = spelling.len();
                        let li = long_spans.len() as u32;
                        long_spans.push((start as u32, end_sp as u32));
                        TAG_LONG | li
                    }
                };"""
        else:
            long_branch = """                } else {
                    let start = spelling.len();
                    spelling.extend_from_slice(tape.bytes(p, wlen));
                    spelling.push(a as u8);
                    let end_sp = spelling.len();
                    if !long_table.is_empty() {
                        let bytes = &spelling[start..end_sp];
                        let idx = long_hash(bytes) as usize & (LONG_TABLE - 1);
                        let old_p1 = long_table[idx] as usize;
                        if old_p1 != 0 {
                            let oi = old_p1 - 1;
                            let (os, oe) = long_spans[oi];
                            if &spelling[os as usize..oe as usize] == bytes {
                                spelling.truncate(start);
                                TAG_LONG | (oi as u32)
                            } else {
                                let li = long_spans.len() as u32;
                                long_spans.push((start as u32, end_sp as u32));
                                long_table[idx] = li + 1;
                                TAG_LONG | li
                            }
                        } else {
                            let li = long_spans.len() as u32;
                            long_spans.push((start as u32, end_sp as u32));
                            long_table[idx] = li + 1;
                            TAG_LONG | li
                        }
                    } else {
                        let li = long_spans.len() as u32;
                        long_spans.push((start as u32, end_sp as u32));
                        TAG_LONG | li
                    }
                };"""

        new_seal = f"""        use super::super::ws_b3movups::TAG_LONG;
        const LONG_TABLE: usize = 1024;
        let (header, arena) = edges.split_at_mut(4 * ns);
        let (live, tail) = arena.split_at_mut(live_nodes_words);
        let long_table = if header.len() >= LONG_TABLE {{
            header[..LONG_TABLE].fill(0);
            &mut header[..LONG_TABLE]
        }} else if tail.len() >= LONG_TABLE {{
            tail[..LONG_TABLE].fill(0);
            &mut tail[..LONG_TABLE]
        }} else {{
            &mut [][..]
        }};

        strat.reset_for_block();
        let slot16 = &mut strat.slot16;
        if n >= 65_536 && slot16.capacity() < 2048 {{
            slot16.reserve_exact(2048 - slot16.len());
        }}
        let long_spans = &mut strat.long_spans;
        let mut cursors = [0; 256];
        let mut id = L::next(live, 0, 0);
        let mut in_node = 0;
        let mut k = 0;
        for a in 0..256 {{
            cursors[a] = bands.len();
            let end = k + thin[a];
            while k < end {{
                let node_width = live[id as usize * L::STRIDE + L::STRIDE - 2];
                let node_word = live[id as usize * L::STRIDE + L::STRIDE - 1];
                let width = (end - k).min(node_width - in_node);
                assert!(width > 0);
                let dst = live[id as usize * L::STRIDE + L::BOTTOM] + in_node;
                let (p, wlen) = tape.get(node_word);
                let code = if wlen == 0 {{
                    a as u32
                }} else if wlen <= 14 {{
                    let mut arr = tape.short_array(p);
                    arr[wlen] = a as u8;
                    arr[15] = (wlen + 1) as u8;
                    let c = slot16.len() as u32;
                    slot16.push(arr);
                    c
{long_branch}
                bands.push(Band::new(k + width, dst, code));
                in_node += width;
                k += width;
                if in_node == node_width {{
                    id = L::next(live, id, 0);
                    in_node = 0;
                }}
            }}
        }}
        assert_eq!(id, 0);

        let cut_long = slot16.len();
        let total_codes = cut_long + long_spans.len();
        for b in bands.iter_mut() {{
            let c = b.code();
            if c >= TAG_LONG {{
                *b = Band::new(b.end(), b.dst(), (cut_long as u32) + (c - TAG_LONG));
            }}
        }}
        strat.cut_long = cut_long;
        strat.total_codes = total_codes;
        strat.active = true;
        Some(cursors)"""

        osf = replace_once(osf, old_seal, new_seal, "osf seal movups")
        if with_c:
            osf += "\n" + STAGE_C_HELPERS + "\n"
        osf_path.write_text(osf)

        # Patch src/open/out_tail_tour.rs
        ott_path = src / "open" / "out_tail_tour.rs"
        ott = ott_path.read_text()
        try_walk_movups = """    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub(super) fn try_walk_movups(
        &mut self,
        links: &mut [u32],
        eligible: bool,
        root: u32,
        bits: u32,
        strat: &super::ws_b3movups::SelfDesc16,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        size: usize,
        out: &mut Vec<u8>,
    ) -> bool {
        if !eligible {
            return false;
        }
        if !strat.active {
            return self.try_walk_out_u16_v2::<false>(links, root, bits, slots, widths, long, size, out);
        }
        let m = links.len();
        let n = size;
        if !(N..=900_000).contains(&m) || root as usize >= m || !(1..=20).contains(&bits) {
            return false;
        }
        let stop = (u32::MAX >> bits).min(u16::MAX as u32);
        if strat.total_codes > stop as usize || m > (1usize << bits) {
            return false;
        }
        let max_pages = m / PAGE_CODES + N + 2;
        if max_pages >= usize::from(NONE_PAGE) || max_pages * U16_PAGE_BYTES > n {
            return false;
        }
        if out.len() < n + INLINE {
            out.resize(n + INLINE, 0);
        }
        self.next_page.clear();
        let at: [usize; N] = std::array::from_fn(|i| (root as usize + i * m / N) % m);
        let initial: [u32; N] = std::array::from_fn(|i| {
            let a = at[i];
            std::mem::replace(&mut links[a], (stop << bits) | a as u32)
        });
        let mut seg_head = [NONE_PAGE; N];
        let mut seg_tail = [NONE_PAGE; N];
        let mut seg_tail_len = [0u16; N];
        let phase1 = self.run_out_u16_v2(
            links,
            &initial,
            root,
            bits,
            stop,
            n,
            max_pages,
            out,
            &mut seg_head,
            &mut seg_tail,
            &mut seg_tail_len,
        );
        for (a, e) in at.into_iter().zip(initial) {
            links[a] = e;
        }
        let Some((path, num_pages)) = phase1 else {
            return false;
        };
        let tape_bytes = num_pages * U16_PAGE_BYTES;
        let back_top = n - tape_bytes;
        super::ws_b3movups::spell_selfdesc16_movups::<N, PAGE_CODES>(
            &self.next_page,
            &path,
            &seg_head,
            &seg_tail,
            &seg_tail_len,
            back_top,
            strat,
            long,
            n,
            out,
            links,
        )
    }
"""
        ott = replace_once(
            ott,
            "    /// Walk the block through the out-tail tour into `out`;",
            try_walk_movups + "\n    /// Walk the block through the out-tail tour into `out`;",
            "ott try_walk_movups",
        )
        ott_path.write_text(ott)


# ---------------------------------------------------------------------------
# Optional Stage D (#3486 prefix-budget-placement) unmodified overlay
# ---------------------------------------------------------------------------

def patch_direct(src: Path) -> None:
    (src / "placed").mkdir(exist_ok=True)
    (src / "placed" / "contiguous").mkdir(exist_ok=True)
    (src / "placed" / "contiguous.rs").write_bytes(git_show(f"{PIN_LINEAR}:src/placed/contiguous.rs"))
    with (src / "placed" / "contiguous.rs").open("a") as f:
        f.write("\npub mod budget;\n")
    (src / "placed" / "contiguous" / "budget.rs").write_bytes(
        git_show(f"{PIN_PR3486}:research/composition-probes/prefix-budget-placement/budget.rs")
    )
    (src / "demand_zero.rs").write_bytes(
        git_show(f"{PIN_PR3486}:research/composition-probes/prefix-budget-placement/zero.rs")
    )
    placed_rs = (src / "placed.rs").read_text()
    for fn_name in ("bzip2", "text"):
        placed_rs = replace_once(
            placed_rs,
            f"    fn {fn_name}(",
            f"    pub(super) fn {fn_name}(",
            f"placed.rs pub(super) {fn_name}",
        )
    placed_rs += "\npub mod contiguous;\n"
    (src / "placed.rs").write_text(placed_rs)

    lib_rs = (src / "lib.rs").read_text()
    lib_rs += '\n#[cfg(feature = "pooled-division")]\nmod demand_zero;\n'
    (src / "lib.rs").write_text(lib_rs)


# ---------------------------------------------------------------------------
# Stage tree, Cargo.toml, build, and test
# ---------------------------------------------------------------------------

def stage_arm(arm: str, jcc32: bool, with_direct: bool) -> Path:
    suffix = ""
    if jcc32:
        suffix += "-jcc32"
    if with_direct:
        suffix += "-direct"
    dest = OUT_ROOT / f"{arm}{suffix}"
    if dest.exists():
        for sub in ("src", "examples"):
            p = dest / sub
            if p.exists():
                shutil.rmtree(p)
    else:
        dest.mkdir(parents=True)

    shutil.copytree(ROOT / "src", dest / "src")
    shutil.copy2(ROOT / "Cargo.toml", dest / "Cargo.toml")
    shutil.copy2(ROOT / "Cargo.lock", dest / "Cargo.lock")
    (dest / "examples").mkdir(exist_ok=True)
    shutil.copy2(HERE / "driver.rs", dest / "examples" / "driver.rs")

    # Strip unrelated examples/benches/tests from staged Cargo.toml and register driver
    cargo_lines = (dest / "Cargo.toml").read_text().splitlines()
    out_lines = []
    skip = False
    for ln in cargo_lines:
        if ln.startswith(("[[example]]", "[[bench]]", "[[test]]")):
            skip = True
        elif ln.startswith("["):
            skip = False
        if not skip:
            out_lines.append(ln)
    out_lines.append('\n[[example]]\nname = "driver"\npath = "examples/driver.rs"\n')
    (dest / "Cargo.toml").write_text("\n".join(out_lines) + "\n")

    with_s = arm in ("s", "sce")
    with_c = arm in ("c", "ce", "sce")
    with_e = arm in ("e", "ce", "sce")

    if with_s:
        patch_s(dest / "src")
    patch_c_and_e(dest / "src", with_c=with_c, with_e=with_e)
    if with_direct:
        patch_direct(dest / "src")

    return dest


def build_arm(arm: str, jcc32: bool, with_direct: bool, run_tests: bool = False) -> Path:
    dest = stage_arm(arm, jcc32, with_direct)
    env = os.environ.copy()
    env["RUSTUP_AUTO_INSTALL"] = "0"
    if jcc32:
        env["RUSTFLAGS"] = JCC32_FLAGS
    else:
        env.pop("RUSTFLAGS", None)

    # Reuse this peer's own private cargo build cache across sequential arms
    cache_dir = OUT_ROOT / ("cargo-cache-jcc32" if jcc32 else "cargo-cache-base")
    feat_args = ["--features", "pooled-division"] if with_direct else []
    cmd = [
        "cargo", "build", "--release", "--locked",
        "--target-dir", str(cache_dir),
        "--example", "driver", *feat_args,
    ]
    print(f"[build] arm={arm} jcc32={jcc32} direct={with_direct} -> {dest}", flush=True)
    subprocess.run(cmd, cwd=dest, env=env, check=True)

    bins_dir = OUT_ROOT / "bins"
    bins_dir.mkdir(parents=True, exist_ok=True)
    suffix = ("-jcc32" if jcc32 else "") + ("-direct" if with_direct else "")
    out_bin = bins_dir / f"driver-{arm}{suffix}"
    shutil.copy2(cache_dir / "release" / "examples" / "driver", out_bin)

    if run_tests:
        tcmd = [
            "cargo", "test", "--release", "--locked",
            "--target-dir", str(cache_dir),
            "--lib", *feat_args,
        ]
        print(f"[test]  arm={arm} jcc32={jcc32} direct={with_direct}", flush=True)
        subprocess.run(tcmd, cwd=dest, env=env, check=True)

    return out_bin


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("arms", nargs="+", choices=["stock", "s", "c", "e", "ce", "sce"])
    ap.add_argument("--jcc32", action="store_true")
    ap.add_argument("--with-direct", action="store_true")
    ap.add_argument("--test", action="store_true")
    args = ap.parse_args()
    for arm in args.arms:
        bin_path = build_arm(arm, jcc32=args.jcc32, with_direct=args.with_direct, run_tests=args.test)
        print(f"BUILT {arm}: {bin_path}")


if __name__ == "__main__":
    main()
