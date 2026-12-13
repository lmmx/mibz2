"""Score paired regime, guard, and trace attribution results for reader-responsibility-reorg."""

import csv
import math
import statistics
from collections import defaultdict
from pathlib import Path

RES_DIR = Path(__file__).resolve().parent / "results"


def geo_mean(vals):
    return math.exp(sum(math.log(v) for v in vals) / len(vals))


def load_tsv(path: Path):
    with path.open() as f:
        return list(csv.DictReader(f, delimiter="\t"))


def score_regime():
    p = RES_DIR / "regime_observations.tsv"
    if not p.exists():
        return
    rows = load_tsv(p)
    by_key = defaultdict(dict)
    for r in rows:
        key = (int(r["round"]), r["mode"], int(r["workers"]))
        by_key[key][r["arm"]] = r

    arms = ["BZ_2W", "POOL", "REORG_LEAN", "REORG_HELP", "REORG_CSCAN"]
    print("## Paired Regime Ratios vs Shipped BZ_4W (Wikidata x4)\n")
    print(
        "| Mode | W | Arm | CPU/BZ_4W (wins) | Sys/BZ_4W | Minflt/BZ_4W | RSS/BZ_4W (MiB) | Wall/BZ_4W (wins) |"
    )
    print("|---|---:|---|---:|---:|---:|---:|---:|")
    for mode in ["C", "FT"]:
        for w in [1, 2, 3, 8]:
            rounds = sorted(k[0] for k in by_key if k[1] == mode and k[2] == w)
            if not rounds:
                continue
            for arm in arms:
                cpu_r, sys_r, flt_r, rss_r, wall_r = [], [], [], [], []
                rss_mib = []
                cpu_wins = 0
                wall_wins = 0
                for rnd in rounds:
                    d = by_key[(rnd, mode, w)]
                    if "BZ_4W" not in d or arm not in d:
                        continue
                    b, c = d["BZ_4W"], d[arm]
                    cr = float(c["ru_cpu_ms"]) / float(b["ru_cpu_ms"])
                    sr = max(float(c["ru_stime_ms"]), 0.1) / max(float(b["ru_stime_ms"]), 0.1)
                    fr = max(float(c["ru_minflt"]), 1.0) / max(float(b["ru_minflt"]), 1.0)
                    rr = float(c["ru_maxrss_kb"]) / float(b["ru_maxrss_kb"])
                    wr = float(c["inner_wall_ms"]) / float(b["inner_wall_ms"])
                    cpu_r.append(cr)
                    sys_r.append(sr)
                    flt_r.append(fr)
                    rss_r.append(rr)
                    wall_r.append(wr)
                    rss_mib.append(float(c["ru_maxrss_kb"]) / 1024.0)
                    if cr < 1.0:
                        cpu_wins += 1
                    if wr < 1.0:
                        wall_wins += 1
                n = len(cpu_r)
                if n == 0:
                    continue
                print(
                    f"| `{mode}` | {w} | `{arm}` | {geo_mean(cpu_r):.4f} ({cpu_wins}/{n}) | "
                    f"{geo_mean(sys_r):.4f} | {geo_mean(flt_r):.4f} | "
                    f"{geo_mean(rss_r):.4f} ({statistics.median(rss_mib):.1f}) | "
                    f"{geo_mean(wall_r):.4f} ({wall_wins}/{n}) |"
                )

    print("\n## Absolute Medians (Wikidata x4)\n")
    print("| Mode | W | Arm | Wall ms | CPU ms | User ms | Sys ms | RSS MiB | Minflt | Nvcsw | Nivcsw |")
    print("|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|")
    for mode in ["C", "FT"]:
        for w in [1, 2, 3, 8]:
            for arm in ["BZ_4W", "BZ_2W", "POOL", "REORG_LEAN", "REORG_HELP", "REORG_CSCAN"]:
                sub = [r for r in rows if r["mode"] == mode and int(r["workers"]) == w and r["arm"] == arm]
                if not sub:
                    continue
                med = lambda col: statistics.median(float(x[col]) for x in sub)
                print(
                    f"| `{mode}` | {w} | `{arm}` | {med('inner_wall_ms'):.1f} | {med('ru_cpu_ms'):.1f} | "
                    f"{med('ru_utime_ms'):.1f} | {med('ru_stime_ms'):.1f} | "
                    f"{med('ru_maxrss_kb')/1024.0:.1f} | {med('ru_minflt'):.0f} | "
                    f"{med('ru_nvcsw'):.0f} | {med('ru_nivcsw'):.0f} |"
                )


def score_guards():
    p = RES_DIR / "guard_observations.tsv"
    if not p.exists():
        return
    rows = load_tsv(p)
    by_key = defaultdict(dict)
    for r in rows:
        key = (int(r["round"]), r["corpus"], r["mode"])
        by_key[key][r["arm"]] = r

    print("\n## Guard Corpora at W=3 (Paired Ratios vs BZ_4W)\n")
    print("| Corpus | Mode | Arm | CPU/BZ_4W | Sys/BZ_4W | Minflt/BZ_4W | RSS/BZ_4W | Wall/BZ_4W |")
    print("|---|---|---|---:|---:|---:|---:|---:|")
    for g in ["text", "random", "runs", "records"]:
        for mode in ["C", "FT"]:
            rounds = sorted(k[0] for k in by_key if k[1] == g and k[2] == mode)
            for arm in ["POOL", "REORG_LEAN", "REORG_HELP", "REORG_CSCAN"]:
                cr, sr, fr, rr, wr = [], [], [], [], []
                for rnd in rounds:
                    d = by_key[(rnd, g, mode)]
                    if "BZ_4W" not in d or arm not in d:
                        continue
                    b, c = d["BZ_4W"], d[arm]
                    cr.append(float(c["ru_cpu_ms"]) / float(b["ru_cpu_ms"]))
                    sr.append(max(float(c["ru_stime_ms"]), 0.1) / max(float(b["ru_stime_ms"]), 0.1))
                    fr.append(max(float(c["ru_minflt"]), 1.0) / max(float(b["ru_minflt"]), 1.0))
                    rr.append(float(c["ru_maxrss_kb"]) / float(b["ru_maxrss_kb"]))
                    wr.append(float(c["inner_wall_ms"]) / float(b["inner_wall_ms"]))
                if cr:
                    print(
                        f"| `{g}` | `{mode}` | `{arm}` | {geo_mean(cr):.4f} | {geo_mean(sr):.4f} | "
                        f"{geo_mean(fr):.4f} | {geo_mean(rr):.4f} | {geo_mean(wr):.4f} |"
                    )


def score_trace():
    p = RES_DIR / "trace_attribution.tsv"
    if not p.exists():
        return
    rows = load_tsv(p)
    print("\n## Traced Per-Thread Attribution Medians (Wikidata x4)\n")
    print(
        "| Mode | W | Arm | Jobs | Runts | Helped | Wakes | MaxSymK | ScExec | ScDelay | ScWork | WkExec | WkWait | WkNvcsw | ClExec | ClRunt | ClHelp |"
    )
    print("|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
    for mode in ["C", "FT"]:
        for w in [1, 2, 3, 8]:
            for arm in ["BZ_4W", "BZ_2W", "POOL", "REORG_LEAN", "REORG_HELP", "REORG_CSCAN"]:
                sub = [r for r in rows if r["mode"] == mode and int(r["workers"]) == w and r["arm"] == arm]
                if not sub:
                    continue
                med = lambda col: statistics.median(float(x[col]) for x in sub)
                print(
                    f"| `{mode}` | {w} | `{arm}` | {med('jobs'):.0f} | {med('runts'):.0f} | "
                    f"{med('helped'):.0f} | {med('wakes'):.0f} | {med('max_sym_cap')/1024.0:.0f} | "
                    f"{med('sc_exec_ms'):.1f} | {med('sc_delay_ms'):.1f} | {med('scan_work_ms'):.1f} | "
                    f"{med('wk_exec_ms'):.1f} | {med('work_wait_ms'):.1f} | {med('wk_nvcsw'):.0f} | "
                    f"{med('cl_exec_ms'):.1f} | {med('caller_runt_ms'):.1f} | {med('caller_help_ms'):.1f} |"
                )


if __name__ == "__main__":
    score_regime()
    score_guards()
    score_trace()
