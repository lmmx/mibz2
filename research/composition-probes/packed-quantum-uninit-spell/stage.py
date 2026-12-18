#!/usr/bin/env python3
"""Stage isolated builds of `packed-quantum-uninit-spell` into `target/pq-probe/<name>`.

Root `src/`, `Cargo.toml`, `Cargo.lock`, and `bench/workstation-queue.txt` stay untouched.
Supports:
  --mode multi              Runtime-configurable factorial probe (all arms in one binary)
  --mode stock              Unmodified `origin/master` baseline binary
  --mode standalone --arm X Zero-dispatch compile-time-specialized binary for arm `X`
  --with-tests              Keep `tests/` and inject `tests.rs` into `src/open.rs`
"""

import argparse
import shutil
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]

ARM_BITS = {
    "stock": "0",
    "base": "0",
    "u": "F_UNINIT",
    "p": "F_PQ_AVX2",
    "p_safe": "F_PQ_SAFE",
    "s": "F_SELFDESC",
    "sd": "F_SELFDESC | F_SLOT_DEDUP",
    "w": "F_WIDE_SPELL",
    "o": "F_ORD_INDUCE",
    "u_o": "F_UNINIT | F_ORD_INDUCE",
    "u_s": "F_UNINIT | F_SELFDESC",
    "u_sd": "F_UNINIT | F_SELFDESC | F_SLOT_DEDUP",
    "p_s": "F_PQ_AVX2 | F_SELFDESC",
    "p_sd": "F_PQ_AVX2 | F_SELFDESC | F_SLOT_DEDUP",
    "p_u": "F_PQ_AVX2 | F_UNINIT",
    "p_safe_u_s": "F_PQ_SAFE | F_UNINIT | F_SELFDESC",
    "w_s": "F_WIDE_SPELL | F_SELFDESC",
    "w_u_s": "F_WIDE_SPELL | F_UNINIT | F_SELFDESC",
    "w_u_sd": "F_WIDE_SPELL | F_UNINIT | F_SELFDESC | F_SLOT_DEDUP",
    "w_u_s_o": "F_WIDE_SPELL | F_UNINIT | F_SELFDESC | F_ORD_INDUCE",
    "p_u_s": "F_PQ_AVX2 | F_UNINIT | F_SELFDESC",
    "p_u_sd": "F_PQ_AVX2 | F_UNINIT | F_SELFDESC | F_SLOT_DEDUP",
    "p_u_s_o": "F_PQ_AVX2 | F_UNINIT | F_SELFDESC | F_ORD_INDUCE",
    "p_u_sd_o": "F_PQ_AVX2 | F_UNINIT | F_SELFDESC | F_SLOT_DEDUP | F_ORD_INDUCE",
}


def make_const_probe_cfg(arm: str) -> str:
    expr = ARM_BITS[arm]
    return f"""//! Compile-time-specialized zero-dispatch configuration for arm `{arm}`.
#![forbid(unsafe_code)]

pub const F_UNINIT: u32 = 1 << 0;
pub const F_PQ_AVX2: u32 = 1 << 1;
pub const F_PQ_SAFE: u32 = 1 << 2;
pub const F_SELFDESC: u32 = 1 << 3;
pub const F_SLOT_DEDUP: u32 = 1 << 4;
pub const F_WIDE_SPELL: u32 = 1 << 5;
pub const F_ORD_INDUCE: u32 = 1 << 6;

const FIXED_MODE: u32 = {expr};

#[inline(always)]
pub fn set_mode(_bits: u32) {{}}

#[inline(always)]
pub fn mode() -> u32 {{
    FIXED_MODE
}}

#[inline(always)]
pub fn has(flag: u32) -> bool {{
    (FIXED_MODE & flag) != 0
}}

pub fn parse_arm(_name: &str) -> u32 {{
    FIXED_MODE
}}
"""


def stage(
    dest: Path,
    mode: str,
    arm: str | None,
    with_tests: bool,
    fat_lto: bool,
    ab_arm: str | None = None,
    from_git_head: bool = False,
) -> None:
    import subprocess

    if dest.exists():
        shutil.rmtree(dest)
    dest.mkdir(parents=True, exist_ok=True)

    if from_git_head:
        inputs = (
            "Cargo.toml",
            "Cargo.lock",
            "rust-toolchain.toml",
            "README.md",
            "src",
            "examples",
            "tests",
            "benches",
            "research/composition-probes/cycle-tape-emitter-i9/src",
            str(HERE.relative_to(ROOT)),
        )
        archive = subprocess.check_output(["git", "archive", "HEAD", *inputs], cwd=ROOT)
        subprocess.run(["tar", "-x", "-C", str(dest)], input=archive, check=True)
        probe_src = dest / HERE.relative_to(ROOT)
    else:
        for name in ("Cargo.toml", "Cargo.lock"):
            shutil.copy2(ROOT / name, dest / name)
        shutil.copytree(ROOT / "src", dest / "src")
        (dest / "examples").mkdir()
        if ab_arm is not None:
            shutil.copy2(ROOT / "examples" / "ab.rs", dest / "examples" / "ab.rs")
            if (ROOT / "tests").exists():
                shutil.copytree(ROOT / "tests", dest / "tests")
            if (ROOT / "benches").exists():
                shutil.copytree(ROOT / "benches", dest / "benches")
            if (ROOT / "README.md").exists():
                shutil.copy2(ROOT / "README.md", dest / "README.md")
        elif with_tests and (ROOT / "tests").exists():
            shutil.copytree(ROOT / "tests", dest / "tests")
        probe_src = HERE

    if ab_arm is not None:
        ab_path = dest / "examples" / "ab.rs"
        ab_src = ab_path.read_text()
        enum_needle = "enum Decoder {\n    Mibz2,"
        # the parse fallthrough: the eager occupancy arms (0.5.33 recalibration recipe) widen it
        parse_needle = next(
            (n for n in ("            _ => match (occ_arm(name), oce_arm(name)) {",
                         "            _ => match occ_arm(name) {") if ab_src.count(n) == 1),
            "            _ => match occ_arm(name) {",
        )
        decode_needle = (
            "        Decoder::Mibz2 if threads == 1 => drain(mibz2::BzReader::new(open()?), h, last),"
        )
        cmd_needle = '        Some("child") => {\n'
        assert ab_src.count(enum_needle) == 1, "unexpected examples/ab.rs Decoder enum needle"
        assert ab_src.count(parse_needle) == 1, "unexpected examples/ab.rs parse needle"
        assert ab_src.count(decode_needle) == 1, "unexpected examples/ab.rs decode needle"
        assert ab_src.count(cmd_needle) == 1, "unexpected examples/ab.rs cmd needle"
        assert "fn pq_whole_run" not in ab_src
        ab_src = ab_src.replace(
            enum_needle,
            "enum Decoder {\n    PqWhole(&'static str),\n    Mibz2,",
            1,
        )
        ab_src = ab_src.replace(
            parse_needle,
            f'            "{ab_arm}" => Decoder::PqWhole("{ab_arm}"),\n' + parse_needle,
            1,
        )
        ab_src = ab_src.replace(
            decode_needle,
            "        Decoder::PqWhole(name) => pq_whole_run(name, threads, path, h, last),\n"
            + decode_needle,
            1,
        )
        ab_src = ab_src.replace(
            cmd_needle,
            '        Some("check-pq-x4") => check_pq_x4(),\n' + cmd_needle,
            1,
        )
        driver_src = (probe_src / "ab_driver.rs").read_text().replace(
            "// PQ_ASSERT_ARM",
            f'assert_eq!(arm, "{ab_arm}", "standalone binary built for {ab_arm}");',
            1,
        )
        ab_path.write_text(ab_src + "\n" + driver_src)
    else:
        # Strip unrelated examples/benches from staged Cargo.toml and register our driver
        lines = (dest / "Cargo.toml").read_text().splitlines()
        out_lines = []
        skip = False
        for ln in lines:
            if ln.startswith(("[[example]]", "[[bench]]")):
                skip = True
            elif ln.startswith("[[test]]") and not with_tests:
                skip = True
            elif ln.startswith("["):
                skip = False
            if not skip:
                out_lines.append(ln)
        out_lines.append('\n[[example]]\nname = "pq_driver"\npath = "examples/pq_driver.rs"\n')
        (dest / "Cargo.toml").write_text("\n".join(out_lines) + "\n")

        driver = (probe_src / "driver.rs").read_text()
        if mode == "stock":
            driver = driver.replace("// PROBE_SET_ARM", 'assert_eq!(arm, "stock");')
            (dest / "examples" / "pq_driver.rs").write_text(driver)
            return
        if mode == "standalone":
            assert arm in ARM_BITS, f"unknown arm {arm}"
            driver = driver.replace(
                "// PROBE_SET_ARM",
                f'assert_eq!(arm, "{arm}", "standalone binary built for {arm}");',
            )
        else:
            driver = driver.replace(
                "// PROBE_SET_ARM",
                "mibz2::probe_cfg::set_mode(mibz2::probe_cfg::parse_arm(arm));",
            )
        (dest / "examples" / "pq_driver.rs").write_text(driver)

    if mode == "stock":
        return

    if mode == "standalone":
        assert arm in ARM_BITS, f"unknown arm {arm}"
        (dest / "src" / "probe_cfg.rs").write_text(make_const_probe_cfg(arm))
    else:
        shutil.copy2(probe_src / "probe_cfg.rs", dest / "src" / "probe_cfg.rs")

    shutil.copy2(probe_src / "uninit_out.rs", dest / "src" / "open" / "uninit_out.rs")
    shutil.copy2(probe_src / "packed_quantum.rs", dest / "src" / "open" / "packed_quantum.rs")

    # 1. Patch src/lib.rs to expose probe_cfg
    lib_path = dest / "src" / "lib.rs"
    lib_src = lib_path.read_text()
    assert "pub mod bits;" in lib_src
    lib_src = lib_src.replace("pub mod bits;", "pub mod probe_cfg;\npub mod bits;", 1)
    lib_path.write_text(lib_src)

    # 2. Patch src/open.rs
    open_path = dest / "src" / "open.rs"
    open_src = open_path.read_text()

    old_k = """    inline16: Vec<[u8; INLINE]>,
    lens: Vec<u8>,"""
    new_k = """    inline16: Vec<[u8; INLINE]>,
    lens: Vec<u8>,
    uq_spill: uninit_out::UqSpill,
    pq_arena: packed_quantum::PackedQuantumArena,
    slot16_ready: bool,"""
    assert old_k in open_src
    open_src = open_src.replace(old_k, new_k, 1)

    old_mod = "mod out_tail_tour;"
    new_mod = "mod out_tail_tour;\nmod packed_quantum;\nmod uninit_out;"
    assert old_mod in open_src
    open_src = open_src.replace(old_mod, new_mod, 1)

    # Wire construct_capped: when F_UNINIT is active on the hot OutQ16 path, skip out.resize(..., 0)
    old_cc = """        // the walk's buffer, `n` bytes and its copies' 16: the queues' until the walk
        out.resize(n as usize + INLINE, 0);
        #[cfg(feature = "ideal-construction")]
        if let Some((lo, hi)) = crate::ideal::construction::keep_interval(records, n, p) {
            return self.construct_in::<INDUCE, QUEUE>(records, n, p, limit, lo, hi, &mut out[..]);
        }
        let (f, ns, heads, over) = if QUEUE && injective && limit == LIMIT {
            self.construct_first_slot8(records, p, cap, &mut out[..], avx2)
        } else {"""
    new_cc = """        // U: Zero-Zero-Fill OutQ16 + FlatUninit + TourUninit
        if INDUCE && QUEUE && injective && limit == LIMIT && crate::probe_cfg::has(crate::probe_cfg::F_UNINIT) {
            let need = n as usize + uninit_out::OUT_SLACK;
            out.clear();
            if out.capacity() < need {
                out.reserve(need);
            }
            // SAFETY: `out.capacity() >= need` and `out.len() == 0`.
            let uninit_slice = unsafe { uninit_out::raw_uninit_slice(out, need) };
            let (f, ns, heads, over) = uninit_out::construct_first_slot8_uninit(
                &mut self.edges,
                &mut self.uq_spill,
                records,
                p,
                cap,
                uninit_slice,
                avx2,
            );
            if over || f.m > cap.m || ns > cap.strips {
                return None;
            }
            return Some(self.finish_outq_uninit(&f, ns, n, &heads, out));
        }
        // the walk's buffer, `n` bytes and its copies' 16 (or 32 for PackedQuantum)
        let slack = if crate::probe_cfg::has(crate::probe_cfg::F_PQ_AVX2 | crate::probe_cfg::F_PQ_SAFE) {
            uninit_out::OUT_SLACK
        } else {
            INLINE
        };
        out.resize(n as usize + slack, 0);
        #[cfg(feature = "ideal-construction")]
        if let Some((lo, hi)) = crate::ideal::construction::keep_interval(records, n, p) {
            return self.construct_in::<INDUCE, QUEUE>(records, n, p, limit, lo, hi, &mut out[..]);
        }
        let (f, ns, heads, over) = if QUEUE && injective && limit == LIMIT {
            self.construct_first_slot8(records, p, cap, &mut out[..], avx2)
        } else {"""
    assert old_cc in open_src
    open_src = open_src.replace(old_cc, new_cc, 1)

    # Clear slot16_ready on the !INDUCE inline_words path as well.
    old_iw = """            inline_words(
                &self.spelling,
                &self.offsets,
                &mut self.inline16,"""
    new_iw = """            self.slot16_ready = false;
            inline_words(
                &self.spelling,
                &self.offsets,
                &mut self.inline16,"""
    assert old_iw in open_src
    open_src = open_src.replace(old_iw, new_iw, 1)

    # Route non-uninit induced_out_scratch_flat through induced_out_scratch_flat_init when any
    # induce/seal flag (O or S) is enabled
    old_ind = "        return self.induced_out_scratch_flat(ns, n, thin, stats, tail);"
    new_ind = """        if crate::probe_cfg::has(crate::probe_cfg::F_ORD_INDUCE | crate::probe_cfg::F_SELFDESC) {
            return self.induced_out_scratch_flat_init(ns, n, thin, stats, tail);
        }
        self.slot16_ready = false;
        return self.induced_out_scratch_flat(ns, n, thin, stats, tail);"""
    assert old_ind in open_src
    open_src = open_src.replace(old_ind, new_ind, 1)

    # Add finish_outq_uninit helper to Kernel
    finish_uninit_code = """
    fn prep_strips_uninit(&mut self, f: &First, ns: usize, n: u32) -> Counts {
        let stats = Counts {
            n: n as usize,
            runs: f.runs,
            retained: f.m as usize,
            thick: ns,
            ..Counts::default()
        };
        let all = std::array::from_fn(|a| f.thin[a] + f.thick_rows[a]);
        assert!(f.m > 0 && all.iter().sum::<u32>() == n);
        let first = starts(all);
        let mut write = starts(f.thick);
        let need = self.arena_words(ns, f.m as usize);
        if self.edges.len() < need {
            let add = need - self.edges.len();
            self.edges.reserve_exact(add);
            self.edges.resize(need, 0);
        }
        {
            let (strips_raw, rest_edges) = self.edges.split_at_mut(3 * ns);
            let image_order = &mut rest_edges[..ns];
            for i in 0..ns {
                let sw = &mut strips_raw[3 * i..3 * i + 3];
                let byte = (sw[2] & 0xFF) as u8;
                let a = usize::from(byte);
                sw[1] += first[a];
                image_order[write[a] as usize] = i as u32;
                write[a] += 1;
            }
        }
        self.bands.clear();
        self.spelling.clear();
        if n >= 65_536 {
            self.spelling.reserve_exact(48 * 1024);
        }
        self.offsets.clear();
        stats
    }

    #[allow(clippy::too_many_arguments)]
    fn finish_outq_uninit(
        &mut self,
        f: &First,
        ns: usize,
        n: u32,
        heads: &uninit_out::UqHeads,
        out: &mut Vec<u8>,
    ) -> (Counts, u32, u32) {
        let mut stats = self.prep_strips_uninit(f, ns, n);
        let need = n as usize + uninit_out::OUT_SLACK;
        // SAFETY: `construct_capped` ensured `out.capacity() >= need` and `out.len() == 0`.
        let uninit_slice = unsafe { uninit_out::raw_uninit_slice(out, need) };
        let free_off = heads.free_offset();
        let cursors = self.induced_out_scratch_flat_uninit(
            ns,
            n,
            &f.thin,
            &mut stats,
            &mut uninit_slice[free_off..],
        );
        let m = f.m;
        let mark = f.mark;
        stats.bands = self.bands.len();
        let bits = (u32::BITS - (m - 1).leading_zeros()).max(1);
        let wide = self.lens.len() - 1 > (u32::MAX >> bits) as usize;
        if self.edges.len() < m as usize {
            self.edges.resize(m as usize, 0);
        }
        self.extra.clear();
        if wide {
            self.extra.resize(m as usize, 0);
        }
        stats.table_bytes = 4 * (m as usize + self.extra.len());
        self.predecessor = None;
        uninit_out::wire_fwd_edges_uninit(
            uninit_slice,
            &self.uq_spill,
            heads,
            &self.bands,
            &cursors,
            bits,
            wide,
            &mut self.edges,
            &mut self.extra,
        );
        (stats, mark, bits)
    }
"""
    anchor_fw = "    #[allow(clippy::too_many_arguments)]\n    fn finish_with<"
    assert anchor_fw in open_src
    open_src = open_src.replace(anchor_fw, finish_uninit_code + "\n" + anchor_fw, 1)

    # Patch walk() to dispatch to PackedQuantumArena or u16 composed tour
    old_walk = """        #[cfg(feature = "out-scratch-flat")]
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
        }"""
    new_walk = """        #[cfg(feature = "out-scratch-flat")]
        if self.predecessor.is_none() && self.extra.is_empty() {
            let uninit = crate::probe_cfg::has(crate::probe_cfg::F_UNINIT);
            let pq_avx2 = crate::probe_cfg::has(crate::probe_cfg::F_PQ_AVX2);
            let pq_safe = crate::probe_cfg::has(crate::probe_cfg::F_PQ_SAFE);
            let selfdesc = crate::probe_cfg::has(crate::probe_cfg::F_SELFDESC) && self.slot16_ready;
            let inline_long = crate::probe_cfg::has(crate::probe_cfg::F_SELFDESC);
            let wide = crate::probe_cfg::has(crate::probe_cfg::F_WIDE_SPELL);

            if pq_avx2 || pq_safe {
                let ok = match (uninit, pq_avx2, selfdesc, inline_long) {
                    (false, true, false, false) => self.pq_arena.try_walk::<false, true, false, false>(
                        &mut self.edges[..m], mark, bits, &self.inline16, &self.lens, &self.spelling, n, out,
                    ),
                    (false, false, false, false) => self.pq_arena.try_walk::<false, false, false, false>(
                        &mut self.edges[..m], mark, bits, &self.inline16, &self.lens, &self.spelling, n, out,
                    ),
                    (false, true, true, true) => self.pq_arena.try_walk::<false, true, true, true>(
                        &mut self.edges[..m], mark, bits, &self.inline16, &self.lens, &self.spelling, n, out,
                    ),
                    (false, true, false, true) => self.pq_arena.try_walk::<false, true, false, true>(
                        &mut self.edges[..m], mark, bits, &self.inline16, &self.lens, &self.spelling, n, out,
                    ),
                    (true, true, false, false) => self.pq_arena.try_walk::<true, true, false, false>(
                        &mut self.edges[..m], mark, bits, &self.inline16, &self.lens, &self.spelling, n, out,
                    ),
                    (true, true, true, true) => self.pq_arena.try_walk::<true, true, true, true>(
                        &mut self.edges[..m], mark, bits, &self.inline16, &self.lens, &self.spelling, n, out,
                    ),
                    (true, true, false, true) => self.pq_arena.try_walk::<true, true, false, true>(
                        &mut self.edges[..m], mark, bits, &self.inline16, &self.lens, &self.spelling, n, out,
                    ),
                    (true, false, true, true) => self.pq_arena.try_walk::<true, false, true, true>(
                        &mut self.edges[..m], mark, bits, &self.inline16, &self.lens, &self.spelling, n, out,
                    ),
                    (true, false, false, true) => self.pq_arena.try_walk::<true, false, false, true>(
                        &mut self.edges[..m], mark, bits, &self.inline16, &self.lens, &self.spelling, n, out,
                    ),
                    (true, false, false, false) => self.pq_arena.try_walk::<true, false, false, false>(
                        &mut self.edges[..m], mark, bits, &self.inline16, &self.lens, &self.spelling, n, out,
                    ),
                    _ => self.pq_arena.try_walk::<false, false, false, false>(
                        &mut self.edges[..m], mark, bits, &self.inline16, &self.lens, &self.spelling, n, out,
                    ),
                };
                if ok {
                    return;
                }
            } else if uninit || selfdesc || inline_long || wide {
                let ok = match (uninit, selfdesc, inline_long, wide) {
                    (true, false, false, false) => self.tour.try_walk_composed::<true, false, false, false>(
                        &mut self.edges[..m], mark, bits, &self.inline16, &self.lens, &self.spelling, n, out,
                    ),
                    (true, true, true, false) => self.tour.try_walk_composed::<true, true, true, false>(
                        &mut self.edges[..m], mark, bits, &self.inline16, &self.lens, &self.spelling, n, out,
                    ),
                    (true, false, true, false) => self.tour.try_walk_composed::<true, false, true, false>(
                        &mut self.edges[..m], mark, bits, &self.inline16, &self.lens, &self.spelling, n, out,
                    ),
                    (true, true, true, true) => self.tour.try_walk_composed::<true, true, true, true>(
                        &mut self.edges[..m], mark, bits, &self.inline16, &self.lens, &self.spelling, n, out,
                    ),
                    (true, false, true, true) => self.tour.try_walk_composed::<true, false, true, true>(
                        &mut self.edges[..m], mark, bits, &self.inline16, &self.lens, &self.spelling, n, out,
                    ),
                    (false, false, false, true) => self.tour.try_walk_composed::<false, false, false, true>(
                        &mut self.edges[..m], mark, bits, &self.inline16, &self.lens, &self.spelling, n, out,
                    ),
                    (false, true, true, true) => self.tour.try_walk_composed::<false, true, true, true>(
                        &mut self.edges[..m], mark, bits, &self.inline16, &self.lens, &self.spelling, n, out,
                    ),
                    (false, false, true, true) => self.tour.try_walk_composed::<false, false, true, true>(
                        &mut self.edges[..m], mark, bits, &self.inline16, &self.lens, &self.spelling, n, out,
                    ),
                    (false, true, true, false) => self.tour.try_walk_composed::<false, true, true, false>(
                        &mut self.edges[..m], mark, bits, &self.inline16, &self.lens, &self.spelling, n, out,
                    ),
                    (false, false, true, false) => self.tour.try_walk_composed::<false, false, true, false>(
                        &mut self.edges[..m], mark, bits, &self.inline16, &self.lens, &self.spelling, n, out,
                    ),
                    _ => self.tour.try_walk(
                        &mut self.edges[..m], true, mark, bits, &self.inline16, &self.lens, &self.spelling, n, out,
                    ),
                };
                if ok {
                    return;
                }
            } else if self.tour.try_walk(
                &mut self.edges[..m], true, mark, bits, &self.inline16, &self.lens, &self.spelling, n, out,
            ) {
                return;
            }
        }
        // Guarantee `out` is safely initialized before any fallback walk (`lanes` / `walk_slices`).
        if out.len() < n + INLINE {
            out.resize(n + INLINE, 0);
        }"""
    assert old_walk in open_src
    open_src = open_src.replace(old_walk, new_walk, 1)

    # Patch try_run_with_settle (#3577 production entry for both decode_parallel and BzReader)
    old_settle = """        match self.tour.try_walk_settle(
            &mut self.edges[..stats.retained],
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
        ) {"""
    new_settle = """        let eligible = self.predecessor.is_none() && self.extra.is_empty();
        let pq_avx2 = crate::probe_cfg::has(crate::probe_cfg::F_PQ_AVX2);
        let pq_safe = crate::probe_cfg::has(crate::probe_cfg::F_PQ_SAFE);
        let uninit = crate::probe_cfg::has(crate::probe_cfg::F_UNINIT);
        let selfdesc = crate::probe_cfg::has(crate::probe_cfg::F_SELFDESC) && self.slot16_ready;
        let inline_long = crate::probe_cfg::has(crate::probe_cfg::F_SELFDESC);
        let outcome = if pq_avx2 || pq_safe {
            match (pq_avx2, selfdesc, inline_long) {
                (true, true, true) => self.pq_arena.try_walk_settle::<true, true, true, true>(
                    &mut self.edges[..stats.retained], eligible, mark, bits,
                    &self.inline16, &self.lens, &self.spelling, n, out, rle_runs, k,
                ),
                (true, false, true) => self.pq_arena.try_walk_settle::<true, false, true, true>(
                    &mut self.edges[..stats.retained], eligible, mark, bits,
                    &self.inline16, &self.lens, &self.spelling, n, out, rle_runs, k,
                ),
                (true, false, false) => self.pq_arena.try_walk_settle::<true, false, false, true>(
                    &mut self.edges[..stats.retained], eligible, mark, bits,
                    &self.inline16, &self.lens, &self.spelling, n, out, rle_runs, k,
                ),
                (false, true, true) => self.pq_arena.try_walk_settle::<false, true, true, true>(
                    &mut self.edges[..stats.retained], eligible, mark, bits,
                    &self.inline16, &self.lens, &self.spelling, n, out, rle_runs, k,
                ),
                (false, false, true) => self.pq_arena.try_walk_settle::<false, false, true, true>(
                    &mut self.edges[..stats.retained], eligible, mark, bits,
                    &self.inline16, &self.lens, &self.spelling, n, out, rle_runs, k,
                ),
                _ => self.pq_arena.try_walk_settle::<false, false, false, true>(
                    &mut self.edges[..stats.retained], eligible, mark, bits,
                    &self.inline16, &self.lens, &self.spelling, n, out, rle_runs, k,
                ),
            }
        } else if uninit {
            self.tour.try_walk_settle_uninit::<true>(
                &mut self.edges[..stats.retained],
                eligible,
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
        } else {
            self.tour.try_walk_settle(
                &mut self.edges[..stats.retained],
                eligible,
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
        match outcome {"""
    assert old_settle in open_src
    open_src = open_src.replace(old_settle, new_settle, 1)

    if with_tests:
        open_src += "\n" + (probe_src / "tests.rs").read_text()
    open_path.write_text(open_src)

    # 3. Patch src/open/out_tail_tour.rs to add try_walk_composed and try_walk_settle_uninit wrappers
    tour_path = dest / "src" / "open" / "out_tail_tour.rs"
    tour_src = tour_path.read_text()
    wrapper = """
    #[allow(clippy::too_many_arguments)]
    pub(super) fn try_walk_composed<
        const UNINIT: bool,
        const SLOT16: bool,
        const INLINE_LONG: bool,
        const WIDE_SPELL: bool,
    >(
        &mut self,
        links: &mut [u32],
        root: u32,
        bits: u32,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
        out: &mut Vec<u8>,
    ) -> bool {
        super::uninit_out::try_walk_u16_composed::<UNINIT, SLOT16, INLINE_LONG, WIDE_SPELL>(
            &mut self.next_page,
            links,
            root,
            bits,
            slots,
            widths,
            long,
            n,
            out,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn try_walk_settle_uninit<const FUSED: bool>(
        &mut self,
        links: &mut [u32],
        eligible: bool,
        root: u32,
        bits: u32,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
        out: &mut Vec<u8>,
        rle_runs: &mut Vec<Run>,
        k: Kernels,
    ) -> SettleOutcome {
        super::uninit_out::try_walk_u16_settle_uninit::<FUSED>(
            &mut self.next_page,
            links,
            eligible,
            root,
            bits,
            slots,
            widths,
            long,
            n,
            out,
            rle_runs,
            k,
        )
    }
"""
    anchor_tw = "    pub(super) fn try_walk("
    assert anchor_tw in tour_src
    tour_src = tour_src.replace(anchor_tw, wrapper + "\n" + anchor_tw, 1)
    tour_path.write_text(tour_src)

    # 4. Patch src/open/endpoint/out_scratch_flat.rs: reset slot16_ready on induced_inline_short
    # and append osf_ext.rs
    osf_path = dest / "src" / "open" / "endpoint" / "out_scratch_flat.rs"
    osf_src = osf_path.read_text()
    old_is = """        let Kernel {
            endpoint,
            bands,
            spelling,
            edges,
            inline16,
            lens,
            ..
        } = self;"""
    new_is = """        let Kernel {
            endpoint,
            bands,
            spelling,
            edges,
            inline16,
            lens,
            slot16_ready,
            ..
        } = self;
        *slot16_ready = false;"""
    assert old_is in osf_src
    osf_src = osf_src.replace(old_is, new_is, 1)
    osf_src += "\n" + (probe_src / "osf_ext.rs").read_text()
    osf_path.write_text(osf_src)


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("dest", type=Path)
    ap.add_argument("--mode", choices=("multi", "stock", "standalone"), default="multi")
    ap.add_argument("--arm", default=None)
    ap.add_argument("--with-tests", action="store_true")
    ap.add_argument("--fat-lto", action="store_true")
    ap.add_argument("--ab-arm", default=None)
    ap.add_argument("--from-git-head", action="store_true")
    args = ap.parse_args()
    stage(args.dest, args.mode, args.arm, args.with_tests, args.fat_lto, args.ab_arm, args.from_git_head)
    print(f"staged {args.mode} (arm={args.arm}, ab_arm={args.ab_arm}, tests={args.with_tests}) -> {args.dest}")


if __name__ == "__main__":
    main()
