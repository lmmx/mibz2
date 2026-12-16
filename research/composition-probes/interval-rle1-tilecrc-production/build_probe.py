#!/usr/bin/env python3
"""Stage and build isolated zero-dispatch binaries for `interval-rle1-tilecrc-production`.

Zero edits to repository `src/`, `Cargo.toml`, or `Cargo.lock`.
Copies crate sources into `target/interval-rle1-tilecrc-production/<kind>`, applies the clean
zero-TLS overlay (`#![forbid(unsafe_code)]`), runs `cargo test --release --locked --lib`, and
builds separate full-LTO binaries for every arm.
"""
from __future__ import annotations

import os
import shutil
import subprocess
import sys
from pathlib import Path

PROBE_DIR = Path(__file__).resolve().parent
REPO_ROOT = PROBE_DIR.parents[2]
DEFAULT_OUT = REPO_ROOT / "target" / "interval-rle1-tilecrc-production"

ARMS: dict[str, tuple[str, list[str]]] = {
    "S": ("stock", []),
    "W": ("overlay", ["--cfg", "arm_w_only"]),
    "E": ("overlay", ["--cfg", "arm_e_only"]),
    "EW": ("overlay", ["--cfg", "arm_ew_prod"]),
    "EW_T16": ("overlay", ["--cfg", "arm_ew_prod", "--cfg", "crc_tile_16k"]),
    "EW_SKIP0": ("overlay", ["--cfg", "arm_ew_prod", "--cfg", "skip_empty_lit"]),
    "S_JCC": ("stock", ["-C", "llvm-args=-x86-align-branch-boundary=32", "-C", "llvm-args=-x86-align-branch=fused+jcc+jmp"]),
    "EW_JCC": ("overlay", ["--cfg", "arm_ew_prod", "-C", "llvm-args=-x86-align-branch-boundary=32", "-C", "llvm-args=-x86-align-branch=fused+jcc+jmp"]),
}


def replace_once(text: str, old: str, new: str, label: str) -> str:
    cnt = text.count(old)
    assert cnt == 1, f"{label}: expected 1 match, found {cnt}"
    return text.replace(old, new, 1)


def copy_base_crate(dst: Path, keep_tests: bool = False) -> None:
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir(parents=True)
    if keep_tests:
        shutil.copy2(REPO_ROOT / "Cargo.toml", dst / "Cargo.toml")
        for sub in ("examples", "tests", "benches"):
            if (REPO_ROOT / sub).exists():
                shutil.copytree(REPO_ROOT / sub, dst / sub)
        cte = REPO_ROOT / "research" / "composition-probes" / "cycle-tape-emitter-i9" / "src"
        if cte.exists():
            shutil.copytree(cte, dst / "research" / "composition-probes" / "cycle-tape-emitter-i9" / "src")
        if (REPO_ROOT / "README.md").exists():
            shutil.copy2(REPO_ROOT / "README.md", dst / "README.md")
    else:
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
    if (REPO_ROOT / "rust-toolchain.toml").exists():
        shutil.copy2(REPO_ROOT / "rust-toolchain.toml", dst / "rust-toolchain.toml")
    if (REPO_ROOT / "build.rs").exists():
        shutil.copy2(REPO_ROOT / "build.rs", dst / "build.rs")
    shutil.copytree(REPO_ROOT / "src", dst / "src")
    bin_dir = dst / "src" / "bin"
    bin_dir.mkdir(exist_ok=True)
    shutil.copy2(PROBE_DIR / "driver.rs", bin_dir / "driver.rs")


def apply_overlay(
    dst: Path,
    include_unit_tests: bool = False,
    *,
    arm_mode: str | None = None,
    probe_dir: Path = PROBE_DIR,
) -> None:
    if arm_mode not in (None, "w", "e", "ew"):
        raise ValueError(f"unknown arm_mode: {arm_mode!r}")
    if arm_mode is None:
        arm_consts = (
            "const ARM_HAS_E: bool = cfg!(any(arm_e_only, arm_ew_prod));\n"
            "const ARM_HAS_W: bool = cfg!(any(arm_w_only, arm_ew_prod));\n"
        )
    else:
        has_e = "true" if arm_mode in ("e", "ew") else "false"
        has_w = "true" if arm_mode in ("w", "ew") else "false"
        arm_consts = (
            f"const ARM_HAS_E: bool = {has_e};\n"
            f"const ARM_HAS_W: bool = {has_w};\n"
        )

    # 1. Copy interval_rle.rs into src/open/
    shutil.copy2(probe_dir / "interval_rle.rs", dst / "src" / "open" / "interval_rle.rs")

    # 2. Append tour_ext.rs into src/open/out_tail_tour.rs
    tour_path = dst / "src" / "open" / "out_tail_tour.rs"
    tour_text = tour_path.read_text(encoding="utf-8")
    ext_text = (probe_dir / "tour_ext.rs").read_text(encoding="utf-8")
    tour_path.write_text(tour_text + "\n" + ext_text, encoding="utf-8")

    # 3. Patch src/bwt.rs (add default trait method invert_runs_post_rle)
    bwt_path = dst / "src" / "bwt.rs"
    bt = bwt_path.read_text(encoding="utf-8")
    bt = replace_once(
        bt,
        """    /// Called only when `reads_runs` is true.
    fn invert_runs(
        &mut self,
        r: &crate::runs::Runs,
        n: usize,
        orig_ptr: u32,
        out: &mut Vec<u8>,
        k: crate::Kernels,
    ) -> bool {""",
        """    /// Whether this kernel may complete RLE1 + CRC-32 directly inside `invert_runs_post_rle`.
    fn supports_post_rle(&self) -> bool {
        false
    }

    /// Like `invert_runs`, but permits a kernel that integrates post-RLE1 decoding and
    /// CRC-32 into its walk to return `Some(computed_crc)` with `out` already holding the
    /// final post-RLE1 bytes. Returns `(done, None)` for normal raw pre-RLE1 output.
    fn invert_runs_post_rle(
        &mut self,
        r: &crate::runs::Runs,
        n: usize,
        orig_ptr: u32,
        out: &mut Vec<u8>,
        k: crate::Kernels,
    ) -> (bool, Option<u32>) {
        (self.invert_runs(r, n, orig_ptr, out, k), None)
    }

    /// Called only when `reads_runs` is true.
    fn invert_runs(
        &mut self,
        r: &crate::runs::Runs,
        n: usize,
        orig_ptr: u32,
        out: &mut Vec<u8>,
        k: crate::Kernels,
    ) -> bool {""",
        "bwt.rs invert_runs_post_rle",
    )
    bwt_path.write_text(bt, encoding="utf-8")

    # 4. Patch src/open.rs
    open_path = dst / "src" / "open.rs"
    t = open_path.read_text(encoding="utf-8")

    t = replace_once(
        t,
        "mod endpoint;\nmod lanes;",
        "mod endpoint;\n#[cfg(feature = \"out-scratch-flat\")]\nmod interval_rle;\nmod lanes;\n"
        + arm_consts,
        "open.rs mod interval_rle",
    )

    t = replace_once(
        t,
        """    /// the out-tail tour's page list (`out_tail_tour`)
    #[cfg(feature = "out-scratch-flat")]
    tour: out_tail_tour::Arena,
}""",
        """    /// the out-tail tour's page list (`out_tail_tour`)
    #[cfg(feature = "out-scratch-flat")]
    tour: out_tail_tour::Arena,
    #[cfg(feature = "out-scratch-flat")]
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
        """    fn induced_shipped<const COLLECT_RLE: bool>(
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
        return self.induced_out_scratch_flat::<COLLECT_RLE>(ns, n, first, thin, stats, tail);""",
        "open.rs induced_shipped sig",
    )

    t = replace_once(
        t,
        """    fn construct_capped<const INDUCE: bool, const QUEUE: bool>(
        &mut self,
        records: &[u16],
        injective: bool,
        n: u32,
        p: u32,
        limit: u32,
        cap: Cap,
        out: &mut Vec<u8>,
    ) -> Option<(Counts, u32, u32)> {""",
        """    fn construct_capped<const INDUCE: bool, const QUEUE: bool, const COLLECT_RLE: bool>(
        &mut self,
        records: &[u16],
        injective: bool,
        n: u32,
        p: u32,
        limit: u32,
        cap: Cap,
        out: &mut Vec<u8>,
    ) -> Option<(Counts, u32, u32)> {""",
        "open.rs construct_capped sig",
    )

    t = replace_once(
        t,
        "Some(self.finish::<INDUCE, QUEUE>(&f, ns, records, n, p, limit, queues, &heads))",
        "Some(self.finish::<INDUCE, QUEUE, COLLECT_RLE>(&f, ns, records, n, p, limit, queues, &heads))",
        "open.rs construct_capped finish call",
    )
    t = t.replace(
        "Some(self.finish::<INDUCE, QUEUE>(&f, ns, records, n, p, limit, out, &heads))",
        "Some(self.finish::<INDUCE, QUEUE, false>(&f, ns, records, n, p, limit, out, &heads))",
    )

    t = replace_once(
        t,
        """    fn finish<const INDUCE: bool, const QUEUE: bool>(
        &mut self,
        f: &First,
        ns: usize,
        records: &[u16],
        n: u32,
        p: u32,
        limit: u32,
        #[cfg(not(feature = "out-scratch-flat"))] out: &[u8],
        #[cfg(feature = "out-scratch-flat")] out: &mut [u8],
        heads: &outq::Heads,
    ) -> (Counts, u32, u32) {
        self.finish_with::<INDUCE, QUEUE, { outq::CHUNK }, { outq::STRIDE }>(
            f, ns, records, n, p, limit, out, heads,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn finish_with<
        const INDUCE: bool,
        const QUEUE: bool,
        const CHUNK: usize,
        const STRIDE: usize,
    >(""",
        """    fn finish<const INDUCE: bool, const QUEUE: bool, const COLLECT_RLE: bool>(
        &mut self,
        f: &First,
        ns: usize,
        records: &[u16],
        n: u32,
        p: u32,
        limit: u32,
        #[cfg(not(feature = "out-scratch-flat"))] out: &[u8],
        #[cfg(feature = "out-scratch-flat")] out: &mut [u8],
        heads: &outq::Heads,
    ) -> (Counts, u32, u32) {
        self.finish_with::<INDUCE, QUEUE, { outq::CHUNK }, { outq::STRIDE }, COLLECT_RLE>(
            f, ns, records, n, p, limit, out, heads,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn finish_with<
        const INDUCE: bool,
        const QUEUE: bool,
        const CHUNK: usize,
        const STRIDE: usize,
        const COLLECT_RLE: bool,
    >(""",
        "open.rs finish and finish_with sig",
    )
    t = t.replace("self.finish::<true, true>(", "self.finish::<true, true, false>(")
    t = t.replace("self.finish_with::<true, true,", "self.finish_with::<true, true,")
    # Also handle any direct finish_with::<true, true, CHUNK, STRIDE> call in fold/tests
    t = t.replace(
        "self.finish_with::<INDUCE, QUEUE, { outq::CHUNK }, { outq::STRIDE }>(",
        "self.finish_with::<INDUCE, QUEUE, { outq::CHUNK }, { outq::STRIDE }, false>(",
    )
    t = t.replace(
        "self.finish_with::<true, true, { outq::CHUNK }, { outq::STRIDE }>(",
        "self.finish_with::<true, true, { outq::CHUNK }, { outq::STRIDE }, false>(",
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
                self.induced_shipped::<COLLECT_RLE>(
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
            self.induced_shipped::<COLLECT_RLE>(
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
            wire_fwd_edges::<CHUNK, STRIDE, COLLECT_RLE>(
                out,
                &self.spill,
                heads,
                &self.bands,
                &cursors,
                bits,
                wide,
                &mut self.edges,
                &mut self.extra,
                #[cfg(feature = "out-scratch-flat")]
                &mut self.rle_meta,
            );
        }""",
        "open.rs wire_fwd_edges call",
    )

    t = replace_once(
        t,
        """        let (stats, mark, bits) = self.construct_and_record::<INDUCE, QUEUE>(
            records, injective, n as u32, p, limit, cap, out,
        )?;
        self.walk(n, stats.retained, mark, bits, out);
        Some(stats)
    }""",
        """        let (stats, mark, bits) = self.construct_and_record::<INDUCE, QUEUE, false>(
            records, injective, n as u32, p, limit, cap, out,
        )?;
        self.walk(n, stats.retained, mark, bits, out);
        Some(stats)
    }

    #[cfg(all(feature = "out-scratch-flat", not(any(feature = "ideal-rle1", feature = "ideal-construction"))))]
    #[allow(clippy::too_many_arguments)]
    fn try_run_post_rle<const INDUCE: bool, const QUEUE: bool>(
        &mut self,
        records: &[u16],
        injective: bool,
        n: usize,
        p: u32,
        limit: u32,
        cap: Cap,
        out: &mut Vec<u8>,
        k: Kernels,
    ) -> Option<(Counts, Option<u32>)> {
        assert!(n > 0 && n <= 900_000 && (p as usize) < n);
        let (stats, mark, bits) = self.construct_and_record::<INDUCE, QUEUE, ARM_HAS_E>(
            records, injective, n as u32, p, limit, cap, out,
        )?;
        if ARM_HAS_E {
            if let Some(crc) = interval_rle::try_pre_tour_rle1::<ARM_HAS_W>(
                self,
                n,
                stats.retained,
                mark,
                bits,
                out,
                k,
            ) {
                return Some((stats, Some(crc)));
            }
        }
        let _ = k;
        self.walk(n, stats.retained, mark, bits, out);
        Some((stats, None))
    }""",
        "open.rs try_run_post_rle",
    )

    t = replace_once(
        t,
        """    fn construct_and_record<const INDUCE: bool, const QUEUE: bool>(
        &mut self,
        records: &[u16],
        injective: bool,
        n: u32,
        p: u32,
        limit: u32,
        cap: Cap,
        out: &mut Vec<u8>,
    ) -> Option<(Counts, u32, u32)> {
        #[cfg(feature = "ideal-construction")]
        crate::ideal::construction::count_constructed();
        #[cfg(feature = "ideal-construction")]
        let t_construct = std::time::Instant::now();
        let res = self.construct_capped::<INDUCE, QUEUE>(records, injective, n, p, limit, cap, out);""",
        """    fn construct_and_record<const INDUCE: bool, const QUEUE: bool, const COLLECT_RLE: bool>(
        &mut self,
        records: &[u16],
        injective: bool,
        n: u32,
        p: u32,
        limit: u32,
        cap: Cap,
        out: &mut Vec<u8>,
    ) -> Option<(Counts, u32, u32)> {
        #[cfg(feature = "ideal-construction")]
        crate::ideal::construction::count_constructed();
        #[cfg(feature = "ideal-construction")]
        let t_construct = std::time::Instant::now();
        let res = self.construct_capped::<INDUCE, QUEUE, COLLECT_RLE>(records, injective, n, p, limit, cap, out);""",
        "open.rs construct_and_record",
    )

    # Also update any other construct_capped::<true, true> call sites (e.g. fold/tests)
    t = t.replace("construct_capped::<true, true>(", "construct_capped::<true, true, false>(")
    t = t.replace("construct_capped::<INDUCE, QUEUE>(", "construct_capped::<INDUCE, QUEUE, false>(")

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
        #[cfg(feature = "out-scratch-flat")]
        if ARM_HAS_W {
            if self.tour.try_walk_wide(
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
        """fn wire_fwd_edges<const CHUNK: usize, const STRIDE: usize, const COLLECT_RLE: bool>(
    out: &[u8],
    spill: &outq::Spill,
    heads: &outq::Heads,
    bands: &[Band],
    cursors: &[usize; 256],
    bits: u32,
    wide: bool,
    edges: &mut [u32],
    extra: &mut [u32],
    #[cfg(feature = "out-scratch-flat")] rle_meta: &mut interval_rle::RleMeta,
) {
    #[cfg(feature = "out-scratch-flat")]
    let collect_aa = COLLECT_RLE && rle_meta.valid && !wide;
    let mask = (1u32 << bits) - 1;
    let mut k = 0;
    for a in 0..256 {
        #[cfg(feature = "out-scratch-flat")]
        if collect_aa {
            rle_meta.aa_band_starts[a] = rle_meta.aa_bands.len() as u32;
        }
        let end = cursors.get(a + 1).copied().unwrap_or(bands.len());
        let bslice = &bands[cursors[a]..end];
        if bslice.is_empty() {
            continue;
        }
        let mut queue = outq::ReaderOf::<CHUNK, STRIDE>::new(out, spill, heads, a);
        #[cfg(feature = "out-scratch-flat")]
        let (lo1, hi1) = (rle_meta.ret_start[a], rle_meta.ret_start[a + 1]);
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
            #[cfg(feature = "out-scratch-flat")]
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
    #[cfg(feature = "out-scratch-flat")]
    if collect_aa {
        rle_meta.aa_band_starts[256] = rle_meta.aa_bands.len() as u32;
    }
    let _ = mask;
}""",
        "open.rs wire_fwd_edges body",
    )

    # Wire OpenCellsOf::invert_runs_post_rle and SeqRouted::invert_runs_post_rle
    t = replace_once(
        t,
        """    fn invert_runs(&mut self, r: &Runs, n: usize, p: u32, out: &mut Vec<u8>, k: Kernels) -> bool {
        #[cfg(any(test, feature = "trace"))]
        {
            self.took = false;
        }
        let recs = r.records();
        if let Some(cap) = Self::cap(recs.len(), n, p) {""",
        """    fn supports_post_rle(&self) -> bool {
        ARM_HAS_E
            && cfg!(all(
                feature = "out-scratch-flat",
                not(any(feature = "ideal-rle1", feature = "ideal-construction"))
            ))
    }

    fn invert_runs_post_rle(
        &mut self,
        r: &Runs,
        n: usize,
        p: u32,
        out: &mut Vec<u8>,
        k: Kernels,
    ) -> (bool, Option<u32>) {
        #[cfg(all(feature = "out-scratch-flat", not(any(feature = "ideal-rle1", feature = "ideal-construction"))))]
        {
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
                    return (self.fallback.invert_runs(r, n, p, out, k), None);
                }
                let ran = self.open.try_run_post_rle::<true, true>(
                    recs,
                    records_injective(recs),
                    n,
                    p,
                    LIMIT,
                    cap,
                    out,
                    k,
                );
                #[cfg(feature = "census")]
                if let Some((ref c, _)) = ran {
                    crate::census::record(r.records(), n, p, LIMIT, c);
                }
                if let Some((_, crc_opt)) = ran {
                    #[cfg(any(test, feature = "trace"))]
                    {
                        self.took = true;
                    }
                    #[cfg(test)]
                    {
                        self.opened += 1;
                    }
                    return (true, crc_opt);
                }
                #[cfg(test)]
                {
                    self.capped += 1;
                }
            }
            return (self.fallback.invert_runs(r, n, p, out, k), None);
        }
        #[cfg(not(all(feature = "out-scratch-flat", not(any(feature = "ideal-rle1", feature = "ideal-construction")))))]
        (self.invert_runs(r, n, p, out, k), None)
    }

    fn invert_runs(&mut self, r: &Runs, n: usize, p: u32, out: &mut Vec<u8>, k: Kernels) -> bool {
        #[cfg(any(test, feature = "trace"))]
        {
            self.took = false;
        }
        let recs = r.records();
        if let Some(cap) = Self::cap(recs.len(), n, p) {""",
        "open.rs OpenCellsOf::invert_runs_post_rle",
    )

    t = replace_once(
        t,
        """    fn invert_runs(&mut self, r: &Runs, n: usize, p: u32, out: &mut Vec<u8>, k: Kernels) -> bool {
        let sym = std::mem::take(&mut self.sym_open);
        if Self::takes_open(sym, r.records().len(), n, p) {""",
        """    fn supports_post_rle(&self) -> bool {
        self.sym_open && self.open.supports_post_rle()
    }

    fn invert_runs_post_rle(
        &mut self,
        r: &Runs,
        n: usize,
        p: u32,
        out: &mut Vec<u8>,
        k: Kernels,
    ) -> (bool, Option<u32>) {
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
            self.open.invert_runs_post_rle(r, n, p, out, k)
        } else {
            #[cfg(any(test, feature = "trace"))]
            {
                self.last_cells = true;
            }
            #[cfg(test)]
            {
                self.cells_blocks += 1;
            }
            (self.cells.invert_runs(r, n, p, out, k), None)
        }
    }

    fn invert_runs(&mut self, r: &Runs, n: usize, p: u32, out: &mut Vec<u8>, k: Kernels) -> bool {
        let sym = std::mem::take(&mut self.sym_open);
        if Self::takes_open(sym, r.records().len(), n, p) {""",
        "open.rs SeqRouted::invert_runs_post_rle",
    )

    if include_unit_tests:
        unit_src = (probe_dir / "tests.rs").read_text(encoding="utf-8")
        t = t + "\n#[cfg(test)]\n" + unit_src

    open_path.write_text(t, encoding="utf-8")

    # 5. Patch src/open/endpoint/out_scratch_flat.rs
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
        """    pub(in crate::open) fn induced_out_scratch_flat<const COLLECT_RLE: bool>(
        &mut self,
        ns: usize,
        n: u32,
        first: &[u32; 256],
        thin: &[u32; 256],
        stats: &mut Counts,
        scratch_out: &mut [u8],
    ) -> [usize; 256] {
        if COLLECT_RLE {
            self.rle_meta.reset();
        }
        let most = Self::nodes_most(ns);
        let res = if self.wide(ns) {
            self.induced_out_scratch_flat_with::<Wide, COLLECT_RLE>(ns, n, first, thin, stats, most, scratch_out)
        } else {
            self.induced_out_scratch_flat_with::<Narrow, COLLECT_RLE>(ns, n, first, thin, stats, most, scratch_out)
        };
        match res {
            Some(cursors) => cursors,
            None => {
                if COLLECT_RLE {
                    self.rle_meta.reset();
                }
                self.bands.clear();
                self.spelling.clear();
                self.induced_inline_short(ns, n, thin, stats)
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn induced_out_scratch_flat_with<L: Links, const COLLECT_RLE: bool>(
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
        } = self;""",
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
                if COLLECT_RLE {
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
            if COLLECT_RLE {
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
        if COLLECT_RLE {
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
                if COLLECT_RLE {
                    rle_meta.raw_mass += (width as usize) * (wlen + 1);
                }
                let code = if wlen == 0 {
                    a as u32
                } else if wlen < INLINE {
                    let mut arr = tape.short_array(p);
                    arr[wlen] = a as u8;
                    let code = lens.len() as u32;
                    if COLLECT_RLE {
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
                        if wlen >= 4
                            && super::super::interval_rle::swar_u128_has_interior_quartet(
                                arr,
                                wlen + 1,
                            )
                        {
                            rle_meta.interior_bands.push(super::super::interval_rle::InteriorBand {
                                dst,
                                span: width,
                                code,
                            });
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
                            (old as u32, (old_raw >> 16) as u8)
                        } else {
                            let flags = if COLLECT_RLE {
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
                        let flags = if COLLECT_RLE {
                            super::super::interval_rle::scan_long_word_flags(&spelling[start..])
                        } else {
                            0
                        };
                        let code = lens.len() as u32;
                        inline16.push(super::super::long_slot(start as u32, spelling.len() as u32));
                        lens.push(LONG);
                        (code, flags)
                    };
                    if COLLECT_RLE {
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
        "        assert_eq!(id, 0);\n        if COLLECT_RLE {\n            rle_meta.valid = true;\n        }\n\n        Some(cursors)",
        "osf.rs mark valid",
    )
    osf_path.write_text(o, encoding="utf-8")

    # 6. Patch src/lib.rs (zero-TLS invert_runs_post_rle in decode_block, decode_block_compact, decode_owned;
    #    direct-into-out zero-copy sequential path when out.is_empty())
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
    new_dbc = """        if out.is_empty() && s.inverse.supports_post_rle() {
            let (done, rle_crc) = s.inverse.invert_runs_post_rle(&s.runs, n, b.orig_ptr, out, k);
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
                let computed = match rle_crc {
                    Some(crc) => Ok(crc),
                    None => rle::unrle_in_place(out, &mut s.rle_runs, &mut s.ll, k),
                };
                let computed = match computed {
                    Ok(c) => c,
                    Err(kind) => {
                        out.clear();
                        return Err(kind);
                    }
                };
                if computed != b.crc {
                    out.clear();
                    return Err(ErrorKind::BlockCrc {
                        stored: b.crc,
                        computed,
                    });
                }
                return Ok(computed);
            }
            out.clear();
        } else {
            let (done, rle_crc) = s.inverse.invert_runs_post_rle(&s.runs, n, b.orig_ptr, &mut s.ll, k);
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
                if let Some(computed) = rle_crc {
                    if computed != b.crc {
                        return Err(ErrorKind::BlockCrc {
                            stored: b.crc,
                            computed,
                        });
                    }
                    out.extend_from_slice(&s.ll);
                    return Ok(computed);
                }
                return finish(&s.ll, b.crc, k, out);
            }
        }"""
    l = l.replace(old_dbc, new_dbc)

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
        """        let (done, rle_crc) = s.inverse.invert_runs_post_rle(&s.runs, n, orig_ptr, &mut out, k);
        #[cfg(feature = "trace")]
        trace::mark(trace::Kind::InvertEnd, trace::NONE);
        if !done {
            debug_assert!(false, "the run records don't tile the block");
            return Err(ErrorKind::Internal(
                "the run records don't tile the block".into(),
            ));
        }""",
        "lib.rs decode_owned invert_runs_post_rle",
    )

    l = replace_once(
        l,
        """        let computed = rle::unrle_in_place(&mut out, &mut s.rle_runs, &mut s.ll, k);""",
        """        let computed = match rle_crc {
            Some(c) => Ok(c),
            None => rle::unrle_in_place(&mut out, &mut s.rle_runs, &mut s.ll, k),
        };""",
        "lib.rs decode_owned skip unrle",
    )
    lib_path.write_text(l, encoding="utf-8")

    # 7. Patch src/placed/contiguous.rs (0.5.31 direct placement):
    #    When `invert_runs_post_rle` returns `Some(crc)` with post-RLE1 bytes in `buf.pre`,
    #    verify `crc == b.crc`, skip `rle::plan`, and copy directly in `Buffer::finish` without
    #    `rle::Expand` or a second CRC pass. Any decline/mismatch falls back identically.
    contig_path = dst / "src" / "placed" / "contiguous.rs"
    if contig_path.exists():
        c = contig_path.read_text(encoding="utf-8")
        c = replace_once(
            c,
            """#[derive(Default)]
struct Buffer {
    pre: Vec<u8>,
    runs: Vec<Run>,
}""",
            """#[derive(Default)]
struct Buffer {
    pre: Vec<u8>,
    runs: Vec<Run>,
    post_rle_crc: Option<u32>,
}""",
            "contiguous.rs Buffer.post_rle_crc",
        )
        c = replace_once(
            c,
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
            """        let s = &mut self.scratch;
        let ptr = b.orig_ptr;
        buf.post_rle_crc = None;
        if s.inverse.reads_runs() && runs::takes_runs_compact(&b) {
            let n = runs::front_compact(&b, &mut s.runs, k).ok()?;
            if ptr as usize >= n {
                return None;
            }
            if s.inverse.supports_post_rle() {
                buf.pre.clear();
                buf.pre.reserve(n);
                let (done, post_crc) =
                    s.inverse.invert_runs_post_rle(&s.runs, n, ptr, &mut buf.pre, k);
                if !done {
                    return None;
                }
                if let Some(crc) = post_crc {
                    if crc != b.crc {
                        return None;
                    }
                    buf.runs.clear();
                    buf.post_rle_crc = Some(crc);
                    self.syms = b.syms;
                    return Some(Plan {
                        end: br.bit_pos(),
                        level,
                        len: buf.pre.len(),
                        crc: b.crc,
                    });
                }
                if buf.pre.len() != n {
                    return None;
                }
            } else {
                buf.pre.reserve(n.saturating_sub(buf.pre.len()));
                if !s.inverse.invert_runs(&s.runs, n, ptr, &mut buf.pre, k) || buf.pre.len() != n {
                    return None;
                }
            }
        } else {""",
            "contiguous.rs Decoder::plan post_rle",
        )
        c = replace_once(
            c,
            """impl Buffer {
    fn finish(&self, dst: &mut [u8], k: Kernels) -> Option<u32> {
        // A literal block is already contiguous. Read the CRC from hot
        // scratch instead of rereading the newly faulted destination.
        if self.runs.is_empty() {""",
            """impl Buffer {
    fn finish(&self, dst: &mut [u8], k: Kernels) -> Option<u32> {
        if let Some(sum) = self.post_rle_crc {
            if self.pre.len() != dst.len() {
                return None;
            }
            dst.copy_from_slice(&self.pre);
            return Some(sum);
        }
        // A literal block is already contiguous. Read the CRC from hot
        // scratch instead of rereading the newly faulted destination.
        if self.runs.is_empty() {""",
            "contiguous.rs Buffer::finish post_rle",
        )
        contig_path.write_text(c, encoding="utf-8")


def build_arm(out_dir: Path, arm: str) -> Path:
    kind, cfgs = ARMS[arm]
    crate_dir = out_dir / kind
    target_dir = out_dir / "target" / arm
    bin_dir = out_dir / "bin"
    bin_dir.mkdir(parents=True, exist_ok=True)
    rustflags = ["--cap-lints=allow"] + cfgs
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
        "--locked",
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


def run_lib_tests(out_dir: Path, arm: str = "EW") -> None:
    test_dir = out_dir / "libtest"
    copy_base_crate(test_dir, keep_tests=True)
    apply_overlay(test_dir, include_unit_tests=True)
    _, cfgs = ARMS[arm]
    env = os.environ.copy()
    env["RUSTUP_AUTO_INSTALL"] = "0"
    env["RUSTFLAGS"] = " ".join(["--cap-lints=allow"] + cfgs)
    cmd = [
        "cargo",
        "test",
        "--release",
        "--locked",
        "--lib",
        "--target-dir",
        str(out_dir / "target" / "libtest"),
    ]
    print(f"[test] cargo test --release --locked --lib ({arm})", flush=True)
    subprocess.run(cmd, cwd=test_dir, env=env, check=True)


def main() -> None:
    out_dir = DEFAULT_OUT
    args = sys.argv[1:]
    if args == ["--test"]:
        run_lib_tests(out_dir, "EW")
        return
    if args == ["--test-all"]:
        for arm in ("W", "E", "EW"):
            run_lib_tests(out_dir, arm)
        return
    selected = args if args else ["S", "W", "E", "EW"]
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
