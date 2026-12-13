"""Analyze Grids 0–4 results and score frozen Rules E0 and R1–R4."""

import csv
import math
import statistics
from collections import defaultdict
from pathlib import Path

PROBE_DIR = Path(__file__).resolve().parent
RESULTS = PROBE_DIR / "results"


def load_tsv(path: Path) -> list[dict]:
    if not path.exists():
        return []
    with path.open() as f:
        return list(csv.DictReader(f, delimiter="\t"))


def med(vals: list[float]) -> float:
    return statistics.median(vals) if vals else float("nan")


def paired_ratios(rows: list[dict], key_a, key_b, metric: str) -> tuple[float, int, int]:
    """Compute median paired ratio A/B across matching rounds, plus wins (A < B) / total."""
    by_r_a = {}
    by_r_b = {}
    for r in rows:
        rd = r.get("round", "1")
        if key_a(r):
            by_r_a[rd] = float(r[metric])
        if key_b(r):
            by_r_b[rd] = float(r[metric])
    ratios = []
    wins = 0
    for rd in sorted(set(by_r_a) & set(by_r_b)):
        va, vb = by_r_a[rd], by_r_b[rd]
        if vb > 0:
            ratios.append(va / vb)
            if va < vb:
                wins += 1
    return (med(ratios) if ratios else float("nan"), wins, len(ratios))


def analyze_grid1() -> str:
    rows = load_tsv(RESULTS / "grid1_finder.tsv")
    if not rows:
        return "Grid 1 missing.\n"
    out = ["## Grid 1: `F4_block_only` (32-pattern) vs `pooled64` (64-pattern) Finder Micro-Benchmark\n"]
    out.append("| Corpus | Bytes | Hits | `pooled64` ms (GB/s) | `F4_block_only` ms (GB/s) | Speedup | `pooled64` cold hits | `F4_block_only` cold hits | Cold-hit ratio |")
    out.append("|---|---:|---:|---:|---:|---:|---:|---:|---:|")
    by_c = defaultdict(list)
    for r in rows:
        by_c[r["corpus"]].append(r)
    for c in ["wikidata_x4", "text", "records", "random", "runs"]:
        if c not in by_c:
            continue
        cr = by_c[c]
        bo = [r for r in cr if r["variant"] == "f4_block_only"]
        p64 = [r for r in cr if r["variant"] == "pooled64"]
        b_bytes = int(bo[0]["bytes"])
        hits = int(bo[0]["hits"])
        bo_ms = med([float(r["wall_ms"]) for r in bo])
        p64_ms = med([float(r["wall_ms"]) for r in p64])
        bo_gbs = med([float(r["gb_s"]) for r in bo])
        p64_gbs = med([float(r["gb_s"]) for r in p64])
        bo_ch = int(bo[0]["cold_hits"])
        p64_ch = int(p64[0]["cold_hits"])
        sp = p64_ms / bo_ms if bo_ms > 0 else float("nan")
        chr_ = bo_ch / p64_ch if p64_ch > 0 else float("nan")
        out.append(
            f"| `{c}` | {b_bytes:,} | {hits:,} | {p64_ms:.2f} ({p64_gbs:.2f}) | **{bo_ms:.2f} ({bo_gbs:.2f})** | **{sp:.2f}x** | {p64_ch:,} | {bo_ch:,} | **{chr_:.3f}x** |"
        )
    out.append("")
    return "\n".join(out)


def analyze_grid2() -> str:
    rows = load_tsv(RESULTS / "grid2_primary.tsv")
    if not rows:
        return "Grid 2 missing.\n"
    out = ["## Grid 2: Primary Architecture x Kernel Factorial on Wikidata x4 (838.8 MB, `io=mem`, n=5 rounds)\n"]
    for w in [1, 2, 3, 8]:
        wr = [r for r in rows if int(r["w"]) == w]
        if not wr:
            continue
        out.append(f"### W = {w} workers\n")
        out.append("| Kernel | Arch | `cpu_ms` | `vs BZ(4W)` | `stime_ms` | `wall_ms` | `VmHWM` MiB | `RSS vs BZ` | `minflt` | `nvcsw` | `sched_cpu` ms | `empty_wait` ms | `cap_wait` ms | `finder` ms | `recon` ms | `gate` ms |")
        out.append("|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
        kernels = sorted(set(r["kernel"] for r in wr), key=lambda x: ["C", "T", "FT"].index(x))
        for k in kernels:
            kr = [r for r in wr if r["kernel"] == k]
            labels = []
            for cand in ["bz_4w", "bz_2w", "ms_s2_2w", "ms_s3_2w", "sf_2w", "sfg_k2_2w", "sfg_k6_2w", "p"]:
                if any(r["label"] == cand for r in kr):
                    labels.append(cand)
            bz_cpu = med([float(r["cpu_ms"]) for r in kr if r["label"] == "bz_4w"])
            bz_rss = med([float(r["vmhwm_kib"]) for r in kr if r["label"] == "bz_4w"])
            for lbl in labels:
                lr = [r for r in kr if r["label"] == lbl]
                cpu = med([float(r["cpu_ms"]) for r in lr])
                stime = med([float(r["stime_ms"]) for r in lr])
                wall = med([float(r["wall_ms"]) for r in lr])
                rss_kib = med([float(r["vmhwm_kib"]) for r in lr])
                minflt = med([float(r["minflt"]) for r in lr])
                nvcsw = med([float(r["nvcsw"]) for r in lr])
                sched = med([
                    float(r["main_run_ms"])
                    + float(r["feeder_run_ms"])
                    + float(r["scanner_run_ms"])
                    + float(r["worker_run_ms"])
                    for r in lr
                ])
                emp = med([float(r["worker_empty_ms"]) for r in lr])
                cap = med([float(r["worker_cap_ms"]) for r in lr])
                fnd = med([float(r["finder_ms"]) for r in lr])
                rec = med([float(r["reconcile_ms"]) for r in lr])
                gate = med([float(r["inv_gate_ms"]) for r in lr])
                pr_cpu, wins, tot = paired_ratios(
                    kr, lambda r, l=lbl: r["label"] == l, lambda r: r["label"] == "bz_4w", "cpu_ms"
                )
                rss_ratio = rss_kib / bz_rss if bz_rss > 0 else float("nan")
                cpu_str = "1.000x" if lbl == "bz_4w" else f"{pr_cpu:.4f}x ({wins}/{tot})"
                out.append(
                    f"| `{k}` | `{lbl}` | {cpu:.0f} | {cpu_str} | {stime:.0f} | {wall:.0f} | {rss_kib/1024:.1f} | {rss_ratio:.3f}x | {minflt:.0f} | {nvcsw:.0f} | {sched:.1f} | {emp:.1f} | {cap:.1f} | {fnd:.2f} | {rec:.2f} | {gate:.1f} |"
                )
        out.append("")

    # Paired FT/C and T/C transfer summary across architectures at W=2,3,8
    out.append("### Paired Kernel Savings (`T/C` and `FT/C`) Within Each Architecture\n")
    out.append("| W | Arch | `T/C` CPU (wins) | `FT/C` CPU (wins) | `FT/C` Wall (wins) | `FT` `VmHWM` vs `BZ(C,4W)` |")
    out.append("|---:|---|---:|---:|---:|---:|")
    for w in [2, 3, 8]:
        wr = [r for r in rows if int(r["w"]) == w]
        bz_c_rss = med([float(r["vmhwm_kib"]) for r in wr if r["kernel"] == "C" and r["label"] == "bz_4w"])
        for lbl in ["bz_4w", "bz_2w", "ms_s2_2w", "ms_s3_2w", "sf_2w", "sfg_k2_2w", "sfg_k6_2w", "p"]:
            lr = [r for r in wr if r["label"] == lbl]
            if not lr:
                continue
            tc_cpu, tc_w, tc_n = paired_ratios(lr, lambda r: r["kernel"] == "T", lambda r: r["kernel"] == "C", "cpu_ms")
            ftc_cpu, ftc_w, ftc_n = paired_ratios(lr, lambda r: r["kernel"] == "FT", lambda r: r["kernel"] == "C", "cpu_ms")
            ftc_wall, ftw_w, ftw_n = paired_ratios(lr, lambda r: r["kernel"] == "FT", lambda r: r["kernel"] == "C", "wall_ms")
            ft_rss = med([float(r["vmhwm_kib"]) for r in lr if r["kernel"] == "FT"])
            rss_vs_bzc = ft_rss / bz_c_rss if bz_c_rss > 0 else float("nan")
            out.append(
                f"| {w} | `{lbl}` | {tc_cpu:.4f}x ({tc_w}/{tc_n}) | **{ftc_cpu:.4f}x** ({ftc_w}/{ftc_n}) | {ftc_wall:.4f}x ({ftw_w}/{ftw_n}) | {rss_vs_bzc:.3f}x ({ft_rss/1024:.1f} MiB) |"
            )
    out.append("")
    return "\n".join(out)


def analyze_grid2b() -> str:
    frows = load_tsv(RESULTS / "grid2_file_rss.tsv")
    drows = load_tsv(RESULTS / "grid2_bz_diag.tsv")
    prows = load_tsv(RESULTS / "grid2_primary.tsv")
    out = []
    if frows:
        out.append("## Grid 2B-1: True Streaming `File` vs Whole-Slice `P` Memory & CPU at W=8 (Wikidata x4, n=3)\n")
        out.append("| Kernel | Arch | `io` | `VmHWM` MiB | `vs BZ(4W)` | `vs P` | `minflt` | `cpu_ms` | `stime_ms` | `wall_ms` | `empty_wait` ms | `tail_carry` KiB |")
        out.append("|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
        for k in ["C", "FT"]:
            kr = [r for r in frows if r["kernel"] == k]
            bz_rss = med([float(r["vmhwm_kib"]) for r in kr if r["label"] == "bz_4w"])
            p_rss = med([float(r["vmhwm_kib"]) for r in kr if r["label"] == "p"])
            for lbl in ["bz_4w", "bz_2w", "ms_s2_2w", "sf_2w", "sfg_k6_2w", "p"]:
                lr = [r for r in kr if r["label"] == lbl]
                if not lr:
                    continue
                rss = med([float(r["vmhwm_kib"]) for r in lr])
                out.append(
                    f"| `{k}` | `{lbl}` | `{lr[0]['io']}` | **{rss/1024:.1f}** | **{rss/bz_rss:.3f}x** | **{rss/p_rss:.3f}x** | {med([float(r['minflt']) for r in lr]):.0f} | {med([float(r['cpu_ms']) for r in lr]):.0f} | {med([float(r['stime_ms']) for r in lr]):.0f} | {med([float(r['wall_ms']) for r in lr]):.0f} | {med([float(r['worker_empty_ms']) for r in lr]):.1f} | {med([float(r['tail_carry_b']) for r in lr])/1024:.1f} |"
                )
        out.append("")

    if drows:
        out.append("## Grid 2B-2: Per-Thread `schedstat` & Starvation Dissection (`BZ` traced vs `MS`, `SF`, `SFG` at W=8)\n")
        out.append("| Kernel | Arch | `feeder` ms | `scanner` ms | `worker` ms | `main` ms | `sched_total` ms | `worker_empty` ms | `worker_cap` ms | `scan_slot` ms | `finder` ms | `reconcile` ms | `inv_gate` ms |")
        out.append("|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
        for k in ["C", "FT"]:
            # BZ from diag
            for lbl in ["bz_4w", "bz_2w"]:
                lr = [r for r in drows if r["kernel"] == k and int(r["w"]) == 8 and r["label"] == lbl]
                if not lr:
                    continue
                fd = med([float(r["feeder_run_ms"]) for r in lr])
                sc = med([float(r["scanner_run_ms"]) for r in lr])
                wk = med([float(r["worker_run_ms"]) for r in lr])
                mn = med([float(r["main_run_ms"]) for r in lr])
                out.append(
                    f"| `{k}` | `{lbl} (diag)` | {fd:.1f} | {sc:.1f} | {wk:.1f} | {mn:.1f} | {fd+sc+wk+mn:.1f} | **{med([float(r['worker_empty_ms']) for r in lr]):.1f}** | {med([float(r['worker_cap_ms']) for r in lr]):.1f} | {med([float(r['scan_slot_ms']) for r in lr]):.1f} | 0.00 | 0.00 | 0.0 |"
                )
            for lbl in ["ms_s2_2w", "ms_s3_2w", "sf_2w", "sfg_k6_2w"]:
                lr = [r for r in prows if r["kernel"] == k and int(r["w"]) == 8 and r["label"] == lbl]
                if not lr:
                    continue
                fd = med([float(r["feeder_run_ms"]) for r in lr])
                sc = med([float(r["scanner_run_ms"]) for r in lr])
                wk = med([float(r["worker_run_ms"]) for r in lr])
                mn = med([float(r["main_run_ms"]) for r in lr])
                out.append(
                    f"| `{k}` | `{lbl}` | {fd:.1f} | {sc:.1f} | {wk:.1f} | {mn:.1f} | {fd+sc+wk+mn:.1f} | **{med([float(r['worker_empty_ms']) for r in lr]):.1f}** | {med([float(r['worker_cap_ms']) for r in lr]):.1f} | {med([float(r['scan_slot_ms']) for r in lr]):.1f} | {med([float(r['finder_ms']) for r in lr]):.2f} | {med([float(r['reconcile_ms']) for r in lr]):.2f} | {med([float(r['inv_gate_ms']) for r in lr]):.1f} |"
                )
        out.append("")
    return "\n".join(out)


def analyze_grid3() -> str:
    rows = load_tsv(RESULTS / "grid3_guards.tsv")
    if not rows:
        return "Grid 3 missing.\n"
    out = ["## Grid 3: Secondary Guard Corpora (`io=file`, n=3 rounds, C & FT at W=2 and W=8)\n"]
    out.append("| Corpus | Kernel | W | `BZ(4W)` cpu/rss | `MS(S=2)` cpu/rss | `SF(2W)` cpu/rss | `SF/BZ` cpu | `SF/BZ` rss | `SF` w_spawn / fb | `P` cpu/rss |")
    out.append("|---|---|---:|---:|---:|---:|---:|---:|---|---:|")
    for c in ["text", "records", "random", "runs", "pattern", "onebyte"]:
        for k in ["C", "FT"]:
            for w in [2, 8]:
                cr = [r for r in rows if r["corpus"] == c and r["kernel"] == k and int(r["w"]) == w]
                if not cr:
                    continue
                def stat(lbl):
                    lr = [r for r in cr if r["label"] == lbl]
                    if not lr:
                        return (float("nan"), float("nan"), 0, 0)
                    return (
                        med([float(r["cpu_ms"]) for r in lr]),
                        med([float(r["vmhwm_kib"]) for r in lr]) / 1024.0,
                        int(lr[0]["w_spawned"]),
                        int(lr[0]["fallback"]),
                    )
                bz_c, bz_r, _, _ = stat("bz_4w")
                ms_c, ms_r, _, _ = stat("ms_s2_2w")
                sf_c, sf_r, sf_ws, sf_fb = stat("sf_2w")
                p_c, p_r, _, _ = stat("p")
                cr_ratio = sf_c / bz_c if bz_c > 0 else float("nan")
                rr_ratio = sf_r / bz_r if bz_r > 0 else float("nan")
                out.append(
                    f"| `{c}` | `{k}` | {w} | {bz_c:.0f} ms / {bz_r:.1f}M | {ms_c:.0f} ms / {ms_r:.1f}M | {sf_c:.0f} ms / {sf_r:.1f}M | **{cr_ratio:.3f}x** | **{rr_ratio:.3f}x** | {sf_ws} / {sf_fb} | {p_c:.0f} ms / {p_r:.1f}M |"
                )
    out.append("")
    return "\n".join(out)


def analyze_grid4() -> str:
    rows = load_tsv(RESULTS / "grid4_envelope.tsv")
    if not rows:
        return "Grid 4 missing.\n"
    out = ["## Grid 4: Streaming Envelope Sensitivity (`SF(FT)`, W=8, Wikidata x4, `io=file`, n=3)\n"]
    out.append("| Config | `chunk_kb` | `slots` | `ready_mb` | `VmHWM` MiB | `cpu_ms` | `wall_ms` | `empty_wait` ms | `cap_wait` ms | `tail_carry` KiB | `chunks` |")
    out.append("|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
    order = [
        "chunk512k_s16_r12",
        "chunk1m_s16_r12",
        "chunk2m_s16_r12",
        "chunk4m_s16_r12",
        "chunk2m_s8_r12",
        "chunk2m_s32_r12",
        "chunk2m_s16_r4",
        "chunk2m_s16_r8",
    ]
    for lbl in order:
        lr = [r for r in rows if r["label"] == lbl]
        if not lr:
            continue
        r0 = lr[0]
        out.append(
            f"| `{lbl}` | {r0['chunk_kb']} | {r0['slots']} | {r0['ready_mb']} | **{med([float(r['vmhwm_kib']) for r in lr])/1024:.1f}** | {med([float(r['cpu_ms']) for r in lr]):.0f} | {med([float(r['wall_ms']) for r in lr]):.0f} | {med([float(r['worker_empty_ms']) for r in lr]):.1f} | {med([float(r['worker_cap_ms']) for r in lr]):.1f} | {med([float(r['tail_carry_b']) for r in lr])/1024:.1f} | {r0['chunks']} |"
        )
    out.append("")
    return "\n".join(out)


def main():
    parts = [
        "# Analysis Summary: Streaming Parallel-Discovery Hybrid `BzReader` Architectures\n",
        analyze_grid1(),
        analyze_grid2(),
        analyze_grid2b(),
        analyze_grid3(),
        analyze_grid4(),
    ]
    text = "\n".join(parts)
    (RESULTS / "SUMMARY.md").write_text(text)
    print(text)


if __name__ == "__main__":
    main()
