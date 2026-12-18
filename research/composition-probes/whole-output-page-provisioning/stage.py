#!/usr/bin/env python3
"""Stage an isolated copy of HEAD with whole_pool, economical growth, and page/fault telemetry.

Never modifies production sources in the working tree. Extracts the exact HEAD tree
via `git archive`, installs `whole_pool.rs` as `src/pooled/whole_pool.rs`, adds
`assemble_guided` to `src/whole.rs` (zero new unsafe), and instruments `examples/ab.rs`
to record user_s, sys_s, minflt, majflt, vm_hwm_kib, vm_peak_kib, anon_huge_kib,
THP policy, hugetlb tunable, and route verification alongside standard `ab` fields.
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
    "research/composition-probes/cycle-tape-emitter-i9/src",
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

    # 1. Install whole_pool.rs as a child module of src/pooled.rs (keeps src/pooled.rs intact)
    pooled_rs = dest / "src" / "pooled.rs"
    pooled_dir = dest / "src" / "pooled"
    pooled_dir.mkdir()
    rel_wp = (HERE / "whole_pool.rs").relative_to(root).as_posix()
    wp_proc = subprocess.run(
        ["git", "show", f"{pin}:{rel_wp}"],
        cwd=root,
        capture_output=True,
    )
    if wp_proc.returncode == 0:
        (pooled_dir / "whole_pool.rs").write_bytes(wp_proc.stdout)
    elif pin == "HEAD":
        shutil.copy2(HERE / "whole_pool.rs", pooled_dir / "whole_pool.rs")
    else:
        raise RuntimeError(f"whole_pool.rs not found at commit {pin}")

    patch_once(
        pooled_rs,
        "        let mut last = None;\n"
        "        let levels: Vec<u32> = cands",
        "        Self::from_candidates(data, workers, affinity, cands)\n"
        "    }\n\n"
        "    pub(super) fn from_candidates(\n"
        "        data: D,\n"
        "        workers: usize,\n"
        "        affinity: bool,\n"
        "        cands: Vec<u64>,\n"
        "    ) -> Self {\n"
        "        let bytes = data.as_ref();\n"
        "        let mut last = None;\n"
        "        let levels: Vec<u32> = cands",
    )
    patch_once(
        dest / "src" / "stream.rs",
        "const MAX_ITEM: usize =",
        "pub(crate) const MAX_ITEM: usize =",
    )
    patch_once(
        pooled_rs,
        "Bits::at(self.data.as_ref(), bit);",
        "whole_pool::item_bits(self.data.as_ref(), bit);",
    )
    with pooled_rs.open("a") as f:
        f.write("\n#[doc(hidden)]\npub mod whole_pool;\n")

    # 2. Add assemble_guided to src/whole.rs (zero new unsafe; reuses exact set_len proof)
    patch_once(
        dest / "src" / "whole.rs",
        "pub(crate) fn assemble(\n"
        "    shape: Shape,\n"
        "    mut next: impl FnMut(Vec<u8>) -> Option<Result<Vec<u8>, Error>>,\n"
        ") -> Result<Vec<u8>, Error> {\n"
        "    let mut out: Vec<u8> = Vec::new();\n",
        "pub(crate) fn assemble(\n"
        "    shape: Shape,\n"
        "    next: impl FnMut(Vec<u8>) -> Option<Result<Vec<u8>, Error>>,\n"
        ") -> Result<Vec<u8>, Error> {\n"
        "    assemble_guided(shape, next, |_| None)\n"
        "}\n\n"
        "pub(crate) fn assemble_guided(\n"
        "    shape: Shape,\n"
        "    mut next: impl FnMut(Vec<u8>) -> Option<Result<Vec<u8>, Error>>,\n"
        "    mut estimate_total: impl FnMut(usize) -> Option<usize>,\n"
        ") -> Result<Vec<u8>, Error> {\n"
        "    let mut out: Vec<u8> = Vec::new();\n",
    )
    patch_once(
        dest / "src" / "whole.rs",
        "        let want = if out.capacity() == 0 {\n"
        "            shape.first.max(1)\n"
        "        } else {\n"
        "            out.capacity()\n"
        "        };\n"
        "        out.reserve(want);\n",
        "        if out.capacity() == 0 {\n"
        "            out.reserve(shape.first.max(1));\n"
        "        } else if let Some(est) = estimate_total(out.len()) {\n"
        "            let min_target = out.len().saturating_add(shape.piece.max(1));\n"
        "            let target = est.max(min_target);\n"
        "            let add = target.saturating_sub(out.len());\n"
        "            if add > 0 && out.try_reserve_exact(add).is_err() {\n"
        "                out.reserve(out.capacity());\n"
        "            }\n"
        "        } else {\n"
        "            out.reserve(out.capacity());\n"
        "        }\n",
    )

    # 4. Instrument staged examples/ab.rs with page/fault/sys/hugepage telemetry and arms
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
        "    used_pool: Option<bool>,\n"
        "}\n\n"
        "static PAGE_TELEM: std::sync::Mutex<PageTelemetry> = std::sync::Mutex::new(PageTelemetry {\n"
        "    vm_hwm_kib: 0,\n"
        "    vm_peak_kib: 0,\n"
        "    anon_huge_kib: 0,\n"
        "    used_pool: None,\n"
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
        "    let Ok(s) = std::fs::read_to_string(path) else { return \"unknown\".into() };\n"
        "    for tok in s.split_whitespace() {\n"
        "        if let Some(inner) = tok.strip_prefix('[').and_then(|t| t.strip_suffix(']')) {\n"
        "            return inner.to_string();\n"
        "        }\n"
        "    }\n"
        "    s.trim().to_string()\n"
        "}\n\n"
        "fn snapshot_live_pages(used_pool: Option<bool>) {\n"
        "    let mut g = PAGE_TELEM.lock().unwrap_or_else(|p| p.into_inner());\n"
        "    g.vm_hwm_kib = read_proc_kib(\"/proc/self/status\", \"VmHWM:\");\n"
        "    g.vm_peak_kib = read_proc_kib(\"/proc/self/status\", \"VmPeak:\");\n"
        "    g.anon_huge_kib = read_proc_kib(\"/proc/self/smaps_rollup\", \"AnonHugePages:\");\n"
        "    g.used_pool = used_pool;\n"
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
        "    if std::env::var_os(\"WHOLE_REPEAT_4\").is_some() {\n"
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
        "    let used = PAGE_TELEM.lock().unwrap_or_else(|p| p.into_inner()).used_pool;\n"
        "    snapshot_live_pages(used);\n"
        "    last();\n"
        "    Ok(())\n"
        "}\n",
    )

    patch_once(
        ab_rs,
        "    Whole,\n    WholeFirsttouch,",
        "    Whole,\n    WholePool,\n    WholePoolExpectPool,\n    WholePoolExpectStream,\n    WholePoolEcon,\n    WholePoolEconExpectPool,\n    WholeStockEcon,\n    WholeFirsttouch,",
    )
    patch_once(
        ab_rs,
        "            \"mibz2-whole\" => Decoder::Whole,\n",
        "            \"mibz2-whole\" => Decoder::Whole,\n"
        "            \"wo-pool\" => Decoder::WholePool,\n"
        "            \"wo-pool-must\" => Decoder::WholePoolExpectPool,\n"
        "            \"wo-stream-must\" => Decoder::WholePoolExpectStream,\n"
        "            \"wo-pool-econ\" => Decoder::WholePoolEcon,\n"
        "            \"wo-pool-econ-must\" => Decoder::WholePoolEconExpectPool,\n"
        "            \"wo-stock-econ\" => Decoder::WholeStockEcon,\n",
    )
    patch_once(
        ab_rs,
        "        Decoder::Whole => whole(path, h, last, |d| {\n"
        "            mibz2::decode_parallel(d, threads).map_err(|e| e.to_string())\n"
        "        }),\n",
        "        Decoder::Whole => whole(path, h, last, |d| {\n"
        "            PAGE_TELEM.lock().unwrap_or_else(|p| p.into_inner()).used_pool = Some(false);\n"
        "            mibz2::decode_parallel(d, threads).map_err(|e| {\n"
        "                record_err_id(&std::io::Error::from(e.clone()));\n"
        "                e.to_string()\n"
        "            })\n"
        "        }),\n"
        "        which @ (Decoder::WholePool\n"
        "        | Decoder::WholePoolExpectPool\n"
        "        | Decoder::WholePoolExpectStream\n"
        "        | Decoder::WholePoolEcon\n"
        "        | Decoder::WholePoolEconExpectPool) => whole(path, h, last, |d| {\n"
        "            let econ = matches!(\n"
        "                which,\n"
        "                Decoder::WholePoolEcon | Decoder::WholePoolEconExpectPool\n"
        "            );\n"
        "            let force_w: Option<usize> = std::env::var(\"WHOLE_FORCE_WORKERS\")\n"
        "                .ok()\n"
        "                .and_then(|v| v.parse().ok());\n"
        "            let force_c: Option<usize> = std::env::var(\"WHOLE_FORCE_COPIERS\")\n"
        "                .ok()\n"
        "                .and_then(|v| v.parse().ok());\n"
        "            let (out, used) = if let Some(w) = force_w {\n"
        "                mibz2::pooled::whole_pool::decode_forced(d, threads, w, force_c, econ)\n"
        "            } else {\n"
        "                mibz2::pooled::whole_pool::decode(d, threads, econ)\n"
        "            }\n"
        "            .map_err(|e| {\n"
        "                record_err_id(&std::io::Error::from(e.clone()));\n"
        "                e.to_string()\n"
        "            })?;\n"
        "            PAGE_TELEM.lock().unwrap_or_else(|p| p.into_inner()).used_pool = Some(used);\n"
        "            match which {\n"
        "                Decoder::WholePoolExpectPool | Decoder::WholePoolEconExpectPool if !used => {\n"
        "                    return Err(\"expected pooled whole-output dispatch, fell back to stream\".into());\n"
        "                }\n"
        "                Decoder::WholePoolExpectStream if used => {\n"
        "                    return Err(\"expected stream dispatch, unexpectedly took pool\".into());\n"
        "                }\n"
        "                _ => {}\n"
        "            }\n"
        "            Ok(out)\n"
        "        }),\n"
        "        Decoder::WholeStockEcon => whole(path, h, last, |d| {\n"
        "            PAGE_TELEM.lock().unwrap_or_else(|p| p.into_inner()).used_pool = Some(false);\n"
        "            mibz2::pooled::whole_pool::decode_stock_econ(d, threads).map_err(|e| {\n"
        "                record_err_id(&std::io::Error::from(e.clone()));\n"
        "                e.to_string()\n"
        "            })\n"
        "        }),\n",
    )

    patch_once(
        ab_rs,
        "    let (res, wall, (nthreads, per_thread, runq, sampler, sampler_cpus), startup) = match arm {\n",
        "    let (u0, s0, _, mf0, mj0) = rusage_full(0);\n"
        "    let (res, wall, (nthreads, per_thread, runq, sampler, sampler_cpus), startup) = match arm {\n",
    )
    patch_once(
        ab_rs,
        "    let (cpu_self, rss_self) = rusage(0);\n"
        "    let (cpu_kids, rss_kids) = rusage(-1);\n",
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
        "    let thp_en = read_thp_bracket(\"/sys/kernel/mm/transparent_hugepage/enabled\");\n"
        "    let thp_df = read_thp_bracket(\"/sys/kernel/mm/transparent_hugepage/defrag\");\n"
        "    let tun = std::env::var(\"GLIBC_TUNABLES\").unwrap_or_default().replace('\"', \"'\");\n"
        "    let used_pool_json = match pt.used_pool {\n"
        "        Some(true) => \"true\",\n"
        "        Some(false) => \"false\",\n"
        "        None => \"null\",\n"
        "    };\n"
        "    let held = format!(\n"
        "        \"{held}{},\\\"user_s\\\":{user_self:.6},\\\"sys_s\\\":{sys_self:.6},\\\"minflt\\\":{minflt_self},\\\"majflt\\\":{majflt_self},\\\"vm_hwm_kib\\\":{},\\\"vm_peak_kib\\\":{},\\\"anon_huge_kib\\\":{},\\\"thp_enabled\\\":\\\"{thp_en}\\\",\\\"thp_defrag\\\":\\\"{thp_df}\\\",\\\"glibc_tunables\\\":\\\"{tun}\\\",\\\"used_pool\\\":{used_pool_json}\",\n"
        "        marks().json(),\n"
        "        pt.vm_hwm_kib,\n"
        "        pt.vm_peak_kib,\n"
        "        pt.anon_huge_kib,\n"
        "    );\n",
    )


def main() -> None:
    if len(sys.argv) < 2:
        sys.exit("usage: stage.py DEST [PIN]")
    dest = Path(sys.argv[1])
    pin = sys.argv[2] if len(sys.argv) > 2 else "HEAD"
    stage(dest, pin)


if __name__ == "__main__":
    main()
