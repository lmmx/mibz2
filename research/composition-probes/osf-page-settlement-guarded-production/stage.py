#!/usr/bin/env python3
"""Stage any of the 4 factorial arms (`stock`, `settle`, `selfdesc`, `composed`) under `target/`.

Zero edits to repository `src/`, `Cargo.toml`, or `Cargo.lock`: every staged crate is a clean
export of `HEAD` (or working-tree probe files when `--local` is passed during development) plus
exact, auditable, `#![forbid(unsafe_code)]` patches.
"""

from __future__ import annotations

import argparse
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
PROBE = HERE.relative_to(ROOT)

INPUTS = (
    "Cargo.toml",
    "Cargo.lock",
    "rust-toolchain.toml",
    "README.md",
    "src",
    "examples",
    "tests",
    "benches",
    "research/composition-probes/cycle-tape-emitter-i9/src",
)

ARMS = {
    "stock": (),
    "settle": ("osf-page-settle",),
    "selfdesc": ("selfdesc16",),
    "composed": ("osf-page-settle", "selfdesc16"),
}


def replace_once(text: str, old: str, new: str, label: str) -> str:
    n = text.count(old)
    if n != 1:
        raise RuntimeError(f"{label}: expected 1 match, found {n}")
    return text.replace(old, new, 1)


def apply_patches_exact(dest: Path, probe: Path, features: tuple[str, ...]) -> None:
    if not features:
        return

    use_settle = "osf-page-settle" in features
    use_selfdesc = "selfdesc16" in features

    # 1. Cargo.toml
    cargo_p = dest / "Cargo.toml"
    cargo = cargo_p.read_text(encoding="utf-8")
    cargo = replace_once(
        cargo,
        'default = ["out-scratch-flat"]',
        'default = ["out-scratch-flat", ' + ", ".join(f'"{f}"' for f in features) + "]",
        "Cargo.toml default features",
    )
    cargo = replace_once(
        cargo,
        "out-scratch-flat = []",
        "out-scratch-flat = []\nosf-page-settle = []\nselfdesc16 = []",
        "Cargo.toml feature declarations",
    )
    cargo_p.write_text(cargo, encoding="utf-8")

    # 2. Copy modules.
    if use_settle:
        shutil.copyfile(probe / "page_cursor.rs", dest / "src/page_cursor.rs")
        shutil.copyfile(probe / "live_stock.rs", dest / "src/open/live_stock.rs")
    if use_selfdesc:
        shutil.copyfile(probe / "selfdesc16.rs", dest / "src/open/selfdesc16.rs")

    # 3. src/rle.rs
    if use_settle:
        rle_p = dest / "src/rle.rs"
        rle = rle_p.read_text(encoding="utf-8")
        rle = replace_once(
            rle,
            "fn find_runs(rle: &[u8], runs: &mut Vec<Run>, k: Kernels) -> Result<(), ErrorKind> {",
            "pub(crate) fn find_runs(rle: &[u8], runs: &mut Vec<Run>, k: Kernels) -> Result<(), ErrorKind> {",
            "src/rle.rs find_runs",
        )
        rle_p.write_text(rle, encoding="utf-8")

    # 4. src/bwt.rs
    if use_settle:
        bwt_p = dest / "src/bwt.rs"
        bwt = bwt_p.read_text(encoding="utf-8")
        bwt = replace_once(
            bwt,
            """    fn invert_runs(
        &mut self,
        r: &crate::runs::Runs,
        n: usize,
        orig_ptr: u32,
        out: &mut Vec<u8>,
        k: crate::Kernels,
    ) -> bool {
        let _ = (r, n, orig_ptr, out, k);
        unreachable!("invert_runs on a kernel that doesn't read runs");
    }
}""",
            """    fn invert_runs(
        &mut self,
        r: &crate::runs::Runs,
        n: usize,
        orig_ptr: u32,
        out: &mut Vec<u8>,
        k: crate::Kernels,
    ) -> bool {
        let _ = (r, n, orig_ptr, out, k);
        unreachable!("invert_runs on a kernel that doesn't read runs");
    }

    #[cfg(feature = "osf-page-settle")]
    fn invert_runs_settled(
        &mut self,
        r: &crate::runs::Runs,
        n: usize,
        orig_ptr: u32,
        out: &mut Vec<u8>,
        _rle_runs: &mut Vec<crate::rle::Run>,
        k: crate::Kernels,
    ) -> InvertOutcome {
        if self.invert_runs(r, n, orig_ptr, out, k) {
            InvertOutcome::Raw
        } else {
            InvertOutcome::Failed
        }
    }
}

#[cfg(feature = "osf-page-settle")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InvertOutcome {
    Failed,
    Raw,
    Settled(u32),
}""",
            "src/bwt.rs invert_runs_settled",
        )
        bwt_p.write_text(bwt, encoding="utf-8")

    # 5. src/lib.rs
    if use_settle:
        lib_p = dest / "src/lib.rs"
        lib = lib_p.read_text(encoding="utf-8")
        lib = replace_once(
            lib,
            "pub mod rle;",
            'pub mod rle;\n#[cfg(feature = "osf-page-settle")]\npub(crate) mod page_cursor;',
            "src/lib.rs mod page_cursor",
        )
        lib = replace_once(
            lib,
            "        let done = s.inverse.invert_runs(&s.runs, n, orig_ptr, &mut out, k);",
            """        #[cfg(feature = "osf-page-settle")]
        let (done, settled_crc) = {
            let use_settle = {
                #[cfg(feature = "ideal-rle1")]
                {
                    ideal::rle1::mode() == ideal::Mode::Off
                }
                #[cfg(not(feature = "ideal-rle1"))]
                {
                    true
                }
            };
            if use_settle {
                match s.inverse.invert_runs_settled(
                    &s.runs,
                    n,
                    orig_ptr,
                    &mut out,
                    &mut s.rle_runs,
                    k,
                ) {
                    bwt::InvertOutcome::Failed => (false, None),
                    bwt::InvertOutcome::Raw => (true, None),
                    bwt::InvertOutcome::Settled(sum) => (true, Some(sum)),
                }
            } else {
                (s.inverse.invert_runs(&s.runs, n, orig_ptr, &mut out, k), None)
            }
        };
        #[cfg(not(feature = "osf-page-settle"))]
        let (done, settled_crc): (bool, Option<u32>) =
            (s.inverse.invert_runs(&s.runs, n, orig_ptr, &mut out, k), None);""",
            "src/lib.rs decode_owned invert_runs_settled",
        )
        lib = replace_once(
            lib,
            "        let computed = rle::unrle_in_place(&mut out, &mut s.rle_runs, &mut s.ll, k);",
            """        let computed = match settled_crc {
            Some(sum) => Ok(sum),
            None => rle::unrle_in_place(&mut out, &mut s.rle_runs, &mut s.ll, k),
        };""",
            "src/lib.rs decode_owned settled_crc",
        )
        lib_p.write_text(lib, encoding="utf-8")

    # 6. src/open/out_tail_tour.rs
    tour_p = dest / "src/open/out_tail_tour.rs"
    tour = tour_p.read_text(encoding="utf-8")
    if use_settle:
        tour = replace_once(
            tour,
            "const NONE_PAGE: u16 = u16::MAX;",
            """const NONE_PAGE: u16 = u16::MAX;

#[cfg(feature = "osf-page-settle")]
include!("live_stock.rs");

#[cfg(feature = "osf-page-settle")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TourOutcome {
    Declined,
    Settled(u32),
    Retry,
}""",
            "out_tail_tour.rs header",
        )

    methods = []
    if use_settle:
        methods.append(
            """
    #[cfg(feature = "osf-page-settle")]
    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub(super) fn try_walk_settled(
        &mut self,
        links: &mut [u32],
        eligible: bool,
        root: u32,
        bits: u32,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        size: usize,
        out: &mut Vec<u8>,
        rle_runs: &mut Vec<crate::rle::Run>,
        k: crate::Kernels,
    ) -> TourOutcome {
        if !eligible {
            return TourOutcome::Declined;
        }
        let m = links.len();
        if !(N..=900_000).contains(&m) || root as usize >= m || !(1..=20).contains(&bits) {
            return TourOutcome::Declined;
        }
        let stop = (u32::MAX >> bits).min(u16::MAX as u32);
        if widths.len() > stop as usize || m > (1usize << bits) {
            return TourOutcome::Declined;
        }
        let max_pages = m / PAGE_CODES + N + 2;
        if max_pages >= usize::from(NONE_PAGE) || max_pages * U16_PAGE_BYTES > size {
            return TourOutcome::Declined;
        }
        if out.len() < size + INLINE {
            out.resize(size + INLINE, 0);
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
            size,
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
            return TourOutcome::Declined;
        };
        let tape_bytes = num_pages * U16_PAGE_BYTES;
        let back_top = size - tape_bytes;
        let mut cursor = crate::page_cursor::Cursor::new(k, rle_runs);
        match self.live_out_u16_v2::<false>(
            &mut cursor,
            &path,
            &seg_head,
            &seg_tail,
            &seg_tail_len,
            back_top,
            slots,
            widths,
            long,
            size,
            out,
            links,
        ) {
            Some(crc) => TourOutcome::Settled(crc),
            None => TourOutcome::Retry,
        }
    }
"""
        )

    if use_selfdesc:
        methods.append(
            """
    #[cfg(feature = "selfdesc16")]
    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub(super) fn try_walk_selfdesc(
        &mut self,
        links: &mut [u32],
        eligible: bool,
        root: u32,
        bits: u32,
        sd: &super::selfdesc16::SelfDesc16,
        long: &[u8],
        size: usize,
        out: &mut Vec<u8>,
    ) -> bool {
        if !eligible {
            return false;
        }
        let m = links.len();
        if !(N..=900_000).contains(&m) || root as usize >= m || !(1..=20).contains(&bits) {
            return false;
        }
        let stop = (u32::MAX >> bits).min(u16::MAX as u32);
        if sd.total_codes > stop as usize || m > (1usize << bits) {
            return false;
        }
        let max_pages = m / PAGE_CODES + N + 2;
        if max_pages >= usize::from(NONE_PAGE) || max_pages * U16_PAGE_BYTES > size {
            return false;
        }
        if out.len() < size + INLINE {
            out.resize(size + INLINE, 0);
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
            size,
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
        let back_top = size - tape_bytes;
        super::selfdesc16::spell_selfdesc16_raw::<N, PAGE_CODES>(
            &self.next_page,
            &path,
            &seg_head,
            &seg_tail,
            &seg_tail_len,
            back_top,
            sd,
            long,
            size,
            out,
            links,
        )
    }
"""
        )

    if use_settle and use_selfdesc:
        methods.append(
            """
    #[cfg(all(feature = "osf-page-settle", feature = "selfdesc16"))]
    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub(super) fn try_walk_selfdesc_settled(
        &mut self,
        links: &mut [u32],
        eligible: bool,
        root: u32,
        bits: u32,
        sd: &super::selfdesc16::SelfDesc16,
        long: &[u8],
        size: usize,
        out: &mut Vec<u8>,
        rle_runs: &mut Vec<crate::rle::Run>,
        k: crate::Kernels,
    ) -> TourOutcome {
        if !eligible {
            return TourOutcome::Declined;
        }
        let m = links.len();
        if !(N..=900_000).contains(&m) || root as usize >= m || !(1..=20).contains(&bits) {
            return TourOutcome::Declined;
        }
        let stop = (u32::MAX >> bits).min(u16::MAX as u32);
        if sd.total_codes > stop as usize || m > (1usize << bits) {
            return TourOutcome::Declined;
        }
        let max_pages = m / PAGE_CODES + N + 2;
        if max_pages >= usize::from(NONE_PAGE) || max_pages * U16_PAGE_BYTES > size {
            return TourOutcome::Declined;
        }
        if out.len() < size + INLINE {
            out.resize(size + INLINE, 0);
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
            size,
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
            return TourOutcome::Declined;
        };
        let tape_bytes = num_pages * U16_PAGE_BYTES;
        let back_top = size - tape_bytes;
        let mut cursor = crate::page_cursor::Cursor::new(k, rle_runs);
        match super::selfdesc16::spell_selfdesc16_settled::<N, PAGE_CODES>(
            &mut cursor,
            &self.next_page,
            &path,
            &seg_head,
            &seg_tail,
            &seg_tail_len,
            back_top,
            sd,
            long,
            size,
            out,
            links,
        ) {
            Some(crc) => TourOutcome::Settled(crc),
            None => TourOutcome::Retry,
        }
    }
"""
        )

    tour = replace_once(
        tour,
        "        eligible\n            && self.try_walk_out_u16_v2::<false>(links, root, bits, slots, widths, long, size, out)\n    }",
        "        eligible\n            && self.try_walk_out_u16_v2::<false>(links, root, bits, slots, widths, long, size, out)\n    }\n"
        + "\n".join(methods),
        "out_tail_tour.rs methods",
    )
    tour_p.write_text(tour, encoding="utf-8")

    # 7. src/open/endpoint/out_scratch_flat.rs: populate SelfDesc16 directly at seal time.
    if use_selfdesc:
        osf_p = dest / "src/open/endpoint/out_scratch_flat.rs"
        osf = osf_p.read_text(encoding="utf-8")
        osf = replace_once(
            osf,
            """        let tape = FlatSlice::create(scratch_out)?;
        let Kernel {
            bands,
            spelling,
            edges,
            inline16,
            lens,
            ..
        } = self;""",
            """        let tape = FlatSlice::create(scratch_out)?;
        let Kernel {
            bands,
            spelling,
            edges,
            selfdesc,
            ..
        } = self;""",
            "out_scratch_flat.rs induced_out_scratch_flat_with destructure",
        )
        osf = replace_once(
            osf,
            """        begin_inline_reset(if n >= 65_536 { 2048 } else { 0 }, inline16, lens);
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

        Some(cursors)""",
            """        use super::super::selfdesc16::TAG_LONG;
        selfdesc.reset_for_block();
        let slot16 = &mut selfdesc.slot16;
        let long_spans = &mut selfdesc.long_spans;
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
                } else if wlen < INLINE - 1 {
                    let mut arr = tape.short_array(p);
                    arr[wlen] = a as u8;
                    arr[15] = (wlen + 1) as u8;
                    let code = slot16.len() as u32;
                    slot16.push(arr);
                    code
                } else {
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

        let cut_long = slot16.len();
        let total_codes = cut_long + long_spans.len();
        for b in bands.iter_mut() {
            let c = b.code();
            if c >= TAG_LONG {
                *b = Band::new(b.end(), b.dst(), (cut_long as u32) + (c - TAG_LONG));
            }
        }
        selfdesc.cut_long = cut_long;
        selfdesc.total_codes = total_codes;
        selfdesc.active = true;
        Some(cursors)""",
            "out_scratch_flat.rs SelfDesc16 seal",
        )
        osf_p.write_text(osf, encoding="utf-8")

    # 8. src/open.rs: wire `SelfDesc16` and/or `osf-page-settle` cleanly.
    open_p = dest / "src/open.rs"
    open_src = open_p.read_text(encoding="utf-8")

    if use_selfdesc:
        open_src = replace_once(
            open_src,
            "    #[cfg(feature = \"out-scratch-flat\")]\n    tour: out_tail_tour::Arena,",
            '    #[cfg(feature = "out-scratch-flat")]\n    tour: out_tail_tour::Arena,\n    #[cfg(feature = "selfdesc16")]\n    selfdesc: selfdesc16::SelfDesc16,',
            "src/open.rs Kernel.selfdesc field",
        )
        open_src = replace_once(
            open_src,
            "mod out_tail_tour;",
            'mod out_tail_tour;\n#[cfg(feature = "selfdesc16")]\nmod selfdesc16;',
            "src/open.rs mod selfdesc16",
        )
        open_src = replace_once(
            open_src,
            "        self.bands.clear();",
            '        #[cfg(feature = "selfdesc16")]\n        {\n            self.selfdesc.active = false;\n        }\n        self.bands.clear();',
            "src/open.rs reset selfdesc.active",
        )
        open_src = replace_once(
            open_src,
            "        let wide = self.lens.len() - 1 > (u32::MAX >> bits) as usize;",
            """        let num_codes = if self.selfdesc.active {
            self.selfdesc.total_codes
        } else {
            self.lens.len()
        };
        let wide = num_codes - 1 > (u32::MAX >> bits) as usize;""",
            "src/open.rs num_codes wide",
        )
        open_src = replace_once(
            open_src,
            "        let xor = !lanes::fits(wide, self.lens.len(), m, bits);",
            "        let xor = !lanes::fits(wide, num_codes, m, bits);",
            "src/open.rs num_codes xor",
        )
        open_src = replace_once(
            open_src,
            """                    Some((stats, mark, bits)) => {
                        match crate::ideal::construction::substitute(records, n, p) {""",
            """                    Some((stats, mark, bits)) => {
                        if self.selfdesc.active {
                            self.selfdesc.materialize_stock(&mut self.inline16, &mut self.lens);
                        }
                        match crate::ideal::construction::substitute(records, n, p) {""",
            "src/open.rs ideal-construction materialize",
        )
        open_src = replace_once(
            open_src,
            """        #[cfg(feature = "out-scratch-flat")]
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
            """        #[cfg(feature = "out-scratch-flat")]
        {
            if self.selfdesc.active {
                if self.tour.try_walk_selfdesc(
                    &mut self.edges[..m],
                    self.predecessor.is_none() && self.extra.is_empty(),
                    mark,
                    bits,
                    &self.selfdesc,
                    &self.spelling,
                    n,
                    out,
                ) {
                    return;
                }
                self.selfdesc.materialize_stock(&mut self.inline16, &mut self.lens);
            } else if self.tour.try_walk(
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
            }
        }""",
            "src/open.rs Kernel::walk selfdesc16",
        )

    if use_settle:
        walk_settled_branch = (
            """            let outcome = if self.selfdesc.active {
                self.tour.try_walk_selfdesc_settled(
                    &mut self.edges[..m],
                    self.predecessor.is_none() && self.extra.is_empty(),
                    mark,
                    bits,
                    &self.selfdesc,
                    &self.spelling,
                    n,
                    out,
                    rle_runs,
                    k,
                )
            } else {
                self.tour.try_walk_settled(
                    &mut self.edges[..m],
                    self.predecessor.is_none() && self.extra.is_empty(),
                    mark,
                    bits,
                    &self.inline16,
                    &self.lens,
                    &self.spelling,
                    n,
                    out,
                    rle_runs,
                    k,
                )
            };
            match outcome {
                out_tail_tour::TourOutcome::Settled(crc) => return WalkSettled::Settled(crc),
                out_tail_tour::TourOutcome::Retry => return WalkSettled::Retry,
                out_tail_tour::TourOutcome::Declined => {
                    if self.selfdesc.active {
                        self.selfdesc.materialize_stock(&mut self.inline16, &mut self.lens);
                    }
                }
            }"""
            if use_selfdesc
            else """            match self.tour.try_walk_settled(
                &mut self.edges[..m],
                self.predecessor.is_none() && self.extra.is_empty(),
                mark,
                bits,
                &self.inline16,
                &self.lens,
                &self.spelling,
                n,
                out,
                rle_runs,
                k,
            ) {
                out_tail_tour::TourOutcome::Settled(crc) => return WalkSettled::Settled(crc),
                out_tail_tour::TourOutcome::Retry => return WalkSettled::Retry,
                out_tail_tour::TourOutcome::Declined => {}
            }"""
        )

        open_src = replace_once(
            open_src,
            """        let (stats, mark, bits) = self.construct_and_record::<INDUCE, QUEUE>(
            records, injective, n as u32, p, limit, cap, out,
        )?;
        self.walk(n, stats.retained, mark, bits, out);
        Some(stats)
    }""",
            f"""        let (stats, mark, bits) = self.construct_and_record::<INDUCE, QUEUE>(
            records, injective, n as u32, p, limit, cap, out,
        )?;
        self.walk(n, stats.retained, mark, bits, out);
        Some(stats)
    }}

    #[cfg(feature = "osf-page-settle")]
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn try_run_settled<const INDUCE: bool, const QUEUE: bool>(
        &mut self,
        records: &[u16],
        injective: bool,
        n: usize,
        p: u32,
        limit: u32,
        cap: Cap,
        out: &mut Vec<u8>,
        rle_runs: &mut Vec<crate::rle::Run>,
        k: Kernels,
    ) -> Option<(Counts, WalkSettled)> {{
        let (stats, mark, bits) = self.construct_and_record::<INDUCE, QUEUE>(
            records, injective, n as u32, p, limit, cap, out,
        )?;
        let ws = self.walk_settled(n, stats.retained, mark, bits, out, rle_runs, k);
        Some((stats, ws))
    }}

    #[cfg(feature = "osf-page-settle")]
    #[allow(clippy::too_many_arguments)]
    fn walk_settled(
        &mut self,
        n: usize,
        m: usize,
        mark: u32,
        bits: u32,
        out: &mut Vec<u8>,
        rle_runs: &mut Vec<crate::rle::Run>,
        k: Kernels,
    ) -> WalkSettled {{
        #[cfg(feature = "out-scratch-flat")]
        {{
{walk_settled_branch}
        }}
        let use_lanes = self.predecessor.is_none()
            && lanes::fits(!self.extra.is_empty(), self.lens.len(), m as u32, bits);
        if use_lanes {{
            lanes::walk(
                &mut self.edges[..m],
                &self.spelling,
                &self.inline16,
                &self.lens,
                n,
                mark,
                bits,
                &mut self.lanes,
                out,
            );
        }} else {{
            walk_slices(
                self.predecessor,
                &self.edges[..m],
                &self.extra,
                &self.spelling,
                &self.inline16,
                &self.lens,
                n,
                mark,
                bits,
                out,
            );
        }}
        WalkSettled::Raw
    }}""",
            "src/open.rs Kernel::try_run_settled",
        )

        open_src = replace_once(
            open_src,
            "#[derive(Default)]\npub struct Kernel {",
            """#[cfg(feature = "osf-page-settle")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WalkSettled {
    Raw,
    Settled(u32),
    Retry,
}

#[derive(Default)]
pub struct Kernel {""",
            "src/open.rs enum WalkSettled",
        )

        open_src = replace_once(
            open_src,
            """            #[cfg(test)]
            {
                self.capped += 1;
            }
        }
        self.fallback.invert_runs(r, n, p, out, k)
    }""",
            """            #[cfg(test)]
            {
                self.capped += 1;
            }
        }
        self.fallback.invert_runs(r, n, p, out, k)
    }

    #[cfg(feature = "osf-page-settle")]
    fn invert_runs_settled(
        &mut self,
        r: &Runs,
        n: usize,
        p: u32,
        out: &mut Vec<u8>,
        rle_runs: &mut Vec<crate::rle::Run>,
        k: Kernels,
    ) -> crate::bwt::InvertOutcome {
        #[cfg(any(test, feature = "trace"))]
        {
            self.took = false;
        }
        let recs = r.records();
        if let Some(cap) = Self::cap(recs.len(), n, p) {
            if cap.m != u32::MAX
                && !crate::cells::lazy_counts_admit(recs.len(), n)
                && !within_cap(recs, p, LIMIT, cap)
            {
                #[cfg(test)]
                {
                    self.capped += 1;
                }
                return self.fallback.invert_runs_settled(r, n, p, out, rle_runs, k);
            }
            let inj = records_injective(recs);
            let ran = self.open.try_run_settled::<true, true>(
                recs, inj, n, p, LIMIT, cap, out, rle_runs, k,
            );
            if let Some((_stats, ws)) = ran {
                #[cfg(feature = "census")]
                crate::census::record(r.records(), n, p, LIMIT, &_stats);
                #[cfg(any(test, feature = "trace"))]
                {
                    self.took = true;
                }
                #[cfg(test)]
                {
                    self.opened += 1;
                }
                return match ws {
                    WalkSettled::Settled(crc) => crate::bwt::InvertOutcome::Settled(crc),
                    WalkSettled::Raw => crate::bwt::InvertOutcome::Raw,
                    WalkSettled::Retry => {
                        out.clear();
                        let ok = self
                            .open
                            .try_run_with::<true, true>(recs, inj, n, p, LIMIT, cap, out)
                            .is_some();
                        if ok {
                            crate::bwt::InvertOutcome::Raw
                        } else {
                            self.fallback.invert_runs_settled(r, n, p, out, rle_runs, k)
                        }
                    }
                };
            }
            #[cfg(test)]
            {
                self.capped += 1;
            }
        }
        self.fallback.invert_runs_settled(r, n, p, out, rle_runs, k)
    }""",
            "src/open.rs OpenCells::invert_runs_settled",
        )

        open_src = replace_once(
            open_src,
            """            self.cells.invert_runs(r, n, p, out, k)
        }
    }""",
            """            self.cells.invert_runs(r, n, p, out, k)
        }
    }

    #[cfg(feature = "osf-page-settle")]
    fn invert_runs_settled(
        &mut self,
        r: &Runs,
        n: usize,
        p: u32,
        out: &mut Vec<u8>,
        rle_runs: &mut Vec<crate::rle::Run>,
        k: Kernels,
    ) -> crate::bwt::InvertOutcome {
        let sym = std::mem::take(&mut self.sym_open);
        if Self::takes_open(sym, r.records().len(), n, p) {
            #[cfg(any(test, feature = "trace"))]
            {
                self.last_cells = false;
            }
            #[cfg(test)]
            {
                self.open_blocks += 1;
            }
            self.open.invert_runs_settled(r, n, p, out, rle_runs, k)
        } else {
            #[cfg(any(test, feature = "trace"))]
            {
                self.last_cells = true;
            }
            #[cfg(test)]
            {
                self.cells_blocks += 1;
            }
            self.cells.invert_runs_settled(r, n, p, out, rle_runs, k)
        }
    }""",
            "src/open.rs SeqRouted::invert_runs_settled",
        )

    open_p.write_text(open_src, encoding="utf-8")

    # 9. src/placed/contiguous.rs: wire guarded OSF page settlement into 0.5.31 direct placement.
    # Eliminates both the full-block `rle::plan` rescan in `Decoder::plan` and the branchy RLE1
    # expansion + cold-destination CRC32 pass in `Buffer::finish`, reducing settled Open blocks to
    # a single `dst.copy_from_slice(&self.pre)`. Any CRC mismatch or retry cleanly falls back to
    # exact stock `rle::plan` / `decode_parallel_shaped` error reporting.
    if use_settle:
        cont_p = dest / "src/placed/contiguous.rs"
        cont = cont_p.read_text(encoding="utf-8")
        cont = replace_once(
            cont,
            """#[derive(Default)]
struct Buffer {
    pre: Vec<u8>,
    runs: Vec<Run>,
}""",
            """#[derive(Default)]
struct Buffer {
    pre: Vec<u8>,
    runs: Vec<Run>,
    #[cfg(feature = "osf-page-settle")]
    settled_crc: Option<u32>,
}""",
            "src/placed/contiguous.rs Buffer.settled_crc",
        )
        cont = replace_once(
            cont,
            """        let s = &mut self.scratch;
        let ptr = b.orig_ptr;
        if s.inverse.reads_runs() && runs::takes_runs_compact(&b) {
            let n = runs::front_compact(&b, &mut s.runs, k).ok()?;
            if ptr as usize >= n {
                return None;
            }
            buf.pre.reserve(n.saturating_sub(buf.pre.len()));
            if !s.inverse.invert_runs(&s.runs, n, ptr, &mut buf.pre, k) || buf.pre.len() != n {
                return None;
            }
        } else {""",
            """        #[cfg(feature = "osf-page-settle")]
        {
            buf.settled_crc = None;
        }
        let s = &mut self.scratch;
        let ptr = b.orig_ptr;
        if s.inverse.reads_runs() && runs::takes_runs_compact(&b) {
            let n = runs::front_compact(&b, &mut s.runs, k).ok()?;
            if ptr as usize >= n {
                return None;
            }
            buf.pre.reserve(n.saturating_sub(buf.pre.len()));
            #[cfg(feature = "osf-page-settle")]
            {
                match s.inverse.invert_runs_settled(
                    &s.runs,
                    n,
                    ptr,
                    &mut buf.pre,
                    &mut buf.runs,
                    k,
                ) {
                    crate::bwt::InvertOutcome::Failed => return None,
                    crate::bwt::InvertOutcome::Raw => {
                        if buf.pre.len() != n {
                            return None;
                        }
                    }
                    crate::bwt::InvertOutcome::Settled(sum) => {
                        if sum != b.crc {
                            return None;
                        }
                        buf.settled_crc = Some(sum);
                        self.syms = b.syms;
                        return Some(Plan {
                            end: br.bit_pos(),
                            level,
                            len: buf.pre.len(),
                            crc: b.crc,
                        });
                    }
                }
            }
            #[cfg(not(feature = "osf-page-settle"))]
            if !s.inverse.invert_runs(&s.runs, n, ptr, &mut buf.pre, k) || buf.pre.len() != n {
                return None;
            }
        } else {""",
            "src/placed/contiguous.rs Decoder::plan invert_runs_settled",
        )
        cont = replace_once(
            cont,
            """impl Buffer {
    fn finish(&self, dst: &mut [u8], k: Kernels) -> Option<u32> {
        // A literal block is already contiguous. Read the CRC from hot""",
            """impl Buffer {
    fn finish(&self, dst: &mut [u8], k: Kernels) -> Option<u32> {
        #[cfg(feature = "osf-page-settle")]
        if let Some(sum) = self.settled_crc {
            if self.pre.len() != dst.len() {
                return None;
            }
            dst.copy_from_slice(&self.pre);
            return Some(sum);
        }
        // A literal block is already contiguous. Read the CRC from hot""",
            "src/placed/contiguous.rs Buffer::finish settled_crc",
        )
        cont = replace_once(
            cont,
            """            assert!(buf.finish(&mut actual[..total - 1], k).is_none());
            assert!(buf.finish(&mut actual[..total + 1], k).is_none());
        }
    }
}

pub(crate) mod budget;""",
            r"""            assert!(buf.finish(&mut actual[..total - 1], k).is_none());
            assert!(buf.finish(&mut actual[..total + 1], k).is_none());
        }
    }

    #[cfg(feature = "osf-page-settle")]
    #[test]
    fn settled_plan_and_finish_hits_open_blocks_and_matches_exact() {
        // Construct a realistic multi-block JSON stream with unique IDs so OpenCells admits
        // (1/64 <= r/n < 0.21), exercising both Decoder::plan's InvertOutcome::Settled fast path
        // and Buffer::finish's settled copy-only path, plus CRC-corruption refusal.
        let mut raw = Vec::with_capacity(600_000);
        let mut x = 0x1234_5678u32;
        for i in 0..8_500u32 {
            x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let h = x >> 16;
            use std::io::Write;
            let _ = write!(
                raw,
                "{{id:Q{i:06},type:item,rev:{h:05},tag:0000{},v:11111,lang:en}}\n",
                (b'a' + (h % 26) as u8) as char
            );
        }
        let enc = bzip2(&raw, "-2");
        let k = Kernels::detect();
        let bits = candidates(&enc, 2).unwrap();
        assert!(bits.len() >= 2);
        let mut dec = Decoder::default();
        let mut buf = Buffer::default();
        let mut settled_blocks = 0usize;
        let mut out_check = Vec::new();
        for &bit in &bits {
            let plan = dec.plan(&enc, bit, 2, &mut buf, k).expect("plan");
            if buf.settled_crc.is_some() {
                settled_blocks += 1;
            }
            let start = out_check.len();
            out_check.resize(start + plan.len, 0);
            let got_crc = buf.finish(&mut out_check[start..], k).expect("finish");
            assert_eq!(got_crc, plan.crc);
        }
        assert!(settled_blocks >= 1, "expected at least one Open block to settle directly");
        assert_eq!(out_check, raw);
        let (got, workers) = budget::attempt_budget(&enc, 4, MAX_OUTPUT).expect("budget");
        assert!(workers >= 1);
        assert_eq!(got, raw);
        // Corrupt a block CRC byte (bytes 10..14 after 4B stream header + 6B block magic).
        let mut bad = enc.clone();
        bad[11] ^= 0x80;
        assert!(budget::attempt_budget(&bad, 4, MAX_OUTPUT).is_none());
        assert!(matches!(
            crate::decode_parallel(&bad, 4).unwrap_err().kind,
            crate::ErrorKind::BlockCrc { .. },
        ));
    }

    #[cfg(feature = "osf-page-settle")]
    #[test]
    fn settled_buffer_reuse_mixed_blocks_and_high_expansion_retry() {
        // 1. Mixed concatenated stream reusing ONE Buffer across Open-settled -> non-Open random
        //    -> Open-settled blocks, proving `buf.settled_crc` resets cleanly on recycled buffers.
        let mut open_raw = Vec::with_capacity(260_000);
        let mut x = 0xCAFE_BABEu32;
        for i in 0..3_800u32 {
            x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let h = x >> 16;
            use std::io::Write;
            let _ = write!(
                open_raw,
                "{{id:Q{i:06},type:item,rev:{h:05},tag:0000{},v:11111,lang:en}}\n",
                (b'a' + (h % 26) as u8) as char
            );
        }
        let mut rand_raw = Vec::with_capacity(120_000);
        let mut y = 0xDEAD_BEEFu32;
        for _ in 0..120_000 {
            y = y.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            rand_raw.push((y >> 24) as u8);
        }
        let enc_open = bzip2(&open_raw, "-2");
        let enc_rand = bzip2(&rand_raw, "-2");
        let mut mixed_enc = Vec::new();
        mixed_enc.extend_from_slice(&enc_open);
        mixed_enc.extend_from_slice(&enc_rand);
        mixed_enc.extend_from_slice(&enc_open);
        let mut mixed_want = Vec::new();
        mixed_want.extend_from_slice(&open_raw);
        mixed_want.extend_from_slice(&rand_raw);
        mixed_want.extend_from_slice(&open_raw);

        let k = Kernels::detect();
        let bits = candidates(&mixed_enc, 2).unwrap();
        let mut dec = Decoder::default();
        let mut buf = Buffer::default();
        let mut flags = Vec::new();
        let mut got = Vec::new();
        for &bit in &bits {
            let plan = dec.plan(&mixed_enc, bit, 2, &mut buf, k).expect("plan");
            flags.push(buf.settled_crc.is_some());
            let start = got.len();
            got.resize(start + plan.len, 0);
            let crc = buf.finish(&mut got[start..], k).expect("finish");
            assert_eq!(crc, plan.crc);
        }
        assert!(flags.contains(&true), "expected settled Open blocks in mixed stream");
        assert!(flags.contains(&false), "expected unsettled random block in mixed stream");
        assert_eq!(got, mixed_want);
        let (budget_got, _) = budget::attempt_budget(&mixed_enc, 4, MAX_OUTPUT).expect("budget");
        assert_eq!(budget_got, mixed_want);

        // 2. High-expansion RLE1 (> 2*n post-RLE1 length) must cleanly fall back (Retry -> Raw ->
        //    rle::plan -> Buffer::finish) with exact bytes and CRC in direct placement and public
        //    `decode_parallel` (even when `budget`'s 24x compressed-size cap defers to production).
        let mut exp_raw = Vec::with_capacity(600_000);
        for i in 0..2_200u32 {
            let b = b'a' + (i % 26) as u8;
            exp_raw.extend(std::iter::repeat_n(b, 250));
        }
        let exp_enc = bzip2(&exp_raw, "-2");
        let exp_bits = candidates(&exp_enc, 2).unwrap();
        let mut exp_got = Vec::new();
        for &bit in &exp_bits {
            let plan = dec.plan(&exp_enc, bit, 2, &mut buf, k).expect("exp plan");
            let start = exp_got.len();
            exp_got.resize(start + plan.len, 0);
            let crc = buf.finish(&mut exp_got[start..], k).expect("exp finish");
            assert_eq!(crc, plan.crc);
        }
        assert_eq!(exp_got, exp_raw);
        assert_eq!(crate::decode_parallel(&exp_enc, 4).unwrap(), exp_raw);
    }
}

pub(crate) mod budget;""",
            "src/placed/contiguous.rs settled_plan_and_finish test",
        )
        cont_p.write_text(cont, encoding="utf-8")


def inject_i9_driver(dest: Path, probe: Path, arm: str) -> None:
    driver_src = (probe / "driver.rs").read_text(encoding="utf-8")
    allowed = f'"{arm}-lent" | "{arm}-whole"'
    driver_src = replace_once(
        driver_src,
        "    // EXPECTED_ARM_ASSERT",
        f'    assert!(matches!(arm, {allowed}), "wrong binary {arm} for arm {{arm}}");',
        "driver.rs expected arm assert",
    )
    ab_p = dest / "examples/ab.rs"
    ab = ab_p.read_text(encoding="utf-8")
    ab = replace_once(
        ab,
        "enum Decoder {\n    Mibz2,",
        "enum Decoder {\n    OsfGuarded(&'static str),\n    Mibz2,",
        "examples/ab.rs Decoder::OsfGuarded",
    )
    ab = replace_once(
        ab,
        '            "mibz2" => Decoder::Mibz2,',
        f'            "{arm}-lent" => Decoder::OsfGuarded("{arm}-lent"),\n'
        f'            "{arm}-whole" => Decoder::OsfGuarded("{arm}-whole"),\n'
        '            "mibz2" => Decoder::Mibz2,',
        "examples/ab.rs parse OsfGuarded",
    )
    ab = replace_once(
        ab,
        "        Decoder::Mibz2 if threads == 1 => drain(mibz2::BzReader::new(open()?), h, last),",
        "        Decoder::OsfGuarded(name) => osf_guarded_run(name, threads, path, h, last),\n"
        "        Decoder::Mibz2 if threads == 1 => drain(mibz2::BzReader::new(open()?), h, last),",
        "examples/ab.rs run OsfGuarded",
    )
    ab_p.write_text(ab + "\n" + driver_src, encoding="utf-8")


def stage(dest: Path, arm: str, use_local: bool = False, i9_driver: bool = False) -> None:
    if arm not in ARMS:
        raise ValueError(f"unknown arm {arm!r}; expected one of {tuple(ARMS)}")
    dest = dest.resolve()
    if ROOT / "target" not in dest.parents:
        raise ValueError("stage destination must lie inside target/")
    if dest.exists():
        shutil.rmtree(dest)
    dest.mkdir(parents=True)

    if use_local:
        archive = subprocess.check_output(["git", "archive", "HEAD", *INPUTS], cwd=ROOT)
        subprocess.run(["tar", "-x", "-C", str(dest)], check=True, input=archive)
        probe_dst = dest / PROBE
        probe_dst.mkdir(parents=True, exist_ok=True)
        for name in ("page_cursor.rs", "selfdesc16.rs", "live_stock.rs", "driver.rs"):
            src_f = HERE / name
            if src_f.exists():
                shutil.copyfile(src_f, probe_dst / name)
        probe_dir = probe_dst
    else:
        archive = subprocess.check_output(["git", "archive", "HEAD", *INPUTS, str(PROBE)], cwd=ROOT)
        subprocess.run(["tar", "-x", "-C", str(dest)], check=True, input=archive)
        probe_dir = dest / PROBE

    apply_patches_exact(dest, probe_dir, ARMS[arm])
    if i9_driver:
        inject_i9_driver(dest, probe_dir, arm)


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("dest", type=Path)
    ap.add_argument("arm", choices=tuple(ARMS))
    ap.add_argument("--local", action="store_true", help="Copy probe .rs files from working tree")
    ap.add_argument("--i9-driver", action="store_true", help="Inject cooperative i9 ab driver")
    args = ap.parse_args()
    stage(args.dest, args.arm, use_local=args.local, i9_driver=args.i9_driver)


if __name__ == "__main__":
    main()
