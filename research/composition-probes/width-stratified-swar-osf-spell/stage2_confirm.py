"""Stage 1C refinement (B3_xmm, B3_fl) + Stage 2 dual-build (default & JCC-32B) multi-route
confirmation (`seq`, `pool_t2`, `bz_t2`, `owned_t2`, synthetic guards) + stage attribution.
"""

import hashlib
import importlib.util
import json
import math
import shutil
import statistics
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
OUT = ROOT / "target" / "ws-osf-spell"

_spec = importlib.util.spec_from_file_location("bb", HERE / "build_and_bench.py")
bb = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(bb)


def replace_once(text: str, old: str, new: str, label: str) -> str:
    cnt = text.count(old)
    assert cnt == 1, f"{label}: expected 1 occurrence, found {cnt}"
    return text.replace(old, new, 1)


def patch_b3opt(src: Path, inline_long: bool) -> None:
    shutil.copy2(HERE / "ws_b3opt.rs", src / "open" / "ws_b3opt.rs")

    op = (src / "open.rs").read_text()
    op = replace_once(
        op,
        "#[cfg(feature = \"out-scratch-flat\")]\nmod out_tail_tour;",
        "#[cfg(feature = \"out-scratch-flat\")]\nmod out_tail_tour;\nmod ws_b3opt;",
        "open.rs mod ws_b3opt",
    )
    op = replace_once(
        op,
        "    #[cfg(feature = \"out-scratch-flat\")]\n    tour: out_tail_tour::Arena,\n}",
        "    #[cfg(feature = \"out-scratch-flat\")]\n    tour: out_tail_tour::Arena,\n    strat: ws_b3opt::SelfDesc16,\n}",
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
        """        if self.tour.try_walk_xmm(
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
        "open.rs walk xmm",
    )
    (src / "open.rs").write_text(op)

    osf = (src / "open" / "endpoint" / "out_scratch_flat.rs").read_text()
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

    new_seal = """        use super::super::ws_b3opt::TAG_LONG;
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

        strat.reset_for_block();
        let slot16 = &mut strat.slot16;
        if n >= 65_536 && slot16.capacity() < 2048 {
            slot16.reserve_exact(2048 - slot16.len());
        }
        let long_spans = &mut strat.long_spans;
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
                } else if wlen <= 14 {
                    let mut arr = tape.short_array(p);
                    arr[wlen] = a as u8;
                    arr[15] = (wlen + 1) as u8;
                    let c = slot16.len() as u32;
                    slot16.push(u128::from_le_bytes(arr));
                    c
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
        strat.cut_long = cut_long;
        strat.total_codes = total_codes;
        strat.active = true;
        Some(cursors)"""
    osf = replace_once(osf, old_seal, new_seal, "osf seal xmm")
    (src / "open" / "endpoint" / "out_scratch_flat.rs").write_text(osf)

    il_str = "true" if inline_long else "false"
    ott = (src / "open" / "out_tail_tour.rs").read_text()
    try_walk_xmm = f"""    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub(super) fn try_walk_xmm(
        &mut self,
        links: &mut [u32],
        eligible: bool,
        root: u32,
        bits: u32,
        strat: &super::ws_b3opt::SelfDesc16,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        size: usize,
        out: &mut Vec<u8>,
    ) -> bool {{
        if !eligible {{
            return false;
        }}
        if !strat.active {{
            return self.try_walk_out_u16_v2::<false>(links, root, bits, slots, widths, long, size, out);
        }}
        let m = links.len();
        let n = size;
        if !(N..=900_000).contains(&m) || root as usize >= m || !(1..=20).contains(&bits) {{
            return false;
        }}
        let stop = (u32::MAX >> bits).min(u16::MAX as u32);
        if strat.total_codes > stop as usize || m > (1usize << bits) {{
            return false;
        }}
        let max_pages = m / PAGE_CODES + N + 2;
        if max_pages >= usize::from(NONE_PAGE) || max_pages * U16_PAGE_BYTES > n {{
            return false;
        }}
        if out.len() < n + INLINE {{
            out.resize(n + INLINE, 0);
        }}
        self.next_page.clear();
        let at: [usize; N] = std::array::from_fn(|i| (root as usize + i * m / N) % m);
        let initial: [u32; N] = std::array::from_fn(|i| {{
            let a = at[i];
            std::mem::replace(&mut links[a], (stop << bits) | a as u32)
        }});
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
        for (a, e) in at.into_iter().zip(initial) {{
            links[a] = e;
        }}
        let Some((path, num_pages)) = phase1 else {{
            return false;
        }};
        let tape_bytes = num_pages * U16_PAGE_BYTES;
        let back_top = n - tape_bytes;
        super::ws_b3opt::spell_selfdesc16_xmm::<N, PAGE_CODES, {il_str}>(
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
    }}
"""
    ott = replace_once(
        ott,
        "    /// Walk the block through the out-tail tour into `out`;",
        try_walk_xmm + "\n    /// Walk the block through the out-tail tour into `out`;",
        "ott try_walk_xmm",
    )
    (src / "open" / "out_tail_tour.rs").write_text(ott)


def patch_b3movups(src: Path, use_m2: bool = False) -> None:
    shutil.copy2(HERE / "ws_b3movups.rs", src / "open" / "ws_b3movups.rs")

    op = (src / "open.rs").read_text()
    op = replace_once(
        op,
        "#[cfg(feature = \"out-scratch-flat\")]\nmod out_tail_tour;",
        "#[cfg(feature = \"out-scratch-flat\")]\nmod out_tail_tour;\nmod ws_b3movups;",
        "open.rs mod ws_b3movups",
    )
    op = replace_once(
        op,
        "    #[cfg(feature = \"out-scratch-flat\")]\n    tour: out_tail_tour::Arena,\n}",
        "    #[cfg(feature = \"out-scratch-flat\")]\n    tour: out_tail_tour::Arena,\n    strat: ws_b3movups::SelfDesc16,\n}",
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

    osf = (src / "open" / "endpoint" / "out_scratch_flat.rs").read_text()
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

    new_seal = """        use super::super::ws_b3movups::TAG_LONG;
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

        strat.reset_for_block();
        let slot16 = &mut strat.slot16;
        if n >= 65_536 && slot16.capacity() < 2048 {
            slot16.reserve_exact(2048 - slot16.len());
        }
        let long_spans = &mut strat.long_spans;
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
                } else if wlen <= 14 {
                    let mut arr = tape.short_array(p);
                    arr[wlen] = a as u8;
                    arr[15] = (wlen + 1) as u8;
                    let c = slot16.len() as u32;
                    slot16.push(arr);
                    c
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
        strat.cut_long = cut_long;
        strat.total_codes = total_codes;
        strat.active = true;
        Some(cursors)"""
    osf = replace_once(osf, old_seal, new_seal, "osf seal movups")
    (src / "open" / "endpoint" / "out_scratch_flat.rs").write_text(osf)

    ott = (src / "open" / "out_tail_tour.rs").read_text()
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
        super::ws_b3movups::""" + ("spell_selfdesc16_m2" if use_m2 else "spell_selfdesc16_movups") + """::<N, PAGE_CODES>(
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
    (src / "open" / "out_tail_tour.rs").write_text(ott)


def build_arm(arm: str, variant: str = "default") -> Path:
    if arm == "S":
        return bb.build_arm("S", variant)
    work = OUT / variant / arm
    if work.exists():
        shutil.rmtree(work)
    work.mkdir(parents=True)
    src = work / "src"
    shutil.copytree(ROOT / "src", src)
    if arm == "B3_xmm":
        patch_b3opt(src, False)
    elif arm == "B3_fl":
        patch_b3opt(src, True)
    elif arm == "B3_movups":
        patch_b3movups(src, False)
    elif arm == "B3_m2":
        patch_b3movups(src, True)
    else:
        raise ValueError(arm)
    extra = list(bb.JCC32_FLAGS) if variant == "jcc32" else []
    rlib = work / "libmibz2.rlib"
    exe = work / "driver"
    subprocess.run(
        ["rustc", "--crate-name", "mibz2", "--crate-type", "rlib", *bb.BASE_FLAGS, *extra, "-o", str(rlib), str(src / "lib.rs")],
        check=True,
    )
    drv_flags = ["--edition=2021", "-Copt-level=3", "-Ccodegen-units=1", "-Clto=fat"]
    if variant == "jcc32":
        drv_flags += bb.JCC32_FLAGS
    subprocess.run(
        ["rustc", *drv_flags, "--extern", f"mibz2={rlib}", "-o", str(exe), str(HERE / "driver.rs")],
        check=True,
    )
    h = hashlib.sha256(exe.read_bytes()).hexdigest()[:16]
    print(f"BUILT {variant}/{arm} -> {exe} (sha256={h})", flush=True)
    return exe


def run_paired_route(
    bz2_path: Path,
    copies: int,
    route: str,
    variant: str,
    cand: str,
    rounds: int = 7,
    passes: int = 4,
    cpu_pin: str | None = None,
) -> dict:
    s_exe = OUT / variant / "S" / "driver"
    c_exe = OUT / variant / cand / "driver"
    s_exec, c_exec, s_wall, c_wall, s_ticks, c_ticks, s_hwm, c_hwm = [], [], [], [], [], [], [], []
    exp_fold = None
    for rnd in range(rounds):
        order = [("S", s_exe), (cand, c_exe)] if rnd % 2 == 0 else [(cand, c_exe), ("S", s_exe)]
        row = {}
        for name, exe in order:
            res = bb.run_one_bench(exe, bz2_path, copies, route, passes, cpu_pin)
            if exp_fold is None:
                exp_fold = res["fold"]
            else:
                assert res["fold"] == exp_fold, f"fold mismatch on {name}/{route}"
            row[name] = res
        s_exec.append(row["S"]["exec_ms"])
        c_exec.append(row[cand]["exec_ms"])
        s_wall.append(row["S"]["wall_ms"])
        c_wall.append(row[cand]["wall_ms"])
        s_ticks.append(row["S"]["ticks"])
        c_ticks.append(row[cand]["ticks"])
        s_hwm.append(row["S"]["hwm_kb"])
        c_hwm.append(row[cand]["hwm_kb"])

    # For multi-threaded routes, proc_stat ticks measures ALL threads; schedstat is main thread only.
    use_exec = (route == "seq")
    er = [c / s for c, s in zip(c_exec, s_exec) if s > 0 and c > 0]
    wr = [c / s for c, s in zip(c_wall, s_wall) if s > 0 and c > 0]
    tr = [c / s for c, s in zip(c_ticks, s_ticks) if s > 0 and c > 0]
    eg, elo, ehi = bb.geom_ci(er) if er else (1.0, 1.0, 1.0)
    wg, wlo, whi = bb.geom_ci(wr) if wr else (1.0, 1.0, 1.0)
    tg, tlo, thi = bb.geom_ci(tr) if tr else (1.0, 1.0, 1.0)
    rec = {
        "variant": variant,
        "route": route,
        "copies": copies,
        "cand": cand,
        "rounds": rounds,
        "s_exec_med": statistics.median(s_exec),
        "c_exec_med": statistics.median(c_exec),
        "exec_ratio": [eg, elo, ehi],
        "exec_wins": sum(1 for x in er if x < 1.0),
        "s_wall_med": statistics.median(s_wall),
        "c_wall_med": statistics.median(c_wall),
        "wall_ratio": [wg, wlo, whi],
        "wall_wins": sum(1 for x in wr if x < 1.0),
        "s_ticks_med": statistics.median(s_ticks),
        "c_ticks_med": statistics.median(c_ticks),
        "ticks_ratio": [tg, tlo, thi],
        "ticks_wins": sum(1 for x in tr if x < 1.0),
        "s_hwm_kb": statistics.median(s_hwm),
        "c_hwm_kb": statistics.median(c_hwm),
        "rss_ratio": statistics.median(c_hwm) / statistics.median(s_hwm),
        "raw_s_exec": s_exec,
        "raw_c_exec": c_exec,
        "raw_s_wall": s_wall,
        "raw_c_wall": c_wall,
        "raw_s_ticks": s_ticks,
        "raw_c_ticks": c_ticks,
    }
    if use_exec:
        print(
            f"{variant:7s} {route:8s} x{copies} | S={rec['s_exec_med']:7.2f}ms {cand}={rec['c_exec_med']:7.2f}ms "
            f"| exec={eg:.4f} [{elo:.4f},{ehi:.4f}] ({rec['exec_wins']}/{rounds}) "
            f"| wall={wg:.4f} | RSS={rec['rss_ratio']:.4f} ({rec['c_hwm_kb']:.0f}/{rec['s_hwm_kb']:.0f} KiB)",
            flush=True,
        )
    else:
        print(
            f"{variant:7s} {route:8s} x{copies} | ticks S={rec['s_ticks_med']:5.1f} {cand}={rec['c_ticks_med']:5.1f} "
            f"ratio={tg:.4f} [{tlo:.4f},{thi:.4f}] ({rec['ticks_wins']}/{rounds}) "
            f"| wall S={rec['s_wall_med']:7.1f} {cand}={rec['c_wall_med']:7.1f} ratio={wg:.4f} [{wlo:.4f},{whi:.4f}] ({rec['wall_wins']}/{rounds}) "
            f"| RSS={rec['rss_ratio']:.4f}",
            flush=True,
        )
    return rec


def main() -> None:
    cmd = sys.argv[1]
    if cmd == "build":
        variant = sys.argv[2]
        for a in sys.argv[3:]:
            build_arm(a, variant)
    elif cmd == "verify":
        bz2_path = Path(sys.argv[2])
        variant = sys.argv[3]
        bb.run_verify(bz2_path, sys.argv[4:], variant)
    elif cmd == "screen":
        bz2_path = Path(sys.argv[2])
        variant = sys.argv[3]
        bb.run_stage1(bz2_path, sys.argv[4:], variant)
    elif cmd == "confirm":
        bz2_path = Path(sys.argv[2])
        variant = sys.argv[3]
        cand = sys.argv[4]
        out_json = Path(sys.argv[5])
        records = []
        records.append(run_paired_route(bz2_path, 1, "seq", variant, cand, rounds=7, passes=4, cpu_pin="0"))
        records.append(run_paired_route(bz2_path, 4, "pool_t2", variant, cand, rounds=7, passes=3, cpu_pin=None))
        records.append(run_paired_route(bz2_path, 4, "bz_t2", variant, cand, rounds=7, passes=3, cpu_pin=None))
        records.append(run_paired_route(bz2_path, 4, "owned_t2", variant, cand, rounds=7, passes=3, cpu_pin=None))
        # Synthetic guard corpora (seq pinned CPU 0)
        synth = bz2_path.parent / "synth"
        for gname in ("text_like", "semi_rand", "stress_900k", "periodic_mix"):
            gp = synth / f"{gname}.bz2"
            if gp.exists():
                r = run_paired_route(gp, 8, "seq", variant, cand, rounds=5, passes=4, cpu_pin="0")
                r["corpus"] = gname
                records.append(r)
        out_json.parent.mkdir(parents=True, exist_ok=True)
        out_json.write_text(json.dumps(records, indent=2) + "\n")
        print(f"SAVED {out_json}", flush=True)
    elif cmd == "route":
        bz2_path = Path(sys.argv[2])
        variant = sys.argv[3]
        cand = sys.argv[4]
        route = sys.argv[5]
        copies = int(sys.argv[6])
        rounds = int(sys.argv[7])
        passes = int(sys.argv[8])
        out_json = Path(sys.argv[9])
        pin = "0" if route == "seq" else None
        rec = run_paired_route(bz2_path, copies, route, variant, cand, rounds=rounds, passes=passes, cpu_pin=pin)
        out_json.parent.mkdir(parents=True, exist_ok=True)
        out_json.write_text(json.dumps(rec, indent=2) + "\n")
        print(f"SAVED {out_json}", flush=True)
    elif cmd == "guards":
        bz2_path = Path(sys.argv[2])
        variant = sys.argv[3]
        cand = sys.argv[4]
        out_json = Path(sys.argv[5])
        synth = bz2_path.parent / "synth"
        records = []
        for gname, cp in [("text_like", 8), ("semi_rand", 8), ("stress_900k", 8), ("periodic_mix", 64)]:
            gp = synth / f"{gname}.bz2"
            if gp.exists():
                r = run_paired_route(gp, cp, "seq", variant, cand, rounds=5, passes=4, cpu_pin="0")
                r["corpus"] = gname
                records.append(r)
        out_json.parent.mkdir(parents=True, exist_ok=True)
        out_json.write_text(json.dumps(records, indent=2) + "\n")
        print(f"SAVED {out_json}", flush=True)
    else:
        raise SystemExit(f"unknown cmd {cmd}")


if __name__ == "__main__":
    main()
