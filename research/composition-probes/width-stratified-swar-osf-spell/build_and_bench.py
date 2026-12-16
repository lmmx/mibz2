"""Build, verify (Gate 0), and benchmark (Stage 1 / Stage 2) all arms of
`width-stratified-swar-osf-spell` as isolated zero-dispatch binaries.

Usage:
  python3 build_and_bench.py build [default|jcc32] [ARM ...]
  python3 build_and_bench.py verify <wikidata.bz2> [ARM ...]
  python3 build_and_bench.py stage1 <wikidata.bz2> [ARM ...]
  python3 build_and_bench.py stage2 <wikidata.bz2> <winner_arm>
"""

import bz2
import hashlib
import math
import os
import random
import shutil
import statistics
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
OUT = ROOT / "target" / "ws-osf-spell"

BASE_FLAGS = [
    "--edition=2021",
    "-Copt-level=3",
    "-Ccodegen-units=1",
    "-Cembed-bitcode=yes",
    "-A",
    "dead_code",
    "--cfg",
    'feature="out-scratch-flat"',
    "--cfg",
    'feature="pooled-division"',
]

JCC32_FLAGS = [
    "-Cllvm-args=-x86-align-branch-boundary=32",
    "-Cllvm-args=-x86-align-branch=fused+jcc+jmp",
]

ARMS = ["S", "A1", "A2", "A3", "A4", "A5"]


def replace_once(text: str, old: str, new: str, label: str) -> str:
    cnt = text.count(old)
    assert cnt == 1, f"{label}: expected 1 occurrence, found {cnt}"
    return text.replace(old, new, 1)


def patch_arm(src: Path, arm: str) -> None:
    if arm == "S":
        return

    shutil.copy2(HERE / "ws_strat.rs", src / "open" / "ws_strat.rs")

    # 1. open.rs: expose ws_strat, add strat field to Kernel (A3/A4/A5), wire try_walk & fallback
    op = (src / "open.rs").read_text()
    op = replace_once(
        op,
        "#[cfg(feature = \"out-scratch-flat\")]\nmod out_tail_tour;",
        "#[cfg(feature = \"out-scratch-flat\")]\nmod out_tail_tour;\nmod ws_strat;",
        "open.rs mod ws_strat",
    )

    if arm in ("A3", "A4", "A5"):
        op = replace_once(
            op,
            "    #[cfg(feature = \"out-scratch-flat\")]\n    tour: out_tail_tour::Arena,\n}",
            "    #[cfg(feature = \"out-scratch-flat\")]\n    tour: out_tail_tour::Arena,\n    strat: ws_strat::StratDict,\n}",
            "open.rs Kernel.strat",
        )
        # Ensure non-OSF induced paths clear strat.active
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
            "        if self.tour.try_walk(\n            &mut self.edges[..m],\n            self.predecessor.is_none() && self.extra.is_empty(),\n            mark,\n            bits,\n            &self.inline16,\n            &self.lens,\n            &self.spelling,\n            n,\n            out,\n        ) {\n            return;\n        }",
            "        if self.tour.try_walk_strat(\n            &mut self.edges[..m],\n            self.predecessor.is_none() && self.extra.is_empty(),\n            mark,\n            bits,\n            &self.strat,\n            &self.inline16,\n            &self.lens,\n            &self.spelling,\n            n,\n            out,\n        ) {\n            return;\n        }\n        if self.strat.active {\n            self.strat.materialize_stock(&mut self.inline16, &mut self.lens);\n        }",
            "open.rs walk strat",
        )
    (src / "open.rs").write_text(op)

    # 2. out_scratch_flat.rs: for A3/A4/A5, replace Seal loop with width-stratified slot8/slot16/long_spans
    if arm in ("A3", "A4", "A5"):
        osf = (src / "open" / "endpoint" / "out_scratch_flat.rs").read_text()
        use_dedup = "true" if arm in ("A3", "A4") else "false"
        old_seal_start = """        let Kernel {
            bands,
            spelling,
            edges,
            inline16,
            lens,
            ..
        } = self;"""
        new_seal_start = """        let Kernel {
            bands,
            spelling,
            edges,
            inline16,
            lens,
            strat,
            ..
        } = self;"""
        osf = replace_once(osf, old_seal_start, new_seal_start, "osf Kernel destructure")

        old_seal_body = """        // `hdr` (`edges[0..4*ns]`) is dead now that nodes are built; reuse for 4 KiB LONG dedup!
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

        new_seal_body = f"""        // Width-stratified seal (`ws_strat`):
        // - 0..256: literals (`slot8[0..256]` pre-initialized once per worker)
        // - 256..SLOT8_CAP: short-7 words (`len 2..=7`), optional 4 KiB 1-probe u64 dedup in dead `header`
        // - SLOT8_CAP..cut_long: mid words (`len 8..=15`) in `slot16` (`byte[15] = len`)
        // - cut_long..total: LONG words (`len >= 16`) in `long_spans` + `spelling`, 4 KiB LONG dedup in dead `header`
        use super::super::ws_strat::{{
            pack_slot8_key, slot8_hash, SLOT8_CAP, TAG_LONG,
        }};
        const LONG_TABLE: usize = 1024;
        const S8_WORDS: usize = 1024; // 2048 packed u16 entries = 4 KiB
        const DO_S8_DEDUP: bool = {use_dedup};
        let (header, arena) = edges.split_at_mut(4 * ns);
        let (live, tail) = arena.split_at_mut(live_nodes_words);
        let (long_table, s8_table): (&mut [u32], &mut [u32]) = if header.len() >= LONG_TABLE + S8_WORDS {{
            let (lt, rest) = header.split_at_mut(LONG_TABLE);
            lt.fill(0);
            if DO_S8_DEDUP {{
                rest[..S8_WORDS].fill(0);
                (lt, &mut rest[..S8_WORDS])
            }} else {{
                (lt, &mut [][..])
            }}
        }} else if header.len() >= LONG_TABLE {{
            header[..LONG_TABLE].fill(0);
            (&mut header[..LONG_TABLE], &mut [][..])
        }} else if tail.len() >= LONG_TABLE {{
            tail[..LONG_TABLE].fill(0);
            (&mut tail[..LONG_TABLE], &mut [][..])
        }} else {{
            (&mut [][..], &mut [][..])
        }};

        strat.reset_for_block();
        let slot8 = &mut *strat.slot8;
        let slot16 = &mut strat.slot16;
        let long_spans = &mut strat.long_spans;
        let mut next_s8 = 256usize;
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
                }} else if wlen <= 6 {{
                    let key = pack_slot8_key(tape.bytes(p, wlen), a as u8);
                    let mut found = 0usize;
                    if DO_S8_DEDUP && !s8_table.is_empty() {{
                        let h = slot8_hash(key);
                        let word = s8_table[h >> 1];
                        let old = if (h & 1) == 0 {{ word & 0xFFFF }} else {{ word >> 16 }} as usize;
                        if old >= 256 && old < next_s8 && slot8[old] == key {{
                            found = old;
                        }} else if next_s8 < SLOT8_CAP {{
                            let c = next_s8;
                            slot8[c] = key;
                            next_s8 += 1;
                            if (h & 1) == 0 {{
                                s8_table[h >> 1] = (word & 0xFFFF_0000) | (c as u32);
                            }} else {{
                                s8_table[h >> 1] = (word & 0x0000_FFFF) | ((c as u32) << 16);
                            }}
                            found = c;
                        }}
                    }} else if next_s8 < SLOT8_CAP {{
                        let c = next_s8;
                        slot8[c] = key;
                        next_s8 += 1;
                        found = c;
                    }}
                    if found != 0 {{
                        found as u32
                    }} else {{
                        // Overflow past SLOT8_CAP: spill cleanly into slot16 (len <= 7 fits byte[15] = len)
                        let mut arr = [0u8; INLINE];
                        arr[..wlen].copy_from_slice(tape.bytes(p, wlen));
                        arr[wlen] = a as u8;
                        arr[15] = (wlen + 1) as u8;
                        let c = (SLOT8_CAP + slot16.len()) as u32;
                        slot16.push(arr);
                        c
                    }}
                }} else if wlen <= 14 {{
                    // Final len in 8..=15 -> fits in slot16 with byte[15] = len
                    let mut arr = tape.short_array(p);
                    arr[wlen] = a as u8;
                    arr[15] = (wlen + 1) as u8;
                    let c = (SLOT8_CAP + slot16.len()) as u32;
                    slot16.push(arr);
                    c
                }} else {{
                    // Final len >= 16 -> LONG in `spelling` + `long_spans`, 4 KiB dedup
                    let start = spelling.len();
                    spelling.extend_from_slice(tape.bytes(p, wlen));
                    spelling.push(a as u8);
                    let end_sp = spelling.len();
                    if !long_table.is_empty() {{
                        let bytes = &spelling[start..end_sp];
                        let idx = long_hash(bytes) as usize & (LONG_TABLE - 1);
                        let old_plus1 = long_table[idx] as usize;
                        if old_plus1 != 0 {{
                            let oi = old_plus1 - 1;
                            let (os, oe) = long_spans[oi];
                            if &spelling[os as usize..oe as usize] == bytes {{
                                spelling.truncate(start);
                                TAG_LONG | (oi as u32)
                            }} else {{
                                let li = long_spans.len() as u32;
                                long_spans.push((start as u32, end_sp as u32));
                                long_table[idx] = li + 1;
                                TAG_LONG | li
                            }}
                        }} else {{
                            let li = long_spans.len() as u32;
                            long_spans.push((start as u32, end_sp as u32));
                            long_table[idx] = li + 1;
                            TAG_LONG | li
                        }}
                    }} else {{
                        let li = long_spans.len() as u32;
                        long_spans.push((start as u32, end_sp as u32));
                        TAG_LONG | li
                    }}
                }};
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

        let cut_long = SLOT8_CAP + slot16.len();
        let total_codes = cut_long + long_spans.len();
        let m_ret = stats.retained as u32;
        let bits = (u32::BITS - (m_ret - 1).leading_zeros()).max(1);
        let stop = (u32::MAX >> bits).min(u16::MAX as u32) as usize;

        if total_codes <= stop {{
            // Fast path (100% of Wikidata blocks): remap only TAG_LONG bands to cut_long + li
            for b in bands.iter_mut() {{
                let c = b.code();
                if c >= TAG_LONG {{
                    let end = b.end();
                    let dst = b.dst();
                    *b = Band::new(end, dst, (cut_long as u32) + (c - TAG_LONG));
                }}
            }}
            strat.next_s8 = next_s8;
            strat.cut_long = cut_long;
            strat.total_codes = total_codes;
            strat.active = true;
        }} else {{
            // Exotic block where SLOT8_CAP sparse padding would exceed edge code budget:
            // compact densely into stock `inline16`/`lens` and remap bands cleanly.
            let compact_mid = next_s8;
            let compact_long = compact_mid + slot16.len();
            let compact_total = compact_long + long_spans.len();
            inline16.clear();
            lens.clear();
            inline16.resize(compact_total, [0u8; INLINE]);
            lens.resize(compact_total, 1);
            for b in 0..256usize {{
                inline16[b][0] = b as u8;
            }}
            for c in 256..next_s8 {{
                let x = slot8[c];
                inline16[c][..7].copy_from_slice(&x.to_le_bytes()[..7]);
                lens[c] = (x >> 56) as u8;
            }}
            for (i, &arr) in slot16.iter().enumerate() {{
                let mut clean = arr;
                let l = clean[15];
                clean[15] = 0;
                inline16[compact_mid + i] = clean;
                lens[compact_mid + i] = l;
            }}
            for (i, &(st, en)) in long_spans.iter().enumerate() {{
                inline16[compact_long + i] = super::super::long_slot(st, en);
                lens[compact_long + i] = LONG;
            }}
            for b in bands.iter_mut() {{
                let c = b.code();
                if c >= TAG_LONG {{
                    *b = Band::new(b.end(), b.dst(), (compact_long as u32) + (c - TAG_LONG));
                }} else if (c as usize) >= SLOT8_CAP {{
                    *b = Band::new(b.end(), b.dst(), (compact_mid as u32) + (c - SLOT8_CAP as u32));
                }}
            }}
            strat.active = false;
        }}

        Some(cursors)"""

        osf = replace_once(osf, old_seal_body, new_seal_body, "osf stratified seal")
        (src / "open" / "endpoint" / "out_scratch_flat.rs").write_text(osf)

    # 3. out_tail_tour.rs: dispatch Phase 2 to ws_strat kernels
    ott = (src / "open" / "out_tail_tour.rs").read_text()
    if arm in ("A1", "A2"):
        swar_flag = "true" if arm == "A2" else "false"
        old_call = """        let ok = self.spell_out_u16_v2::<FLAT_LONG>(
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
        );"""
        new_call = f"""        let ok = super::ws_strat::spell_direct_stock::<N, PAGE_CODES, {swar_flag}>(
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
        );"""
        ott = replace_once(ott, old_call, new_call, "ott A1/A2 call")
    else:
        quad_flag = "true" if arm in ("A4", "A5") else "false"
        try_walk_strat = f"""    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub(super) fn try_walk_strat(
        &mut self,
        links: &mut [u32],
        eligible: bool,
        root: u32,
        bits: u32,
        strat: &super::ws_strat::StratDict,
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
        super::ws_strat::spell_strat_u16::<N, PAGE_CODES, {quad_flag}>(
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
            try_walk_strat + "\n    /// Walk the block through the out-tail tour into `out`;",
            "ott try_walk_strat",
        )
    (src / "open" / "out_tail_tour.rs").write_text(ott)


def build_arm(arm: str, variant: str = "default") -> Path:
    work = OUT / variant / arm
    if work.exists():
        shutil.rmtree(work)
    work.mkdir(parents=True)
    src = work / "src"
    shutil.copytree(ROOT / "src", src)
    patch_arm(src, arm)
    extra = list(JCC32_FLAGS) if variant == "jcc32" else []
    if arm != "S":
        extra += ["--cfg", f'ws_arm="{arm}"']
    rlib = work / "libmibz2.rlib"
    exe = work / "driver"
    subprocess.run(
        ["rustc", "--crate-name", "mibz2", "--crate-type", "rlib", *BASE_FLAGS, *extra, "-o", str(rlib), str(src / "lib.rs")],
        check=True,
    )
    drv_flags = ["--edition=2021", "-Copt-level=3", "-Ccodegen-units=1", "-Clto=fat"]
    if variant == "jcc32":
        drv_flags += JCC32_FLAGS
    subprocess.run(
        ["rustc", *drv_flags, "--extern", f"mibz2={rlib}", "-o", str(exe), str(HERE / "driver.rs")],
        check=True,
    )
    h = hashlib.sha256(exe.read_bytes()).hexdigest()[:16]
    print(f"BUILT {variant}/{arm} -> {exe} (sha256={h})", flush=True)
    return exe


def make_synthetic_cases(tmp_dir: Path) -> tuple[list[tuple[str, Path, Path]], list[tuple[str, Path]]]:
    """Generate synthetic valid edge/stress/off-cycle streams and malformed streams."""
    tmp_dir.mkdir(parents=True, exist_ok=True)
    valid = []
    # 1. Empty, 1-byte, single-run, alternating
    cases = {
        "empty": b"",
        "onebyte": b"A",
        "single_run": b"Z" * 100_000,
        "alternating": b"AB" * 200_000,
        # Periodic off-cycle thick-strip stress (levels 1 and 9)
        "periodic_mix": (b"0123456789abcdef" * 3000 + b"XYZ" * 10000),
        # Multi-byte JSON-like repetitive + varying runs
        "text_like": (b'{"id":"Q12345","type":"item","labels":{"en":{"language":"en","value":"example"}}}\n' * 12000),
        # 900K high-entropy stress (forces > 768 distinct short-7 words -> tests slot8 overflow!)
        "stress_900k": bytes(((i * 1103515245 + 12345) >> 16) & 0xFF for i in range(900_000)),
        # Semi-random mixed runs (exercises Open + slot8 overflow + LONG + evac)
        "semi_rand": b"".join(
            bytes([(i * 37 + j) & 0x7F for j in range(1 + (i % 23))]) + bytes([65 + (i % 26)]) * (1 + (i % 7))
            for i in range(45_000)
        ),
    }
    rng = random.Random(20261215)
    # Multi-stream concatenation
    ms_raw = cases["text_like"][:200_000] + cases["periodic_mix"][:200_000]
    ms_bz2 = bz2.compress(cases["text_like"][:200_000], 9) + bz2.compress(cases["periodic_mix"][:200_000], 1)
    p_bz = tmp_dir / "multistream.bz2"
    p_raw = tmp_dir / "multistream.raw"
    p_bz.write_bytes(ms_bz2)
    p_raw.write_bytes(ms_raw)
    valid.append(("multistream", p_bz, p_raw))

    for name, raw in cases.items():
        p_raw = tmp_dir / f"{name}.raw"
        p_bz = tmp_dir / f"{name}.bz2"
        p_raw.write_bytes(raw)
        p_bz.write_bytes(bz2.compress(raw, 9))
        valid.append((name, p_bz, p_raw))

    # Malformed streams (truncated + single-bit-flipped across text_like & semi_rand)
    malformed = []
    base_bz = (tmp_dir / "text_like.bz2").read_bytes()
    for frac_i, frac in enumerate([0.05, 0.25, 0.5, 0.75, 0.95, 0.99]):
        p = tmp_dir / f"trunc_{frac_i}.bz2"
        p.write_bytes(base_bz[: max(1, int(len(base_bz) * frac))])
        malformed.append((f"trunc_{frac_i}", p))
    for flip_i in range(16):
        b = bytearray(base_bz)
        pos = rng.randrange(4, len(b))
        b[pos] ^= 1 << rng.randrange(8)
        p = tmp_dir / f"flip_{flip_i}.bz2"
        p.write_bytes(bytes(b))
        malformed.append((f"flip_{flip_i}", p))
    return valid, malformed


def run_verify(bz2_path: Path, arms: list[str], variant: str = "default") -> None:
    scratch = bz2_path.parent
    raw_path = scratch / "wikidata.raw"
    if not raw_path.exists():
        print("Decompressing wikidata.bz2 reference with Python bz2...", flush=True)
        raw_bytes = bz2.decompress(bz2_path.read_bytes())
        h = hashlib.sha256(raw_bytes).hexdigest()
        assert h == "3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf", f"bad raw sha {h}"
        raw_path.write_bytes(raw_bytes)
        print(f"Reference wikidata.raw verified ({len(raw_bytes)} B, sha256={h})", flush=True)

    valid_cases, malformed_cases = make_synthetic_cases(scratch / "synth")

    # Stock malformed reference replies
    s_exe = OUT / variant / "S" / "driver"
    stock_mal = {}
    for name, mp in malformed_cases:
        for route in ("seq", "bz_t2"):
            r = subprocess.run([str(s_exe), "malformed", str(mp), route], capture_output=True, text=True, check=True)
            stock_mal[(name, route)] = r.stdout.strip()

    for arm in arms:
        exe = OUT / variant / arm / "driver"
        # 1. Full Wikidata x1 across all 4 routes
        r = subprocess.run([str(exe), "verify", str(bz2_path), str(raw_path)], capture_output=True, text=True, check=True)
        assert r.stdout.count("VERIFY_OK") == 4, r.stdout
        # 2. All synthetic valid edge/stress cases across all 4 routes
        for name, vp, rp in valid_cases:
            r = subprocess.run([str(exe), "verify", str(vp), str(rp)], capture_output=True, text=True, check=True)
            assert r.stdout.count("VERIFY_OK") == 4, f"{arm} failed {name}: {r.stdout}"
        # 3. Malformed-input parity against S
        for name, mp in malformed_cases:
            for route in ("seq", "bz_t2"):
                r = subprocess.run([str(exe), "malformed", str(mp), route], capture_output=True, text=True, check=True)
                got = r.stdout.strip()
                exp = stock_mal[(name, route)]
                assert got == exp, f"{arm} malformed mismatch on {name}/{route}: got {got!r} != stock {exp!r}"
        print(f"GATE0 PASS {variant}/{arm}: wikidata(4 routes) + {len(valid_cases)} synthetic(4 routes) + {len(malformed_cases)*2} malformed exact!", flush=True)


def run_one_bench(exe: Path, bz2_path: Path, copies: int, route: str, passes: int, cpu_pin: str | None) -> dict:
    cmd = [str(exe), "bench", str(bz2_path), str(copies), route, str(passes)]
    if cpu_pin is not None:
        cmd = ["taskset", "-c", cpu_pin] + cmd
    r = subprocess.run(cmd, capture_output=True, text=True, check=True)
    walls, ticks, minflts, execs, waits = [], [], [], [], []
    hwm = 0
    bytes_out = 0
    fold = 0
    for line in r.stdout.splitlines():
        parts = line.split()
        if parts[0] == "pass":
            idx = int(parts[1])
            if idx > 0:  # skip pass 0 warmup
                walls.append(int(parts[2]))
                ticks.append(int(parts[3]))
                minflts.append(int(parts[4]))
                if len(parts) >= 11:
                    execs.append(int(parts[9]))
                    waits.append(int(parts[10]))
            bytes_out = int(parts[6])
            fold = int(parts[8])
        elif parts[0] == "hwm_kb":
            hwm = int(parts[1])
    return {
        "wall_ms": statistics.median(walls) / 1e6,
        "exec_ms": (statistics.median(execs) / 1e6) if execs else (statistics.median(walls) / 1e6),
        "wait_ms": (statistics.median(waits) / 1e6) if waits else 0.0,
        "walls_ns": walls,
        "ticks": statistics.median(ticks),
        "minflt": statistics.median(minflts),
        "hwm_kb": hwm,
        "bytes": bytes_out,
        "fold": fold,
    }


def geom_ci(ratios: list[float]) -> tuple[float, float, float]:
    logs = [math.log(x) for x in ratios]
    m = sum(logs) / len(logs)
    if len(logs) < 2:
        g = math.exp(m)
        return g, g, g
    sd = math.sqrt(sum((x - m) ** 2 for x in logs) / (len(logs) - 1))
    # 95% t critical (df = n-1)
    t_crit = {1: 12.706, 2: 4.303, 3: 3.182, 4: 2.776, 5: 2.571, 6: 2.447, 7: 2.365, 8: 2.306, 9: 2.262}.get(
        len(logs) - 1, 2.0
    )
    half = t_crit * sd / math.sqrt(len(logs))
    return math.exp(m), math.exp(m - half), math.exp(m + half)


def run_stage1(bz2_path: Path, arms: list[str], variant: str = "default") -> None:
    print(f"\n=== STAGE 1 PAIRED ABLATION ({variant}, wikidata x1 seq pinned CPU 0, 5 interleaved rounds x 4 passes) ===", flush=True)
    rounds = 5
    execs = {a: [] for a in arms}
    walls = {a: [] for a in arms}
    waits = {a: [] for a in arms}
    hwms = {a: [] for a in arms}
    expected_fold = None
    for rnd in range(rounds):
        order = list(arms) if rnd % 2 == 0 else list(reversed(arms))
        for arm in order:
            exe = OUT / variant / arm / "driver"
            res = run_one_bench(exe, bz2_path, 1, "seq", 4, "0")
            if expected_fold is None:
                expected_fold = res["fold"]
            else:
                assert res["fold"] == expected_fold, f"fold mismatch on {arm}"
            execs[arm].append(res["exec_ms"])
            walls[arm].append(res["wall_ms"])
            waits[arm].append(res["wait_ms"])
            hwms[arm].append(res["hwm_kb"])
    s_hwm = statistics.median(hwms["S"])
    print(f"{'Arm':6s} | {'Exec ms':>8s} | {'Exec Ratio vs S [95% CI]':>24s} | {'Wins':>5s} | {'Wall ms':>8s} | {'Wait ms':>7s} | {'VmHWM':>7s}")
    print("-" * 82)
    for arm in arms:
        med_e = statistics.median(execs[arm])
        med_w = statistics.median(walls[arm])
        med_wt = statistics.median(waits[arm])
        hwm = statistics.median(hwms[arm])
        if arm == "S":
            print(f"{arm:6s} | {med_e:8.2f} | {'1.0000 (baseline)':>24s} | {'-':>5s} | {med_w:8.2f} | {med_wt:7.1f} | {hwm:7.0f}")
        else:
            ratios = [c / s for c, s in zip(execs[arm], execs["S"])]
            g, lo, hi = geom_ci(ratios)
            wins = sum(1 for r in ratios if r < 1.0)
            print(f"{arm:6s} | {med_e:8.2f} | {g:6.4f} [{lo:6.4f}, {hi:6.4f}] | {wins:2d}/{rounds:<2d} | {med_w:8.2f} | {med_wt:7.1f} | {hwm:7.0f}")


def main() -> None:
    cmd = sys.argv[1]
    if cmd == "build":
        variant = sys.argv[2]
        arms = sys.argv[3:] or ARMS
        for a in arms:
            build_arm(a, variant)
    elif cmd == "verify":
        bz2_path = Path(sys.argv[2])
        arms = sys.argv[3:] or ARMS
        run_verify(bz2_path, arms, "default")
    elif cmd == "stage1":
        bz2_path = Path(sys.argv[2])
        arms = sys.argv[3:] or ARMS
        run_stage1(bz2_path, arms, "default")
    else:
        raise SystemExit(f"unknown cmd {cmd}")


if __name__ == "__main__":
    main()
