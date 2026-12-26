#!/usr/bin/env python3
"""Frozen scorer for ten-worker-memory-traffic (base vs A2 on i9-10900K).

Usage:
  score.py counts.jsonl
  score.py --selftest
"""
import json, math, statistics, sys
from collections import defaultdict

X4_FNV = "d5cc8377f4962d85"
X1_FNV = "38e3c98a3b10adaa"
T95 = {
    1: 12.706, 2: 4.303, 3: 3.182, 4: 2.776, 5: 2.571,
    6: 2.447, 7: 2.365, 8: 2.306, 9: 2.262, 10: 2.228,
    11: 2.201, 12: 2.179, 13: 2.160, 14: 2.145, 15: 2.131,
}
SCALE = {"B": 1.0, "KiB": 1024.0, "MiB": 1024.0**2, "GiB": 1024.0**3, "KB": 1e3, "MB": 1e6, "GB": 1e9}


def t_crit(df):
    return T95.get(df, 1.96)


def ci_mean(xs):
    n = len(xs)
    m = statistics.mean(xs)
    if n < 2:
        return (m, m, m)
    sd = statistics.stdev(xs)
    hw = t_crit(n - 1) * sd / math.sqrt(n)
    return (m, m - hw, m + hw)


def ci_log_ratio(pairs):
    """pairs: list of (base, cand) positive floats -> (gm, lo, hi) for cand / base."""
    ls = [math.log(c / b) for b, c in pairs]
    m, lo, hi = ci_mean(ls)
    return (math.exp(m), math.exp(lo), math.exp(hi))


def imc_total_bytes(row):
    """Return (reads_bytes, writes_bytes, ok) from perf CSV rows."""
    r_b = w_b = None
    ok = True
    for line in row.get("perf_lines", []):
        p = line.strip().split(",")
        if len(p) < 3 or line.startswith("#"):
            continue
        ev = p[2]
        if "data_reads" not in ev and "data_writes" not in ev:
            continue
        try:
            val = float(p[0]) * SCALE.get(p[1], 1.0)
        except ValueError:
            return (None, None, False)
        en = float(p[4]) if len(p) > 4 and p[4] else 100.0
        if en < 99.0:
            ok = False
        if "data_reads" in ev:
            r_b = val
        elif "data_writes" in ev:
            w_b = val
    if r_b is None or w_b is None:
        return (None, None, False)
    return (r_b, w_b, ok)


def score(rows):
    failed = [r for r in rows if r.get("failed")]
    valid_ok = True
    reasons = []

    verify = [r for r in rows if r.get("phase") == "verify"]
    for arm in ("base", "A2"):
        vx4 = [r for r in verify if r["arm"] == arm and r["corpus"] == "x4"]
        if not vx4 or vx4[0].get("fnv64") != X4_FNV:
            valid_ok = False
            reasons.append(f"verify failed x4 {arm}")
        vx1 = [r for r in verify if r["arm"] == arm and r["corpus"] == "x1"]
        if vx1 and vx1[0].get("fnv64") != X1_FNV:
            valid_ok = False
            reasons.append(f"verify failed x1 {arm}")

    by_time = defaultdict(dict)
    by_imc = defaultdict(dict)
    by_text = defaultdict(dict)
    rss = defaultdict(list)
    base_x4_ms = []
    base_x4_imc_gb = []
    base_x4_w8_ms = []
    base_x4_w8_imc_gb = []

    for r in rows:
        if r.get("failed"):
            continue
        ph = r.get("phase")
        arm = r.get("arm")
        corp = r.get("corpus")
        t = r.get("threads")
        if ph == "time" and corp == "x4" and t == 10:
            by_time[r["round"]][arm] = r["call_ms"]
            rss[arm].append(r["maxrss_kb"])
            if arm == "base":
                base_x4_ms.append(r["call_ms"])
        elif ph == "time" and corp == "x4" and t == 8 and arm == "base":
            base_x4_w8_ms.append(r["call_ms"])
        elif ph == "time" and corp == "text" and t == 10:
            by_text[r["round"]][arm] = r["call_ms"]
        elif ph == "imc" and corp == "x4" and t == 10:
            rb, wb, ok = imc_total_bytes(r)
            if not ok:
                valid_ok = False
                reasons.append(f"imc incomplete/multiplexed round {r['round']} {arm}")
                continue
            by_imc[r["round"]][arm] = (rb + wb) / 1e6
            if arm == "base":
                base_x4_imc_gb.append((rb + wb) / 1e9)
        elif ph == "imc" and corp == "x4" and t == 8 and arm == "base":
            rb, wb, ok = imc_total_bytes(r)
            if ok:
                base_x4_w8_imc_gb.append((rb + wb) / 1e9)

    time_pairs = [(d["base"], d["A2"]) for _, d in sorted(by_time.items()) if "base" in d and "A2" in d]
    imc_pairs = [(d["base"], d["A2"]) for _, d in sorted(by_imc.items()) if "base" in d and "A2" in d]
    text_pairs = [(d["base"], d["A2"]) for _, d in sorted(by_text.items()) if "base" in d and "A2" in d]

    if len(time_pairs) < 10:
        valid_ok = False
        reasons.append(f"only {len(time_pairs)} paired time rounds (<10)")
    if len(imc_pairs) < 5:
        valid_ok = False
        reasons.append(f"only {len(imc_pairs)} paired imc rounds (<5)")

    out = {
        "failed_rows": len(failed),
        "n_time_pairs": len(time_pairs),
        "n_imc_pairs": len(imc_pairs),
        "n_text_pairs": len(text_pairs),
        "base_x4_10t_median_ms": statistics.median(base_x4_ms) if base_x4_ms else None,
        "base_x4_10t_imc_median_gb": statistics.median(base_x4_imc_gb) if base_x4_imc_gb else None,
        "base_x4_8t_median_ms": statistics.median(base_x4_w8_ms) if base_x4_w8_ms else None,
        "base_x4_8t_imc_median_gb": statistics.median(base_x4_w8_imc_gb) if base_x4_w8_imc_gb else None,
    }

    if not valid_ok:
        out["verdict"] = "INVALID"
        out["reasons"] = reasons
        return out

    tm, tlo, thi = ci_log_ratio(time_pairs)
    im_mb, ilo_mb, ihi_mb = ci_mean([c - b for b, c in imc_pairs])
    rss_ratio = statistics.median(rss["A2"]) / statistics.median(rss["base"])
    out["time_ratio_gm"] = [tm, tlo, thi]
    out["imc_delta_mb"] = [im_mb, ilo_mb, ihi_mb]
    out["maxrss_ratio"] = rss_ratio

    text_ok = True
    text_stop = False
    if len(text_pairs) >= 5:
        xm, xlo, xhi = ci_log_ratio(text_pairs)
        out["text_ratio_gm"] = [xm, xlo, xhi]
        text_ok = xhi <= 1.020
        text_stop = xlo > 1.020

    if tlo > 1.005 or rss_ratio > 1.020 or text_stop:
        verdict = "STOP"
    elif thi < 0.990 and (ihi_mb < -25.0 or (thi < 0.975 and ihi_mb <= 25.0)) and text_ok:
        verdict = "ADOPT_CANDIDATE"
    elif ihi_mb < -25.0 and tlo <= 1.010 and thi >= 0.990:
        verdict = "TRAFFIC_ONLY"
    elif thi < 0.990 and ilo_mb <= 25.0 and ihi_mb >= -25.0 and text_ok:
        verdict = "TIME_ONLY"
    else:
        verdict = "STOP"

    out["verdict"] = verdict
    return out


def selftest():
    def mk_base(t_base, t_a2, mb_base, mb_a2, rss_a2=900000):
        rows = [
            {"phase": "verify", "arm": "base", "corpus": "x4", "fnv64": X4_FNV},
            {"phase": "verify", "arm": "A2", "corpus": "x4", "fnv64": X4_FNV},
        ]
        for r in range(12):
            rows.append({"phase": "time", "round": r, "arm": "base", "corpus": "x4", "threads": 10, "call_ms": t_base + (r % 3) * 0.2, "maxrss_kb": 900000})
            rows.append({"phase": "time", "round": r, "arm": "A2", "corpus": "x4", "threads": 10, "call_ms": t_a2 + (r % 3) * 0.2, "maxrss_kb": rss_a2})
        for r in range(6):
            for arm, mb in [("base", mb_base), ("A2", mb_a2)]:
                rb = mb * 0.44
                wb = mb * 0.56
                rows.append({
                    "phase": "imc", "round": r, "arm": arm, "corpus": "x4", "threads": 10, "call_ms": t_base,
                    "perf_lines": [
                        f"{rb:.2f},MB,uncore_imc/data_reads/,1,100.00",
                        f"{wb:.2f},MB,uncore_imc/data_writes/,1,100.00",
                    ],
                })
        return rows

    assert score(mk_base(126.0, 123.0, 3200.0, 3080.0))["verdict"] == "ADOPT_CANDIDATE"
    assert score(mk_base(126.0, 125.9, 3200.0, 3080.0))["verdict"] == "TRAFFIC_ONLY"
    assert score(mk_base(126.0, 123.0, 3200.0, 3198.0))["verdict"] == "TIME_ONLY"
    assert score(mk_base(126.0, 127.5, 3200.0, 3200.0))["verdict"] == "STOP"
    assert score(mk_base(126.0, 123.0, 3200.0, 3080.0, rss_a2=950000))["verdict"] == "STOP"
    bad = mk_base(126.0, 123.0, 3200.0, 3080.0)
    bad[0]["fnv64"] = "0000000000000000"
    assert score(bad)["verdict"] == "INVALID"
    print("score.py --selftest: all 6 cases passed")


if __name__ == "__main__":
    if len(sys.argv) == 2 and sys.argv[1] == "--selftest":
        selftest()
    else:
        rows = [json.loads(line) for line in open(sys.argv[1]) if line.strip()]
        print(json.dumps(score(rows), indent=2))
