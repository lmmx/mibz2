#!/usr/bin/env python3
"""Stage an isolated copy of a pin with route tracing and page/fault telemetry.

For bench-direct-output-hugetlb-i9. Never modifies the working tree. Extracts the
exact pin's tree via `git archive`, adds `decode_parallel_traced` to the staged
`src/lib.rs` (the production `decode_parallel` body, returning whether the 0.5.31+
direct contiguous route was taken; no new unsafe), and instruments the staged
`examples/ab.rs` with the `mibz2-whole-traced` arm plus user_s, sys_s, minflt,
majflt, vm_hwm_kib, vm_peak_kib, anon_huge_kib, THP policy, the GLIBC_TUNABLES
value and `used_direct`. The ab instrumentation is the parent probe's (../stage.py)
with the pooled arms removed and `used_pool` renamed `used_direct`.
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

    # 1. The production decode_parallel body, reporting which route produced the output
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
        "/// Staged probe only: `decode_parallel`, and whether the direct route produced it\n"
        "#[doc(hidden)]\n"
        "pub fn decode_parallel_traced(data: &[u8], threads: usize) -> (Result<Vec<u8>, Error>, bool) {\n"
        "    if let Some((out, _)) = decode_parallel_direct(data, threads) {\n"
        "        return (Ok(out), true);\n"
        "    }\n"
        "    let res = decode_parallel_shaped(data, threads, whole::Shape::for_input(data.len()));\n"
        "    (res, false)\n"
        "}\n",
    )

    # 2. Instrument staged examples/ab.rs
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
        "}\n\n"
        "static PAGE_TELEM: std::sync::Mutex<PageTelemetry> = std::sync::Mutex::new(PageTelemetry {\n"
        "    vm_hwm_kib: 0,\n"
        "    vm_peak_kib: 0,\n"
        "    anon_huge_kib: 0,\n"
        "    used_direct: None,\n"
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
        "fn snapshot_live_pages(used_direct: Option<bool>) {\n"
        "    let mut g = PAGE_TELEM.lock().unwrap_or_else(|p| p.into_inner());\n"
        '    g.vm_hwm_kib = read_proc_kib("/proc/self/status", "VmHWM:");\n'
        '    g.vm_peak_kib = read_proc_kib("/proc/self/status", "VmPeak:");\n'
        '    g.anon_huge_kib = read_proc_kib("/proc/self/smaps_rollup", "AnonHugePages:");\n'
        "    g.used_direct = used_direct;\n"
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
        "    let used = PAGE_TELEM.lock().unwrap_or_else(|p| p.into_inner()).used_direct;\n"
        "    snapshot_live_pages(used);\n"
        "    last();\n"
        "    Ok(())\n"
        "}\n",
    )

    patch_once(
        ab_rs,
        "    Whole,\n    WholeFirsttouch,",
        "    Whole,\n    WholeTraced,\n    WholeFirsttouch,",
    )
    patch_once(
        ab_rs,
        '            "mibz2-whole" => Decoder::Whole,\n',
        '            "mibz2-whole" => Decoder::Whole,\n'
        '            "mibz2-whole-traced" => Decoder::WholeTraced,\n',
    )
    patch_once(
        ab_rs,
        "        Decoder::Whole => whole(path, h, last, |d| {\n",
        "        Decoder::WholeTraced => whole(path, h, last, |d| {\n"
        "            let (res, direct) = mibz2::decode_parallel_traced(d, threads);\n"
        "            PAGE_TELEM.lock().unwrap_or_else(|p| p.into_inner()).used_direct = Some(direct);\n"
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
        "    let held = format!(\n"
        '        "{held}{},\\"user_s\\":{user_self:.6},\\"sys_s\\":{sys_self:.6},\\"minflt\\":{minflt_self},\\"majflt\\":{majflt_self},\\"vm_hwm_kib\\":{},\\"vm_peak_kib\\":{},\\"anon_huge_kib\\":{},\\"thp_enabled\\":\\"{thp_en}\\",\\"thp_defrag\\":\\"{thp_df}\\",\\"glibc_tunables\\":\\"{tun}\\",\\"used_direct\\":{used_direct_json}",\n'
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
