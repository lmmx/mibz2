"""Build, verify (Gate 0), inspect assembly, and benchmark (Stage 1B & Stage 2) the
B-series zero-bounds-check, zero-spill, branch-minimized arms:
  S   : unmodified stock OSF
  B4  : stock dict + zero-bounds-check `[u8; 4112]` window + zero-cur_buf + packed 2x-u16 evac
  B3  : self-describing `slot16` (len 1..=15, byte[15]=len, zero `widths` load) + ZBC + packed evac
  B1  : width-stratified `slot8` (2048 x u64, len 1..=7, 90.66% single branch) + ZBC + packed evac
  B2a : B1 + 2-code `u32` chunked `slot8` branchless `u128` pair-coalesced 16B store (84.36% 1-br/2-codes)
  B2b : B1 + 2-code `u32` chunked `slot8` 2x-unrolled 8B+8B direct stores (no u128 variable shift)
"""

import hashlib
import shutil
import statistics
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
OUT = ROOT / "target" / "ws-osf-spell"

import importlib.util
_spec = importlib.util.spec_from_file_location("bb", HERE / "build_and_bench.py")
bb = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(bb)

B_ARMS = ["B4", "B3", "B1", "B2a", "B2b"]


def replace_once(text: str, old: str, new: str, label: str) -> str:
    cnt = text.count(old)
    assert cnt == 1, f"{label}: expected 1 occurrence, found {cnt}"
    return text.replace(old, new, 1)


def patch_b_arm(src: Path, arm: str) -> None:
    if arm == "S":
        return
    shutil.copy2(HERE / "ws_zbc.rs", src / "open" / "ws_zbc.rs")
    op = (src / "open.rs").read_text()
    op = replace_once(
        op,
        "#[cfg(feature = \"out-scratch-flat\")]\nmod out_tail_tour;",
        "#[cfg(feature = \"out-scratch-flat\")]\nmod out_tail_tour;\nmod ws_zbc;",
        "open.rs mod ws_zbc",
    )

    if arm == "B4":
        (src / "open.rs").write_text(op)
        ott = (src / "open" / "out_tail_tour.rs").read_text()
        ott = replace_once(
            ott,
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
            """        let ok = super::ws_zbc::spell_stock_zbc::<N, PAGE_CODES>(
            &self.next_page,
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
            "ott B4 call",
        )
        (src / "open" / "out_tail_tour.rs").write_text(ott)
        return

    is_sd16 = (arm == "B3")
    dict_ty = "ws_zbc::SelfDesc16" if is_sd16 else "ws_zbc::StratDict"

    op = replace_once(
        op,
        "    #[cfg(feature = \"out-scratch-flat\")]\n    tour: out_tail_tour::Arena,\n}",
        f"    #[cfg(feature = \"out-scratch-flat\")]\n    tour: out_tail_tour::Arena,\n    strat: {dict_ty},\n}}",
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
        """        if self.tour.try_walk_zbc(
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
        "open.rs walk zbc",
    )
    (src / "open.rs").write_text(op)

    # Patch out_scratch_flat.rs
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
            inline16,
            lens,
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

    if is_sd16:
        new_seal = """        use super::super::ws_zbc::TAG_LONG;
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
    else:
        new_seal = """        use super::super::ws_zbc::{pack_slot8_key, SLOT8_CAP, TAG_LONG};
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
        let slot8 = &mut *strat.slot8;
        let slot16 = &mut strat.slot16;
        let long_spans = &mut strat.long_spans;
        let mut next_s8 = 256usize;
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
                } else if wlen <= 6 && next_s8 < SLOT8_CAP {
                    let key = pack_slot8_key(tape.bytes(p, wlen), a as u8);
                    let c = next_s8;
                    slot8[c] = key;
                    next_s8 += 1;
                    c as u32
                } else if wlen <= 14 {
                    let mut arr = tape.short_array(p);
                    arr[wlen] = a as u8;
                    arr[15] = (wlen + 1) as u8;
                    let c = (SLOT8_CAP + slot16.len()) as u32;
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

        let cut_long = SLOT8_CAP + slot16.len();
        let total_codes = cut_long + long_spans.len();
        let m_ret = stats.retained as u32;
        let bits = (u32::BITS - (m_ret - 1).leading_zeros()).max(1);
        let stop = (u32::MAX >> bits).min(u16::MAX as u32) as usize;
        if total_codes <= stop {
            for b in bands.iter_mut() {
                let c = b.code();
                if c >= TAG_LONG {
                    *b = Band::new(b.end(), b.dst(), (cut_long as u32) + (c - TAG_LONG));
                }
            }
            strat.next_s8 = next_s8;
            strat.cut_long = cut_long;
            strat.total_codes = total_codes;
            strat.active = true;
        } else {
            let compact_mid = next_s8;
            let compact_long = compact_mid + slot16.len();
            let compact_total = compact_long + long_spans.len();
            inline16.clear();
            lens.clear();
            inline16.resize(compact_total, [0u8; INLINE]);
            lens.resize(compact_total, 1);
            for b in 0..256usize {
                inline16[b][0] = b as u8;
            }
            for c in 256..next_s8 {
                let x = slot8[c];
                inline16[c][..7].copy_from_slice(&x.to_le_bytes()[..7]);
                lens[c] = (x >> 56) as u8;
            }
            for (i, &arr) in slot16.iter().enumerate() {
                let mut clean = arr;
                let l = clean[15];
                clean[15] = 0;
                inline16[compact_mid + i] = clean;
                lens[compact_mid + i] = l;
            }
            for (i, &(st, en)) in long_spans.iter().enumerate() {
                inline16[compact_long + i] = super::super::long_slot(st, en);
                lens[compact_long + i] = LONG;
            }
            for b in bands.iter_mut() {
                let c = b.code();
                if c >= TAG_LONG {
                    *b = Band::new(b.end(), b.dst(), (compact_long as u32) + (c - TAG_LONG));
                } else if (c as usize) >= SLOT8_CAP {
                    *b = Band::new(b.end(), b.dst(), (compact_mid as u32) + (c - SLOT8_CAP as u32));
                }
            }
            strat.active = false;
        }
        Some(cursors)"""

    osf = replace_once(osf, old_seal, new_seal, "osf seal b-series")
    (src / "open" / "endpoint" / "out_scratch_flat.rs").write_text(osf)

    # Patch out_tail_tour.rs
    ott = (src / "open" / "out_tail_tour.rs").read_text()
    if is_sd16:
        call_spell = """super::ws_zbc::spell_selfdesc16_zbc::<N, PAGE_CODES>(
            &self.next_page, &path, &seg_head, &seg_tail, &seg_tail_len,
            back_top, strat, long, n, out, links,
        )"""
    else:
        mode = {"B1": 0, "B2a": 1, "B2b": 2}[arm]
        call_spell = f"""super::ws_zbc::spell_strat_zbc::<N, PAGE_CODES, {mode}>(
            &self.next_page, &path, &seg_head, &seg_tail, &seg_tail_len,
            back_top, strat, long, n, out, links,
        )"""

    try_walk_zbc = f"""    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub(super) fn try_walk_zbc(
        &mut self,
        links: &mut [u32],
        eligible: bool,
        root: u32,
        bits: u32,
        strat: &super::{dict_ty},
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
        {call_spell}
    }}
"""
    ott = replace_once(
        ott,
        "    /// Walk the block through the out-tail tour into `out`;",
        try_walk_zbc + "\n    /// Walk the block through the out-tail tour into `out`;",
        "ott try_walk_zbc",
    )
    (src / "open" / "out_tail_tour.rs").write_text(ott)


def build_b_arm(arm: str, variant: str = "default") -> Path:
    if arm == "S":
        return bb.build_arm("S", variant)
    work = OUT / variant / arm
    if work.exists():
        shutil.rmtree(work)
    work.mkdir(parents=True)
    src = work / "src"
    shutil.copytree(ROOT / "src", src)
    patch_b_arm(src, arm)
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


def main() -> None:
    cmd = sys.argv[1]
    if cmd == "build":
        variant = sys.argv[2]
        arms = sys.argv[3:] or B_ARMS
        for a in arms:
            build_b_arm(a, variant)
    elif cmd == "verify":
        bz2_path = Path(sys.argv[2])
        variant = sys.argv[3]
        arms = sys.argv[4:] or B_ARMS
        bb.run_verify(bz2_path, arms, variant)
    elif cmd == "stage1b":
        bz2_path = Path(sys.argv[2])
        variant = sys.argv[3]
        arms = sys.argv[4:] or (["S"] + B_ARMS)
        bb.run_stage1(bz2_path, arms, variant)
    else:
        raise SystemExit(f"unknown cmd {cmd}")


if __name__ == "__main__":
    main()
