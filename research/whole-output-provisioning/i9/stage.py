#!/usr/bin/env python3
"""Stage an isolated copy of a pin for bench-direct-prefault-i9.

Never modifies production src/ in the working tree. Extracts the exact pin via
`git archive`, adds a minimal isolated OS helper (`src/wop_mpw.rs`, outside
`#![forbid(unsafe_code)]` `src/placed/`), adds `decode_parallel_direct_prefault`
(supporting `mpw_min_cap = usize::MAX` for unmodified shipped direct-plain and
`mpw_min_cap = 16 << 20` for worker-side `MADV_POPULATE_WRITE` inside
`Work::Finish` before `buf.finish(dst, k)`), and instruments staged
`examples/ab.rs` with arms `mibz2-whole-plain` and `mibz2-whole-mpw` plus page
and route telemetry (`user_s`, `sys_s`, `minflt`, `majflt`, `vm_hwm_kib`,
`vm_peak_kib`, `anon_huge_kib`, `thp_enabled`, `thp_defrag`, `used_direct`,
`mpw_min_cap`).
"""

from __future__ import annotations

import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
INPUTS = (
    "Cargo.toml",
    "Cargo.lock",
    "rust-toolchain.toml",
    "README.md",
    "src",
    "examples",
    "tests",
    "benches",
)

WOP_MPW_RS = """//! Isolated Linux `MADV_POPULATE_WRITE` helper for `bench-direct-prefault-i9`.
//! Kept outside `src/placed/` so `src/placed.rs` retains `#![forbid(unsafe_code)]`.

#[cfg(target_os = "linux")]
use core::ffi::c_void;

#[cfg(target_os = "linux")]
const PAGE: usize = 4096;
#[cfg(target_os = "linux")]
const MADV_POPULATE_WRITE: i32 = 23;

#[cfg(target_os = "linux")]
unsafe extern "C" {
    fn madvise(addr: *mut c_void, length: usize, advice: i32) -> i32;
}

/// Populate the strictly interior 4 KiB-aligned pages of an exclusively owned destination slice
/// via `madvise(MADV_POPULATE_WRITE)` on Linux (no-op on other OSes or slices < 1 page).
#[cfg(target_os = "linux")]
#[inline]
pub(crate) fn populate_interior_4k(dst: &mut [u8]) {
    let start = dst.as_ptr() as usize;
    let end = start + dst.len();
    let lo = (start + (PAGE - 1)) & !(PAGE - 1);
    let hi = end & !(PAGE - 1);
    if hi > lo {
        // SAFETY: `[lo, hi)` lies strictly inside `dst`'s exclusively owned live allocation
        // and is aligned to the 4 KiB page size. `MADV_POPULATE_WRITE` preserves memory
        // contents and does not unmap, move, or split the VMA.
        unsafe {
            let _ = madvise(lo as *mut c_void, hi - lo, MADV_POPULATE_WRITE);
        }
    }
}

#[cfg(not(target_os = "linux"))]
#[inline]
pub(crate) fn populate_interior_4k(_dst: &mut [u8]) {}
"""


def patch_once(path: Path, old: str, new: str) -> None:
    text = path.read_text()
    count = text.count(old)
    assert count == 1, f"{path}: expected 1 match for {old[:60]!r}, found {count}"
    path.write_text(text.replace(old, new, 1))


def stage(dest: Path, pin: str = "HEAD") -> None:
    root = Path(
        subprocess.check_output(
            ["git", "-C", str(HERE), "rev-parse", "--show-toplevel"], text=True
        ).strip()
    )
    if dest.exists():
        shutil.rmtree(dest)
    dest.mkdir(parents=True)
    archive = subprocess.check_output(["git", "archive", pin, *INPUTS], cwd=root)
    subprocess.run(["tar", "-x", "-C", str(dest)], input=archive, check=True)

    # 1. Add isolated src/wop_mpw.rs
    (dest / "src" / "wop_mpw.rs").write_text(WOP_MPW_RS)

    # 2. Add worker-side MADV_POPULATE_WRITE parameter to Decode::epoch_mpw in staged contiguous.rs
    patch_once(
        dest / "src" / "placed" / "contiguous.rs",
        "    fn worker(\n"
        "        &self,\n"
        "        data: &[u8],\n"
        "        bits: &[u64],\n"
        "        levels: &[u32],\n"
        "        k: Kernels,\n"
        "        decoder: &mut Decoder,\n"
        "    ) -> Option<()> {\n"
        "        while let Some(job) = self.take() {\n"
        "            match job {\n"
        "                Work::Plan(i, mut buf) => {\n"
        "                    let plan = decoder.plan(data, bits[i], levels[i], &mut buf, k)?;\n"
        "                    let mut st = self.state.lock().unwrap();\n"
        "                    st.plans[i] = Some(plan);\n"
        "                    st.pending[i] = Some(buf);\n"
        "                    if i == st.front {\n"
        "                        self.moved.notify_all();\n"
        "                    }\n"
        "                }\n"
        "                Work::Finish(buf, dst, stored) => {\n"
        "                    if buf.finish(dst, k)? != stored {\n"
        "                        return None;\n"
        "                    }\n"
        "                    self.state.lock().unwrap().free.push(buf);\n"
        "                }\n"
        "            }\n"
        "        }\n"
        "        Some(())\n"
        "    }\n",
        "    fn worker(\n"
        "        &self,\n"
        "        data: &[u8],\n"
        "        bits: &[u64],\n"
        "        levels: &[u32],\n"
        "        k: Kernels,\n"
        "        decoder: &mut Decoder,\n"
        "        mpw: bool,\n"
        "    ) -> Option<()> {\n"
        "        while let Some(job) = self.take() {\n"
        "            match job {\n"
        "                Work::Plan(i, mut buf) => {\n"
        "                    let plan = decoder.plan(data, bits[i], levels[i], &mut buf, k)?;\n"
        "                    let mut st = self.state.lock().unwrap();\n"
        "                    st.plans[i] = Some(plan);\n"
        "                    st.pending[i] = Some(buf);\n"
        "                    if i == st.front {\n"
        "                        self.moved.notify_all();\n"
        "                    }\n"
        "                }\n"
        "                Work::Finish(buf, dst, stored) => {\n"
        "                    if mpw {\n"
        "                        crate::wop_mpw::populate_interior_4k(dst);\n"
        "                    }\n"
        "                    if buf.finish(dst, k)? != stored {\n"
        "                        return None;\n"
        "                    }\n"
        "                    self.state.lock().unwrap().free.push(buf);\n"
        "                }\n"
        "            }\n"
        "        }\n"
        "        Some(())\n"
        "    }\n",
    )

    patch_once(
        dest / "src" / "placed" / "contiguous.rs",
        "    fn epoch<'b>(&mut self, state: State<'b>) -> Option<State<'b>> {\n"
        "        let pool = Pool {\n"
        "            state: Mutex::new(state),\n"
        "            moved: Condvar::new(),\n"
        "            window: self.decoders.len() * WINDOW_PER_WORKER,\n"
        "        };\n"
        "        let run = |decoder: &mut Decoder| {\n"
        "            // Wake every waiter even when a speculative parse panics. No\n"
        "            // reference to the destination survives the enclosing scope.\n"
        "            if !matches!(\n"
        "                catch_unwind(AssertUnwindSafe(|| {\n"
        "                    pool.worker(self.data, self.bits, &self.levels, self.k, decoder)\n"
        "                })),\n"
        "                Ok(Some(()))\n"
        "            ) {\n"
        "                pool.cancel();\n"
        "            }\n"
        "        };\n",
        "    fn epoch<'b>(&mut self, state: State<'b>) -> Option<State<'b>> {\n"
        "        self.epoch_with_mpw(state, false)\n"
        "    }\n\n"
        "    fn epoch_with_mpw<'b>(&mut self, state: State<'b>, mpw: bool) -> Option<State<'b>> {\n"
        "        let pool = Pool {\n"
        "            state: Mutex::new(state),\n"
        "            moved: Condvar::new(),\n"
        "            window: self.decoders.len() * WINDOW_PER_WORKER,\n"
        "        };\n"
        "        let run = |decoder: &mut Decoder| {\n"
        "            // Wake every waiter even when a speculative parse panics. No\n"
        "            // reference to the destination survives the enclosing scope.\n"
        "            if !matches!(\n"
        "                catch_unwind(AssertUnwindSafe(|| {\n"
        "                    pool.worker(self.data, self.bits, &self.levels, self.k, decoder, mpw)\n"
        "                })),\n"
        "                Ok(Some(()))\n"
        "            ) {\n"
        "                pool.cancel();\n"
        "            }\n"
        "        };\n",
    )

    # 3. Add attempt_budget_mpw in staged src/placed/contiguous/budget.rs
    patch_once(
        dest / "src" / "placed" / "contiguous" / "budget.rs",
        "pub(crate) fn attempt_budget(\n"
        "    data: &[u8],\n"
        "    workers: usize,\n"
        "    limit: usize,\n"
        ") -> Option<(Vec<u8>, usize)> {\n"
        "    let workers = workers.clamp(1, MAX_WORKERS);\n"
        "    let bits = candidates(data, workers)?;\n"
        "    let mut decode = Decode::new(data, &bits, 1)?;\n"
        "    let shape = budget(data, &bits, &decode.levels, workers)?;\n"
        "    if shape.capacity > limit {\n"
        "        return None;\n"
        "    }\n"
        "    let mut dst = crate::demand_zero::try_zeroed(shape.capacity)?;\n"
        "    decode.decoders.resize_with(shape.workers, Decoder::default);\n"
        "    let state = decode.epoch(State::fresh(bits.len()).rebind(&mut dst))?;\n"
        "    if state.need != 0 {\n"
        "        return None;\n"
        "    }\n"
        "    let len = shape.capacity - state.tail.len();\n"
        "    drop(state);\n"
        "    dst.truncate(len);\n"
        "    dst.shrink_to_fit();\n"
        "    Some((dst, shape.workers))\n"
        "}\n",
        "pub(crate) fn attempt_budget(\n"
        "    data: &[u8],\n"
        "    workers: usize,\n"
        "    limit: usize,\n"
        ") -> Option<(Vec<u8>, usize)> {\n"
        "    attempt_budget_mpw(data, workers, limit, usize::MAX)\n"
        "}\n\n"
        "pub(crate) fn attempt_budget_mpw(\n"
        "    data: &[u8],\n"
        "    workers: usize,\n"
        "    limit: usize,\n"
        "    mpw_min_cap: usize,\n"
        ") -> Option<(Vec<u8>, usize)> {\n"
        "    let workers = workers.clamp(1, MAX_WORKERS);\n"
        "    let bits = candidates(data, workers)?;\n"
        "    let mut decode = Decode::new(data, &bits, 1)?;\n"
        "    let shape = budget(data, &bits, &decode.levels, workers)?;\n"
        "    if shape.capacity > limit {\n"
        "        return None;\n"
        "    }\n"
        "    let mut dst = crate::demand_zero::try_zeroed(shape.capacity)?;\n"
        "    decode.decoders.resize_with(shape.workers, Decoder::default);\n"
        "    let mpw = shape.capacity >= mpw_min_cap;\n"
        "    let state = decode.epoch_with_mpw(State::fresh(bits.len()).rebind(&mut dst), mpw)?;\n"
        "    if state.need != 0 {\n"
        "        return None;\n"
        "    }\n"
        "    let len = shape.capacity - state.tail.len();\n"
        "    drop(state);\n"
        "    dst.truncate(len);\n"
        "    dst.shrink_to_fit();\n"
        "    Some((dst, shape.workers))\n"
        "}\n",
    )

    # 4. Wire mod wop_mpw and decode_parallel_direct_prefault in staged src/lib.rs
    patch_once(
        dest / "src" / "lib.rs",
        "pub fn decode_parallel(data: &[u8], threads: usize) -> Result<Vec<u8>, Error> {\n"
        "    if let Some((out, _)) = decode_parallel_direct(data, threads) {\n"
        "        return Ok(out);\n"
        "    }\n"
        "    decode_parallel_shaped(data, threads, whole::Shape::for_input(data.len()))\n"
        "}\n",
        "pub fn decode_parallel(data: &[u8], threads: usize) -> Result<Vec<u8>, Error> {\n"
        "    if let Some((out, _)) = decode_parallel_direct(data, threads) {\n"
        "        return Ok(out);\n"
        "    }\n"
        "    decode_parallel_shaped(data, threads, whole::Shape::for_input(data.len()))\n"
        "}\n\n"
        "/// Staged probe only: `decode_parallel` with optional worker-side `MADV_POPULATE_WRITE`\n"
        "/// threshold `mpw_min_cap`, returning whether the direct route produced the output.\n"
        "#[doc(hidden)]\n"
        "pub fn decode_parallel_direct_prefault(\n"
        "    data: &[u8],\n"
        "    threads: usize,\n"
        "    mpw_min_cap: usize,\n"
        ") -> (Result<Vec<u8>, Error>, bool) {\n"
        "    if parallel::pool_workers_here(threads, Kernels::detect()).is_some() {\n"
        "        if let Some((out, _)) = placed::contiguous::budget::attempt_budget_mpw(\n"
        "            data,\n"
        "            threads,\n"
        "            placed::contiguous::MAX_OUTPUT,\n"
        "            mpw_min_cap,\n"
        "        ) {\n"
        "            return (Ok(out), true);\n"
        "        }\n"
        "    }\n"
        "    let res = decode_parallel_shaped(data, threads, whole::Shape::for_input(data.len()));\n"
        "    (res, false)\n"
        "}\n",
    )
    lib_rs = dest / "src" / "lib.rs"
    lib_rs.write_text(lib_rs.read_text() + "\nmod wop_mpw;\n")

    # 5. Instrument staged examples/ab.rs
    ab_rs = dest / "examples" / "ab.rs"
    patch_once(
        ab_rs,
        "fn rusage(who: i32) -> (f64, i64) {\n"
        "    let mut r = Rusage::default();\n"
        "    // SAFETY: a plain out-parameter of the size the kernel writes (struct rusage, LP64)\n"
        "    unsafe { getrusage(who, &mut r) };\n"
        "    let t = |tv: [i64; 2]| tv[0] as f64 + tv[1] as f64 * 1e-6;\n"
        "    (t(r.utime) + t(r.stime), r.rest[0])\n"
        "}\n",
        "fn rusage(who: i32) -> (f64, i64) {\n"
        "    let (u, s, rss, _, _) = rusage_full(who);\n"
        "    (u + s, rss)\n"
        "}\n\n"
        "fn rusage_full(who: i32) -> (f64, f64, i64, i64, i64) {\n"
        "    let mut r = Rusage::default();\n"
        "    // SAFETY: a plain out-parameter of the size the kernel writes (struct rusage, LP64)\n"
        "    unsafe { getrusage(who, &mut r) };\n"
        "    let t = |tv: [i64; 2]| tv[0] as f64 + tv[1] as f64 * 1e-6;\n"
        "    (t(r.utime), t(r.stime), r.rest[0], r.rest[4], r.rest[5])\n"
        "}\n\n"
        "#[derive(Default, Clone)]\n"
        "struct PageTelemetry {\n"
        "    vm_hwm_kib: u64,\n"
        "    vm_peak_kib: u64,\n"
        "    anon_huge_kib: u64,\n"
        "    used_direct: Option<bool>,\n"
        "    mpw_min_cap: Option<u64>,\n"
        "}\n\n"
        "static PAGE_TELEM: std::sync::Mutex<PageTelemetry> = std::sync::Mutex::new(PageTelemetry {\n"
        "    vm_hwm_kib: 0,\n"
        "    vm_peak_kib: 0,\n"
        "    anon_huge_kib: 0,\n"
        "    used_direct: None,\n"
        "    mpw_min_cap: None,\n"
        "});\n\n"
        "fn read_proc_kib(path: &str, key: &str) -> u64 {\n"
        "    let Ok(s) = std::fs::read_to_string(path) else { return 0 };\n"
        "    for line in s.lines() {\n"
        "        if let Some(rest) = line.strip_prefix(key) {\n"
        "            if let Some(tok) = rest.split_whitespace().next() {\n"
        "                if let Ok(v) = tok.parse::<u64>() {\n"
        "                    return v;\n"
        "                }\n"
        "            }\n"
        "        }\n"
        "    }\n"
        "    0\n"
        "}\n\n"
        "fn read_thp_bracket(path: &str) -> String {\n"
        '    let Ok(s) = std::fs::read_to_string(path) else { return "unknown".into() };\n'
        "    for tok in s.split_whitespace() {\n"
        "        if let Some(inner) = tok.strip_prefix('[').and_then(|t| t.strip_suffix(']')) {\n"
        "            return inner.to_string();\n"
        "        }\n"
        "    }\n"
        "    s.trim().to_string()\n"
        "}\n\n"
        "fn snapshot_live_pages() {\n"
        "    let mut g = PAGE_TELEM.lock().unwrap_or_else(|p| p.into_inner());\n"
        '    g.vm_hwm_kib = read_proc_kib("/proc/self/status", "VmHWM:");\n'
        '    g.vm_peak_kib = read_proc_kib("/proc/self/status", "VmPeak:");\n'
        '    g.anon_huge_kib = read_proc_kib("/proc/self/smaps_rollup", "AnonHugePages:");\n'
        "}\n",
    )

    patch_once(
        ab_rs,
        "fn whole(\n"
        "    path: &str,\n"
        "    h: &mut Hash,\n"
        "    last: &dyn Fn(),\n"
        "    call: impl FnOnce(&[u8]) -> Result<Vec<u8>, String>,\n"
        ") -> Result<(), String> {\n"
        "    let data = std::fs::read(path).map_err(|e| e.to_string())?;\n"
        "    marks().read = Some(Instant::now());\n"
        "    let out = call(&data)?;\n"
        "    marks().api = Some(Instant::now());\n"
        "    h.update(&out);\n"
        "    marks().verified = Some(Instant::now());\n"
        "    last();\n"
        "    Ok(())\n"
        "}\n",
        "fn whole(\n"
        "    path: &str,\n"
        "    h: &mut Hash,\n"
        "    last: &dyn Fn(),\n"
        "    call: impl FnOnce(&[u8]) -> Result<Vec<u8>, String>,\n"
        ") -> Result<(), String> {\n"
        "    let mut data = std::fs::read(path).map_err(|e| e.to_string())?;\n"
        '    if std::env::var_os("WHOLE_REPEAT_4").is_some() {\n'
        "        let orig = data.len();\n"
        "        data.reserve_exact(orig * 3);\n"
        "        for _ in 0..3 {\n"
        "            data.extend_from_within(0..orig);\n"
        "        }\n"
        "    }\n"
        "    marks().read = Some(Instant::now());\n"
        "    let out = call(&data)?;\n"
        "    marks().api = Some(Instant::now());\n"
        "    h.update(&out);\n"
        "    marks().verified = Some(Instant::now());\n"
        "    snapshot_live_pages();\n"
        "    last();\n"
        "    Ok(())\n"
        "}\n",
    )

    patch_once(
        ab_rs,
        "    Whole,\n    WholeFirsttouch,",
        "    Whole,\n    WholePlain,\n    WholeMpw,\n    WholeFirsttouch,",
    )
    patch_once(
        ab_rs,
        '            "mibz2-whole" => Decoder::Whole,\n',
        '            "mibz2-whole" => Decoder::Whole,\n'
        '            "mibz2-whole-plain" => Decoder::WholePlain,\n'
        '            "mibz2-whole-mpw" => Decoder::WholeMpw,\n',
    )
    patch_once(
        ab_rs,
        "        Decoder::Whole => whole(path, h, last, |d| {\n",
        "        Decoder::WholePlain => whole(path, h, last, |d| {\n"
        "            let (res, direct) = mibz2::decode_parallel_direct_prefault(d, threads, usize::MAX);\n"
        "            let mut g = PAGE_TELEM.lock().unwrap_or_else(|p| p.into_inner());\n"
        "            g.used_direct = Some(direct);\n"
        "            g.mpw_min_cap = Some(0);\n"
        "            drop(g);\n"
        "            res.map_err(|e| {\n"
        "                record_err_id(&std::io::Error::from(e.clone()));\n"
        "                e.to_string()\n"
        "            })\n"
        "        }),\n"
        "        Decoder::WholeMpw => whole(path, h, last, |d| {\n"
        "            let (res, direct) = mibz2::decode_parallel_direct_prefault(d, threads, 16 << 20);\n"
        "            let mut g = PAGE_TELEM.lock().unwrap_or_else(|p| p.into_inner());\n"
        "            g.used_direct = Some(direct);\n"
        "            g.mpw_min_cap = Some(16 << 20);\n"
        "            drop(g);\n"
        "            res.map_err(|e| {\n"
        "                record_err_id(&std::io::Error::from(e.clone()));\n"
        "                e.to_string()\n"
        "            })\n"
        "        }),\n"
        "        Decoder::Whole => whole(path, h, last, |d| {\n",
    )
    patch_once(
        ab_rs,
        "    let (res, wall, (nthreads, per_thread, runq, sampler, sampler_cpus), startup) = match arm {\n",
        "    let (u0, s0, _, mf0, mj0) = rusage_full(0);\n"
        "    let (res, wall, (nthreads, per_thread, runq, sampler, sampler_cpus), startup) = match arm {\n",
    )
    patch_once(
        ab_rs,
        "    let (cpu_self, rss_self) = rusage(0);\n    let (cpu_kids, rss_kids) = rusage(-1);\n",
        "    let (user_end, sys_end, rss_self, minflt_end, majflt_end) = rusage_full(0);\n"
        "    let user_self = (user_end - u0).max(0.0);\n"
        "    let sys_self = (sys_end - s0).max(0.0);\n"
        "    let minflt_self = (minflt_end - mf0).max(0);\n"
        "    let majflt_self = (majflt_end - mj0).max(0);\n"
        "    let cpu_self = user_self + sys_self;\n"
        "    let (cpu_kids, rss_kids) = if is_program { rusage(-1) } else { (0.0, 0) };\n",
    )
    patch_once(
        ab_rs,
        "    let held = held + &marks().json();\n",
        "    let pt = PAGE_TELEM.lock().unwrap_or_else(|p| p.into_inner()).clone();\n"
        '    let thp_en = read_thp_bracket("/sys/kernel/mm/transparent_hugepage/enabled");\n'
        '    let thp_df = read_thp_bracket("/sys/kernel/mm/transparent_hugepage/defrag");\n'
        '    let tun = std::env::var("GLIBC_TUNABLES").unwrap_or_default().replace(\'"\', "\'");\n'
        "    let used_direct_json = match pt.used_direct {\n"
        '        Some(true) => "true",\n'
        '        Some(false) => "false",\n'
        '        None => "null",\n'
        "    };\n"
        "    let mpw_json = match pt.mpw_min_cap {\n"
        "        Some(v) => v.to_string(),\n"
        '        None => "null".to_string(),\n'
        "    };\n"
        "    let held = format!(\n"
        '        "{held}{},\\"user_s\\":{user_self:.6},\\"sys_s\\":{sys_self:.6},\\"minflt\\":{minflt_self},\\"majflt\\":{majflt_self},\\"vm_hwm_kib\\":{},\\"vm_peak_kib\\":{},\\"anon_huge_kib\\":{},\\"thp_enabled\\":\\"{thp_en}\\",\\"thp_defrag\\":\\"{thp_df}\\",\\"glibc_tunables\\":\\"{tun}\\",\\"used_direct\\":{used_direct_json},\\"mpw_min_cap\\":{mpw_json}",\n'
        "        marks().json(),\n"
        "        pt.vm_hwm_kib,\n"
        "        pt.vm_peak_kib,\n"
        "        pt.anon_huge_kib,\n"
        "    );\n",
    )


def main() -> None:
    if len(sys.argv) < 2:
        sys.exit("usage: stage.py DEST [PIN]")
    stage(Path(sys.argv[1]), sys.argv[2] if len(sys.argv) > 2 else "HEAD")


if __name__ == "__main__":
    main()
