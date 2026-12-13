"""Build isolated overlay fat-LTO binaries in target/reader-responsibility-reorg without touching src/."""

import os
import shutil
import subprocess
import sys
from pathlib import Path

PROBE_DIR = Path(__file__).resolve().parent
ROOT = PROBE_DIR.parents[2]
REGIME_DIR = ROOT / "research" / "composition-probes" / "pool-vs-reader-regime"
OUT = ROOT / "target" / "reader-responsibility-reorg"
OUT.mkdir(parents=True, exist_ok=True)

COMMON_FLAGS = [
    "--edition=2021",
    "-Copt-level=3",
    "-Ccodegen-units=1",
    "-Cembed-bitcode=yes",
    "-Cdebuginfo=line-tables-only",
    "--cfg",
    'feature="pooled-division"',
]


def call(args):
    env = dict(os.environ)
    env["RUSTUP_AUTO_INSTALL"] = "0"
    print("+", " ".join(map(str, args)), flush=True)
    subprocess.run(args, check=True, env=env)


def swap(path: Path, old: str, new: str):
    text = path.read_text()
    cnt = text.count(old)
    if cnt != 1:
        raise ValueError(f"{path}: expected 1 match, got {cnt}:\n{old[:140]}")
    path.write_text(text.replace(old, new))


def between(path: Path, start: str, end: str, replacement: str):
    text = path.read_text()
    i = text.index(start)
    j = text.index(end, i)
    path.write_text(text[:i] + replacement + text[j:])


def prepare_tree(name: str) -> Path:
    dst = OUT / f"src-{name}"
    if dst.exists():
        shutil.rmtree(dst)
    shutil.copytree(ROOT / "src", dst)
    return dst


def patch_sentinel(src: Path):
    shutil.copy(REGIME_DIR / "sentinel.rs", src / "open" / "sentinel.rs")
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
        f.write("\n" + (REGIME_DIR / "flat_arena.rs").read_text())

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
    shutil.copy(REGIME_DIR / "thread_stats.rs", src / "thread_stats.rs")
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


def patch_reorg(src: Path):
    with (src / "huff.rs").open("a") as f:
        f.write("\n" + (PROBE_DIR / "u8_huff_ext.rs").read_text())
    with (src / "block.rs").open("a") as f:
        f.write("\n" + (PROBE_DIR / "u8_block_ext.rs").read_text())
    shutil.copy(PROBE_DIR / "reorg.rs", src / "reorg.rs")
    with (src / "lib.rs").open("a") as f:
        f.write("\npub mod reorg;\n")


def compile_variant(name: str, use_flat: bool, traced: bool):
    src = prepare_tree(name)
    patch_sentinel(src)
    if use_flat:
        patch_flat(src)
    if traced:
        patch_traced(src)
    patch_reorg(src)

    rlib = OUT / f"libmibz2_{name}.rlib"
    exe = OUT / name
    lib_flags = list(COMMON_FLAGS)
    bin_flags = list(COMMON_FLAGS) + ["-Clto=fat"]
    if use_flat:
        lib_flags += ["--cfg", "flat_terminal"]
        bin_flags += ["--cfg", "flat_mode"]
    if traced:
        lib_flags += ["--cfg", "reorg_trace"]
        bin_flags += ["--cfg", "reorg_trace"]

    rlib_deps = [
        PROBE_DIR / "reorg.rs",
        PROBE_DIR / "u8_huff_ext.rs",
        PROBE_DIR / "u8_block_ext.rs",
    ]
    need_rlib = not rlib.exists() or any(
        d.stat().st_mtime > rlib.stat().st_mtime for d in rlib_deps
    )
    if need_rlib:
        call(
            ["rustc", "--crate-type=rlib", "--crate-name=mibz2"]
            + lib_flags
            + [str(src / "lib.rs"), "-o", str(rlib)]
        )
    call(
        ["rustc", "--crate-name=driver"]
        + bin_flags
        + ["--extern", f"mibz2={rlib}", str(PROBE_DIR / "driver.rs"), "-o", str(exe)]
    )


def main():
    targets = sys.argv[1:] or ["expr", "flat", "traced_expr", "traced_flat"]
    spec = {
        "expr": (False, False),
        "flat": (True, False),
        "traced_expr": (False, True),
        "traced_flat": (True, True),
    }
    for t in targets:
        use_flat, traced = spec[t]
        compile_variant(t, use_flat, traced)
    print("BUILD_ALL_OK", targets, flush=True)


if __name__ == "__main__":
    main()
