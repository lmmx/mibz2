"""Score bench-distillate-i9's bundle against the frozen predictions (research/distillate/i9/README.md).

    python3 research/distillate/i9/score.py RUN_DIR

Reads RUN_DIR/m1 (per-worker perf counts), m2 (latency against busy cores) and m3 (walk times),
and the predictions committed before the run (i9/predictions/). Prints tables and one
`OUTCOME ...` line. Standard library only. Decides nothing in production.
"""

import re
import statistics
import sys
from collections import defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
BUILDS = ["default", "jcc32"]
TAGS = ["059", "0510"]

# Frozen at ef1670ce (results/step5-prediction.tsv) and in research/distillate/README.md, step 5:
# per worker and decode, mean over the n workers, i9 model, n workers sharing L3, warm.
FILLS = {("059", 1): 0, ("059", 6): 31635, ("059", 7): 44585, ("0510", 1): 0, ("0510", 6): 8128, ("0510", 7): 16308}
T_MAX = {("059", 1): 718.7, ("059", 6): 1030.1, ("059", 7): 1202.2, ("0510", 1): 757.8, ("0510", 6): 753.8, ("0510", 7): 779.3}
DRAM_LOADS = {("059", 1): 0.0, ("059", 6): 2239.8, ("059", 7): 3328.9, ("0510", 1): 0.0, ("0510", 6): 897.0, ("0510", 7): 1886.7}
RESOLUTION = 0.085


MULTIPLEXED = []


def perf(path):
    c = {}
    for line in Path(path).read_text().splitlines():
        f = line.split(",")
        if len(f) < 3 or line.startswith("#") or not f[0].strip():
            continue
        try:
            c[f[2]] = float(f[0])
        except ValueError:
            c[f[2]] = float("nan")  # <not counted> / <not supported>
        if len(f) > 4 and f[4] and f[2] != "task-clock" and float(f[4]) < 99.9:
            MULTIPLEXED.append(f"{Path(path).name} {f[2]} {f[4]}%")
    return c


def outline(path):
    f = Path(path).read_text().split()
    return {f[i]: float(f[i + 1]) for i in range(0, len(f) - 1, 2)}


def imc_bytes(path):
    scale = {"B": 1, "KiB": 2**10, "MiB": 2**20, "GiB": 2**30, "": 64}
    total = 0.0
    for line in Path(path).read_text().splitlines():
        f = line.split(",")
        if len(f) >= 3 and "uncore_imc/data_reads" in f[2]:
            total += float(f[0]) * scale.get(f[1], 1)
    return total


def m1(run):
    d = run / "m1"
    if not d.is_dir():
        return ["measurement 1: not run (perf could not count here)"], "m1 not run"
    rx = re.compile(r"^(\w+)-(\d+)-n(\d)-r(\d+)-d([\d.]+)-w(\d+)-b(\d+)\.perf$")
    raw = {}
    for p in d.glob("*.perf"):
        m = rx.match(p.name)
        b, t, n, r, dur, w, blk = m.groups()
        raw[(b, t, int(n), int(r), dur != "0", int(w), int(blk))] = (perf(p), outline(p.with_suffix(".out")))
    idle_rate = None
    if (d / "idle.imc").exists():
        idle_rate = imc_bytes(d / "idle.imc") / 5.0
    # per (build, tag, n, rep, worker, block): counts per decode in the counted loop, setup removed
    per = {}
    for (b, t, n, r, counted, w, blk), (c, o) in raw.items():
        if not counted:
            continue
        c0, _ = raw[(b, t, n, r, False, w, blk)]
        k = o["decodes"]
        per[(b, t, n, r, w, blk)] = {
            **{e: (c[e] - c0.get(e, 0.0)) / k for e in c if e != "task-clock"},
            "us_per_decode": o["seconds"] / k * 1e6,
            "bytes": o["per_decode_bytes"],
            "decodes": k,
        }
    reps = sorted({k[3] for k in per})
    lines, verdicts = [], {}
    lines.append("## Measurement 1: Open's whole worker decode, warm, n workers on n cores, each its own block")
    lines.append("# llc = LONGEST_LAT_CACHE.MISS a decode (setup subtracted); spill = llc at n less the same block's llc alone (n=1),")
    lines.append("# mean over the n workers, median over reps; predicted = the frozen DRAM line fills a worker and block (step 5).")
    lines.append("build\ttag\tn\tllc\tllc_per_KB\tllc_ref\tspill\tpredicted_fills\tspill/pred\tload_l3_miss\tpred_dram_loads\tus_decode\tpred_t_max\tus/pred\tipc\timc_lines_per_decode")
    table = {}
    for b in BUILDS:
        for t in TAGS:
            alone = {}
            for r in reps:
                for (bb, tt, n, rr, w, blk), v in per.items():
                    if (bb, tt, n, rr) == (b, t, 1, r):
                        alone[(r, blk)] = v
            for n in (1, 6, 7):
                rows = []
                for r in reps:
                    ws = [v | {"blk": blk} for (bb, tt, nn, rr, w, blk), v in per.items() if (bb, tt, nn, rr) == (b, t, n, r)]
                    if not ws:
                        continue
                    mean = lambda key: statistics.fmean(x[key] for x in ws)  # noqa: E731
                    spill = statistics.fmean(x["llc_miss"] - alone[(r, x["blk"])]["llc_miss"] for x in ws)
                    first = [x for x in ws if x["blk"] == 81]
                    imc = float("nan")
                    imcs = list(d.glob(f"{b}-{t}-n{n}-r{r}-d*.imc"))
                    if imcs and idle_rate is not None and n > 1:
                        dur = float(re.search(r"-d([\d.]+)\.imc$", imcs[0].name).group(1))
                        traffic = imc_bytes(imcs[0]) - idle_rate * dur
                        imc = traffic / 64 / sum(x["decodes"] for x in ws)
                    rows.append({
                        "llc": mean("llc_miss"), "per_KB": statistics.fmean(x["llc_miss"] / x["bytes"] * 1e3 for x in ws),
                        "spill": spill, "l3miss": mean("load_l3_miss"), "ref": mean("llc_ref"),
                        "us": (first[0]["us_per_decode"] if n == 1 and first else mean("us_per_decode")),
                        "ipc": mean("instructions") / mean("cycles"), "imc": imc,
                    })
                if not rows:
                    continue
                med = {k: statistics.median(x[k] for x in rows) for k in rows[0]}
                bad = [k for k in ("llc", "spill", "l3miss", "ref", "us", "ipc") if med[k] != med[k]]
                if bad:
                    raise SystemExit(f"OUTCOME VOID: measurement 1 {b} {t} n={n}: no count for {', '.join(bad)}")
                table[(b, t, n)] = med
                pf = FILLS[(t, n)]
                ratio = med["spill"] / pf if pf else float("nan")
                lines.append(
                    f"{b}\t{t}\t{n}\t{med['llc']:.0f}\t{med['per_KB']:.2f}\t{med['ref']:.0f}\t{med['spill']:.0f}\t{pf}\t{ratio:.3f}\t{med['l3miss']:.0f}\t{DRAM_LOADS[(t, n)]:.0f}"
                    f"\t{med['us']:.1f}\t{T_MAX[(t, n)]:.1f}\t{med['us'] / T_MAX[(t, n)]:.3f}\t{med['ipc']:.2f}\t{med['imc']:.0f}"
                )
    lines.append("# verdicts (frozen rule, README): per (tag, n>1) cell, spill/pred < 0.5 'LRU over-spills', 0.5-2 'level confirmed', > 2 'under-predicts';")
    lines.append("# shape: 0.5.9 spills more than 0.5.10 at 6 and at 7; 7 workers spill more than 6 for each tag; 0.5.9/0.5.10 within 2x of 3.89 (6) and 2.73 (7)")
    for b in BUILDS:
        cells = []
        for t in TAGS:
            for n in (6, 7):
                if (b, t, n) not in table:
                    continue
                r = table[(b, t, n)]["spill"] / FILLS[(t, n)]
                cells.append(f"{t}@{n} {'LRU over-spills' if r < 0.5 else 'level confirmed' if r <= 2 else 'under-predicts'} ({r:.2f})")
        if not cells:
            continue
        s = lambda t, n: table[(b, t, n)]["spill"]  # noqa: E731
        shape = [
            f"0.5.9>0.5.10 at 6: {s('059', 6) > s('0510', 6)}", f"at 7: {s('059', 7) > s('0510', 7)}",
            f"7>6 for 0.5.9: {s('059', 7) > s('059', 6)}", f"for 0.5.10: {s('0510', 7) > s('0510', 6)}",
        ]
        rat = []
        for n, pred in ((6, 31635 / 8128), (7, 44585 / 16308)):
            m = s("059", n) / s("0510", n) if s("0510", n) > 0 else float("inf")
            rat.append(f"ratio at {n} {m:.2f} vs {pred:.2f} ({'within 2x' if pred / 2 <= m <= pred * 2 else 'outside 2x'})")
        verdicts[b] = "; ".join(c.rsplit(" (", 1)[0] for c in cells)
        lines.append(f"{b}: " + "; ".join(cells) + " | " + ", ".join(shape) + " | " + "; ".join(rat))
        one = "; ".join(f"{t} alone {table[(b, t, 1)]['llc']:.0f} LLC misses a decode ({table[(b, t, 1)]['per_KB']:.2f} a KB)" for t in TAGS)
        lines.append(f"{b}: 1 worker (predicted 0 fills): {one}")
    if len(verdicts) == 2:
        same = verdicts["default"] == verdicts["jcc32"]
        lines.append("builds: the verdicts " + ("agree" if same else "differ: ALIGNMENT-SENSITIVE (default is primary)"))
        if not same:
            verdicts["jcc32"] += " [ALIGNMENT-SENSITIVE]"
    if MULTIPLEXED:
        lines.append(f"WARNING: {len(MULTIPLEXED)} counts were multiplexed (scaled estimates): " + "; ".join(MULTIPLEXED[:5]))
    return lines, "m1 " + " / ".join(f"{b}: {v}" for b, v in verdicts.items()) + (" (MULTIPLEXED)" if MULTIPLEXED else "")


def m2(run):
    d = run / "m2"
    lines = ["## Measurement 2: load-to-use latency on one core against busy cores (each busy core: 8 chases through 1.5 MiB)"]
    lines.append("build\tk\tclock_GHz\tsize_KiB\tns_min\tns_median\tcycles_min\tcycles_median\tbusy_ns_per_load_per_chain\tloaders_alive")
    curve = {}
    for b in BUILDS:
        for k in (1, 2, 4, 6, 8, 10):
            p = d / f"{b}-k{k}-probe.tsv"
            if not p.exists():
                continue
            text = p.read_text()
            ghz = float(re.search(r"# clock: ([\d.]+) GHz", text).group(1))
            alive = re.search(r"loaders_alive_through_probe (\w+)", text).group(1)
            loads = [float(x.read_text().split("\t")[4]) for x in d.glob(f"{b}-k{k}-load*.txt")]
            busy = statistics.fmean(loads) if loads else float("nan")
            for line in text.splitlines():
                f = line.split("\t")
                if len(f) == 5 and f[0].isdigit():
                    kib = int(f[0]) >> 10
                    curve[(b, k, kib)] = (float(f[1]), float(f[2]), ghz)
                    lines.append(f"{b}\t{k}\t{ghz:.3f}\t{kib}\t{f[1]}\t{f[2]}\t{f[3]}\t{f[4]}\t{busy:.2f}\t{alive}")
    for b in BUILDS:
        if (b, 1, 2048) in curve:
            base = curve[(b, 1, 2048)][1]
            cb = base * curve[(b, 1, 2048)][2]
            lines.append(f"{b}: 2 MiB median latency relative to k=1, ns (cycles at each k's clock): " + ", ".join(
                f"k={k} {curve[(b, k, 2048)][1] / base:.3f} ({curve[(b, k, 2048)][1] * curve[(b, k, 2048)][2] / cb:.3f})"
                for k in (1, 2, 4, 6, 8, 10) if (b, k, 2048) in curve))
    return lines, curve


def m3(run):
    pred = {}
    pf = HERE / "predictions/walk.tsv"
    for line in pf.read_text().splitlines():
        if line.startswith("#") or line.startswith("block"):
            continue
        f = line.split("\t")
        pred[int(f[0])] = {"m": int(f[1]), 1: (float(f[6]), float(f[7]), float(f[8])), 10: (float(f[10]), float(f[11]), float(f[12]))}
    lines = ["## Measurement 3: Open's settled walk per block, min over the reps (us), against the frozen prediction (predictions/walk.tsv)"]
    lines.append("build\tworkers\tblocks\tmeasured_mean\tpred_mean\tratio\tratio_min\tratio_max\tin_band\tslope_ns_row\tpred_slope\tslope_ratio\tintercept_us\tpred_intercept\tcorr\tsecondary_ratio\tmedian_over_min")
    summary = []
    meas = {}
    for b in BUILDS:
        for n in (1, 10):
            p = run / "m3" / f"{b}-w{n}.tsv"
            if not p.exists():
                continue
            per = {}
            for line in p.read_text().splitlines()[1:]:
                f = line.split("\t")
                v = sorted(int(x) / 1e3 for x in f[2:])
                per[int(f[0])] = (v[0], v[len(v) // 2])
            meas[(b, n)] = per
            bl = sorted(set(per) & set(pred))
            x = [pred[k]["m"] for k in bl]
            y = [per[k][0] for k in bl]
            yp = [pred[k][n][0] for k in bl]
            ratios = [a / c for a, c in zip(y, yp)]
            band = sum(pred[k][n][0] <= per[k][0] <= pred[k][n][1] for k in bl)
            sl, ic = ols(x, y)
            psl, pic = ols(x, yp)
            corr = statistics.correlation(y, yp)
            sec = statistics.fmean(y) / statistics.fmean(pred[k][n][2] for k in bl)
            mom = statistics.fmean(per[k][1] for k in bl) / statistics.fmean(y)
            ratio = statistics.fmean(y) / statistics.fmean(yp)
            lines.append(
                f"{b}\t{n}\t{len(bl)}\t{statistics.fmean(y):.1f}\t{statistics.fmean(yp):.1f}\t{ratio:.3f}\t{min(ratios):.3f}\t{max(ratios):.3f}\t{band}/{len(bl)}"
                f"\t{sl * 1e3:.3f}\t{psl * 1e3:.3f}\t{sl / psl:.3f}\t{ic:.1f}\t{pic:.1f}\t{corr:.3f}\t{sec:.3f}\t{mom:.3f}"
            )
            summary.append(f"{b} w{n} level {ratio:.2f} ({'within' if abs(ratio - 1) <= RESOLUTION else 'outside'} 8.5%), "
                           f"slope {sl / psl:.2f} ({'within' if abs(sl / psl - 1) <= RESOLUTION else 'outside'})")
    for b in BUILDS:
        if (b, 1) in meas and (b, 10) in meas:
            bl = sorted(set(meas[(b, 1)]) & set(meas[(b, 10)]) & set(pred))
            mr = statistics.fmean(meas[(b, 10)][k][0] for k in bl) / statistics.fmean(meas[(b, 1)][k][0] for k in bl)
            pr = statistics.fmean(pred[k][10][0] for k in bl) / statistics.fmean(pred[k][1][0] for k in bl)
            lines.append(f"{b}: 10 workers over 1, walk time: measured {mr:.3f}, predicted {pr:.3f}")
            summary.append(f"{b} w10/w1 {mr:.2f} vs {pr:.2f}")
    return lines, "m3 " + "; ".join(summary)


def ols(x, y):
    mx, my = statistics.fmean(x), statistics.fmean(y)
    sxx = sum((a - mx) ** 2 for a in x)
    sl = sum((a - mx) * (c - my) for a, c in zip(x, y)) / sxx
    return sl, my - sl * mx


def main(run):
    run = Path(run)
    l1, o1 = m1(run)
    l2, _ = m2(run)
    l3, o3 = m3(run) if (run / "m3").is_dir() else (["measurement 3: not run"], "m3 not run")
    print("\n".join(l1 + [""] + l2 + [""] + l3))
    print(f"OUTCOME SCORED: {o1} | m2 curve recorded | {o3}")


if __name__ == "__main__":
    main(sys.argv[1])
