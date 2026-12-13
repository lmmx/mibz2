"""Score IdleHelp balanced paired grids and evaluate frozen pre-data decision rules D1-D4."""

import csv
import math
import statistics
from collections import defaultdict
from pathlib import Path

PROBE_DIR = Path(__file__).resolve().parent
RESULTS = PROBE_DIR / "results"

# Two-sided 95% t critical values for df = 1..20
T95 = {
    1: 12.706, 2: 4.303, 3: 3.182, 4: 2.776, 5: 2.571,
    6: 2.447, 7: 2.365, 8: 2.306, 9: 2.262, 10: 2.228,
}


def load_tsv(path: Path) -> list[dict]:
    if not path.exists():
        return []
    with path.open() as f:
        return list(csv.DictReader(f, delimiter="\t"))


def geo_ci(ratios: list[float]) -> tuple[float, float, float]:
    logs = [math.log(r) for r in ratios if r > 0]
    n = len(logs)
    m = sum(logs) / n
    if n < 2:
        g = math.exp(m)
        return g, g, g
    var = sum((x - m) ** 2 for x in logs) / (n - 1)
    se = math.sqrt(var / n)
    t = T95.get(n - 1, 1.96)
    return math.exp(m), math.exp(m - t * se), math.exp(m + t * se)


def med(xs: list[float]) -> float:
    return statistics.median(xs) if xs else 0.0


def main():
    reg = load_tsv(RESULTS / "regime_observations.tsv")
    trc = load_tsv(RESULTS / "trace_observations.tsv")
    adv = load_tsv(RESULTS / "adversarial_false_magic.tsv")

    lines = ["# IdleHelp Scoring Summary", ""]

    if reg:
        lines.append("## Grid 1: Paired Process CPU, Wall, RSS & Offload Share (Wikidata x4)")
        lines.append("")
        by_kw = defaultdict(lambda: defaultdict(dict))
        for r in reg:
            if r["grid"] not in ("regime", "w1_guard"):
                continue
            key = (r["grid"], r["kernel"], int(r["w"]))
            by_kw[key][int(r["round"])][r["arch"]] = r

        lines.append("| Kernel | W | Arch | CPU med ms | CPU/BZ [95% CI] (wins) | CPU/BZ-C | Wall med ms | Wall/BZ | RSS MiB | RSS/BZ | Offload % | Handover MB | Disc ms | False BWT |")
        lines.append("|---|---:|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|")

        bz_c_by_w = {}
        for (grid, kernel, w), rnds in sorted(by_kw.items()):
            if kernel == "C":
                bz_c_by_w[w] = {rnd: float(m["BZ"]["ru_cpu_ms"]) for rnd, m in rnds.items() if "BZ" in m}

        for (grid, kernel, w), rnds in sorted(by_kw.items(), key=lambda x: (x[0][0], x[0][1], x[0][2])):
            archs = sorted({a for m in rnds.values() for a in m.keys()}, key=lambda a: ["BZ", "P", "H1r", "H2s", "H2r", "H2e"].index(a) if a in ["BZ", "P", "H1r", "H2s", "H2r", "H2e"] else 99)
            for arch in archs:
                rs = [rnd for rnd in sorted(rnds) if arch in rnds[rnd] and "BZ" in rnds[rnd]]
                cpus = [float(rnds[rnd][arch]["ru_cpu_ms"]) for rnd in rs]
                bz_cpus = [float(rnds[rnd]["BZ"]["ru_cpu_ms"]) for rnd in rs]
                cpu_ratios = [c / b for c, b in zip(cpus, bz_cpus)]
                gm, lo, hi = geo_ci(cpu_ratios)
                wins = sum(1 for r in cpu_ratios if r < 1.0)
                walls = [float(rnds[rnd][arch]["wall_ms"]) for rnd in rs]
                bz_walls = [float(rnds[rnd]["BZ"]["wall_ms"]) for rnd in rs]
                w_gm, _, _ = geo_ci([a / b for a, b in zip(walls, bz_walls)])
                rsss = [float(rnds[rnd][arch]["rss_kb"]) / 1024.0 for rnd in rs]
                bz_rsss = [float(rnds[rnd]["BZ"]["rss_kb"]) / 1024.0 for rnd in rs]
                rss_rat = med([a / b for a, b in zip(rsss, bz_rsss)])
                spec_pcts = []
                hands = []
                discs = []
                fbwts = []
                for rnd in rs:
                    row = rnds[rnd][arch]
                    sb = int(row["serial_blk"])
                    sp = int(row["spec_blk"])
                    spec_pcts.append(100.0 * sp / (sb + sp) if (sb + sp) > 0 else 0.0)
                    hands.append(float(row["hand_mb"]))
                    discs.append(float(row["disc_us"]) / 1000.0)
                    fbwts.append(int(row["false_bwt"]))
                if w in bz_c_by_w and all(rnd in bz_c_by_w[w] for rnd in rs):
                    c_gm, _, _ = geo_ci([float(rnds[rnd][arch]["ru_cpu_ms"]) / bz_c_by_w[w][rnd] for rnd in rs])
                    c_str = f"{c_gm:.4f}"
                else:
                    c_str = "—"
                lines.append(
                    f"| `{kernel}` | {w} | `{arch}` | {med(cpus):.1f} | {gm:.4f} [{lo:.4f}, {hi:.4f}] ({wins}/{len(rs)}) | {c_str} | {med(walls):.1f} | {w_gm:.4f} | {med(rsss):.1f} | {rss_rat:.3f} | {med(spec_pcts):.1f}% | {med(hands):.1f} | {med(discs):.2f} | {max(fbwts)} |"
                )
        lines.append("")

    if trc:
        lines.append("## Grid 2: Per-Thread `schedstat` Attribution, Implied Crossover $W^*$, Starvation & `slots` Sweep")
        lines.append("")
        by_kws = defaultdict(list)
        for r in trc:
            by_kws[(r["kernel"], int(r["w"]), int(r["slots"]), r["arch"])].append(r)
        lines.append("| Kernel | W | Slots | Arch | Main ms | Feed ms | Chain/Scan ms | Work ms | Implied $W^*$ | Scan delay ms | Work wait ms | Work nvcsw | RSS MiB | Offload % | Hand MB | Disc ms |")
        lines.append("|---|---:|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
        for (kernel, w, slots, arch), rows in sorted(by_kws.items()):
            main_m = med([float(r["main_exec_ms"]) for r in rows])
            feed_m = med([float(r["feed_exec_ms"]) for r in rows])
            scan_m = med([float(r["scan_exec_ms"]) for r in rows])
            sdel_m = med([float(r["scan_delay_ms"]) for r in rows])
            work_m = med([float(r["work_exec_ms"]) for r in rows])
            ww_m = med([float(r["work_wait_ms"]) for r in rows])
            pw_m = med([float(r["pool_wait_ms"]) for r in rows])
            wait_m = pw_m if arch == "P" else ww_m
            nvcsw_m = med([float(r["work_nvcsw"]) for r in rows])
            rss_m = med([float(r["rss_kb"]) / 1024.0 for r in rows])
            off_m = med([100.0 * int(r["spec_blk"]) / (int(r["serial_blk"]) + int(r["spec_blk"])) if (int(r["serial_blk"]) + int(r["spec_blk"])) > 0 else 0.0 for r in rows])
            hand_m = med([float(r["hand_mb"]) for r in rows])
            disc_m = med([float(r["disc_us"]) / 1000.0 for r in rows])
            wstar = f"{work_m / scan_m:.2f}" if scan_m > 0.1 else "N/A"
            lines.append(
                f"| `{kernel}` | {w} | {slots} | `{arch}` | {main_m:.1f} | {feed_m:.1f} | {scan_m:.1f} | {work_m:.1f} | {wstar} | {sdel_m:.1f} | {wait_m:.1f} | {nvcsw_m:.0f} | {rss_m:.1f} | {off_m:.1f}% | {hand_m:.1f} | {disc_m:.2f} |"
            )
        lines.append("")

    if adv:
        lines.append("## Grid 3: Adversarial False-Magic Guard (`false_magic_payload.bz2` ×8, W=4)")
        lines.append("")
        by_a = defaultdict(list)
        for r in adv:
            by_a[r["arch"]].append(r)
        lines.append("| Arch | CPU med ms | Wall med ms | Magic hits | Pre-filter rej | End-cert rej | False BWT wasted | Stale evict |")
        lines.append("|---|---:|---:|---:|---:|---:|---:|---:|")
        for arch in ["BZ", "P", "H1r", "H2s", "H2r", "H2e"]:
            if arch not in by_a:
                continue
            rows = by_a[arch]
            lines.append(
                f"| `{arch}` | {med([float(r['ru_cpu_ms']) for r in rows]):.2f} | {med([float(r['wall_ms']) for r in rows]):.2f} | "
                f"{med([int(r['mhits']) for r in rows]):.0f} | {med([int(r['pref_rej']) for r in rows]):.0f} | "
                f"{med([int(r['end_rej']) for r in rows]):.0f} | {max(int(r['false_bwt']) for r in rows)} | "
                f"{med([int(r['stale_evict']) for r in rows]):.0f} |"
            )
        lines.append("")

    text = "\n".join(lines) + "\n"
    (RESULTS / "SUMMARY.md").write_text(text)
    print(text)


if __name__ == "__main__":
    main()
