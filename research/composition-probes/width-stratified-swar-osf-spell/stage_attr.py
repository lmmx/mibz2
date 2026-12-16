"""Exact JCC-32B stage-level attribution comparing Stock S vs B3_movups.
Instruments only outer per-block stage boundaries (~233 blocks x 5 calls ~= 0.03 ms overhead)
to measure exact ms and ratios for: seal, tour_phase1, spell_pre_evac, evac_copy, spell_post_evac.
"""

import importlib.util
import json
import shutil
import statistics
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
OUT = ROOT / "target" / "ws-osf-spell" / "jcc32_attr"

_spec1 = importlib.util.spec_from_file_location("bb", HERE / "build_and_bench.py")
bb = importlib.util.module_from_spec(_spec1)
_spec1.loader.exec_module(bb)

_spec2 = importlib.util.spec_from_file_location("s2", HERE / "stage2_confirm.py")
s2 = importlib.util.module_from_spec(_spec2)
_spec2.loader.exec_module(s2)

ATTR_DRIVER = r"""
use mibz2::bwt::OpenCells;
use mibz2::open::stage_attr;
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{decode_block, Kernels, Scratch};
use std::fs;
use std::time::Instant;

fn schedstat() -> (u64, u64) {
    let s = fs::read_to_string("/proc/self/schedstat").unwrap_or_default();
    let mut it = s.split_whitespace();
    let e = it.next().and_then(|v| v.parse().ok()).unwrap_or(0);
    let w = it.next().and_then(|v| v.parse().ok()).unwrap_or(0);
    (e, w)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let bz2 = fs::read(&args[1]).expect("read bz2");
    let passes: usize = args[2].parse().unwrap_or(4);
    let k = Kernels::detect();
    let mut best_exec = u64::MAX;
    let mut best_rec = String::new();
    for p in 0..=passes {
        stage_attr::reset();
        let (e0, w0) = schedstat();
        let t0 = Instant::now();
        let mut scan = Scanner::new(SliceSource(&bz2));
        let mut worker = Scratch::<OpenCells>::default();
        let mut syms = Vec::new();
        let mut out = Vec::new();
        let mut total_bytes = 0usize;
        while let Event::Block { symbols, .. } = scan.next(syms).expect("scan") {
            out.clear();
            decode_block(&symbols, k, &mut worker, &mut out).expect("decode");
            total_bytes += out.len();
            syms = symbols.syms;
        }
        let wall_ns = t0.elapsed().as_nanos() as u64;
        let (e1, w1) = schedstat();
        let exec_ns = e1.saturating_sub(e0);
        let wait_ns = w1.saturating_sub(w0);
        if p > 0 && exec_ns < best_exec {
            best_exec = exec_ns;
            let s = stage_attr::snapshot();
            best_rec = format!(
                "{{\"bytes\":{},\"exec_ms\":{:.4},\"wall_ms\":{:.4},\"wait_ms\":{:.4},\"seal_ms\":{:.4},\"phase1_ms\":{:.4},\"spell_pre_ms\":{:.4},\"evac_copy_ms\":{:.4},\"spell_post_ms\":{:.4},\"blocks\":{}}}",
                total_bytes,
                exec_ns as f64 / 1e6,
                wall_ns as f64 / 1e6,
                wait_ns as f64 / 1e6,
                s[0] as f64 / 1e6,
                s[1] as f64 / 1e6,
                s[2] as f64 / 1e6,
                s[3] as f64 / 1e6,
                s[4] as f64 / 1e6,
                s[5],
            );
        }
    }
    println!("{best_rec}");
}
"""

STAGE_MOD = r"""
pub mod stage_attr {
    use std::sync::atomic::{AtomicU64, Ordering};
    pub static SEAL_NS: AtomicU64 = AtomicU64::new(0);
    pub static PHASE1_NS: AtomicU64 = AtomicU64::new(0);
    pub static SPELL_PRE_NS: AtomicU64 = AtomicU64::new(0);
    pub static EVAC_COPY_NS: AtomicU64 = AtomicU64::new(0);
    pub static SPELL_POST_NS: AtomicU64 = AtomicU64::new(0);
    pub static BLOCKS: AtomicU64 = AtomicU64::new(0);

    pub fn reset() {
        SEAL_NS.store(0, Ordering::Relaxed);
        PHASE1_NS.store(0, Ordering::Relaxed);
        SPELL_PRE_NS.store(0, Ordering::Relaxed);
        EVAC_COPY_NS.store(0, Ordering::Relaxed);
        SPELL_POST_NS.store(0, Ordering::Relaxed);
        BLOCKS.store(0, Ordering::Relaxed);
    }

    pub fn snapshot() -> [u64; 6] {
        [
            SEAL_NS.load(Ordering::Relaxed),
            PHASE1_NS.load(Ordering::Relaxed),
            SPELL_PRE_NS.load(Ordering::Relaxed),
            EVAC_COPY_NS.load(Ordering::Relaxed),
            SPELL_POST_NS.load(Ordering::Relaxed),
            BLOCKS.load(Ordering::Relaxed),
        ]
    }
}
"""


def build_attr(arm: str) -> Path:
    work = OUT / arm
    if work.exists():
        shutil.rmtree(work)
    work.mkdir(parents=True)
    src = work / "src"
    shutil.copytree(ROOT / "src", src)

    if arm == "B3_movups":
        s2.patch_b3movups(src, False)

    # Expose open::stage_attr publicly
    lib_rs = (src / "lib.rs").read_text()
    lib_rs = s2.replace_once(lib_rs, "mod open;", "pub mod open;", "lib.rs pub mod open")
    (src / "lib.rs").write_text(lib_rs)

    open_rs = (src / "open.rs").read_text()
    open_rs += "\n" + STAGE_MOD
    (src / "open.rs").write_text(open_rs)

    # Instrument seal in out_scratch_flat.rs
    osf = (src / "open" / "endpoint" / "out_scratch_flat.rs").read_text()
    osf = s2.replace_once(
        osf,
        "        const LONG_TABLE: usize = 1024;\n        let (header, arena) = edges.split_at_mut(4 * ns);",
        "        let __t_seal = std::time::Instant::now();\n        const LONG_TABLE: usize = 1024;\n        let (header, arena) = edges.split_at_mut(4 * ns);",
        "osf seal start",
    )
    seal_end_anchor = "        assert_eq!(id, 0);\n\n        Some(cursors)" if arm == "S" else "        strat.active = true;\n        Some(cursors)"
    osf = s2.replace_once(
        osf,
        seal_end_anchor,
        seal_end_anchor.replace(
            "        Some(cursors)",
            "        crate::open::stage_attr::SEAL_NS.fetch_add(__t_seal.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);\n        crate::open::stage_attr::BLOCKS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);\n        Some(cursors)",
        ),
        "osf seal end",
    )
    (src / "open" / "endpoint" / "out_scratch_flat.rs").write_text(osf)

    if arm == "S":
        ott = (src / "open" / "out_tail_tour.rs").read_text()
        ott = s2.replace_once(
            ott,
            "        let phase1 = self.run_out_u16_v2(",
            "        let __t_p1 = std::time::Instant::now();\n        let phase1 = self.run_out_u16_v2(",
            "S phase1 start",
        )
        ott = s2.replace_once(
            ott,
            "        let Some((path, num_pages)) = phase1 else {",
            "        crate::open::stage_attr::PHASE1_NS.fetch_add(__t_p1.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);\n        let Some((path, num_pages)) = phase1 else {",
            "S phase1 end",
        )
        ott = s2.replace_once(
            ott,
            "        let mut d = 0usize;\n        let mut cur_buf = [0u16; PAGE_CODES];",
            "        let __t_pre = std::time::Instant::now();\n        let mut d = 0usize;\n        let mut cur_buf = [0u16; PAGE_CODES];",
            "S spell_pre start",
        )
        # First evacuation site (before page)
        ott = s2.replace_once(
            ott,
            """                if d + cnt * INLINE > safe_top {
                    let evac_len = self.evacuate_to_edges(
                        &cur_buf[..cnt],
                        path,
                        idx,
                        next_p,
                        seg_head,
                        seg_tail,
                        seg_tail_len,
                        n,
                        out,
                        links,
                    );
                    return spell_evac_u32::<FLAT_LONG>(
                        &links[..evac_len],
                        d,
                        slots,
                        widths,
                        long,
                        n,
                        out,
                    );
                }""",
            """                if d + cnt * INLINE > safe_top {
                    crate::open::stage_attr::SPELL_PRE_NS.fetch_add(__t_pre.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
                    let __t_ev = std::time::Instant::now();
                    let evac_len = self.evacuate_to_edges(
                        &cur_buf[..cnt],
                        path,
                        idx,
                        next_p,
                        seg_head,
                        seg_tail,
                        seg_tail_len,
                        n,
                        out,
                        links,
                    );
                    crate::open::stage_attr::EVAC_COPY_NS.fetch_add(__t_ev.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
                    let __t_post = std::time::Instant::now();
                    let __ok = spell_evac_u32::<FLAT_LONG>(
                        &links[..evac_len],
                        d,
                        slots,
                        widths,
                        long,
                        n,
                        out,
                    );
                    crate::open::stage_attr::SPELL_POST_NS.fetch_add(__t_post.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
                    return __ok;
                }""",
            "S evac site 1",
        )
        # Second evacuation site (mid-page on LONG)
        ott = s2.replace_once(
            ott,
            """                        if end + (cnt - wi - 1) * INLINE > safe_top {
                            let evac_len = self.evacuate_to_edges(
                                &cur_buf[wi + 1..cnt],
                                path,
                                idx,
                                next_p,
                                seg_head,
                                seg_tail,
                                seg_tail_len,
                                n,
                                out,
                                links,
                            );
                            out[d..d + value.len()].copy_from_slice(value);
                            if FLAT_LONG {
                                out[d + value.len()] = slots[w][8];
                            }
                            return spell_evac_u32::<FLAT_LONG>(
                                &links[..evac_len],
                                end,
                                slots,
                                widths,
                                long,
                                n,
                                out,
                            );
                        }""",
            """                        if end + (cnt - wi - 1) * INLINE > safe_top {
                            crate::open::stage_attr::SPELL_PRE_NS.fetch_add(__t_pre.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
                            let __t_ev = std::time::Instant::now();
                            let evac_len = self.evacuate_to_edges(
                                &cur_buf[wi + 1..cnt],
                                path,
                                idx,
                                next_p,
                                seg_head,
                                seg_tail,
                                seg_tail_len,
                                n,
                                out,
                                links,
                            );
                            crate::open::stage_attr::EVAC_COPY_NS.fetch_add(__t_ev.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
                            let __t_post = std::time::Instant::now();
                            out[d..d + value.len()].copy_from_slice(value);
                            if FLAT_LONG {
                                out[d + value.len()] = slots[w][8];
                            }
                            let __ok = spell_evac_u32::<FLAT_LONG>(
                                &links[..evac_len],
                                end,
                                slots,
                                widths,
                                long,
                                n,
                                out,
                            );
                            crate::open::stage_attr::SPELL_POST_NS.fetch_add(__t_post.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
                            return __ok;
                        }""",
            "S evac site 2",
        )
        ott = s2.replace_once(
            ott,
            "                p = next_p;\n            }\n        }\n        finish(d, n, out)\n    }",
            "                p = next_p;\n            }\n        }\n        let __ok = finish(d, n, out);\n        crate::open::stage_attr::SPELL_PRE_NS.fetch_add(__t_pre.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);\n        __ok\n    }",
            "S spell_pre finish",
        )
        (src / "open" / "out_tail_tour.rs").write_text(ott)
    else:
        ott = (src / "open" / "out_tail_tour.rs").read_text()
        ott = s2.replace_once(
            ott,
            """        let phase1 = self.run_out_u16_v2(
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
        for (a, e) in at.into_iter().zip(initial) {
            links[a] = e;
        }
        let Some((path, num_pages)) = phase1 else {
            return false;
        };
        let tape_bytes = num_pages * U16_PAGE_BYTES;
        let back_top = n - tape_bytes;
        super::ws_b3movups::spell_selfdesc16_movups""",
            """        let __t_p1 = std::time::Instant::now();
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
        crate::open::stage_attr::PHASE1_NS.fetch_add(__t_p1.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
        for (a, e) in at.into_iter().zip(initial) {
            links[a] = e;
        }
        let Some((path, num_pages)) = phase1 else {
            return false;
        };
        let tape_bytes = num_pages * U16_PAGE_BYTES;
        let back_top = n - tape_bytes;
        super::ws_b3movups::spell_selfdesc16_movups""",
            "B3 phase1",
        )
        (src / "open" / "out_tail_tour.rs").write_text(ott)

        ws_full = (src / "open" / "ws_b3movups.rs").read_text()
        cut_m2 = ws_full.index("/// `B3_m2`:")
        ws, ws_tail = ws_full[:cut_m2], ws_full[cut_m2:]
        ws = s2.replace_once(
            ws,
            "    const U16_PAGE_BYTES: usize = 256 * 2;\n    let mut d = 0usize;\n\n    for (idx, &seg) in path.iter().enumerate() {",
            "    const U16_PAGE_BYTES: usize = 256 * 2;\n    let __t_pre = std::time::Instant::now();\n    let mut d = 0usize;\n\n    for (idx, &seg) in path.iter().enumerate() {",
            "B3 pre start",
        )
        ws = s2.replace_once(
            ws,
            """            if d + WIN_LEN > safe_top {
                let evac_codes = evacuate_packed_u16::<N, PAGE_CODES>(
                    next_page,
                    &out[base..base + cnt * 2],
                    path,
                    idx,
                    next_p,
                    seg_head,
                    seg_tail,
                    seg_tail_len,
                    n,
                    out,
                    links,
                );
                return spell_evac_movups(links, evac_codes, d, sd, long, n, out);
            }""",
            """            if d + WIN_LEN > safe_top {
                crate::open::stage_attr::SPELL_PRE_NS.fetch_add(__t_pre.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
                let __t_ev = std::time::Instant::now();
                let evac_codes = evacuate_packed_u16::<N, PAGE_CODES>(
                    next_page,
                    &out[base..base + cnt * 2],
                    path,
                    idx,
                    next_p,
                    seg_head,
                    seg_tail,
                    seg_tail_len,
                    n,
                    out,
                    links,
                );
                crate::open::stage_attr::EVAC_COPY_NS.fetch_add(__t_ev.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
                let __t_post = std::time::Instant::now();
                let __ok = spell_evac_movups(links, evac_codes, d, sd, long, n, out);
                crate::open::stage_attr::SPELL_POST_NS.fetch_add(__t_post.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
                return __ok;
            }""",
            "B3 evac 1",
        )
        ws = s2.replace_once(
            ws,
            """                    let evac_codes = evacuate_packed_u16::<N, PAGE_CODES>(
                        next_page,
                        &out[base + (wi + 1) * 2..base + cnt * 2],
                        path,
                        idx,
                        next_p,
                        seg_head,
                        seg_tail,
                        seg_tail_len,
                        n,
                        out,
                        links,
                    );
                    copy_long_fast(&mut out[cur_d..end], value);
                    return spell_evac_movups(links, evac_codes, end, sd, long, n, out);""",
            """                    crate::open::stage_attr::SPELL_PRE_NS.fetch_add(__t_pre.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
                    let __t_ev = std::time::Instant::now();
                    let evac_codes = evacuate_packed_u16::<N, PAGE_CODES>(
                        next_page,
                        &out[base + (wi + 1) * 2..base + cnt * 2],
                        path,
                        idx,
                        next_p,
                        seg_head,
                        seg_tail,
                        seg_tail_len,
                        n,
                        out,
                        links,
                    );
                    crate::open::stage_attr::EVAC_COPY_NS.fetch_add(__t_ev.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
                    let __t_post = std::time::Instant::now();
                    copy_long_fast(&mut out[cur_d..end], value);
                    let __ok = spell_evac_movups(links, evac_codes, end, sd, long, n, out);
                    crate::open::stage_attr::SPELL_POST_NS.fetch_add(__t_post.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
                    return __ok;""",
            "B3 evac 2",
        )
        ws = s2.replace_once(
            ws,
            "            p = next_p;\n        }\n    }\n    finish_out(d, n, out)\n}",
            "            p = next_p;\n        }\n    }\n    let __ok = finish_out(d, n, out);\n    crate::open::stage_attr::SPELL_PRE_NS.fetch_add(__t_pre.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);\n    __ok\n}",
            "B3 pre finish",
        )
        (src / "open" / "ws_b3movups.rs").write_text(ws + ws_tail)

    drv = work / "attr_driver.rs"
    drv.write_text(ATTR_DRIVER)
    rlib = work / "libmibz2.rlib"
    exe = work / "attr_driver"
    subprocess.run(
        ["rustc", "--crate-name", "mibz2", "--crate-type", "rlib", *bb.BASE_FLAGS, *bb.JCC32_FLAGS, "-o", str(rlib), str(src / "lib.rs")],
        check=True,
    )
    subprocess.run(
        ["rustc", "--edition=2021", "-Copt-level=3", "-Ccodegen-units=1", "-Clto=fat", *bb.JCC32_FLAGS, "--extern", f"mibz2={rlib}", "-o", str(exe), str(drv)],
        check=True,
    )
    print(f"BUILT jcc32_attr/{arm} -> {exe}", flush=True)
    return exe


def main() -> None:
    bz2_path = Path(sys.argv[1])
    out_json = Path(sys.argv[2])
    s_exe = OUT / "S" / "attr_driver"
    if not s_exe.exists():
        s_exe = build_attr("S")
    b_exe = OUT / "B3_movups" / "attr_driver"
    if not b_exe.exists():
        b_exe = build_attr("B3_movups")

    s_rows, b_rows = [], []
    for rnd in range(5):
        order = [("S", s_exe), ("B3_movups", b_exe)] if rnd % 2 == 0 else [("B3_movups", b_exe), ("S", s_exe)]
        for name, exe in order:
            p = subprocess.run(["taskset", "-c", "0", str(exe), str(bz2_path), "4"], capture_output=True, text=True, check=True)
            rec = json.loads(p.stdout.strip())
            if name == "S":
                s_rows.append(rec)
            else:
                b_rows.append(rec)

    keys = ["exec_ms", "wall_ms", "seal_ms", "phase1_ms", "spell_pre_ms", "evac_copy_ms", "spell_post_ms"]
    summary = {"S": {}, "B3_movups": {}, "ratio": {}, "delta_ms": {}, "raw_S": s_rows, "raw_B3_movups": b_rows}
    for k in keys:
        sm = statistics.median([r[k] for r in s_rows])
        bm = statistics.median([r[k] for r in b_rows])
        summary["S"][k] = sm
        summary["B3_movups"][k] = bm
        summary["ratio"][k] = bm / sm if sm > 0 else 1.0
        summary["delta_ms"][k] = bm - sm
    # Combined spell+evac and seal+spell+evac
    for label, sub in [
        ("spell_total_ms", ["spell_pre_ms", "evac_copy_ms", "spell_post_ms"]),
        ("seal_plus_spell_ms", ["seal_ms", "spell_pre_ms", "evac_copy_ms", "spell_post_ms"]),
    ]:
        sv = [sum(r[k] for k in sub) for r in s_rows]
        bv = [sum(r[k] for k in sub) for r in b_rows]
        sm, bm = statistics.median(sv), statistics.median(bv)
        summary["S"][label] = sm
        summary["B3_movups"][label] = bm
        summary["ratio"][label] = bm / sm
        summary["delta_ms"][label] = bm - sm

    print("\n=== JCC-32B STAGE ATTRIBUTION (5 interleaved rounds x 4 passes, pinned CPU 0) ===")
    print(f"{'Stage':20s} | {'S (ms)':>9s} | {'B3 (ms)':>9s} | {'Delta ms':>9s} | {'Ratio':>8s}")
    print("-" * 66)
    for k in keys + ["spell_total_ms", "seal_plus_spell_ms"]:
        print(f"{k:20s} | {summary['S'][k]:9.2f} | {summary['B3_movups'][k]:9.2f} | {summary['delta_ms'][k]:+9.2f} | {summary['ratio'][k]:8.4f}")
    out_json.parent.mkdir(parents=True, exist_ok=True)
    out_json.write_text(json.dumps(summary, indent=2) + "\n")
    print(f"SAVED {out_json}", flush=True)


if __name__ == "__main__":
    main()
