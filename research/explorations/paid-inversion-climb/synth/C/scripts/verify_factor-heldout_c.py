#!/usr/bin/env python3
"""Adversarial verifier for route STOP W1 (synth/C/w-feed-w-composition.md), lens COMPOSITION FACTOR AND HELD-OUT.

Build-free: Python 3 + numpy. Reads immutable evidence bundles with `git show` (each checked against its sha256
receipt on the same evidence ref), in memory; writes nothing; prints its report.

Questions:
  1. What composition factor c (measured stack saving / priced saving) do the recorded multi-body stacks give, in
     both builds, and is c >= 1.04 plausible?
  2. Are W1's three c scenarios (1.051, 0.836, 0.669) derived correctly?
  3. Does the STOP hold on held-out blocks at every recorded c, with the held-out call measured rather than scaled?

Evidence classes: MEASURED (bundle rows), PRICED (planner or pool prices), and the composition arithmetic on them.
c is always measured saving over a priced saving of the same stack; the two are never mixed with search effort.

Usage (repository root):
  python3 -I research/explorations/paid-inversion-climb/synth/C/scripts/verify_factor-heldout_c.py
"""
import hashlib
import io
import json
import math
import os
import statistics
import subprocess
import sys
import tarfile

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.abspath(os.path.join(HERE, *[".."] * 6))
INV = os.path.join(REPO, "research/explorations/paid-inversion-climb")
sys.path.insert(0, os.path.join(INV, "synth"))
sys.path.insert(0, HERE)
import w_composition as W  # noqa: E402  (W1's own witness: bodies, family values, anchors)

T95 = {11: 2.201, 15: 2.131}       # t quantiles for paired 12-round and 16-round designs

BUNDLES = {
    # name: (ref path on origin/evidence, sha256 of the tarball as its receipt records it)
    "wks": ("worker-kernel-stack-i9/run-20261219T230725Z.tar.gz",
            "ad3175cab36d9871edaff31cc8f60699010bb28887d5a28c702a1916dbc4df09"),
    "atlas": ("atlas-stack-i9/run-20261221T021321Z.tar.gz",
              "42257b855b9f9d7b0c9292b3082dc2fa34dae81e74c3af7cfa5bc246faf65820"),
    "fr": ("front-ranks/run-20261223T233056Z.tar.gz",
           "b9f4af4601ea8ff75b60dd80205522b95c5a6c0bad382c01864078c1a8b46194"),
    "or": ("output-reuse/run-20261222T210833Z.tar.gz",
           "4cc6dcbb60a7ec96df621a1fb70c209d955d76cc61b716b51ba8affaa562190e"),
}


def git_show(path):
    return subprocess.run(["git", "-C", REPO, "show", "origin/evidence:" + path], capture_output=True,
                          check=True).stdout


def bundle(name):
    path, sha = BUNDLES[name]
    raw = git_show(path)
    got = hashlib.sha256(raw).hexdigest()
    receipt = git_show(path + ".sha256").decode().split()[0]
    if got != sha or receipt != sha:
        sys.exit(f"{name}: sha256 {got} (receipt {receipt}) != {sha}")
    tf = tarfile.open(fileobj=io.BytesIO(raw), mode="r:gz")
    root = path.split("/")[-1].replace(".tar.gz", "")

    def member(m):
        return tf.extractfile(f"{root}/{m}").read().decode()
    return member


def jsonl(text):
    return [json.loads(x) for x in text.splitlines() if x.strip()]


def geo_ratio(pairs, df=None):
    """Geometric mean of paired cand/base ratios with a t interval (the frozen front-ranks scorer's estimator)."""
    lr = np.log(np.array([c / b for b, c in pairs]))
    n = len(lr)
    t = T95.get(df if df is not None else n - 1, 2.2)
    half = t * lr.std(ddof=1) / math.sqrt(n)
    return math.exp(lr.mean()), math.exp(lr.mean() - half), math.exp(lr.mean() + half)


def c_of(meas, pred):
    """Composition factor: measured saving fraction over predicted saving fraction (ratios are cand/base)."""
    return (1.0 - meas) / (1.0 - pred)


L = []
say = L.append

# =====================================================================================================================
# 1. Recorded multi-body stacks at ten workers, Wikidata x4 (par_fused; no multi-body direct stack exists on record)
# =====================================================================================================================
say("== 1. Recorded multi-body stacks at ten workers on Wikidata x4: c = measured saving / planner naive saving")
cells = []   # (stack, build, c_naive, c_lo, c_hi, c_ovlp, c_arms, c_cpu, note)

# 1a. 0.5.35 worker-kernel-stack (V6b + P6 + r7a + r7b) on par_fused, frozen planner prediction (naive sum, no alpha)
wks = bundle("wks")
S = json.loads(wks("summary.json"))["builds"]
say("  1a worker-kernel-stack (V6b+P6+r7a+r7b), bundle %s (planner 7d1b5da3, frozen, naive sum)" %
    BUNDLES["wks"][1][:12])
ARMS = ("pf_v6b", "pf_p6", "pf_r7a", "pf_r7b")
for b in ("default", "jcc32"):
    for cell in ("10t_par_fused", "1t_fused", "1t_oneshot"):
        s = S[b][cell]
        st = s["pf_stack"]
        arm_sum = sum(1 - s[a]["ratio"] for a in ARMS)
        arm_cpu = sum(1 - s[a]["cpu_ratio"] for a in ARMS)
        reg_sum = sum(1 - s[a]["pred_ratio"] for a in ARMS)
        cn = c_of(st["ratio"], st["pred_ratio"])
        lo, hi = c_of(st["ci95"][1], st["pred_ratio"]), c_of(st["ci95"][0], st["pred_ratio"])
        ca = (1 - st["ratio"]) / arm_sum
        ccpu = (1 - st["cpu_ratio"]) / (1 - st["pred_ratio"])
        # rows carry CPU at 0.01 s resolution: at one thread the arms' CPU ratios are quantised (can sum to 0)
        cacpu = (1 - st["cpu_ratio"]) / arm_cpu if abs(arm_cpu) > 0.02 else float("nan")
        pair = s["pf_v6b_p6"]
        cp = c_of(pair["ratio"], pair["pred_ratio"])
        cp_lo, cp_hi = c_of(pair["ci95"][1], pair["pred_ratio"]), c_of(pair["ci95"][0], pair["pred_ratio"])
        cpa = (1 - pair["ratio"]) / ((1 - s["pf_v6b"]["ratio"]) + (1 - s["pf_p6"]["ratio"]))
        say("    %-7s %-13s stack %.4f [%.4f, %.4f] pred %.4f (arms' preds sum %.2f%%) -> c %.3f [%.2f, %.2f]; "
            "CPU c %.3f; vs measured arms %.3f (CPU %.3f) | pair v6b+p6 %.4f pred %.4f -> c %.3f [%.2f, %.2f], "
            "vs its arms %.3f" % (b, cell, st["ratio"], *st["ci95"], st["pred_ratio"], 100 * reg_sum, cn, lo, hi,
                                  ccpu, ca, cacpu, pair["ratio"], pair["pred_ratio"], cp, cp_lo, cp_hi, cpa))
        if cell == "10t_par_fused":
            cells.append(("worker-kernel-stack, paired", b, cn, lo, hi, None, ca, ccpu, "wks bundle"))

# 1b. The same stack and its two split-flatq successors, cross-run, as plan.py records them (alpha's calibration)
say("  1b plan.py:42-55 COMPOSITION_OVERLAP_CALIBRATION (cross-run, anchored to par_fused 109.08 ms; default only)")
for name, base, naive, meas in (("#3772 worker-kernel-stack", 109.08, 100.10, 101.13),
                                ("#3780 stack + split-flatq", 109.08, 95.790, 98.614),
                                ("#3786 stack + split-flatq + retained-rank", 109.08, 92.239, 94.494)):
    c = (base - meas) / (base - naive)
    say("    %-42s naive saving %.2f ms, measured %.2f ms -> c %.3f" % (name, base - naive, base - meas, c))
    cells.append((name + ", cross-run", "default", c, None, None, None, None, None, "plan.py:42-55"))
# jcc32 cross-run point for the worker stack: atlas prediction.json parents (102.13 J) against the frozen anchored
# planner value 101.14 J and the par_fused 109.46 J (wks prediction.json)
cj = (109.46 - 102.13) / (109.46 - 101.14)
say("    %-42s naive saving %.2f ms, measured %.2f ms -> c %.3f (jcc32)" % (
    "#3772 worker-kernel-stack", 109.46 - 101.14, 109.46 - 102.13, cj))
cells.append(("#3772 worker-kernel-stack, cross-run", "jcc32", cj, None, None, None, None, None,
              "atlas prediction.json parents; wks prediction.json"))

# 1c. Atlas stack (I1b + D1 + D9 + D5 + H2) on the worker stack and on plain par_fused, planner with alpha
atl = bundle("atlas")
AS = json.loads(atl("summary.json"))["builds"]
AP = json.loads(atl("prediction.json"))
say("  1c atlas stack (I1b+D1+D9+D5+H2), bundle %s; planner prediction with alpha 0.1641, naive = alpha removed" %
    BUNDLES["atlas"][1][:12])
alpha = 0.1641
for parent, key, arms in (("pf_wk", "pf_wk_atlas_vs_pf_wk", ("i1b", "d1d9", "d5", "h2")),
                          ("pf_base", "pf_base_atlas_vs_pf_base", ())):
    for b in ("default", "jcc32"):
        base_ms = AP["parents"][parent]["measured_i9_wall_ms"][b]
        pr = AP["predictions"][key][b]
        ovlp = 1 - (base_ms - pr["wall_ms"]) / base_ms
        naive = 1 - (base_ms - pr["wall_ms"]) / (1 - alpha) / base_ms
        m = AS[b]["10t_par_fused:" + key]
        w, cpu = m["wall"], m["cpu"]
        cn = c_of(w["ratio"], naive)
        lo, hi = c_of(w["ci_hi"], naive), c_of(w["ci_lo"], naive)
        co = c_of(w["ratio"], ovlp)
        # CPU: predicted CPU fraction = delta_cpu_x4 / measured parent CPU (median cpu_s of the parent arm, x1000)
        rows = [r for r in jsonl(atl("ab_par_fused.jsonl")) if r["build"] == b and r["cell"] == "10t_par_fused"
                and r["arm"] == parent]
        par_cpu = statistics.median(r["cpu_s"] for r in rows) * 1e3
        ccpu = (1 - cpu["ratio"]) / (-pr["delta_cpu_x4_ms"] / par_cpu)
        ca = None
        if arms:
            ssum = sum(1 - AS[b]["10t_par_fused:pf_wk_%s_vs_pf_wk" % a]["wall"]["ratio"] for a in arms)
            ca = (1 - w["ratio"]) / ssum
        say("    %-7s on %-7s stack %.4f [%.4f, %.4f] pred %.4f (naive %.4f) -> c %.3f [%.2f, %.2f], vs alpha-pred "
            "%.3f; CPU c %.3f%s" % (b, parent, w["ratio"], w["ci_lo"], w["ci_hi"], ovlp, naive, cn, lo, hi, co, ccpu,
                                    "" if ca is None else "; vs measured arms %.3f" % ca))
        cells.append(("atlas stack on %s" % parent, b, cn, lo, hi, co, ca, ccpu, "atlas bundle"))

# 1d. Factorial S* = R+B+S+M (2^(5-1)_V) and its frozen paired confirmation; planner naive / alpha predictions
FP = json.load(open(os.path.join(REPO, "research/composition-probes/factorial-stack-composition/v5/prediction.json")))
FMEAS = {"default": (0.9592, 0.9421, 0.9766), "jcc32": (0.9542, 0.9270, 0.9822)}      # factorial-v5-readback.md:17-18
FCONF = {"default": (0.95421, 0.92250, 0.98701), "jcc32": (0.96267, 0.94343, 0.98230)}  # calibration-record TSV
FLOG = {"default": (0.04333, 0.04168), "jcc32": (0.03973, 0.04684)}                    # factorial-v5-readback.md:14
say("  1d factorial S* (R+B+S+M) on worker-kernel-stack (planner naive and alpha from v5/prediction.json)")
for b in ("default", "jcc32"):
    p = FP["predictions"][b]
    for lbl, (m, lo_r, hi_r) in (("factorial run", FMEAS[b]), ("frozen confirm", FCONF[b])):
        cn = c_of(m, p["arm15_plan_naive_ratio"])
        lo, hi = c_of(hi_r, p["arm15_plan_naive_ratio"]), c_of(lo_r, p["arm15_plan_naive_ratio"])
        co = c_of(m, p["arm15_plan_ovlp_ratio"])
        ce = c_of(m, p["arm15_emp_i9_ovlp_ratio"])
        say("    %-7s %-14s %.4f [%.4f, %.4f] planner naive %.4f -> c %.3f [%.2f, %.2f]; vs alpha-pred %.3f; vs "
            "earlier-measured arms with alpha %.3f" % (b, lbl, m, lo_r, hi_r, p["arm15_plan_naive_ratio"], cn, lo, hi,
                                                       co, ce))
        cells.append(("factorial S* (%s)" % lbl, b, cn, lo, hi, co, None, None, "v5/prediction.json"))
    sm, act = FLOG[b]
    say("    %-7s same-run main effects sum %.5f log, combination %.5f -> c vs its own measured mains %.3f" % (
        b, sm, act, act / sm))

vals = np.array([c[2] for c in cells])
say("  ---- %d ten-worker stack cells vs planner naive: median %.3f, quartiles %.3f .. %.3f, range %.3f .. %.3f; "
    "c >= 1.04 in %d (%s)" % (len(vals), np.median(vals), np.percentile(vals, 25), np.percentile(vals, 75),
                              vals.min(), vals.max(), int((vals >= 1.04).sum()),
                              ", ".join("%s %s %.3f" % (c[0], c[1], c[2]) for c in cells if c[2] >= 1.04)))
pairs = {}
for c in cells:
    pairs.setdefault(c[0], {})[c[1]] = c[2]
both = {k: min(v.values()) for k, v in pairs.items() if len(v) == 2}
say("  ---- both builds (the campaign's rule 5): min(default, jcc32) per stack: %s -> best %.3f" % (
    "; ".join("%s %.3f" % kv for kv in both.items()), max(both.values())))

# =====================================================================================================================
# 2. #3940 on the direct route: the bench verdict's 0.960 is whole-process wall, not the call
# =====================================================================================================================
fr = bundle("fr")
say("")
say("== 2. #3940 front-ranks on the direct route (bundle %s): whole-process wall against the call itself" %
    BUNDLES["fr"][1][:12])
VJ = json.loads(fr("verdict.json"))
PLAN_OVLP = 0.9500                      # map/prices.md:387, run K (overlap +1.44 included)
PLAN_NAIVE = (139.47 - 1.44) / 146.81   # same run, overlap removed
fr_meas = {}
for b in ("default", "jcc32"):
    rows = jsonl(fr("runs-%s.jsonl" % b))
    for corp in ("wikidata-x4", "wikidata-distinct"):
        by = {}
        for r in rows:
            if r["corpus"] == corp:
                by.setdefault(r["round"], {})["base" if "base" in r["arm"] else "cand"] = r
        out = {}
        for f in ("wall", "api_s", "cpu"):
            out[f] = geo_ratio([(v["base"][f], v["cand"][f]) for v in by.values()])
        base_api = statistics.median(v["base"]["api_s"] for v in by.values()) * 1e3
        base_wall = statistics.median(v["base"]["wall"] for v in by.values()) * 1e3
        nbytes = next(iter(by.values()))["base"]["out"]
        fr_meas[(b, corp)] = (out, base_api, base_wall, nbytes)
        v = VJ["table"][b][corp]
        say("  %-7s %-17s verdict %.4f [%.4f, %.4f] on base %.2f ms = whole-process wall (recomputed %.4f [%.4f, "
            "%.4f]); the call (api_s, base %.1f ms) %.4f [%.4f, %.4f]; process CPU %.4f [%.4f, %.4f]" % (
                b, corp, v["ratio"], v["lo"], v["hi"], v["base_ms"], *out["wall"], base_api, *out["api_s"],
                *out["cpu"]))
say("  planner on direct: %.4f with overlap, %.4f naive (map/prices.md:387); W1 used 0.960 x 135.9 ms -> 5.44 ms" % (
    PLAN_OVLP, PLAN_NAIVE))
fr_model = {}
for b in ("default", "jcc32"):
    (out, base_api, base_wall, nbytes) = fr_meas[(b, "wikidata-x4")]
    r, lo, hi = out["api_s"]
    rz = [c_of(x, PLAN_NAIVE) for x in (r, hi, lo)]
    ro = [c_of(x, PLAN_OVLP) for x in (r, hi, lo)]
    wall_saved = (1 - r) * W.WALL_NOW                # the call ratio applied to the in-situ 135.9 ms call
    fr_model[b] = (wall_saved / W.ANCHOR, wall_saved / (W.WALL_NOW / (329.38 * 0.4) * 0.4))
    say("  %-7s call saving %.2f ms of 135.9 [%.2f, %.2f] = %.1f model ms x1 at the anchor (%.1f real ms x1); "
        "realisation vs planner naive %.2f [%.2f, %.2f], vs planner with overlap %.2f [%.2f, %.2f] (W1: 0.80)" % (
            b, wall_saved, (1 - hi) * W.WALL_NOW, (1 - lo) * W.WALL_NOW, *fr_model[b], *rz, *ro))
say("  W2 carries #3940 at realistic 17.63 / ceiling 25.48 model ms; its measured call saving is %.1f-%.1f" % (
    min(v[0] for v in fr_model.values()), max(v[0] for v in fr_model.values())))

# =====================================================================================================================
# 3. W1's requirement with #3940 at its measured value and c applied only to the priced bodies
# =====================================================================================================================
say("")
say("== 3. W1's requirement (135.0 model ms anchor; 126.1 real) with #3940 measured, c on the eight priced bodies")
allf = {"front", "construction", "output-memory", "visits", "scheduling", "crc"}
real, ceil, rows = W.family_values(allf, head="3940")
sr, sc = sum(real.values()), sum(ceil.values())
sc_nv = sc - ceil["visits"]
r3940 = next(x for x in rows if x["id"] == "#3940")
need_model = (W.WALL_NOW - W.TARGET) / W.ANCHOR
conv_real = W.WALL_NOW / (329.38 * 4 / 10) * 0.4      # 0.4126 ms wall per real ms x1 (W1 section 1)
need_real = (W.WALL_NOW - W.TARGET) / conv_real
say("  W1 as published: realistic %.1f, ceilings %.1f (no visits), %.1f (visit oracle); c needed %.2f-%.2f / "
    "%.2f-%.2f / %.2f-%.2f" % (sr, sc_nv, sc, need_real / sr, need_model / sr, need_real / sc_nv,
                               need_model / sc_nv, need_real / sc, need_model / sc))
res3 = {}
for b in ("default", "jcc32"):
    m_model, m_real = fr_model[b]
    out = []
    for lbl, s in (("realistic", sr), ("ceilings, no visit body", sc_nv), ("ceilings + visit oracle", sc)):
        rest = s - (r3940["realistic"] if lbl == "realistic" else r3940["ceiling"])
        ca = (need_model - m_model) / rest
        cr = (need_real - m_real) / rest
        out.append((lbl, rest, cr, ca))
    res3[b] = out
    say("  %-7s #3940 measured %.1f model (%.1f real): " % (b, m_model, m_real) + "; ".join(
        "%s rest %.1f -> c >= %.2f (real) / %.2f (anchor)" % o for o in out))
cmax = vals.max()
for b in ("default",):
    m_model, m_real = fr_model[b]
    w_r = W.WALL_NOW - W.ANCHOR * (m_model + cmax * (sr - r3940["realistic"]))
    w_c = W.WALL_NOW - W.ANCHOR * (m_model + cmax * (sc_nv - r3940["ceiling"]))
    w_cr = W.WALL_NOW - conv_real * (m_real + cmax * (sc_nv - r3940["ceiling"]))
    say("  at the record's maximum c %.3f (one build): realistic -> %.1f ms (%.2f GB/s); every ceiling, no visit "
        "body -> %.1f ms anchor (%.2f GB/s), %.1f ms real (%.2f GB/s)" % (
            cmax, w_r, W.OUT_BYTES / w_r / 1e6, w_c, W.OUT_BYTES / w_c / 1e6, w_cr, W.OUT_BYTES / w_cr / 1e6))

# =====================================================================================================================
# 4. Held-out regime: the call is measured on the i9 at v0.5.35 (distinct-1200, 853.2 MB, under the 1 GiB cap)
# =====================================================================================================================
orb = bundle("or")
say("")
say("== 4. Held-out regime measured (output-reuse bundle %s, v0.5.35 pin 67c0573e, i9, ten workers, fresh output)" %
    BUNDLES["or"][1][:12])
ho = {}
for b in ("default", "jcc32"):
    rows = jsonl(orb("%s.jsonl" % b))
    for arm in ("0", "api"):
        per = {}
        for corp in ("wikidata-x4", "wikidata-distinct-1200"):
            calls = [c for r in rows if r["cell"] == corp and r["arm"] == arm for c in r["calls"] if c["lap"] == 0]
            ms = statistics.median(c["call_ms"] for c in calls)
            us = statistics.median(c["user_ms"] for c in calls)
            sy = statistics.median(c["sys_ms"] for c in calls)
            out = calls[0]["out"]
            per[corp] = (ms, us, sy, out, len(calls))
        x4, d = per["wikidata-x4"], per["wikidata-distinct-1200"]
        k = W.OUT_BYTES / d[3]
        ho[(b, arm)] = (d[0] * k, d[0] * k / x4[0], (d[1] + d[2]) * k / (x4[1] + x4[2]), d[1] * k / x4[1],
                        d[2] * k / x4[2], d[3] / d[0] / 1e6)
        say("  %-7s arm %-3s first call: x4 %.1f ms (n %d); distinct-1200 %.1f ms for %d B (n %d) = %.1f ms per "
            "838.8 MB, %.2f GB/s; per byte wall x%.3f, CPU x%.3f (user x%.3f, sys x%.3f)" % (
                b, arm, x4[0], x4[4], d[0], d[3], d[4], d[0] * k, ho[(b, arm)][5], ho[(b, arm)][1],
                ho[(b, arm)][2], ho[(b, arm)][3], ho[(b, arm)][4]))
say("  W1 section F projects 177.7-187.4 ms per 838.8 MB (x1.31-1.38, 4.48-4.72 GB/s)")
walls_ho = [v[0] for v in ho.values()]
w_lo, w_hi = min(walls_ho), max(walls_ho)
need_ho = [(w - W.TARGET) / W.ANCHOR for w in (w_lo, w_hi)]
rh, chh, rows_h = W.family_values(allf, held=True)
srh, sch = sum(rh.values()), sum(chh.values())
sch_nv = sch - chh["visits"]
say("  measured held-out wall %.1f-%.1f ms -> 10 GB/s needs %.1f-%.1f model ms x1 before composition (anchor)" % (
    w_lo, w_hi, *need_ho))
# Scale of the held-out inversion work implied by the measured call, against W1's projection (fresh-output x1.0)
WJ = json.load(open(os.path.join(HERE, "out", "w_composition.json")))["held_out"]
stg = dict(W.T.STAGE_MS)
base = WJ["base"]
fresh = stg["spell+check"] - W.VISIT_WORK + (W.T.TOTAL_MS - sum(stg.values()))
proj = tuple(WJ["range"])
meas_model = base * w_lo / W.WALL_NOW
f_lo, f_hi = (meas_model - fresh) / (proj[1] - fresh), (meas_model - fresh) / (proj[0] - fresh)
say("  implied held-out inversion work: %.1f model ms per 838.8 MB, x%.2f-%.2f W1's projected inversion work" % (
    meas_model - fresh, f_lo, f_hi))
r3940h = next(x for x in rows_h if x["id"] == "#3940")
(fo, fb_api, fb_wall, fbytes) = fr_meas[("default", "wikidata-distinct")]
fr_ho_model = (1 - fo["api_s"][0]) * fb_api * W.OUT_BYTES / fbytes / W.ANCHOR
say("  W2 held-out stack: realistic %.1f, ceilings %.1f (no visits), %.1f (visit oracle); its #3940 term %.1f "
    "realistic / %.1f ceiling against a measured %.1f on wikidata-distinct (2.67 GB, above the 1 GiB cap: caveat)" % (
        srh, sch_nv, sch, r3940h["realistic"], r3940h["ceiling"], fr_ho_model))
for lbl, s in (("realistic", srh), ("ceilings, no visit body", sch_nv), ("ceilings + visit oracle", sch)):
    say("    %-24s %6.1f -> c >= %.2f-%.2f unscaled; %.2f-%.2f if every held-out value scales x%.2f-%.2f" % (
        lbl, s, need_ho[0] / s, need_ho[1] / s, need_ho[0] / (s * f_hi), need_ho[1] / (s * f_lo), f_lo, f_hi))
for c in (1.051, cmax, 0.836, 0.669):
    say("    c %.3f: union of held-out ceilings x c = %.1f (scaled %.1f-%.1f) against need %.1f-%.1f -> %s" % (
        c, c * sch, c * sch * f_lo, c * sch * f_hi, *need_ho,
        "reachable only with every ceiling, the free visit oracle and the full scaling" if c * sch * f_hi >= need_ho[0]
        else "UNREACHABLE"))

print("\n".join(L))
