#!/usr/bin/env python3
"""Statistics of the CSP screen cells (native/csp/SCREEN.md).

usage: python3 -I screen_stats.py RUN.out [RUN.out ...] [--json OUT.json]

For each hole_replay output (JSON lines, '#' lines ignored except the replay's own summary, which is
cross-checked): per arm the medians of timed, plan (chase) and finish ms over the timed rounds; the
geometric mean of the per-round cand/shipped and aa/shipped ratios with the two-sided 95% Student-t
interval of hole_replay.rs (same t table); bad counts and hashes; the A/A validity of map/harness.md 4.5
(interval contains 1.000, point in [0.985, 1.015]) and, for information, the pending v2 window
([0.98, 1.02]); and the conversion of the timed ratio to whole-call terms, keeping apart
  VM kernel ms    : the measured per-pass difference on this VM (shipped median - cand median, and
                    (1 - r) x the shipped median),
  projected x1 ms : (1 - r) x 170.4 tier-L model ms x1 x transfer (0.40 and 0.74; map/harness.md F9),
against the bar 10.58 ms x1 (VM ratio <= 0.845 at transfer 0.40, <= 0.916 at 0.74, i9 ratio <= 0.938).
"""
import json
import math
import re
import sys

T95 = [12.706, 4.303, 3.182, 2.776, 2.571, 2.447, 2.365, 2.306, 2.262, 2.228, 2.201, 2.179, 2.160,
       2.145, 2.131, 2.120, 2.110, 2.101, 2.093, 2.086, 2.080, 2.074, 2.069, 2.064, 2.060, 2.056,
       2.052, 2.048, 2.045, 2.042]
TIER_L_MS = 170.4      # tier L model ms x1 (map/harness.md 4.1, 48.3% of 352.7)
CHASE_MS, SPELL_MS = 42.6, 127.8   # its two stages (chase; spell+check), for the information-only reweighting
BAR_MS = 10.58         # materiality bar, ms x1 of charged decoder CPU
TRANSFERS = (0.40, 0.74)
ARMS = ("shipped", "aa", "cand")
PARTS = ("timed_ms", "plan_ms", "finish_ms")


def ratio_ci(num, den):
    lg = [math.log(a / b) for a, b in zip(num, den)]
    n = len(lg)
    m = sum(lg) / n
    if n < 2:
        return math.exp(m), float("nan"), float("nan"), float("nan")
    sd = math.sqrt(sum((x - m) ** 2 for x in lg) / (n - 1))
    t = T95[n - 2] if n - 2 < len(T95) else 1.96
    h = t * sd / math.sqrt(n)
    return math.exp(m), math.exp(m - h), math.exp(m + h), sd


def median(v):
    v = sorted(v)
    k = len(v)
    return v[k // 2] if k % 2 else (v[k // 2 - 1] + v[k // 2]) / 2


def bar_ratio(transfer):
    return 1 - BAR_MS / (TIER_L_MS * transfer)


def cell(path):
    head, rows, summary, prov = None, [], {}, []
    for line in open(path):
        line = line.rstrip("\n")
        if line.startswith('{"file"'):
            head = json.loads(line)
        elif line.startswith('{"round"'):
            rows.append(json.loads(line))
        elif line.startswith("# shipped") or line.startswith("# aa ") or line.startswith("# cand "):
            summary[line.split()[1]] = line
        elif line.startswith("#"):
            prov.append(line)
    timed = [r for r in rows if not r["warmup"]]
    rounds = sorted({r["round"] for r in timed})
    by = {(r["round"], r["arm"]): r for r in timed}
    col = {(a, p): [by[(k, a)][p] for k in rounds] for a in ARMS for p in PARTS}
    out = {
        "file": path,
        "corpus": head["file"],
        "every": head["every"],
        "depth": head["depth"],
        "programs": head["programs"],
        "blocks": head["blocks"],
        "bytes": head["bytes"],
        "rounds": len(rounds),
        "warmup_passes": len([r for r in rows if r["warmup"]]),
        "bad": sum(r["bad"] for r in rows),
        "hashes": sorted({r["hash"] for r in rows}),
        "minflt": sorted({r["minflt"] for r in timed}),
        "provenance": prov,
        "median": {a: {p: median(col[(a, p)]) for p in PARTS} for a in ARMS},
        "ratio": {},
    }
    for a in ("aa", "cand"):
        out["ratio"][a] = {}
        for p in PARTS:
            g, lo, hi, sd = ratio_ci(col[(a, p)], col[("shipped", p)])
            out["ratio"][a][p] = {"gm": g, "lo": lo, "hi": hi, "sd_log": sd}
    # cross-check against the replay's own '#' summary
    for a in ("aa", "cand"):
        mt = re.search(r"ratio ([0-9.]+) \[([0-9.]+), ([0-9.]+)\]", summary.get(a, ""))
        if mt:
            g = tuple(float(x) for x in mt.groups())
            r = out["ratio"][a]["timed_ms"]
            ok = all(abs(x - y) < 6e-5 for x, y in zip(g, (r["gm"], r["lo"], r["hi"])))
            out.setdefault("summary_match", {})[a] = ok
    aa = out["ratio"]["aa"]["timed_ms"]
    out["aa_valid_4_5"] = aa["lo"] <= 1.0 <= aa["hi"] and 0.985 <= aa["gm"] <= 1.015
    out["aa_valid_v2"] = aa["lo"] <= 1.0 <= aa["hi"] and 0.98 <= aa["gm"] <= 1.02
    c = out["ratio"]["cand"]["timed_ms"]
    ms, mc = out["median"]["shipped"]["timed_ms"], out["median"]["cand"]["timed_ms"]
    out["vm_kernel_ms"] = {
        "median_diff": ms - mc,
        "gm_saving_of_shipped_median": (1 - c["gm"]) * ms,
        "per_block_us_gm": (1 - c["gm"]) * ms / head["blocks"] * 1e3,
    }
    proj = {}
    for tr in TRANSFERS:
        proj[str(tr)] = {k: (1 - c[k]) * TIER_L_MS * tr for k in ("gm", "lo", "hi")}
        proj[str(tr)]["bar_ratio"] = bar_ratio(tr)
        proj[str(tr)]["point_clears"] = c["gm"] <= bar_ratio(tr)
        proj[str(tr)]["upper_clears"] = c["hi"] <= bar_ratio(tr)
    out["projected_x1_ms"] = proj
    # information only (not the decision statistic): the chase and finish point ratios reweighted by
    # the model's stage ms instead of this VM's
    rp, rf = out["ratio"]["cand"]["plan_ms"]["gm"], out["ratio"]["cand"]["finish_ms"]["gm"]
    out["model_weighted_ratio"] = (CHASE_MS * rp + SPELL_MS * rf) / TIER_L_MS
    out["model_ms_parts"] = {"chase": (1 - rp) * CHASE_MS, "spell_check": (1 - rf) * SPELL_MS}
    return out


def show(o):
    print(f"== {o['file']}")
    print(f"   corpus {o['corpus']} every {o['every']} depth {o['depth']}: {o['blocks']} of {o['programs']} "
          f"programs, {o['bytes']:,} B; {o['rounds']} timed rounds + {o['warmup_passes']} warm-up passes")
    for line in o["provenance"]:
        print("   " + line)
    print(f"   bad {o['bad']}  hashes {o['hashes']}  minflt {o['minflt']}  replay summary match {o.get('summary_match')}")
    for a in ARMS:
        m = o["median"][a]
        print(f"   median {a:8} timed {m['timed_ms']:8.3f}  chase(plan) {m['plan_ms']:7.3f}  finish {m['finish_ms']:8.3f} ms")
    for a in ("aa", "cand"):
        s = "   %-4s/shipped" % a
        for p in PARTS:
            r = o["ratio"][a][p]
            s += f"  {p[:-3]} {r['gm']:.4f} [{r['lo']:.4f}, {r['hi']:.4f}] sd {100 * r['sd_log']:.2f}%"
        print(s)
    print(f"   A/A valid (4.5 window 0.985-1.015): {o['aa_valid_4_5']}   (pending v2 window 0.98-1.02: {o['aa_valid_v2']})")
    v = o["vm_kernel_ms"]
    print(f"   VM kernel ms a pass: median diff {v['median_diff']:+.3f}; (1 - gm) x shipped median "
          f"{v['gm_saving_of_shipped_median']:+.3f} ({v['per_block_us_gm']:+.2f} us a block)")
    for tr, p in o["projected_x1_ms"].items():
        print(f"   projected charged x1 ms at transfer {tr}: {p['gm']:+.2f} [{p['hi']:+.2f}, {p['lo']:+.2f}] "
              f"(bar {BAR_MS}: VM ratio <= {p['bar_ratio']:.3f}; point clears {p['point_clears']}, "
              f"upper clears {p['upper_clears']})")
    mp = o["model_ms_parts"]
    print(f"   information only: stage points reweighted by model ms (chase 42.6, spell+check 127.8): ratio "
          f"{o['model_weighted_ratio']:.4f}; saving chase {mp['chase']:+.2f}, spell+check {mp['spell_check']:+.2f} model ms at transfer 1")


def main():
    args = sys.argv[1:]
    js = None
    if "--json" in args:
        i = args.index("--json")
        js = args[i + 1]
        del args[i:i + 2]
    res = [cell(p) for p in args]
    for o in res:
        show(o)
    if js:
        with open(js, "w") as f:
            for o in res:
                f.write(json.dumps(o, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()
