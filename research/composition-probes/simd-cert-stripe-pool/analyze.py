"""Analyze discovery, certification, regime, stripe-sweep, and adversarial TSV results."""

import csv
from collections import defaultdict
from pathlib import Path
from statistics import median

PROBE_DIR = Path(__file__).resolve().parent
RES = PROBE_DIR / "results"


def read_tsv(path: Path):
    if not path.exists():
        return []
    with path.open() as f:
        return list(csv.DictReader(f, delimiter="\t"))


def med_ci(vals):
    """Return (median, lo, hi) where lo/hi are order statistics (min/max for n<=5, [1,-2] for n>=6)."""
    s = sorted(vals)
    n = len(s)
    if n == 0:
        return (0.0, 0.0, 0.0)
    m = median(s)
    if n >= 6:
        return (m, s[1], s[-2])
    return (m, s[0], s[-1])


def analyze_discovery():
    rows = read_tsv(RES / "discovery.tsv")
    if not rows:
        return
    print("## Grid 1: Exact BLOCK_MAGIC Discovery Micro-Ledger (47.42 MB Wikidata x4)\n")
    by_tf = defaultdict(list)
    by_t_round = defaultdict(dict)
    for r in rows:
        t = int(r["threads"])
        f = r["finder"]
        by_tf[(t, f)].append(r)
        by_t_round[(t, int(r["round"]))][f] = r

    print(
        "| Threads | Finder | Count | Wall ms [lo, hi] | CPU ms (`wait4`) [lo, hi] | Sched exec ms | GB/s | CPU vs `d0` |"
    )
    print("|---:|---|---:|---:|---:|---:|---:|---:|")
    for t in sorted({int(r["threads"]) for r in rows}):
        for f in ("d0", "d1", "d2", "d3"):
            rs = by_tf[(t, f)]
            if not rs:
                continue
            wm, wlo, whi = med_ci([float(x["wall_ms"]) for x in rs])
            cm, clo, chi = med_ci([float(x["ru_cpu_ms"]) for x in rs])
            em = median([float(x["sched_exec_ms"]) for x in rs])
            gm = median([float(x["gbps"]) for x in rs])
            ratios = []
            for rnd in sorted({int(x["round"]) for x in rs}):
                d0_cpu = float(by_t_round[(t, rnd)]["d0"]["ru_cpu_ms"])
                fx_cpu = float(by_t_round[(t, rnd)][f]["ru_cpu_ms"])
                if d0_cpu > 0:
                    ratios.append(fx_cpu / d0_cpu)
            rm, rlo, rhi = med_ci(ratios)
            spd = 1.0 / rm if rm > 0 else 0.0
            print(
                f"| {t} | `{f}` | {rs[0]['count']} | {wm:.2f} [{wlo:.2f}, {whi:.2f}] | "
                f"{cm:.2f} [{clo:.2f}, {chi:.2f}] | {em:.2f} | {gm:.2f} | "
                f"{rm:.3f}x ({spd:.2f}x faster) |"
            )
    print()


def analyze_regime():
    rows = read_tsv(RES / "regime.tsv")
    if not rows:
        return
    print("## Grid 3: End-to-End Paid Concurrency Regime (Wikidata x4, 838.8 MB, 1,724 blocks)\n")
    by_key = defaultdict(list)
    by_wr = defaultdict(dict)
    for r in rows:
        w = int(r["workers"])
        m = r["mode"]
        lbl = r["label"]
        by_key[(w, m, lbl)].append(r)
        by_wr[(w, int(r["round"]))][(m, lbl)] = r

    labels = ["bz_4w", "bz_2w", "pool_4w", "simd_pool_2w", "stripe_cert_2w"]
    print(
        "| W | Mode | Arch | CPU ms (`wait4`) | CPU vs `bz_4w` | CPU vs `pool_4w` | Wall ms | HWM MiB | `minflt` | First-blk us | Disc ms | Work wait ms |"
    )
    print("|---:|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
    for w in sorted({int(r["workers"]) for r in rows}):
        for m in ("C", "FT"):
            for lbl in labels:
                rs = by_key[(w, m, lbl)]
                if not rs:
                    continue
                cm = median([float(x["ru_cpu_ms"]) for x in rs])
                wm = median([float(x["wall_ms"]) for x in rs])
                hwm = median([float(x["hwm_kib"]) for x in rs]) / 1024.0
                mf = int(median([float(x["minflt"]) for x in rs]))
                fb = int(median([float(x["first_block_us"]) for x in rs]))
                dm = median([float(x["disc_ms"]) for x in rs])
                ww = median([float(x["w_wait_ms"]) for x in rs])
                r_bz = median(
                    [
                        float(by_wr[(w, int(x["round"]))][(m, lbl)]["ru_cpu_ms"])
                        / float(by_wr[(w, int(x["round"]))][(m, "bz_4w")]["ru_cpu_ms"])
                        for x in rs
                    ]
                )
                r_pl = median(
                    [
                        float(by_wr[(w, int(x["round"]))][(m, lbl)]["ru_cpu_ms"])
                        / float(by_wr[(w, int(x["round"]))][(m, "pool_4w")]["ru_cpu_ms"])
                        for x in rs
                    ]
                )
                print(
                    f"| {w} | `{m}` | `{lbl}` | {cm:.1f} | {r_bz:.4f} | {r_pl:.4f} | "
                    f"{wm:.1f} | {hwm:.1f} | {mf} | {fb} | {dm:.2f} | {ww:.1f} |"
                )
    print()

    print("### Paired `FT / C` Retention Across Architectures\n")
    print("| W | Arch | `FT/C` CPU [lo, hi] | `FT/C` Wall [lo, hi] | `FT/C` HWM |")
    print("|---:|---|---:|---:|---:|")
    for w in sorted({int(r["workers"]) for r in rows}):
        for lbl in labels:
            rc = by_key[(w, "C", lbl)]
            rft = by_key[(w, "FT", lbl)]
            if not rc or not rft:
                continue
            rounds = sorted({int(x["round"]) for x in rc} & {int(x["round"]) for x in rft})
            c_rats = [
                float(by_wr[(w, rnd)][("FT", lbl)]["ru_cpu_ms"])
                / float(by_wr[(w, rnd)][("C", lbl)]["ru_cpu_ms"])
                for rnd in rounds
            ]
            w_rats = [
                float(by_wr[(w, rnd)][("FT", lbl)]["wall_ms"])
                / float(by_wr[(w, rnd)][("C", lbl)]["wall_ms"])
                for rnd in rounds
            ]
            h_rats = [
                float(by_wr[(w, rnd)][("FT", lbl)]["hwm_kib"])
                / float(by_wr[(w, rnd)][("C", lbl)]["hwm_kib"])
                for rnd in rounds
            ]
            cm, clo, chi = med_ci(c_rats)
            wm, wlo, whi = med_ci(w_rats)
            hm = median(h_rats)
            print(
                f"| {w} | `{lbl}` | {cm:.4f} [{clo:.4f}, {chi:.4f}] | "
                f"{wm:.4f} [{wlo:.4f}, {whi:.4f}] | {hm:.4f} |"
            )
    print()


def analyze_stripe():
    rows = read_tsv(RES / "stripe_sweep.tsv")
    if not rows:
        return
    print("## Grid 4: Stripe-Size Sensitivity (`stripe_cert_3b`, `FT`, `2*W` slots)\n")
    by_ws = defaultdict(list)
    for r in rows:
        by_ws[(int(r["workers"]), int(r["stripe_kb"]))].append(r)
    print("| W | Stripe KiB | Stripes | CPU ms | Wall ms | HWM MiB | First-blk us | Disc ms | Wait ms | nvcsw |")
    print("|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
    for w, skb in sorted(by_ws):
        rs = by_ws[(w, skb)]
        print(
            f"| {w} | {skb} | {rs[0]['stripes']} | "
            f"{median([float(x['ru_cpu_ms']) for x in rs]):.1f} | "
            f"{median([float(x['wall_ms']) for x in rs]):.1f} | "
            f"{median([float(x['hwm_kib']) for x in rs]) / 1024.0:.1f} | "
            f"{int(median([float(x['first_block_us']) for x in rs]))} | "
            f"{median([float(x['disc_ms']) for x in rs]):.2f} | "
            f"{median([float(x['w_wait_ms']) for x in rs]):.1f} | "
            f"{int(median([float(x['w_nvcsw']) for x in rs]))} |"
        )
    print()


def analyze_adversarial():
    rows = read_tsv(RES / "adversarial.tsv")
    if not rows:
        return
    print("## Grid 5: Adversarial & Surgical Reconciliation vs Whole-File Fallback (`FT`, `W=3`)\n")
    by_ca = defaultdict(list)
    for r in rows:
        by_ca[(r["case"], r["arch"])].append(r)
    print("| Case | Arch | CPU ms | Wall ms | HWM MiB | Raw | Cert | Rej | Fast | RecGap/FB |")
    print("|---|---|---:|---:|---:|---:|---:|---:|---:|---:|")
    for case in ("planted_1000", "late_trailing_err", "level_shift"):
        for arch in ("bz", "pool", "simd_pool_nocert", "simd_pool_3b", "stripe_cert_3b"):
            rs = by_ca[(case, arch)]
            if not rs:
                continue
            print(
                f"| `{case}` | `{arch}` | "
                f"{median([float(x['ru_cpu_ms']) for x in rs]):.1f} | "
                f"{median([float(x['wall_ms']) for x in rs]):.1f} | "
                f"{median([float(x['hwm_kib']) for x in rs]) / 1024.0:.1f} | "
                f"{rs[0]['cands_raw']} | {rs[0]['cands_cert']} | {rs[0]['cands_rej']} | "
                f"{rs[0]['fast']} | {rs[0]['rec_gap']} |"
            )
    print()


def main():
    analyze_discovery()
    analyze_regime()
    analyze_stripe()
    analyze_adversarial()


if __name__ == "__main__":
    main()
