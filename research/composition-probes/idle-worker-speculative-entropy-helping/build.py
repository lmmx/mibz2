"""Build isolated zero-unsafe overlay binaries in target/idle-help/ without touching src/."""

import shutil
import subprocess
import sys
from pathlib import Path

PROBE_DIR = Path(__file__).resolve().parent
ROOT = PROBE_DIR.parents[2]
REF_PROBE = ROOT / "research" / "composition-probes" / "pool-vs-reader-regime"
OUT = ROOT / "target" / "idle-help"
OUT.mkdir(parents=True, exist_ok=True)

COMMON_FLAGS = [
    "--edition=2021",
    "-Copt-level=3",
    "-Ccodegen-units=1",
    "-Cdebuginfo=line-tables-only",
    "--cfg",
    'feature="pooled-division"',
]


def call(args):
    """Run a subprocess command and raise on failure."""
    print("+", " ".join(map(str, args)), flush=True)
    subprocess.run(args, check=True)


def swap(path: Path, old: str, new: str):
    """Replace a unique substring in path."""
    text = path.read_text()
    cnt = text.count(old)
    if cnt != 1:
        raise ValueError(f"{path}: expected 1 match for snippet, got {cnt}:\n{old[:120]}")
    path.write_text(text.replace(old, new))


def between(path: Path, start: str, end: str, replacement: str):
    """Replace the slice from start up to end with replacement."""
    text = path.read_text()
    i = text.index(start)
    j = text.index(end, i)
    path.write_text(text[:i] + replacement + text[j:])


def prepare_tree(name: str) -> Path:
    """Copy repository src/ into an isolated build tree and attach idle_help.rs."""
    dst = OUT / f"src-{name}"
    if dst.exists():
        shutil.rmtree(dst)
    shutil.copytree(ROOT / "src", dst)
    shutil.copy(PROBE_DIR / "idle_help.rs", dst / "idle_help.rs")
    with (dst / "lib.rs").open("a") as f:
        f.write("\npub mod idle_help;\n")
    return dst


def patch_sentinel(src: Path):
    """Apply absorbing-sentinel tour overlay (same kernel as PR #3070)."""
    shutil.copy(REF_PROBE / "sentinel.rs", src / "open" / "sentinel.rs")
    swap(
        src / "open.rs",
        "    lanes: lanes::Arena,",
        "    lanes: lanes::Arena,\n    tour: sentinel::Arena,",
    )
    site = "        let use_lanes = self.predecessor.is_none()"
    swap(
        src / "open.rs",
        site,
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
        }
"""
        + site,
    )
    with (src / "open.rs").open("a") as f:
        f.write("\npub mod sentinel;\n")
    with (src / "lib.rs").open("a") as f:
        f.write("\npub use open::sentinel::{configure, stats};\n")


def patch_flat(src: Path):
    """Apply immediate flat spelling overlay (same kernel as PR #3070)."""
    ep = src / "open" / "endpoint.rs"
    swap(
        ep,
        "    a: &'a mut [u32],\n    base:",
        "    a: &'a mut [u32],\n    tape: Flat<'a>,\n    base:",
    )
    swap(ep, "(1 << ID_BITS) | (u32::from(byte) + 1)", "flat_atom(byte)")
    between(
        ep,
        "        let id = ((self.top - self.base)",
        "    /// `word` repeated",
        "        self.tape.put(left, right)\n    }\n\n",
    )
    swap(
        ep,
        "            endpoint,\n            bands,",
        "            endpoint,\n            failed,\n            bands,",
    )
    swap(
        ep,
        "            a: arena,\n            base: 0,",
        "            a: arena,\n            tape: Flat::create(spelling),\n            base: 0,",
    )
    between(
        ep,
        "        let room = if SPIRALS",
        "            let (x, y) = (L::prev",
        "        let done = loop {\n            if left == 0 {\n                break true;\n            }\n",
    )
    between(
        ep,
        "        while !if spirals {",
        "        stats.steps = steps;",
        """        if spirals {
            e.eliminate::<true>(&mut remaining, &mut steps);
        } else {
            e.eliminate::<false>(&mut remaining, &mut steps);
        }
""",
    )
    between(
        ep,
        "        // After elimination the strip/order prefix",
        "        let mut cursors = [0; 256];",
        "        begin_inline(if n >= 65_536 { 1536 } else { 0 }, inline16, lens);\n",
    )
    between(
        ep,
        "                if node_word != 0 {",
        "                bands.push(Band::new",
        "                let code = e.tape.seal(node_word, a as u8, inline16, lens);\n",
    )
    swap(
        ep,
        "        assert_eq!(id, 0);\n        cursors",
        "        assert_eq!(id, 0);\n        *failed = e.tape.failed;\n        cursors",
    )
    with ep.open("a") as f:
        f.write("\n" + (REF_PROBE / "flat_arena.rs").read_text())

    op = src / "open.rs"
    swap(op, "pub struct Kernel {", "pub struct Kernel {\n    failed: bool,")
    swap(
        op,
        """        self.spelling.clear();
        if INDUCE && n >= 65_536 {
            self.spelling.reserve_exact(48 * 1024);
        }""",
        "        if !INDUCE { self.spelling.clear(); }",
    )
    swap(
        op,
        """        let (stats, mark, bits) = self.construct_and_record::<INDUCE, QUEUE>(
            records, injective, n as u32, p, limit, cap, out,
        )?;
        self.walk(n, stats.retained, mark, bits, out);
        Some(stats)""",
        """        self.failed = false;
        let (stats, mark, bits) = self.construct_and_record::<INDUCE, QUEUE>(
            records, injective, n as u32, p, limit, cap, out,
        )?;
        if self.failed {
            sentinel::note_flat_fallback();
            out.clear();
            return None;
        }
        self.walk(n, stats.retained, mark, bits, out);
        Some(stats)""",
    )
    swap(
        op,
        """            let word = long_word(&inline16[code], spelling);
            let take = word.len().min(n - at);
            out[at..at + take].copy_from_slice(&word[..take]);
            at += take;""",
        """            let word = long_word(&inline16[code], spelling);
            let take = word.len().min(n - at);
            out[at..at + take].copy_from_slice(&word[..take]);
            at += take;
            if cfg!(flat_terminal) && at < n {
                out[at] = inline16[code][8];
                at += 1;
            }""",
    )
    swap(
        op,
        """            let word = if lf == LONG {
                long_word(&inline[cf], spelling)
            } else {
                &inline[cf][..usize::from(lf)]
            };
            let take = word.len().min(hi - lo);
            out[lo..lo + take].copy_from_slice(&word[..take]);
            lo += take;""",
        """            let word = if lf == LONG {
                long_word(&inline[cf], spelling)
            } else {
                &inline[cf][..usize::from(lf)]
            };
            let take = word.len().min(hi - lo);
            out[lo..lo + take].copy_from_slice(&word[..take]);
            lo += take;
            if cfg!(flat_terminal) && lf == LONG && lo < hi {
                out[lo] = inline[cf][8];
                lo += 1;
            }""",
    )
    swap(
        op,
        """            let word = if lb == LONG {
                long_word(&inline[cb], spelling)
            } else {
                &inline[cb][..usize::from(lb)]
            };
            let take = word.len().min(hi - lo);
            out[hi - take..hi].copy_from_slice(&word[word.len() - take..]);
            hi -= take;""",
        """            let word = if lb == LONG {
                long_word(&inline[cb], spelling)
            } else {
                &inline[cb][..usize::from(lb)]
            };
            if cfg!(flat_terminal) && lb == LONG && lo < hi {
                hi -= 1;
                out[hi] = inline[cb][8];
            }
            let take = word.len().min(hi - lo);
            out[hi - take..hi].copy_from_slice(&word[word.len() - take..]);
            hi -= take;""",
    )
    ln = src / "open" / "lanes.rs"
    swap(
        ln,
        """            if word.is_empty() {
                return;
            }
        }
    }""",
        """            if word.is_empty() {
                break;
            }
        }
        if cfg!(flat_terminal) && len == LONG {
            let o = usize::from(lane.off);
            lane.slab[o] = self.inline[code][8];
            let next_o = o + 1;
            lane.off = next_o as u16;
            if next_o == SLAB {
                self.flush_full_chunk(lane);
            }
        }
    }""",
    )
    swap(
        ln,
        """                } else if len == LONG {
                    let word = long_word(&inline[code], spelling);
                    let wlen = word.len();
                    if wlen <= SLAB - o {
                        lanes[i].slab[o..o + wlen].copy_from_slice(word);
                        off[i] = o + wlen;
                    } else {""",
        """                } else if len == LONG {
                    let word = long_word(&inline[code], spelling);
                    let wlen = word.len();
                    let extra = usize::from(cfg!(flat_terminal));
                    if wlen + extra <= SLAB - o {
                        lanes[i].slab[o..o + wlen].copy_from_slice(word);
                        if cfg!(flat_terminal) {
                            lanes[i].slab[o + wlen] = inline[code][8];
                        }
                        off[i] = o + wlen + extra;
                    } else {""",
    )


def patch_traced(src: Path):
    """Attach per-thread schedstat + stage timing hooks to BzReader, pooled, and idle_help."""
    shutil.copy(REF_PROBE / "thread_stats.rs", src / "thread_stats.rs")
    with (src / "lib.rs").open("a") as f:
        f.write("\npub mod thread_stats;\n")

    swap(
        src / "read.rs",
        "                let _unwind = CancelOnUnwind(&d, &e);",
        '                let _guard = crate::thread_stats::Guard::new("feeder");\n                let _unwind = CancelOnUnwind(&d, &e);',
    )
    par = src / "parallel.rs"
    swap(
        par,
        "fn scanner(shared: &Shared, rx: Receiver<Vec<u8>>, jobs: impl JobSink) {",
        'fn scanner(shared: &Shared, rx: Receiver<Vec<u8>>, jobs: impl JobSink) {\n    let _tguard = crate::thread_stats::Guard::new("scanner");',
    )
    swap(
        par,
        "        // a slot first, and a symbols buffer to reuse\n        mark!(SlotWait);",
        "        // a slot first, and a symbols buffer to reuse\n        let _t_sw = std::time::Instant::now();\n        mark!(SlotWait);",
    )
    swap(
        par,
        "        mark!(SlotGot);\n        let next = catch_unwind(AssertUnwindSafe(|| sc.next(syms)))",
        "        crate::thread_stats::add_scan_wait(_t_sw.elapsed().as_nanos() as u64);\n        mark!(SlotGot);\n        let _t_sn = std::time::Instant::now();\n        let next = catch_unwind(AssertUnwindSafe(|| sc.next(syms)))",
    )
    swap(
        par,
        "            .unwrap_or_else(|p| Err(Error::new(ErrorKind::Internal(panic_message(p)))));\n        match next {",
        "            .unwrap_or_else(|p| Err(Error::new(ErrorKind::Internal(panic_message(p)))));\n        crate::thread_stats::add_scan_work(_t_sn.elapsed().as_nanos() as u64);\n        match next {",
    )
    swap(
        par,
        "fn worker<I: super::bwt::InverseBwt>(shared: &Shared, jobs: &Jobs, k: Kernels) {",
        'fn worker<I: super::bwt::InverseBwt>(shared: &Shared, jobs: &Jobs, k: Kernels) {\n    let _tguard = crate::thread_stats::Guard::new("worker");',
    )
    swap(
        par,
        "        mark!(JobRecv);\n        let job = jobs.recv();",
        "        let _t_ww = std::time::Instant::now();\n        mark!(JobRecv);\n        let job = jobs.recv();\n        crate::thread_stats::add_work_wait(_t_ww.elapsed().as_nanos() as u64);",
    )
    swap(
        par,
        "        mark!(DecodeStart, place);",
        "        let _t_wd = std::time::Instant::now();\n        mark!(DecodeStart, place);",
    )
    swap(
        par,
        '        #[cfg(feature = "phase-counters")]\n        crate::phase::whole_end();',
        '        crate::thread_stats::add_work_decode(_t_wd.elapsed().as_nanos() as u64);\n        #[cfg(feature = "phase-counters")]\n        crate::phase::whole_end();',
    )

    pool = src / "pooled.rs"
    swap(
        pool,
        "    fn worker(&self, k: Kernels, worker: usize) {",
        '    fn worker(&self, k: Kernels, worker: usize) {\n        let _tguard = crate::thread_stats::Guard::new("pool-worker");',
    )
    swap(
        pool,
        "            let mut out = {\n                let mut st = self.state.lock().unwrap();",
        "            let _t_pw = std::time::Instant::now();\n            let mut out = {\n                let mut st = self.state.lock().unwrap();",
    )
    swap(
        pool,
        "                Self::take_buffer(&mut st, self.affinity, worker)\n            };",
        "                Self::take_buffer(&mut st, self.affinity, worker)\n            };\n            crate::thread_stats::add_pool_wait(_t_pw.elapsed().as_nanos() as u64);",
    )
    swap(
        pool,
        "                let mut br = Bits::at(self.data, bit);\n                let item = block::read_item_with_scratch(",
        "                let _t_ps = std::time::Instant::now();\n                let mut br = Bits::at(self.data, bit);\n                let item = block::read_item_with_scratch(",
    )
    swap(
        pool,
        "                if br.overran() {",
        "                crate::thread_stats::add_pool_scan(_t_ps.elapsed().as_nanos() as u64);\n                if br.overran() {",
    )
    swap(
        pool,
        "                let bytes = decode_owned(&mut b, k, &mut scratch, |n, s| {",
        "                let _t_pd = std::time::Instant::now();\n                let bytes = decode_owned(&mut b, k, &mut scratch, |n, s| {",
    )
    swap(
        pool,
        "                if syms.capacity() == 0 {",
        "                crate::thread_stats::add_pool_decode(_t_pd.elapsed().as_nanos() as u64);\n                if syms.capacity() == 0 {",
    )
    swap(
        pool,
        "    let mut cands = block_magics(data, workers);",
        "    let _t_pf = std::time::Instant::now();\n    let mut cands = block_magics(data, workers);\n    crate::thread_stats::add_pool_finder(_t_pf.elapsed().as_nanos() as u64);",
    )


def compile_variant(name: str, src: Path, extra_lib_flags=(), extra_bin_flags=(), build_edge=False):
    """Compile mibz2 rlib and driver binary (plus optional verify_edge binary) with fat LTO."""
    lib = OUT / f"lib{name}.rlib"
    src_mtime = (PROBE_DIR / "idle_help.rs").stat().st_mtime
    if not (lib.exists() and lib.stat().st_mtime >= src_mtime):
        call(
            [
                "rustc",
                *COMMON_FLAGS,
                *extra_lib_flags,
                "-A",
                "unused",
                "--crate-type=rlib",
                "--crate-name=mibz2",
                src / "lib.rs",
                "-o",
                lib,
            ]
        )
    call(
        [
            "rustc",
            "--edition=2021",
            "-Copt-level=3",
            "--cfg",
            'feature="pooled-division"',
            *extra_bin_flags,
            "--extern",
            f"mibz2={lib}",
            PROBE_DIR / "driver.rs",
            "-o",
            OUT / name,
        ]
    )
    if build_edge:
        call(
            [
                "rustc",
                "--edition=2021",
                "-Copt-level=2",
                "--cfg",
                'feature="pooled-division"',
                *extra_bin_flags,
                "--extern",
                f"mibz2={lib}",
                PROBE_DIR / "verify_edge.rs",
                "-o",
                OUT / f"verify_edge_{name}",
            ]
        )


def main():
    targets = set(sys.argv[1:]) or {"expr", "flat", "traced_expr", "traced_flat"}
    if "expr" in targets:
        s = prepare_tree("expr")
        patch_sentinel(s)
        compile_variant("expr", s, extra_bin_flags=("--cfg", "overlay"), build_edge=True)
    if "flat" in targets:
        s = prepare_tree("flat")
        patch_sentinel(s)
        patch_flat(s)
        compile_variant(
            "flat",
            s,
            extra_lib_flags=("--cfg", "flat_terminal"),
            extra_bin_flags=("--cfg", "overlay", "--cfg", "flat_mode"),
            build_edge=True,
        )
    if "traced_expr" in targets:
        s = prepare_tree("traced_expr")
        patch_sentinel(s)
        patch_traced(s)
        compile_variant(
            "traced_expr",
            s,
            extra_lib_flags=("--cfg", "traced"),
            extra_bin_flags=("--cfg", "overlay", "--cfg", "traced"),
        )
    if "traced_flat" in targets:
        s = prepare_tree("traced_flat")
        patch_sentinel(s)
        patch_flat(s)
        patch_traced(s)
        compile_variant(
            "traced_flat",
            s,
            extra_lib_flags=("--cfg", "flat_terminal", "--cfg", "traced"),
            extra_bin_flags=("--cfg", "overlay", "--cfg", "flat_mode", "--cfg", "traced"),
        )


if __name__ == "__main__":
    main()
