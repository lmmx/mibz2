"""Build isolated overlay binaries in target/streaming-parallel-entropy-reader/ without touching src/."""

import shutil
import subprocess
import sys
from pathlib import Path

PROBE_DIR = Path(__file__).resolve().parent
ROOT = PROBE_DIR.parents[2]
OUT = ROOT / "target" / "streaming-parallel-entropy-reader"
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
    print("+", " ".join(map(str, args)), flush=True)
    subprocess.run(args, check=True)


def swap(path: Path, old: str, new: str):
    text = path.read_text()
    cnt = text.count(old)
    if cnt != 1:
        raise ValueError(f"{path}: expected 1 match for snippet, got {cnt}:\n{old[:160]}")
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


DECODE_OWNED_GATED_RS = """
pub mod thread_stats;
pub mod stream_discovery;
pub mod stream_fused;
pub mod multi_scan;

/// Exact production `decode_owned` with an optional phase-separated `InvertGate` acquired
/// strictly around the L3-heavy inverse-BWT walk (after `runs::front`/`mtf` releases `syms`,
/// and released before `rle::unrle_in_place` + CRC). Zero overhead when `gate` is `None`.
pub(crate) fn decode_owned_gated<I: bwt::InverseBwt>(
    b: &mut block::Symbols,
    k: Kernels,
    s: &mut Scratch<I>,
    gate: Option<&stream_fused::InvertGate>,
    take: impl FnOnce(usize, Vec<u16>) -> Vec<u8>,
) -> Result<Vec<u8>, ErrorKind> {
    let (crc, orig_ptr) = (b.crc, b.orig_ptr);
    let runs_n: Option<usize> = if s.inverse.reads_runs() && runs::takes_runs(b) {
        Some(runs::front(b, &mut s.runs, k)?)
    } else {
        None
    };
    if let Some(n) = runs_n {
        if orig_ptr as usize >= n {
            return Err(ErrorKind::BadOrigPtr);
        }
        let mut out = take(n, std::mem::take(&mut b.syms));
        let done = {
            let _permit = gate.map(|g| g.acquire());
            s.inverse.invert_runs(&s.runs, n, orig_ptr, &mut out, k)
        };
        if !done {
            return Err(ErrorKind::Internal(
                "the run records don't tile the block".into(),
            ));
        }
        let computed = rle::unrle_in_place(&mut out, &mut s.rle_runs, &mut s.ll, k)?;
        if computed != crc {
            return Err(ErrorKind::BlockCrc {
                stored: crc,
                computed,
            });
        }
        return Ok(out);
    }
    let cooperative = s.inverse.wants_checkpoints();
    let n = if cooperative {
        mtf::mtf_checkpoints(b, &mut s.ll, &mut s.counts, &mut s.checkpoints, k)?
    } else {
        mtf::mtf(b, &mut s.ll, &mut s.counts, k)?
    };
    if orig_ptr as usize >= n {
        return Err(ErrorKind::BadOrigPtr);
    }
    let mut out = take(n, std::mem::take(&mut b.syms));
    out.clear();
    {
        let _permit = gate.map(|g| g.acquire());
        column(s, n, orig_ptr, crc, b.max_len, k, &mut out)?;
    }
    Ok(out)
}
"""

NOOP_SENTINEL_STUB = """
pub fn configure(_active: bool) {}
pub fn stats() -> [usize; 5] { [0; 5] }
"""

NOOP_BZ_DIAG_STUB = """
pub fn reset_bz_diag() {}
pub fn take_bz_diag() -> thread_stats::TelemetrySnapshot {
    thread_stats::TelemetrySnapshot::default()
}
"""

TRACED_BZ_DIAG_RS = """
static BZ_DIAG_CELL: std::sync::OnceLock<std::sync::Mutex<std::sync::Arc<thread_stats::RunTelemetry>>> =
    std::sync::OnceLock::new();

pub(crate) fn bz_diag() -> std::sync::Arc<thread_stats::RunTelemetry> {
    let cell = BZ_DIAG_CELL.get_or_init(|| {
        std::sync::Mutex::new(std::sync::Arc::new(thread_stats::RunTelemetry::default()))
    });
    std::sync::Arc::clone(&cell.lock().unwrap_or_else(|e| e.into_inner()))
}

pub fn reset_bz_diag() {
    let cell = BZ_DIAG_CELL.get_or_init(|| {
        std::sync::Mutex::new(std::sync::Arc::new(thread_stats::RunTelemetry::default()))
    });
    *cell.lock().unwrap_or_else(|e| e.into_inner()) =
        std::sync::Arc::new(thread_stats::RunTelemetry::default());
}

pub fn take_bz_diag() -> thread_stats::TelemetrySnapshot {
    bz_diag().snapshot()
}
"""


def add_streaming_modules(src: Path, with_bz_diag: bool):
    for name in [
        "thread_stats.rs",
        "stream_discovery.rs",
        "stream_fused.rs",
        "multi_scan.rs",
    ]:
        shutil.copy(PROBE_DIR / name, src / name)
    with (src / "lib.rs").open("a") as f:
        f.write(DECODE_OWNED_GATED_RS)
        f.write(TRACED_BZ_DIAG_RS if with_bz_diag else NOOP_BZ_DIAG_STUB)


def patch_sentinel(src: Path):
    shutil.copy(PROBE_DIR / "sentinel.rs", src / "open" / "sentinel.rs")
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
        f.write("\n" + (PROBE_DIR / "flat_arena.rs").read_text())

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


def patch_bz_diag(src: Path):
    """Add exact schedstat + JobRecv/SlotWait attribution to BzReader in diag builds only."""
    # Feeder thread in read.rs
    swap(
        src / "read.rs",
        "                let _unwind = CancelOnUnwind(&d, &e);",
        """                let _s0 = crate::thread_stats::SchedSnap::now();
                let _diag = crate::bz_diag();
                struct FeedGuard(crate::thread_stats::SchedSnap, std::sync::Arc<crate::thread_stats::RunTelemetry>);
                impl Drop for FeedGuard {
                    fn drop(&mut self) { self.1.add_feeder(crate::thread_stats::SchedSnap::now().delta(self.0)); }
                }
                let _fg = FeedGuard(_s0, _diag);
                let _unwind = CancelOnUnwind(&d, &e);""",
    )

    par = src / "parallel.rs"
    swap(
        par,
        "fn scanner(shared: &Shared, rx: Receiver<Vec<u8>>, jobs: impl JobSink) {",
        """fn scanner(shared: &Shared, rx: Receiver<Vec<u8>>, jobs: impl JobSink) {
    let _sc_s0 = crate::thread_stats::SchedSnap::now();
    let _sc_diag = crate::bz_diag();
    _sc_diag.scanners_spawned.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    struct ScanGuard(crate::thread_stats::SchedSnap, std::sync::Arc<crate::thread_stats::RunTelemetry>);
    impl Drop for ScanGuard {
        fn drop(&mut self) { self.1.add_scanner(crate::thread_stats::SchedSnap::now().delta(self.0)); }
    }
    let _sg = ScanGuard(_sc_s0, std::sync::Arc::clone(&_sc_diag));""",
    )
    swap(
        par,
        """            while !st.cancelled && shared.full(&st) {
                #[cfg(test)]
                {
                    st.capped_waits += u64::from(st.issued - st.taken < shared.slots);
                }
                st.scanner_waiting = true;
                st = shared.scan_cv.wait(st).unwrap_or_else(|e| e.into_inner());
            }""",
        """            let _sw_t0 = std::time::Instant::now();
            while !st.cancelled && shared.full(&st) {
                #[cfg(test)]
                {
                    st.capped_waits += u64::from(st.issued - st.taken < shared.slots);
                }
                st.scanner_waiting = true;
                st = shared.scan_cv.wait(st).unwrap_or_else(|e| e.into_inner());
            }
            _sc_diag.scan_slot_wait_ns.fetch_add(_sw_t0.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);""",
    )
    swap(
        par,
        "fn worker<I: super::bwt::InverseBwt>(shared: &Shared, jobs: &Jobs, k: Kernels) {",
        """fn worker<I: super::bwt::InverseBwt>(shared: &Shared, jobs: &Jobs, k: Kernels) {
    let _w_s0 = crate::thread_stats::SchedSnap::now();
    let _w_diag = crate::bz_diag();
    _w_diag.workers_spawned.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    struct WorkGuard(crate::thread_stats::SchedSnap, std::sync::Arc<crate::thread_stats::RunTelemetry>);
    impl Drop for WorkGuard {
        fn drop(&mut self) { self.1.add_worker(crate::thread_stats::SchedSnap::now().delta(self.0)); }
    }
    let _wg = WorkGuard(_w_s0, std::sync::Arc::clone(&_w_diag));""",
    )
    swap(
        par,
        "        let job = jobs.recv();",
        """        let _jr_t0 = std::time::Instant::now();
        let job = jobs.recv();
        _w_diag.worker_empty_wait_ns.fetch_add(_jr_t0.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);""",
    )
    swap(
        par,
        """            if shared.ready_bytes.load(Ordering::Acquire) >= cap.bytes
                && !shared.wait_worker_cap(place, cap)""",
        """            let _wc_t0 = std::time::Instant::now();
            let _wc_hit = shared.ready_bytes.load(Ordering::Acquire) >= cap.bytes;
            let _wc_cancel = _wc_hit && !shared.wait_worker_cap(place, cap);
            if _wc_hit {
                _w_diag.worker_cap_wait_ns.fetch_add(_wc_t0.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
            }
            if _wc_cancel""",
    )


def build_variant(name: str, with_sentinel: bool, with_flat: bool, with_bz_diag: bool, extra_bin=None):
    src = prepare_tree(name)
    add_streaming_modules(src, with_bz_diag)
    if with_sentinel:
        patch_sentinel(src)
    else:
        with (src / "lib.rs").open("a") as f:
            f.write(NOOP_SENTINEL_STUB)
    if with_flat:
        patch_flat(src)
    if with_bz_diag:
        patch_bz_diag(src)

    rlib = OUT / f"libmibz2_{name}.rlib"
    extra_cfgs = ["--cfg", "flat_terminal"] if with_flat else []
    call(
        [
            "rustc",
            "--crate-name",
            "mibz2",
            "--crate-type=rlib",
            *COMMON_FLAGS,
            *extra_cfgs,
            str(src / "lib.rs"),
            "-o",
            str(rlib),
        ]
    )
    bin_out = OUT / f"driver-{name}"
    call(
        [
            "rustc",
            "--crate-name",
            "driver",
            "--crate-type=bin",
            *COMMON_FLAGS,
            "-Clto=fat",
            "--extern",
            f"mibz2={rlib}",
            str(PROBE_DIR / "driver.rs"),
            "-o",
            str(bin_out),
        ]
    )
    if extra_bin is not None:
        src_rs, bin_name = extra_bin
        call(
            [
                "rustc",
                "--crate-name",
                bin_name.replace("-", "_"),
                "--crate-type=bin",
                *COMMON_FLAGS,
                "-Clto=fat",
                "--extern",
                f"mibz2={rlib}",
                str(PROBE_DIR / src_rs),
                "-o",
                str(OUT / bin_name),
            ]
        )


def main():
    wanted = set(sys.argv[1:]) if len(sys.argv) > 1 else {"C", "T", "FT", "diag-C", "diag-FT"}
    if "C" in wanted:
        build_variant("C", with_sentinel=False, with_flat=False, with_bz_diag=False, extra_bin=("test_exact.rs", "test-exact-C"))
    if "T" in wanted:
        build_variant("T", with_sentinel=True, with_flat=False, with_bz_diag=False)
    if "FT" in wanted:
        build_variant("FT", with_sentinel=True, with_flat=True, with_bz_diag=False, extra_bin=("test_exact.rs", "test-exact-FT"))
    if "diag-C" in wanted:
        build_variant("diag-C", with_sentinel=False, with_flat=False, with_bz_diag=True)
    if "diag-FT" in wanted:
        build_variant("diag-FT", with_sentinel=True, with_flat=True, with_bz_diag=True)
    print("BUILD COMPLETE:", sorted(wanted))


if __name__ == "__main__":
    main()
