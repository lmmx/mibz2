#!/usr/bin/env python3
"""Stage and build isolated zero-dispatch binaries for `worker-survival-safe-stack`.

Zero edits to repository `src/`, `Cargo.toml`, or `Cargo.lock`.
Stages clean copies under `target/worker-survival/<variant>/<arm>/` using compile-time
`--cfg` flags (zero runtime arm dispatch branches) across:
  - `stock`:      unmodified origin/master (9a8eecd7d, post-#3468 OpenCells)
  - `huff`:       H (#3475 D11g per-group gated Huffman + direct-window 1-lane engine)
  - `ind`:        I (#3487 ord_regw_pre branchless FlatSlice + regword + pre-copy LONG dedup)
  - `wspell`:     S (#3481 W_SPELL_V4 16-code wide-bitmask collective spelling + packed-u16 evac)
  - `ind_wspell`: I + S
  - `full_safe`:  H + I + S

When `--with-placed` is enabled, mounts `#3486` (`67301659ea3f`) read-only from git into the
local staging sandbox so the identical driver can compare delivery contracts across `seq`,
`bz_pool`, `decode_parallel`, and `placed_budget` without duplicating `#3486` source files.
"""
from __future__ import annotations

import argparse
import os
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
OUT_ROOT = ROOT / "target" / "worker-survival"
PLACED_PIN = "67301659ea3f2f39b25122a3136ba24f2d9f2e5e"
PLACED_PREFIX = "research/composition-probes/prefix-budget-placement"

ARMS: dict[str, list[str]] = {
    "stock": [],
    "huff": ["arm-huff"],
    "ind": ["arm-ind"],
    "wspell": ["arm-wspell"],
    "ind_wspell": ["arm-ind", "arm-wspell"],
    "full_safe": ["arm-huff", "arm-ind", "arm-wspell"],
}

JCC_FLAGS = [
    "-C",
    "llvm-args=-x86-align-branch-boundary=32",
    "-C",
    "llvm-args=-x86-align-branch=fused+jcc+jmp",
]

ORD_REGW_PRE_HELPERS = r"""
/// Pre-copy hash of `(prefix || a)` where `prefix.len() >= 16`, bit-identical to `long_hash`.
#[cfg(feature = "arm-ind")]
#[inline(always)]
fn long_hash_plus(prefix: &[u8], a: u8) -> u64 {
    let wlen = prefix.len();
    debug_assert!(wlen >= INLINE);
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

#[cfg(feature = "arm-ind")]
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

#[cfg(feature = "arm-ind")]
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

#[cfg(feature = "arm-ind")]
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


def replace_once(text: str, old: str, new: str, label: str) -> str:
    cnt = text.count(old)
    assert cnt == 1, f"{label}: expected 1 match, found {cnt}"
    return text.replace(old, new, 1)


def copy_base_crate(dst: Path, with_placed: bool) -> None:
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir(parents=True)
    toml_lines = (ROOT / "Cargo.toml").read_text(encoding="utf-8").splitlines(keepends=True)
    kept: list[str] = []
    skip = False
    for line in toml_lines:
        stripped = line.strip()
        if stripped in ("[[example]]", "[[test]]", "[[bench]]"):
            skip = True
            continue
        if stripped.startswith("["):
            skip = False
        if not skip:
            kept.append(line)
    kept.append('\n[[bin]]\nname = "driver"\npath = "src/bin/driver.rs"\n')
    toml_text = "".join(kept)
    toml_text = replace_once(
        toml_text,
        "[features]\n",
        '[features]\narm-huff = []\narm-ind = []\narm-wspell = []\nwith-placed = ["pooled-division"]\n',
        "Cargo.toml features",
    )
    (dst / "Cargo.toml").write_text(toml_text, encoding="utf-8")
    shutil.copy2(ROOT / "Cargo.lock", dst / "Cargo.lock")
    if (ROOT / "build.rs").exists():
        shutil.copy2(ROOT / "build.rs", dst / "build.rs")
    shutil.copytree(ROOT / "src", dst / "src")
    bin_dir = dst / "src" / "bin"
    bin_dir.mkdir(exist_ok=True)
    shutil.copy2(HERE / "driver.rs", bin_dir / "driver.rs")

    if with_placed:
        mount_placed_probe(dst)


def git_show(sha: str, rel: str) -> bytes:
    return subprocess.check_output(["git", "show", f"{sha}:{rel}"], cwd=ROOT)


def mount_placed_probe(dst: Path) -> None:
    """Mount `#3486` (`67301659ea3f`) read-only from git into the staged sandbox."""
    src = dst / "src"
    mod_dir = src / "placed" / "contiguous"
    (mod_dir / "budget").mkdir(parents=True)
    (mod_dir.with_suffix(".rs")).write_bytes(git_show(PLACED_PIN, f"{PLACED_PREFIX}/linear.rs"))
    (mod_dir / "budget.rs").write_bytes(git_show(PLACED_PIN, f"{PLACED_PREFIX}/budget.rs"))
    (src / "demand_zero.rs").write_bytes(git_show(PLACED_PIN, f"{PLACED_PREFIX}/zero.rs"))

    lib_p = src / "lib.rs"
    lib_p.write_text(
        lib_p.read_text(encoding="utf-8") + '\n#[cfg(feature = "pooled-division")]\nmod demand_zero;\n',
        encoding="utf-8",
    )
    placed_p = src / "placed.rs"
    pt = placed_p.read_text(encoding="utf-8")
    for helper in ("bzip2", "text"):
        pt = replace_once(pt, f"fn {helper}(", f"pub(super) fn {helper}(", f"placed.rs {helper}")
    placed_p.write_text(pt + "\n#[doc(hidden)]\npub mod contiguous;\n", encoding="utf-8")
    cont_p = mod_dir.with_suffix(".rs")
    cont_p.write_text(cont_p.read_text(encoding="utf-8") + "\npub mod budget;\n", encoding="utf-8")


def apply_overlay(dst: Path) -> None:
    src = dst / "src"

    # 1. Constituent H (#3475 D11g): src/huff_d11g.rs + bits.rs + huff.rs + block.rs + lib.rs
    shutil.copy2(HERE / "huff_d11g.rs", src / "huff_d11g.rs")

    lib_p = src / "lib.rs"
    lib_t = lib_p.read_text(encoding="utf-8")
    lib_t = replace_once(
        lib_t,
        "mod huff;\n",
        "mod huff;\n#[cfg(feature = \"arm-huff\")]\nmod huff_d11g;\n",
        "lib.rs huff_d11g mod",
    )
    lib_p.write_text(lib_t, encoding="utf-8")

    # src/bits.rs: add Reg::refill_inbounds
    bits_p = src / "bits.rs"
    bits_t = bits_p.read_text(encoding="utf-8")
    bits_t = replace_once(
        bits_t,
        "    /// The next `n` bits (1 to 32), not consumed\n    #[inline(always)]\n    pub(crate) fn peek(&mut self, data: &[u8], n: u32) -> u32 {",
        """    #[cfg(feature = "arm-huff")]
    #[inline(always)]
    pub(crate) fn refill_inbounds(&mut self, data: &[u8]) -> bool {
        if let Some(w) = data.get(self.pos..self.pos + 8) {
            let v = u64::from_be_bytes(w.try_into().unwrap());
            self.buf |= v >> self.live;
            let take = (63 - self.live) >> 3;
            self.pos += take as usize;
            self.live += take * 8;
            true
        } else {
            false
        }
    }

    /// The next `n` bits (1 to 32), not consumed
    #[inline(always)]
    pub(crate) fn peek(&mut self, data: &[u8], n: u32) -> u32 {""",
        "bits.rs refill_inbounds",
    )
    bits_p.write_text(bits_t, encoding="utf-8")

    # src/huff.rs: quad_mode_code, build_into_gated, lut_ref, eob_sym, decode_entry_slow
    huff_p = src / "huff.rs"
    huff_t = huff_p.read_text(encoding="utf-8")
    huff_t = replace_once(
        huff_t,
        "    multi: bool,\n    alpha: i32,",
        "    pub(crate) multi: bool,\n    #[cfg(feature = \"arm-huff\")]\n    pub(crate) quad_mode_code: u8,\n    alpha: i32,",
        "huff.rs quad_mode_code field",
    )
    huff_t = replace_once(
        huff_t,
        "            multi: false,\n            alpha: 0,",
        "            multi: false,\n            #[cfg(feature = \"arm-huff\")]\n            quad_mode_code: 0,\n            alpha: 0,",
        "huff.rs quad_mode_code default",
    )
    huff_t = replace_once(
        huff_t,
        "    pub(crate) fn build_into(&mut self, lens: &[u8], build_pairs: bool, build_triples: bool) {",
        """    #[cfg(feature = "arm-huff")]
    pub(crate) fn lut_ref(&self) -> &[u32; LUT_LEN] {
        &self.lut
    }

    #[cfg(feature = "arm-huff")]
    pub(crate) fn eob_sym(&self) -> u16 {
        self.eob
    }

    #[allow(dead_code)]
    pub(crate) fn build_into(&mut self, lens: &[u8], build_pairs: bool, build_triples: bool) {
        self.build_into_ext(lens, build_pairs, build_triples, true);
    }

    pub(crate) fn build_into_ext(
        &mut self,
        lens: &[u8],
        build_pairs: bool,
        build_triples: bool,
        build_sublut: bool,
    ) {""",
        "huff.rs build_into_ext",
    )
    huff_t = replace_once(
        huff_t,
        "    fn decode_entry_slow(&self, e: u32, mut r: Reg, data: &[u8]) -> (Result<u16, ErrorKind>, Reg) {",
        "    pub(crate) fn decode_entry_slow(&self, e: u32, mut r: Reg, data: &[u8]) -> (Result<u16, ErrorKind>, Reg) {",
        "huff.rs pub(crate) decode_entry_slow",
    )
    huff_t = replace_once(
        huff_t,
        """        self.multi = build_pairs && 2 * min_l <= LUT_BITS as usize;
        self.fill_lut(min_l as u32, max_l, build_pairs);
        if build_pairs && build_triples {
            self.fill_triples(min_l as u32);
        }
    }""",
        """        self.multi = build_pairs && 2 * min_l <= LUT_BITS as usize;
        self.fill_lut(min_l as u32, max_l, build_pairs, build_sublut);
        if build_pairs && build_triples && 3 * min_l <= LUT_BITS as usize {
            self.fill_triples(min_l as u32);
        }
        #[cfg(feature = "arm-huff")]
        {
            self.quad_mode_code = if !self.multi {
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
        }
    }""",
        "huff.rs quad_mode_code compute",
    )
    huff_t = replace_once(
        huff_t,
        "    fn fill_lut(&mut self, min_len: u32, max_l: usize, build_pairs: bool) {",
        "    fn fill_lut(&mut self, min_len: u32, max_l: usize, build_pairs: bool, build_sublut: bool) {",
        "huff.rs fill_lut sig",
    )
    huff_t = replace_once(
        huff_t,
        "        self.lut[filled_to..].fill(0);\n        // Each root index",
        "        self.lut[filled_to..].fill(0);\n        if !build_sublut {\n            return;\n        }\n        // Each root index",
        "huff.rs build_sublut gate",
    )
    huff_p.write_text(huff_t, encoding="utf-8")

    # src/block.rs: group_sel tracking + per-group gating + D11g adaptive dispatch in read_item_compact_with_scratch
    blk_p = src / "block.rs"
    blk_t = blk_p.read_text(encoding="utf-8")
    blk_t = replace_once(
        blk_t,
        "struct ParsedHeader",
        "#[allow(dead_code)]\nstruct UnusedSentinel;\n#[allow(clippy::large_enum_variant)]\nstruct _IgnoreMarker;\n",
        "dummy check",
    ) if False else blk_t
    # Expose MAX_GROUPS and SymBuf to huff_d11g
    blk_t = replace_once(
        blk_t,
        "const MAX_GROUPS: usize = 6;",
        "pub(crate) const MAX_GROUPS: usize = 6;",
        "block.rs MAX_GROUPS pub(crate)",
    )
    blk_t = replace_once(
        blk_t,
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
    group_sel: &mut [u32; MAX_GROUPS],
) -> Result<(usize, u8), ErrorKind> {
    let data_len = data.len();
    let mut mtf: u64 = 0x0000_0504_0302_0100;
    let mut n_runs = 0usize;
    let mut used = 0u8;
    *group_sel = [0u32; MAX_GROUPS];""",
        "block.rs read_selectors sig",
    )
    blk_t = replace_once(
        blk_t,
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
        return Ok((n_runs, used));""",
        "block.rs read_selectors fast group_sel",
    )
    blk_t = replace_once(
        blk_t,
        """        if i < MAX_SELECTORS {
            let v = mtf_take(&mut mtf, j);
            used |= 1u8 << v;""",
        """        if i < MAX_SELECTORS {
            let v = mtf_take(&mut mtf, j);
            used |= 1u8 << v;
            group_sel[v as usize] += 1;""",
        "block.rs read_selectors slow group_sel",
    )
    blk_t = replace_once(
        blk_t,
        """        n_runs: usize,
        r: Reg,
    },""",
        """        n_runs: usize,
        #[cfg(feature = "arm-huff")]
        n_sel: usize,
        #[cfg(feature = "arm-huff")]
        use_direct_1lane: bool,
        #[cfg(feature = "arm-huff")]
        quad_modes: [crate::huff_d11g::QuadMode; MAX_GROUPS],
        r: Reg,
    },""",
        "block.rs ParsedHeader fields",
    )
    blk_t = replace_once(
        blk_t,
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
        """    let mut group_sel = [0u32; MAX_GROUPS];
    let (n_runs, used_groups) =
        match read_selectors(&mut r, data, n_groups, n_sel, &mut scratch.runs, &mut group_sel) {
            Ok(v) => v,
            Err(k) => {
                br.set(r);
                return Err(k);
            }
        };

    #[cfg(not(feature = "arm-huff"))]
    let build_pairs = n_sel >= PAIR_GATE_SEL;
    #[cfg(not(feature = "arm-huff"))]
    let build_triples = n_sel >= TRIPLE_GATE_SEL;
    #[cfg(feature = "arm-huff")]
    let mut quad_modes = [crate::huff_d11g::QuadMode::None; MAX_GROUPS];
    let mut lens = [0u8; MAX_ALPHA];
    for g in 0..n_groups {
        if let Err(k) = read_lengths(&mut r, data, &mut lens[..alpha]) {
            br.set(r);
            return Err(k);
        }
        if (used_groups >> g) & 1 != 0 {
            #[cfg(feature = "arm-huff")]
            {
                let gs = group_sel[g];
                scratch.tables[g].build_into_ext(&lens[..alpha], gs >= 16, gs >= 128, gs >= 8);
                quad_modes[g] = match scratch.tables[g].quad_mode_code {
                    1 => crate::huff_d11g::QuadMode::Fixed7x4,
                    2 => crate::huff_d11g::QuadMode::Fixed8x4,
                    _ => crate::huff_d11g::QuadMode::None,
                };
            }
            #[cfg(not(feature = "arm-huff"))]
            scratch.tables[g].build_into(&lens[..alpha], build_pairs, build_triples);
        }
    }

    #[cfg(feature = "arm-huff")]
    let use_direct_1lane = {
        let mut single_sel = 0u32;
        for g in 0..n_groups {
            if ((used_groups >> g) & 1 != 0) && !scratch.tables[g].multi {
                single_sel += group_sel[g];
            }
        }
        single_sel * 2 >= (n_sel.min(MAX_SELECTORS) as u32)
    };

    let eob = (alpha - 1) as u16;
    Ok(ParsedHeader::Block {
        crc,
        orig_ptr,
        seq_to_unseq,
        eob,
        max_len,
        n_runs,
        #[cfg(feature = "arm-huff")]
        n_sel,
        #[cfg(feature = "arm-huff")]
        use_direct_1lane,
        #[cfg(feature = "arm-huff")]
        quad_modes,
        r,
    })""",
        "block.rs read_block_header D11g",
    )
    blk_t = replace_once(
        blk_t,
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
    blk_t = replace_once(
        blk_t,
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
        """    let header = match read_block_header(br, level, scratch) {
        Ok(ParsedHeader::End(stored)) => return Ok((CompactItem::End(stored), Some(syms))),
        Ok(b @ ParsedHeader::Block { .. }) => b,
        Err(k) => return Err((k, syms)),
    };
    let ParsedHeader::Block {
        crc,
        orig_ptr,
        seq_to_unseq,
        eob,
        max_len,
        n_runs,
        #[cfg(feature = "arm-huff")]
        n_sel,
        #[cfg(feature = "arm-huff")]
        use_direct_1lane,
        #[cfg(feature = "arm-huff")]
        quad_modes,
        r,
    } = header
    else {
        unreachable!()
    };

    syms.clear();
    if syms.bytes.capacity() < MAX_SYMS {
        syms.bytes.reserve(MAX_SYMS);
    }
    let data = br.parts().0;
    #[cfg(all(feature = "arm-huff", target_arch = "x86_64"))]
    let (res, r) = if use_direct_1lane && std::arch::is_x86_feature_detected!("bmi2") {
        crate::huff_d11g::decode_runs_direct_1lane(
            &scratch.tables,
            &quad_modes,
            &scratch.runs[..n_runs],
            r,
            data,
            &mut syms,
            n_sel,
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
    };
    #[cfg(not(all(feature = "arm-huff", target_arch = "x86_64")))]
    let (res, r) = decode_runs(
        &scratch.tables,
        &scratch.runs[..n_runs],
        r,
        data,
        &mut scratch.chunk,
        &mut scratch.patches,
        &mut syms,
    );""",
        "block.rs read_item_compact_with_scratch dispatch",
    )
    blk_t = replace_once(
        blk_t,
        "let got = read_selectors(&mut ra, &data, n_groups, n_sel, &mut runs)",
        "let mut gs = [0u32; MAX_GROUPS];\n                let got = read_selectors(&mut ra, &data, n_groups, n_sel, &mut runs, &mut gs)",
        "block.rs test read_selectors call",
    )
    blk_p.write_text(blk_t, encoding="utf-8")

    # 2. Constituent I (#3487 ord_regw_pre): src/open/endpoint/out_scratch_flat.rs
    osf_p = src / "open" / "endpoint" / "out_scratch_flat.rs"
    osf_t = osf_p.read_text(encoding="utf-8")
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
    new_form = """        #[cfg(feature = "arm-ind")]
        let ordered = L::STRIDE == Narrow::STRIDE && ns > 0 && n > 0 && e.a.len() >= 4 * most + ns;
        #[cfg(not(feature = "arm-ind"))]
        let ordered = false;
        let widest = if ordered {
            #[cfg(feature = "arm-ind")]
            {
                let (nodes, w) = ordered_lists_narrow(strips_raw, image_order, n, e.a, most);
                e.nodes = nodes;
                stats.open_nodes = nodes as usize - 1;
                w
            }
            #[cfg(not(feature = "arm-ind"))]
            unreachable!()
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
            #[cfg(feature = "arm-ind")]
            e.ordered_reduce_regword(&mut remaining, &mut steps);
            #[cfg(not(feature = "arm-ind"))]
            unreachable!();
        } else {
            e.eliminate::<false>(&mut remaining, &mut steps);
        }"""
    osf_t = replace_once(osf_t, old_form, new_form, "out_scratch_flat form+reduce")

    old_seal = """                } else {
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
    new_seal = """                } else {
                    #[cfg(feature = "arm-ind")]
                    {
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
                    }
                    #[cfg(not(feature = "arm-ind"))]
                    {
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
                    }
                };"""
    osf_t = replace_once(osf_t, old_seal, new_seal, "out_scratch_flat precopy LONG dedup")
    osf_p.write_text(osf_t + "\n" + ORD_REGW_PRE_HELPERS, encoding="utf-8")

    # 3. Constituent S (#3481 W_SPELL_V4): src/open/out_tail_tour.rs
    tour_p = src / "open" / "out_tail_tour.rs"
    tour_t = tour_p.read_text(encoding="utf-8")
    tour_t = replace_once(
        tour_t,
        """        let ok = self.spell_out_u16_v2::<FLAT_LONG>(
            &path,
            &seg_head,
            &seg_tail,
            &seg_tail_len,
            back_top,
            slots,
            widths,
            long,
            n,
            out,
            links,
        );""",
        """        #[cfg(feature = "arm-wspell")]
        let ok = self.spell_out_wide_u16(
            &path,
            &seg_head,
            &seg_tail,
            &seg_tail_len,
            back_top,
            slots,
            widths,
            long,
            n,
            out,
            links,
        );
        #[cfg(not(feature = "arm-wspell"))]
        let ok = self.spell_out_u16_v2::<FLAT_LONG>(
            &path,
            &seg_head,
            &seg_tail,
            &seg_tail_len,
            back_top,
            slots,
            widths,
            long,
            n,
            out,
            links,
        );""",
        "out_tail_tour.rs wide spell hook",
    )
    wspell_code = (HERE / "wspell_v4.rs").read_text(encoding="utf-8")
    tour_p.write_text(tour_t + "\n#[cfg(feature = \"arm-wspell\")]\nmod _wspell_guard {}\n" + "\n".join(
        line for line in wspell_code.splitlines()
    ) + "\n", encoding="utf-8")


def build_arm(variant: str, arm: str, with_placed: bool, run_tests: bool) -> Path:
    feats = list(ARMS[arm])
    if with_placed:
        feats.append("with-placed")

    src_kind = "stock" if arm == "stock" else "overlay"
    suffix = "placed" if with_placed else "plain"
    src_dir = OUT_ROOT / f"src-{src_kind}-{suffix}"
    target_dir = OUT_ROOT / f"build-{variant}"
    bins_dir = OUT_ROOT / "bins"
    bins_dir.mkdir(parents=True, exist_ok=True)

    # Only restage source directory if missing (keeps Cargo fingerprints warm!)
    if not (src_dir / "Cargo.toml").exists():
        copy_base_crate(src_dir, with_placed=with_placed)
        if src_kind == "overlay":
            apply_overlay(src_dir)

    env = dict(os.environ)
    env["RUSTUP_AUTO_INSTALL"] = "0"
    if variant == "jcc32":
        env["RUSTFLAGS"] = " ".join(JCC_FLAGS)
    else:
        env.pop("RUSTFLAGS", None)

    cmd = ["cargo", "build", "--release", "--locked", "--target-dir", str(target_dir), "--bin", "driver"]
    if feats:
        cmd += ["--features", ",".join(feats)]
    print(f"[build] variant={variant} arm={arm} placed={with_placed} feats={feats}", flush=True)
    subprocess.run(cmd, cwd=src_dir, env=env, check=True)

    if run_tests:
        tcmd = ["cargo", "test", "--lib", "--release", "--locked", "--target-dir", str(target_dir)]
        if feats:
            tcmd += ["--features", ",".join(feats)]
        print(f"[test] variant={variant} arm={arm} placed={with_placed}", flush=True)
        subprocess.run(tcmd, cwd=src_dir, env=env, check=True)

    built = target_dir / "release" / "driver"
    assert built.exists(), f"missing binary {built}"
    out_bin = bins_dir / f"driver-{variant}-{arm}-{suffix}"
    shutil.copy2(built, out_bin)
    return out_bin


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--variant", choices=["default", "jcc32"], default="default")
    ap.add_argument("--arms", nargs="+", default=list(ARMS.keys()))
    ap.add_argument("--with-placed", action="store_true")
    ap.add_argument("--test", action="store_true")
    args = ap.parse_args()
    for arm in args.arms:
        if arm not in ARMS:
            sys.exit(f"unknown arm {arm}")
        p = build_arm(args.variant, arm, args.with_placed, args.test)
        print(f"BUILT\t{args.variant}\t{arm}\t{p}", flush=True)


if __name__ == "__main__":
    main()
