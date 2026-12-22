#!/usr/bin/env python3
"""Stage a pin's source for the output-page studies: `stage.py DEST PIN`.

`git archive PIN` plus: `src/wop.rs` (the switch and its counters), `src/kept.rs` appended to
the direct route (the reuse study's entry; the i9 arms never call it), and two arms in the
staged `examples/ab.rs`. Both arms call the public `decode_parallel`; they differ in one
relaxed boolean read once a block inside `Work::Finish`. The checkout's own src/ is untouched.
Every patch must match exactly once, so a pin whose direct route has moved fails here.
"""

import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
INPUTS = ["Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "README.md"]
INPUTS += ["src", "examples", "tests", "benches"]


def once(path: Path, old: str, new: str) -> None:
    text = path.read_text()
    n = text.count(old)
    if n != 1:
        sys.exit(f"stage: {path}: expected 1 match, found {n}: {old[:70]!r}")
    path.write_text(text.replace(old, new))


def direct_route(src: Path) -> None:
    lib = src / "lib.rs"
    once(lib, "pub mod bits;\n", "#[doc(hidden)]\npub mod wop;\npub mod bits;\n")
    once(
        lib,
        "    let workers = parallel::whole_output_workers_here(threads, Kernels::detect())?;\n"
        "    placed::contiguous::budget::attempt_budget(data, workers, placed::contiguous::MAX_OUTPUT)\n",
        "    let workers = match wop::forced() {\n"
        "        Some(n) => n,\n"
        "        None => parallel::whole_output_workers_here(threads, Kernels::detect())?,\n"
        "    };\n"
        "    let out = placed::contiguous::budget::attempt_budget(\n"
        "        data,\n        workers,\n        placed::contiguous::MAX_OUTPUT,\n    );\n"
        "    wop::DIRECT.store(out.is_some(), std::sync::atomic::Ordering::Relaxed);\n"
        "    out\n",
    )
    route = src / "placed" / "contiguous.rs"
    once(
        route,
        "                Work::Finish(buf, dst, stored) => {\n",
        "                Work::Finish(buf, dst, stored) => {\n"
        "                    crate::wop::provision(dst);\n",
    )
    route.write_text(route.read_text() + (HERE / "kept.rs").read_text())
    budget = src / "placed" / "contiguous" / "budget.rs"
    once(
        budget,
        "    let mut dst = crate::demand_zero::try_zeroed(shape.capacity)?;\n",
        "    let mut dst = crate::demand_zero::try_zeroed(shape.capacity)?;\n"
        "    crate::wop::reserve(shape.capacity);\n",
    )
    budget.write_text(
        budget.read_text()
        + "\npub(super) fn shape(d: &[u8], b: &[u64], l: &[u32], w: usize) -> Option<(usize, usize)> {\n"
        "    budget(d, b, l, w).map(|s| (s.capacity, s.workers))\n}\n"
    )
    shutil.copy(HERE / "wop.rs", src / "wop.rs")


def harness(ab: Path) -> None:
    once(
        ab,
        '            "mibz2-whole" => Decoder::Whole,\n',
        '            "mibz2-whole" => Decoder::Whole,\n'
        '            "direct-plain" => Decoder::DirectPlain,\n'
        '            "direct-provision" => Decoder::DirectProvision,\n',
    )
    once(
        ab,
        "    Whole,\n    WholeFirsttouch,",
        "    Whole,\n    DirectPlain,\n    DirectProvision,\n    WholeFirsttouch,",
    )
    arm = (
        "        Decoder::DirectPlain | Decoder::DirectProvision => whole(path, h, last, |d| {\n"
        "            let ask = matches!(arm, Decoder::DirectProvision);\n"
        "            mibz2::wop::ASKED.store(ask, std::sync::atomic::Ordering::Relaxed);\n"
        "            let before = pages_now();\n"
        "            let r = mibz2::decode_parallel(d, threads).map_err(|e| e.to_string());\n"
        "            let after = pages_now();\n"
        "            *PAGES.lock().unwrap() = Some((before, after));\n"
        "            r\n"
        "        }),\n"
    )
    once(
        ab,
        "        Decoder::Whole => whole(path, h, last, |d| {\n",
        arm + "        Decoder::Whole => whole(path, h, last, |d| {\n",
    )
    once(
        ab,
        "fn rusage(who: i32) -> (f64, i64) {\n",
        "type Pages = (f64, f64, i64, i64);\n"
        "static PAGES: std::sync::Mutex<Option<(Pages, Pages)>> = std::sync::Mutex::new(None);\n"
        "static HUGE: std::sync::Mutex<Option<u64>> = std::sync::Mutex::new(None);\n\n"
        "/// Read after the output is verified and before it is freed: outside `api_s`, inside `wall`\n"
        "fn huge_now() {\n"
        '    *HUGE.lock().unwrap() = std::fs::read_to_string("/proc/self/smaps_rollup").ok().and_then(|s| {\n'
        '        s.lines().find_map(|l| l.strip_prefix("AnonHugePages:")?.split_whitespace().next()?.parse::<u64>().ok())\n'
        "    });\n"
        "}\n\n"
        "/// (user s, system s, minor faults, major faults) of this process so far\n"
        "fn pages_now() -> Pages {\n"
        "    let mut r = Rusage::default();\n"
        "    // SAFETY: a plain out-parameter of the size the kernel writes (struct rusage, LP64)\n"
        "    unsafe { getrusage(0, &mut r) };\n"
        "    let t = |tv: [i64; 2]| tv[0] as f64 + tv[1] as f64 * 1e-6;\n"
        "    (t(r.utime), t(r.stime), r.rest[4], r.rest[5])\n"
        "}\n\n"
        "/// The call's own share of those, and what the switch did\n"
        "fn pages_json() -> String {\n"
        "    let Some((a, b)) = *PAGES.lock().unwrap() else { return String::new() };\n"
        "    use std::sync::atomic::Ordering::Relaxed;\n"
        "    let w = |x: &std::sync::atomic::AtomicU64| x.load(Relaxed);\n"
        "    let huge = *HUGE.lock().unwrap();\n"
        '    let thp = std::fs::read_to_string("/sys/kernel/mm/transparent_hugepage/enabled").unwrap_or_default();\n'
        "    let thp = thp.split(['[', ']']).nth(1).unwrap_or(\"unknown\").to_string();\n"
        "    format!(\n"
        '        ",\\"call_user_s\\":{:.6},\\"call_sys_s\\":{:.6},\\"call_minflt\\":{},\\"call_majflt\\":{},\\"thp\\":\\"{thp}\\",\\"anon_huge_kib\\":{},\\"used_direct\\":{},\\"forced_workers\\":{},\\"asked\\":{},\\"provision_calls\\":{},\\"provision_bytes\\":{},\\"provision_failed\\":{},\\"provision_errno\\":{}",\n'
        "        b.0 - a.0, b.1 - a.1, b.2 - a.2, b.3 - a.3,\n"
        '        huge.map_or("null".into(), |v| v.to_string()),\n'
        "        mibz2::wop::DIRECT.load(Relaxed),\n"
        '        mibz2::wop::forced().map_or("null".into(), |v| v.to_string()),\n'
        "        mibz2::wop::ASKED.load(Relaxed),\n"
        "        w(&mibz2::wop::CALLS), w(&mibz2::wop::BYTES), w(&mibz2::wop::FAILED),\n"
        "        mibz2::wop::ERRNO.load(Relaxed),\n"
        "    )\n"
        "}\n\n"
        "fn rusage(who: i32) -> (f64, i64) {\n",
    )
    once(
        ab,
        "    marks().verified = Some(Instant::now());\n    last();\n    Ok(())\n}\n\n/// An in-memory reader arm's run",
        "    marks().verified = Some(Instant::now());\n    huge_now();\n    last();\n    Ok(())\n}\n\n/// An in-memory reader arm's run",
    )
    once(
        ab,
        "    let held = held + &marks().json();\n",
        "    let held = held + &marks().json() + &pages_json();\n",
    )


def main() -> None:
    dest, pin = Path(sys.argv[1]), sys.argv[2]
    if dest.exists():
        sys.exit(f"stage: {dest} exists")
    dest.mkdir(parents=True)
    root = subprocess.check_output(
        ["git", "-C", str(HERE), "rev-parse", "--show-toplevel"], text=True
    ).strip()
    tar = subprocess.check_output(["git", "archive", pin, *INPUTS], cwd=root)
    subprocess.run(["tar", "-x", "-C", str(dest)], input=tar, check=True)
    direct_route(dest / "src")
    harness(dest / "examples" / "ab.rs")
    for probe in ("reuse_probe.rs", "checks.rs", "sequence_probe.rs"):
        shutil.copy(HERE / probe, dest / "examples" / probe)


if __name__ == "__main__":
    main()
