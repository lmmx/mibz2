#!/usr/bin/env python3
"""Build isolated zero-dispatch binaries for `bwt-interval-rle1-tilecrc-spell`.

Zero edits to repository `src/`. Copies `src/`, `Cargo.toml`, `Cargo.lock` into
`OUT_DIR/stock` (pure unpatched `S`) and `OUT_DIR/overlay` (patched with
`interval_rle.rs` and `tour_ext.rs`), then builds each arm as a separate binary.
"""
from __future__ import annotations

import os
import shutil
import subprocess
import sys
from pathlib import Path

PROBE_DIR = Path(__file__).resolve().parent
REPO_ROOT = PROBE_DIR.parents[2]
DEFAULT_OUT = Path("/tmp/bwt-rle1-peer1/build")

ARMS: dict[str, tuple[str, list[str]]] = {
    "S": ("stock", []),
    "W_SPELL": ("overlay", ["--cfg", "arm_w_spell"]),
    "E_SEP": ("overlay", ["--cfg", "arm_e_sep"]),
    "E_TILE": ("overlay", ["--cfg", "arm_e_tile"]),
    "G_CRC": ("overlay", ["--cfg", "arm_g_crc"]),
    "EW_FULL": ("overlay", ["--cfg", "arm_ew_full"]),
    "CENSUS_E": ("overlay", ["--cfg", "arm_e_tile", "--cfg", "census"]),
    "CENSUS_EW": ("overlay", ["--cfg", "arm_ew_full", "--cfg", "census"]),
    "W_SPELL_V2": ("overlay", ["--cfg", "arm_w_spell"]),
    "E_TILE_V2": ("overlay", ["--cfg", "arm_e_tile"]),
    "EW_V2": ("overlay", ["--cfg", "arm_ew_full"]),
    "CENSUS_V2": ("overlay", ["--cfg", "arm_ew_full", "--cfg", "census"]),
    "W_SPELL_V3": ("overlay", ["--cfg", "arm_w_spell"]),
    "E_TILE_V3": ("overlay", ["--cfg", "arm_e_tile"]),
    "EW_V3": ("overlay", ["--cfg", "arm_ew_full"]),
    "W_SPELL_V4": ("overlay", ["--cfg", "arm_w_spell"]),
    "EW_V4": ("overlay", ["--cfg", "arm_ew_full"]),
    "DIAG_S": ("overlay", ["--cfg", "arm_s_diag", "--cfg", "diag"]),
    "DIAG_W": ("overlay", ["--cfg", "arm_w_spell", "--cfg", "diag"]),
    "DIAG_E_TILE": ("overlay", ["--cfg", "arm_e_tile", "--cfg", "diag"]),
    "DIAG_EW": ("overlay", ["--cfg", "arm_ew_full", "--cfg", "diag"]),
}


def replace_once(text: str, old: str, new: str, label: str) -> str:
    cnt = text.count(old)
    assert cnt == 1, f"{label}: expected 1 match, found {cnt}"
    return text.replace(old, new, 1)


def copy_base_crate(dst: Path) -> None:
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir(parents=True)
    # Strip [[example]], [[test]], [[bench]] stanzas from scratch Cargo.toml
    toml_lines = (REPO_ROOT / "Cargo.toml").read_text(encoding="utf-8").splitlines(keepends=True)
    kept: list[str] = []
    skip = False
    for line in toml_lines:
        stripped = line.strip()
        if stripped.startswith("[[") and stripped in ("[[example]]", "[[test]]", "[[bench]]"):
            skip = True
            continue
        if stripped.startswith("[") and not stripped.startswith("[["):
            skip = False
        elif stripped.startswith("[[") and stripped not in ("[[example]]", "[[test]]", "[[bench]]"):
            skip = False
        if not skip:
            kept.append(line)
    (dst / "Cargo.toml").write_text("".join(kept), encoding="utf-8")
    shutil.copy2(REPO_ROOT / "Cargo.lock", dst / "Cargo.lock")
    if (REPO_ROOT / "build.rs").exists():
        shutil.copy2(REPO_ROOT / "build.rs", dst / "build.rs")
    shutil.copytree(REPO_ROOT / "src", dst / "src")
    bin_dir = dst / "src" / "bin"
    bin_dir.mkdir(exist_ok=True)
    shutil.copy2(PROBE_DIR / "driver.rs", bin_dir / "driver.rs")


def apply_overlay(dst: Path) -> None:
    # 1. Copy interval_rle.rs into src/open/
    shutil.copy2(PROBE_DIR / "interval_rle.rs", dst / "src" / "open" / "interval_rle.rs")

    # 2. Append tour_ext.rs into src/open/out_tail_tour.rs
    tour_path = dst / "src" / "open" / "out_tail_tour.rs"
    tour_text = tour_path.read_text(encoding="utf-8")
    ext_text = (PROBE_DIR / "tour_ext.rs").read_text(encoding="utf-8")
    tour_path.write_text(tour_text + "\n" + ext_text, encoding="utf-8")

    # 3. Patch src/open.rs
    open_path = dst / "src" / "open.rs"
    t = open_path.read_text(encoding="utf-8")

    t = replace_once(
        t,
        """    /// the out-tail tour's page list (`out_tail_tour`)
    #[cfg(feature = "out-scratch-flat")]
    tour: out_tail_tour::Arena,
}""",
        """    /// the out-tail tour's page list (`out_tail_tour`)
    #[cfg(feature = "out-scratch-flat")]
    tour: out_tail_tour::Arena,
    rle_meta: interval_rle::RleMeta,
}""",
        "open.rs Kernel.rle_meta",
    )

    t = replace_once(
        t,
        """    fn induced_shipped(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
        #[cfg(feature = "out-scratch-flat")] tail: &mut [u8],
    ) -> [usize; 256] {
        // `out-scratch-flat` spells on the dead tail of the block's output and falls back
        // inside itself (`induced_inline_short`), so it never returns to the cases below
        #[cfg(feature = "out-scratch-flat")]
        return self.induced_out_scratch_flat(ns, n, thin, stats, tail);""",
        """    fn induced_shipped(
        &mut self,
        ns: usize,
        n: u32,
        first: &[u32; 256],
        thin: &[u32; 256],
        stats: &mut Counts,
        #[cfg(feature = "out-scratch-flat")] tail: &mut [u8],
    ) -> [usize; 256] {
        // `out-scratch-flat` spells on the dead tail of the block's output and falls back
        // inside itself (`induced_inline_short`), so it never returns to the cases below
        #[cfg(feature = "out-scratch-flat")]
        return self.induced_out_scratch_flat(ns, n, first, thin, stats, tail);""",
        "open.rs induced_shipped sig",
    )

    t = replace_once(
        t,
        """            } else {
                self.induced_shipped(
                    ns,
                    n,
                    &thin,
                    &mut stats,
                    #[cfg(feature = "out-scratch-flat")]
                    &mut out[heads.free_offset(STRIDE)..],
                )
            }
            #[cfg(not(feature = "a6b-endpoint-redesign"))]
            self.induced_shipped(
                ns,
                n,
                &thin,
                &mut stats,
                #[cfg(feature = "out-scratch-flat")]
                &mut out[heads.free_offset(STRIDE)..],
            )""",
        """            } else {
                self.induced_shipped(
                    ns,
                    n,
                    &first,
                    &thin,
                    &mut stats,
                    #[cfg(feature = "out-scratch-flat")]
                    &mut out[heads.free_offset(STRIDE)..],
                )
            }
            #[cfg(not(feature = "a6b-endpoint-redesign"))]
            self.induced_shipped(
                ns,
                n,
                &first,
                &thin,
                &mut stats,
                #[cfg(feature = "out-scratch-flat")]
                &mut out[heads.free_offset(STRIDE)..],
            )""",
        "open.rs induced_shipped call",
    )

    t = replace_once(
        t,
        """        } else if QUEUE {
            wire_fwd_edges::<CHUNK, STRIDE>(
                out,
                &self.spill,
                heads,
                &self.bands,
                &cursors,
                bits,
                wide,
                &mut self.edges,
                &mut self.extra,
            );
        }""",
        """        } else if QUEUE {
            wire_fwd_edges::<CHUNK, STRIDE>(
                out,
                &self.spill,
                heads,
                &self.bands,
                &cursors,
                bits,
                wide,
                &mut self.edges,
                &mut self.extra,
                &mut self.rle_meta,
            );
        }""",
        "open.rs wire_fwd_edges call",
    )

    t = replace_once(
        t,
        """    /// The walk from the marked row using the constructed dictionary: the block's bytes into `out`
    fn walk(&mut self, n: usize, m: usize, mark: u32, bits: u32, out: &mut Vec<u8>) {
        #[cfg(feature = "out-scratch-flat")]
        if self.tour.try_walk(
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
        """    /// The walk from the marked row using the constructed dictionary: the block's bytes into `out`
    fn walk(&mut self, n: usize, m: usize, mark: u32, bits: u32, out: &mut Vec<u8>) {
        #[cfg(all(feature = "out-scratch-flat", any(arm_g_crc, arm_e_sep, arm_e_tile, arm_ew_full)))]
        if interval_rle::try_pre_tour_rle1(self, n, m, mark, bits, out) {
            return;
        }
        #[cfg(all(feature = "out-scratch-flat", any(arm_w_spell, arm_s_diag)))]
        {
            let mut local = interval_rle::CensusStats::default();
            let wide_spell = cfg!(arm_w_spell);
            if self.tour.try_walk_ext(
                &mut self.edges[..m],
                self.predecessor.is_none() && self.extra.is_empty(),
                mark,
                bits,
                &self.inline16,
                &self.lens,
                &self.spelling,
                n,
                out,
                false,
                wide_spell,
                crate::Kernels::scalar(),
                &mut local,
            ).is_some() {
                if cfg!(any(census, diag)) {
                    local.blocks_ok = 1;
                    interval_rle::merge_census(&local);
                }
                return;
            }
        }
        #[cfg(feature = "out-scratch-flat")]
        if self.tour.try_walk(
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
        "open.rs Kernel::walk",
    )

    t = replace_once(
        t,
        """fn wire_fwd_edges<const CHUNK: usize, const STRIDE: usize>(
    out: &[u8],
    spill: &outq::Spill,
    heads: &outq::Heads,
    bands: &[Band],
    cursors: &[usize; 256],
    bits: u32,
    wide: bool,
    edges: &mut [u32],
    extra: &mut [u32],
) {
    let mut k = 0;
    for a in 0..256 {
        let end = cursors.get(a + 1).copied().unwrap_or(bands.len());
        let bslice = &bands[cursors[a]..end];
        if bslice.is_empty() {
            continue;
        }
        let mut queue = outq::ReaderOf::<CHUNK, STRIDE>::new(out, spill, heads, a);
        for &b in bslice {
            let bend = b.end();
            let span = (bend - k) as usize;
            let dst = b.dst() as usize;
            let bcode = b.code();
            let pack = if wide { 0 } else { bcode << bits };
            if wide {
                extra[dst..dst + span].fill(bcode);
            }
            queue.wire(&mut edges[dst..dst + span], pack);
            k = bend;
        }
    }
}""",
        """fn wire_fwd_edges<const CHUNK: usize, const STRIDE: usize>(
    out: &[u8],
    spill: &outq::Spill,
    heads: &outq::Heads,
    bands: &[Band],
    cursors: &[usize; 256],
    bits: u32,
    wide: bool,
    edges: &mut [u32],
    extra: &mut [u32],
    rle_meta: &mut interval_rle::RleMeta,
) {
    let collect_aa = (cfg!(any(arm_e_sep, arm_e_tile, arm_ew_full))
        || (cfg!(arm_g_crc) && interval_rle::is_training()))
        && rle_meta.valid
        && !wide;
    let mask = (1u32 << bits) - 1;
    let mut k = 0;
    for a in 0..256 {
        if collect_aa {
            rle_meta.aa_band_starts[a] = rle_meta.aa_bands.len() as u32;
        }
        let end = cursors.get(a + 1).copied().unwrap_or(bands.len());
        let bslice = &bands[cursors[a]..end];
        if bslice.is_empty() {
            continue;
        }
        let mut queue = outq::ReaderOf::<CHUNK, STRIDE>::new(out, spill, heads, a);
        let lo1 = rle_meta.ret_start[a];
        let hi1 = rle_meta.ret_start[a + 1];
        for &b in bslice {
            let bend = b.end();
            let span = (bend - k) as usize;
            let dst = b.dst() as usize;
            let bcode = b.code();
            let pack = if wide { 0 } else { bcode << bits };
            if wide {
                extra[dst..dst + span].fill(bcode);
            }
            queue.wire(&mut edges[dst..dst + span], pack);
            if collect_aa && lo1 < hi1 {
                let y_first = edges[dst] & mask;
                let y_last = edges[dst + span - 1] & mask;
                if y_last >= lo1 && y_first < hi1 {
                    rle_meta.aa_bands.push(interval_rle::AaBand {
                        dst: dst as u32,
                        span: span as u32,
                        y_first,
                        y_last,
                    });
                }
            }
            k = bend;
        }
    }
    if collect_aa {
        rle_meta.aa_band_starts[256] = rle_meta.aa_bands.len() as u32;
    }
}""",
        "open.rs wire_fwd_edges body",
    )

    t = replace_once(
        t,
        "mod endpoint;\nmod lanes;",
        "mod endpoint;\npub(crate) mod interval_rle;\nmod lanes;",
        "open.rs mod interval_rle",
    )
    open_path.write_text(t, encoding="utf-8")

    # 4. Patch src/open/endpoint/out_scratch_flat.rs
    osf_path = dst / "src" / "open" / "endpoint" / "out_scratch_flat.rs"
    o = osf_path.read_text(encoding="utf-8")

    o = replace_once(
        o,
        """    pub(in crate::open) fn induced_out_scratch_flat(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
        scratch_out: &mut [u8],
    ) -> [usize; 256] {
        let most = Self::nodes_most(ns);
        let res = if self.wide(ns) {
            self.induced_out_scratch_flat_with::<Wide>(ns, n, thin, stats, most, scratch_out)
        } else {
            self.induced_out_scratch_flat_with::<Narrow>(ns, n, thin, stats, most, scratch_out)
        };
        match res {
            Some(cursors) => cursors,
            None => {
                self.bands.clear();
                self.spelling.clear();
                self.induced_inline_short(ns, n, thin, stats)
            }
        }
    }

    fn induced_out_scratch_flat_with<L: Links>(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
        most: usize,
        scratch_out: &mut [u8],
    ) -> Option<[usize; 256]> {
        let tape = FlatSlice::create(scratch_out)?;
        let Kernel {
            bands,
            spelling,
            edges,
            inline16,
            lens,
            ..
        } = self;""",
        """    pub(in crate::open) fn induced_out_scratch_flat(
        &mut self,
        ns: usize,
        n: u32,
        first: &[u32; 256],
        thin: &[u32; 256],
        stats: &mut Counts,
        scratch_out: &mut [u8],
    ) -> [usize; 256] {
        self.rle_meta.reset();
        let most = Self::nodes_most(ns);
        let res = if self.wide(ns) {
            self.induced_out_scratch_flat_with::<Wide>(ns, n, first, thin, stats, most, scratch_out)
        } else {
            self.induced_out_scratch_flat_with::<Narrow>(ns, n, first, thin, stats, most, scratch_out)
        };
        match res {
            Some(cursors) => cursors,
            None => {
                self.rle_meta.reset();
                self.bands.clear();
                self.spelling.clear();
                self.induced_inline_short(ns, n, thin, stats)
            }
        }
    }

    fn induced_out_scratch_flat_with<L: Links>(
        &mut self,
        ns: usize,
        n: u32,
        first: &[u32; 256],
        thin: &[u32; 256],
        stats: &mut Counts,
        most: usize,
        scratch_out: &mut [u8],
    ) -> Option<[usize; 256]> {
        let tape = FlatSlice::create(scratch_out)?;
        let Kernel {
            bands,
            spelling,
            edges,
            inline16,
            lens,
            rle_meta,
            ..
        } = self;
        let collect_meta = cfg!(any(arm_e_sep, arm_e_tile, arm_ew_full))
            || (cfg!(arm_g_crc) && super::super::interval_rle::is_training());""",
        "osf.rs sig",
    )

    o = replace_once(
        o,
        """        for i in 0..ns {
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
        }""",
        """        for i in 0..ns {
            let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
            e.node(s.width, flat_atom(s.byte));
            widest = widest.max(s.width);
        }
        let (mut terminals, mut order) = ([(0, 0); 2], [(0, 0); 2]);
        let mut x = 0u32;
        let mut cum_ret = 0u32;
        let mut fb = 0usize;
        for i in 0..ns {
            let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
            if x < s.from {
                if collect_meta {
                    while fb < 256 && first[fb] <= x {
                        rle_meta.ret_start[fb] = cum_ret;
                        fb += 1;
                    }
                    while fb < 256 && first[fb] < s.from {
                        rle_meta.ret_start[fb] = cum_ret + (first[fb] - x);
                        fb += 1;
                    }
                    cum_ret += s.from - x;
                }
                widest = widest.max(s.from - x);
                let id = e.node(s.from - x, 0);
                e.append_to(&mut order[0], id, 0);
                e.append_to(&mut terminals[1], id, 1);
            }
            e.append_to(&mut order[0], i as u32 + 1, 0);
            x = s.from + s.width;
        }
        if x < n {
            if collect_meta {
                while fb < 256 && first[fb] <= x {
                    rle_meta.ret_start[fb] = cum_ret;
                    fb += 1;
                }
                while fb < 256 && first[fb] < n {
                    rle_meta.ret_start[fb] = cum_ret + (first[fb] - x);
                    fb += 1;
                }
                cum_ret += n - x;
            }
            widest = widest.max(n - x);
            let id = e.node(n - x, 0);
            e.append_to(&mut order[0], id, 0);
            e.append_to(&mut terminals[1], id, 1);
        }
        if collect_meta {
            while fb <= 256 {
                rle_meta.ret_start[fb] = cum_ret;
                fb += 1;
            }
        }""",
        "osf.rs side-0 ret_start",
    )

    o = replace_once(
        o,
        """                let (p, wlen) = tape.get(node_word);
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
                };""",
        """                let (p, wlen) = tape.get(node_word);
                if collect_meta {
                    rle_meta.raw_mass += (width as usize) * (wlen + 1);
                }
                let code = if wlen == 0 {
                    a as u32
                } else if wlen < INLINE {
                    let mut arr = tape.short_array(p);
                    arr[wlen] = a as u8;
                    let code = lens.len() as u32;
                    if collect_meta {
                        let ab = a as u8;
                        if arr[wlen - 1] == ab {
                            let mut max_j = 2u8;
                            if wlen >= 2 && arr[wlen - 2] == ab {
                                max_j = 3;
                                if wlen >= 3 && arr[wlen - 3] == ab {
                                    max_j = 4;
                                }
                            }
                            rle_meta.suffix_bands.push(super::super::interval_rle::SuffixBand {
                                dst,
                                span: width,
                                a: ab,
                                max_j,
                            });
                        }
                        if wlen >= 4 {
                            if cfg!(census) {
                                let mut c = super::super::interval_rle::CensusStats::default();
                                c.short_swar_checked = 1;
                                super::super::interval_rle::merge_census(&c);
                            }
                            if super::super::interval_rle::swar_u128_has_interior_quartet(arr, wlen + 1) {
                                rle_meta.interior_bands.push(super::super::interval_rle::InteriorBand {
                                    dst,
                                    span: width,
                                    code,
                                });
                            }
                        }
                    }
                    inline16.push(arr);
                    lens.push((wlen + 1) as u8);
                    code
                } else {
                    let start = spelling.len();
                    spelling.extend_from_slice(tape.bytes(p, wlen));
                    spelling.push(a as u8);
                    let (code, long_flags) = if !long_table.is_empty() {
                        let bytes = &spelling[start..];
                        let idx = long_hash(bytes) as usize & (LONG_TABLE - 1);
                        let old_raw = long_table[idx];
                        let old = (old_raw & 0xFFFF) as usize;
                        if old != 0
                            && lens[old] == LONG
                            && super::super::long_word(&inline16[old], spelling) == bytes
                        {
                            spelling.truncate(start);
                            if cfg!(census) && collect_meta {
                                let mut c = super::super::interval_rle::CensusStats::default();
                                c.long_dedup_hits = 1;
                                super::super::interval_rle::merge_census(&c);
                            }
                            (old as u32, (old_raw >> 16) as u8)
                        } else {
                            let flags = if collect_meta {
                                if cfg!(census) {
                                    let mut c = super::super::interval_rle::CensusStats::default();
                                    c.long_unique_scanned = 1;
                                    c.long_unique_bytes = bytes.len();
                                    super::super::interval_rle::merge_census(&c);
                                }
                                super::super::interval_rle::scan_long_word_flags(bytes)
                            } else {
                                0
                            };
                            let code = lens.len() as u32;
                            inline16
                                .push(super::super::long_slot(start as u32, spelling.len() as u32));
                            lens.push(LONG);
                            if code < 65_536 {
                                long_table[idx] = (u32::from(flags) << 16) | code;
                            }
                            (code, flags)
                        }
                    } else {
                        let flags = if collect_meta {
                            let bytes = &spelling[start..];
                            super::super::interval_rle::scan_long_word_flags(bytes)
                        } else {
                            0
                        };
                        let code = lens.len() as u32;
                        inline16.push(super::super::long_slot(start as u32, spelling.len() as u32));
                        lens.push(LONG);
                        (code, flags)
                    };
                    if collect_meta {
                        let suff = long_flags & 7;
                        if suff >= 2 {
                            rle_meta.suffix_bands.push(super::super::interval_rle::SuffixBand {
                                dst,
                                span: width,
                                a: a as u8,
                                max_j: suff,
                            });
                        }
                        if (long_flags >> 3) != 0 {
                            rle_meta.interior_bands.push(super::super::interval_rle::InteriorBand {
                                dst,
                                span: width,
                                code,
                            });
                        }
                    }
                    code
                };""",
        "osf.rs seal metadata",
    )

    o = replace_once(
        o,
        "        assert_eq!(id, 0);\n\n        Some(cursors)",
        "        assert_eq!(id, 0);\n        if collect_meta || cfg!(arm_g_crc) {\n            rle_meta.valid = true;\n        }\n\n        Some(cursors)",
        "osf.rs mark valid",
    )
    osf_path.write_text(o, encoding="utf-8")

    # 5. Patch src/lib.rs (decode_owned + decode_block_compact + driver helpers)
    lib_path = dst / "src" / "lib.rs"
    l = lib_path.read_text(encoding="utf-8")

    old_dbc = """        let done = s.inverse.invert_runs(&s.runs, n, b.orig_ptr, &mut s.ll, k);
        #[cfg(feature = "trace")]
        trace::mark(trace::Kind::InvertEnd, trace::NONE);
        if done {
            #[cfg(any(test, feature = "trace"))]
            s.record_allocation(
                if s.inverse.took_cells() {
                    trace::OutputRoute::Cells
                } else {
                    trace::OutputRoute::Runs
                },
                n,
                b.max_len,
                k,
            );
            return finish(&s.ll, b.crc, k, out);
        }"""
    assert l.count(old_dbc) == 2, f"lib.rs decode_block(_compact): expected 2 matches, found {l.count(old_dbc)}"
    l = l.replace(
        old_dbc,
        """        #[cfg(any(arm_g_crc, arm_e_sep, arm_e_tile, arm_ew_full))]
        open::interval_rle::begin_block(b.crc, n, b.orig_ptr, k);
        let done = s.inverse.invert_runs(&s.runs, n, b.orig_ptr, &mut s.ll, k);
        #[cfg(feature = "trace")]
        trace::mark(trace::Kind::InvertEnd, trace::NONE);
        if done {
            #[cfg(any(arm_g_crc, arm_e_sep, arm_e_tile, arm_ew_full))]
            if let Some(crc_opt) = open::interval_rle::take_result() {
                let t_post = if cfg!(diag) { Some(std::time::Instant::now()) } else { None };
                let computed = crc_opt.unwrap_or_else(|| crc::crc32(&s.ll, k));
                if let Some(t) = t_post {
                    let mut st = open::interval_rle::CensusStats::default();
                    st.ns_post_rle_crc = t.elapsed().as_nanos() as u64;
                    open::interval_rle::merge_census(&st);
                }
                if computed != b.crc {
                    return Err(ErrorKind::BlockCrc {
                        stored: b.crc,
                        computed,
                    });
                }
                out.extend_from_slice(&s.ll);
                return Ok(b.crc);
            }
            #[cfg(any(test, feature = "trace"))]
            s.record_allocation(
                if s.inverse.took_cells() {
                    trace::OutputRoute::Cells
                } else {
                    trace::OutputRoute::Runs
                },
                n,
                b.max_len,
                k,
            );
            let t_post = if cfg!(diag) { Some(std::time::Instant::now()) } else { None };
            let res = finish(&s.ll, b.crc, k, out);
            if let Some(t) = t_post {
                let mut st = open::interval_rle::CensusStats::default();
                st.ns_post_rle_crc = t.elapsed().as_nanos() as u64;
                open::interval_rle::merge_census(&st);
            }
            return res;
        }
        #[cfg(any(arm_g_crc, arm_e_sep, arm_e_tile, arm_ew_full))]
        let _ = open::interval_rle::take_result();""",
    )

    l = replace_once(
        l,
        """        let done = s.inverse.invert_runs(&s.runs, n, orig_ptr, &mut out, k);
        #[cfg(feature = "trace")]
        trace::mark(trace::Kind::InvertEnd, trace::NONE);
        if !done {
            debug_assert!(false, "the run records don't tile the block");
            return Err(ErrorKind::Internal(
                "the run records don't tile the block".into(),
            ));
        }""",
        """        #[cfg(any(arm_g_crc, arm_e_sep, arm_e_tile, arm_ew_full))]
        open::interval_rle::begin_block(crc, n, orig_ptr, k);
        let done = s.inverse.invert_runs(&s.runs, n, orig_ptr, &mut out, k);
        #[cfg(feature = "trace")]
        trace::mark(trace::Kind::InvertEnd, trace::NONE);
        if !done {
            #[cfg(any(arm_g_crc, arm_e_sep, arm_e_tile, arm_ew_full))]
            let _ = open::interval_rle::take_result();
            debug_assert!(false, "the run records don't tile the block");
            return Err(ErrorKind::Internal(
                "the run records don't tile the block".into(),
            ));
        }""",
        "lib.rs decode_owned begin_block",
    )

    l = replace_once(
        l,
        """        let computed = rle::unrle_in_place(&mut out, &mut s.rle_runs, &mut s.ll, k);""",
        """        let computed = {
            #[cfg(any(arm_g_crc, arm_e_sep, arm_e_tile, arm_ew_full))]
            let done_rle = open::interval_rle::take_result();
            #[cfg(not(any(arm_g_crc, arm_e_sep, arm_e_tile, arm_ew_full)))]
            let done_rle: Option<Option<u32>> = None;
            let t_post = if cfg!(diag) { Some(std::time::Instant::now()) } else { None };
            let r = if let Some(crc_opt) = done_rle {
                Ok(crc_opt.unwrap_or_else(|| crc::crc32(&out, k)))
            } else {
                rle::unrle_in_place(&mut out, &mut s.rle_runs, &mut s.ll, k)
            };
            if let Some(t) = t_post {
                let mut st = open::interval_rle::CensusStats::default();
                st.ns_post_rle_crc = t.elapsed().as_nanos() as u64;
                open::interval_rle::merge_census(&st);
            }
            r
        };""",
        "lib.rs decode_owned take_result",
    )

    l += """
#[doc(hidden)]
pub fn open_rle_begin_oracle_train() {
    open::interval_rle::begin_oracle_train();
}

#[doc(hidden)]
pub fn open_rle_freeze_oracle() -> (usize, usize) {
    open::interval_rle::freeze_oracle()
}

#[doc(hidden)]
pub fn open_rle_reset_census() {
    open::interval_rle::reset_census();
}

#[doc(hidden)]
pub fn open_rle_take_census() -> open::interval_rle::CensusStats {
    open::interval_rle::take_census()
}
"""
    lib_path.write_text(l, encoding="utf-8")


def build_arm(out_dir: Path, arm: str) -> Path:
    kind, cfgs = ARMS[arm]
    crate_dir = out_dir / kind
    target_dir = out_dir / "target" / arm
    bin_dir = out_dir / "bin"
    bin_dir.mkdir(parents=True, exist_ok=True)
    rustflags = [
        "--cap-lints=allow",
    ] + cfgs
    env = os.environ.copy()
    env["RUSTUP_AUTO_INSTALL"] = "0"
    env["CARGO_PROFILE_RELEASE_LTO"] = "fat"
    env["CARGO_PROFILE_RELEASE_CODEGEN_UNITS"] = "1"
    env["CARGO_PROFILE_RELEASE_OPT_LEVEL"] = "3"
    env["RUSTFLAGS"] = " ".join(rustflags)
    cmd = [
        "cargo",
        "build",
        "--release",
        "--features",
        "pooled-division",
        "--bin",
        "driver",
        "--target-dir",
        str(target_dir),
    ]
    print(f"[build] {arm} ({kind}) flags={cfgs}", flush=True)
    subprocess.run(cmd, cwd=crate_dir, env=env, check=True)
    dst = bin_dir / arm
    shutil.copy2(target_dir / "release" / "driver", dst)
    return dst


def main() -> None:
    out_dir = DEFAULT_OUT
    selected = sys.argv[1:] if len(sys.argv) > 1 else ["S", "W_SPELL", "E_SEP", "E_TILE", "G_CRC", "EW_FULL", "CENSUS_E", "CENSUS_EW"]
    need_stock = any(ARMS[a][0] == "stock" for a in selected)
    need_overlay = any(ARMS[a][0] == "overlay" for a in selected)
    if need_stock:
        copy_base_crate(out_dir / "stock")
    if need_overlay:
        copy_base_crate(out_dir / "overlay")
        apply_overlay(out_dir / "overlay")
    for arm in selected:
        p = build_arm(out_dir, arm)
        print(f"[ok] {arm} -> {p}", flush=True)


if __name__ == "__main__":
    main()
