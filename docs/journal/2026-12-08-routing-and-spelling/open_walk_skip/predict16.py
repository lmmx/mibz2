#!/usr/bin/env python3
"""Predict the K = 16 walk from i9 counters at K = 4 and K = 8, before timing 16.

Stated at 15:40Z on 10 December, before any i9 run. The rule, its inputs and its
failure conditions are fixed here so that sixteen is a held-out test, not a third fitted
point.

Inputs: a JSON file with walk-scoped i9 counters per build (see COUNTERS below), each a
list of interleaved repeats, already divided by the number of corpus passes so that one
pass = the 233 Wikidata blocks of the replay. Uses exposure_hist.csv and
anchor_exposure.csv from this directory (batch-miss histograms and control loads per K).

Model (one free per-round latency, one free overlap cap, both fitted on K = 4 and 8):
    S_K = lam * controls_K
        + sum over batches n * max(0, lam * r(h, P_K) - hide)
    hide = min(B, w_K * d) for steady batches, 0 for starts and first batches
where h = shared-cache edge misses in the batch, d = active lanes, P_K = observed
overlap l1d_pend_miss.pending / l1d_pend_miss.pending_cycles for that build, r(h, P) =
ceil(h/P) interpolated linearly between floor(P) and ceil(P), and w_K = non-stall walk
cycles per retained visit, (cycles - stalls_l2_miss) / visits.

Run with no argument for the synthetic self-test, or with a counters JSON.
"""

from collections import defaultdict
from pathlib import Path
import csv, json, math, sys

root = Path(__file__).resolve().parent
VISITS = 26_567_581
PCAP = 12  # L1D fill buffers per core on this core family; check fb_full
ROB = 224  # reorder-buffer entries (fused-domain uops) on Skylake-family cores
COUNTERS = ("cycles", "instructions", "stalls_l2_miss", "pending", "pending_cycles")


def load():
    hist = defaultdict(list)
    with (root / "exposure_hist.csv").open() as f:
        for r in csv.DictReader(f):
            if r["anchors"] == "16":
                hist[int(r["k"])].append(
                    (r["kind"], int(r["active"]), int(r["misses"]), int(r["batches"]))
                )
    ctrl = defaultdict(int)
    with (root / "anchor_exposure.csv").open() as f:
        for r in csv.DictReader(f):
            if r["anchors"] == "16":
                ctrl[int(r["k"])] += int(r["edge"]) - int(r["visit"])
    return hist, ctrl


def r(h, p):
    if h == 0:
        return 0.0
    lo, hi = max(1, math.floor(p)), max(1, math.ceil(p))
    a, b = math.ceil(h / lo), math.ceil(h / hi)
    return a if lo == hi else a + (b - a) * (p - lo) / (hi - lo)


def stalls(hist, ctrl, k, lam, B, P, w):
    s = lam * ctrl[k]
    for kind, d, h, n in hist[k]:
        hide = min(B, w * d) if kind == "steady" else 0.0
        s += n * max(0.0, lam * r(h, P) - hide)
    return s


def mean_sd(xs):
    m = sum(xs) / len(xs)
    sd = math.sqrt(sum((x - m) ** 2 for x in xs) / (len(xs) - 1)) if len(xs) > 1 else 0.0
    return m, sd


def summarise(c):
    out = {}
    for key in COUNTERS:
        out[key] = mean_sd(c[key])
    cyc, st = out["cycles"][0], out["stalls_l2_miss"][0]
    out["P"] = out["pending"][0] / out["pending_cycles"][0]
    out["w"] = (cyc - st) / VISITS
    out["ipc_w"] = out["instructions"][0] / (cyc - st)
    # uops per instruction from uops_issued.any if recorded, else 1.0
    upi = mean_sd(c["uops_issued"])[0] / out["instructions"][0] if "uops_issued" in c else 1.0
    # The next batch's loads can issue during emission only once they are inside the
    # reorder buffer, so the hideable lead is at most ROB uops of the current batch's tail:
    out["B_rob"] = ROB / (upi * out["ipc_w"])
    return out


BS = [x / 2 for x in range(0, 401)] + [float(x) for x in range(208, 2001, 8)] + [math.inf]  # cycles


def lam_for(hist, ctrl, k, B, s, target):
    """Stalls are nondecreasing in lam at fixed B: bisect lam in (0, 2000] cycles per round."""
    lo, hi = 0.0, 2000.0
    if stalls(hist, ctrl, k, hi, B, s["P"], s["w"]) < target:
        return None
    for _ in range(50):
        mid = (lo + hi) / 2
        if stalls(hist, ctrl, k, mid, B, s["P"], s["w"]) < target:
            lo = mid
        else:
            hi = mid
    return hi


def fit(hist, ctrl, s4, s8, sig=2.0):
    """All (lam, B) reproducing K = 4 and K = 8 walk stalls within 2 sigma (at least 0.1%).
    Returns (lam_lo, lam_hi, B) triples: for each B, the lam interval both builds allow."""
    ok = []
    for B in BS:
        iv = []
        for k, s in ((4, s4), (8, s8)):
            m, sd = s["stalls_l2_miss"]
            tol = max(sig * sd, 1e-3 * m)
            lo, hi = lam_for(hist, ctrl, k, B, s, m - tol), lam_for(hist, ctrl, k, B, s, m + tol)
            if lo is None:
                break
            iv.append((lo, hi if hi is not None else 2000.0))
        else:
            lo, hi = max(iv[0][0], iv[1][0]), min(iv[0][1], iv[1][1])
            if lo <= hi:
                ok.append((lo, hi, B))
    return ok


def fit_rob(hist, ctrl, s4, s8, sig=2.0):
    """B fixed by the reorder buffer for each build; one free lam, two equations."""
    iv = []
    for k, s in ((4, s4), (8, s8)):
        m, sd = s["stalls_l2_miss"]
        tol = max(sig * sd, 1e-3 * m)
        lo = lam_for(hist, ctrl, k, s["B_rob"], s, m - tol)
        hi = lam_for(hist, ctrl, k, s["B_rob"], s, m + tol)
        if lo is None:
            return None
        iv.append((lo, hi if hi is not None else 2000.0))
    lo, hi = max(iv[0][0], iv[1][0]), min(iv[0][1], iv[1][1])
    return (lo, hi) if lo <= hi else None


def predict(hist, ctrl, s4, s8, i16, feasible):
    """Interval for walk stalls and cycles at K = 16, before timing it."""
    p_lo = s8["P"]
    p_hi = min(PCAP, s8["P"] * max(1.0, s8["P"] / s4["P"]))
    ipcs = (s4["ipc_w"], s8["ipc_w"])
    w_lo, w_hi = i16 / max(ipcs), i16 / min(ipcs)
    w16 = (w_lo / VISITS, w_hi / VISITS)
    S = [
        stalls(hist, ctrl, 16, lam, B, P, w)
        for lo, hi, B in feasible
        for lam in (lo, hi)
        for P in (p_lo, p_hi)
        for w in w16
    ]
    return (min(S), max(S)), (w_lo + min(S), w_hi + max(S)), (p_lo, p_hi)


def verdict(pred_c, c8, c16, sd8, sd16):
    """Failure rule F2: measured C16 - C8 outside the predicted interval widened by 2 sigma."""
    lo, hi = pred_c[0] - c8, pred_c[1] - c8
    noise = 2 * math.hypot(sd8, sd16)
    d = c16 - c8
    if d < lo - noise or d > hi + noise:
        return "FAIL (model)", d, (lo, hi), noise
    return "PASS", d, (lo, hi), noise


def synthetic(hist, ctrl, lam, B, P, w, ipc=3.0, jitter=0.0):
    out = {}
    for k in (4, 8, 16):
        s = stalls(hist, ctrl, k, lam, ROB / ipc if B is None else B, P[k], w[k])
        work = w[k] * VISITS
        cyc = work + s
        pend_cycles = 0.25 * cyc
        out[str(k)] = {
            "cycles": [cyc * (1 + jitter), cyc * (1 - jitter)],
            "instructions": [work * ipc] * 2,
            "stalls_l2_miss": [s * (1 + jitter), s * (1 - jitter)],
            "pending": [P[k] * pend_cycles] * 2,
            "pending_cycles": [pend_cycles] * 2,
        }
    return out


def run(hist, ctrl, data, i16_ratio, label):
    s4, s8 = summarise(data["4"]), summarise(data["8"])
    i16 = s8["instructions"][0] * i16_ratio
    feas = fit(hist, ctrl, s4, s8)
    print(
        f"[{label}] P4 {s4['P']:.2f} P8 {s8['P']:.2f} w4 {s4['w']:.2f} w8 {s8['w']:.2f}"
        f" feasible (lam,B) {len(feas)}",
        end="",
    )
    if not feas:
        print(" -> F1 (free B): no (lam, B) reproduces K=4 and K=8 stalls")
        feas = None
    else:
        print(
            f" lam {min(f[0] for f in feas):.1f}..{max(f[1] for f in feas):.1f}"
            f" B {min(f[2] for f in feas)}..{max(f[2] for f in feas)}"
        )
    c8 = s8["cycles"][0]
    pP = (s8["P"], min(PCAP, s8["P"] * max(1.0, s8["P"] / s4["P"])))
    pC = None
    if feas:
        pS, pC, pP = predict(hist, ctrl, s4, s8, i16, feas)
        print(
            f"  free B: predicted S16 {pS[0] / 1e6:.2f}..{pS[1] / 1e6:.2f}M  C16-C8 {(pC[0] - c8) / 1e6:+.2f}..{(pC[1] - c8) / 1e6:+.2f}M"
            f"  (P16 assumed {pP[0]:.2f}..{pP[1]:.2f})"
        )
    rob = fit_rob(hist, ctrl, s4, s8)
    if rob is None:
        print("  ROB-fixed B: F1, no single lam reproduces both builds")
    else:
        B16 = (min(s4["B_rob"], s8["B_rob"]), max(s4["B_rob"], s8["B_rob"]))

        def s16_at(P):
            return [
                stalls(hist, ctrl, 16, lam, B, P, w)
                for lam in rob
                for B in B16
                for w in (
                    i16 / max(s4["ipc_w"], s8["ipc_w"]) / VISITS,
                    i16 / min(s4["ipc_w"], s8["ipc_w"]) / VISITS,
                )
            ]

        print(
            f"  ROB-fixed B {B16[0]:.1f}..{B16[1]:.1f} cycles, lam {rob[0]:.2f}..{rob[1]:.2f}; S16-S8 by P16:",
            ", ".join(
                f"{P:g}: {(min(s16_at(P)) - s8['stalls_l2_miss'][0]) / 1e6:+.2f}..{(max(s16_at(P)) - s8['stalls_l2_miss'][0]) / 1e6:+.2f}M"
                for P in (pP[0], (pP[0] + pP[1]) / 2, pP[1])
            ),
        )
    if rob is not None:
        # Break-even overlap at 16: predicted walk cycles at 16 equal measured cycles at 8.
        lam, B = sum(rob) / 2, s8["B_rob"]
        w16c = i16 / s8["ipc_w"]

        def gap(P):
            return w16c + stalls(hist, ctrl, 16, lam, B, P, w16c / VISITS) - c8

        lo, hi = 1.0, float(PCAP)
        if gap(hi) > 0:
            print(f"  break-even P16: none up to {PCAP} (sixteen cannot beat eight on this model)")
        elif gap(lo) <= 0:
            print("  break-even P16: sixteen beats eight at any overlap")
        else:
            for _ in range(60):
                mid = (lo + hi) / 2
                lo, hi = (mid, hi) if gap(mid) > 0 else (lo, mid)
            print(
                f"  break-even P16 = {hi:.2f} (measured P8 {s8['P']:.2f}): sixteen wins only if its observed overlap exceeds this"
            )
    if "16" in data:
        s16 = summarise(data["16"])
        if rob is not None:
            S = s16_at(s16["P"])
            m, sd = s16["stalls_l2_miss"]
            ok = min(S) - 2 * sd <= m <= max(S) + 2 * sd
            print(
                f"  conditional on measured P16 {s16['P']:.2f}: predicted S16 {min(S) / 1e6:.2f}..{max(S) / 1e6:.2f}M,"
                f" measured {m / 1e6:.2f}M -> {'PASS' if ok else 'FAIL (model, F2-ROB)'}"
            )
        if pC is None:
            return None
        v = verdict(pC, c8, s16["cycles"][0], s8["cycles"][1], s16["cycles"][1])
        print(
            f"  free B: measured C16-C8 {v[1] / 1e6:+.2f}M, noise 2 sigma {v[3] / 1e6:.2f}M -> {v[0]}"
            f"; measured P16 {s16['P']:.2f}"
            + (
                ""
                if pP[0] - 1e-9 <= s16["P"] <= pP[1] + 1e-9
                else " OUTSIDE assumed P bracket (F3)"
            )
        )
    return pC


def main():
    hist, ctrl = load()
    if len(sys.argv) > 1:
        cfg = json.loads(Path(sys.argv[1]).read_text())
        run(hist, ctrl, cfg["builds"], cfg["i16_over_i8_callgrind"], sys.argv[1])
        return
    # Self-test 1: identifiable. Truth lam 60, B 150, overlap rising with K.
    P = {4: 3.0, 8: 4.5, 16: 5.5}
    w = {4: 10.0, 8: 10.2, 16: 10.2}
    run(hist, ctrl, synthetic(hist, ctrl, 60.0, 150.0, P, w), 1.0, "synthetic B=150")
    # Self-test 2: overlap cap saturated at both 4 and 8 (B large): B unidentified.
    run(hist, ctrl, synthetic(hist, ctrl, 60.0, math.inf, P, w), 1.0, "synthetic B=inf")
    # Self-test 3: the hardware obeys the ROB cap; B then needs no fitting.
    run(hist, ctrl, synthetic(hist, ctrl, 60.0, None, P, w), 1.0, "synthetic B=ROB")
    # Self-test 4: data the round model cannot produce (stalls fall 4->8 but rise per round).
    bad = synthetic(hist, ctrl, 60.0, 150.0, P, w)
    bad["8"]["stalls_l2_miss"] = [x * 1.6 for x in bad["8"]["stalls_l2_miss"]]
    run(hist, ctrl, bad, 1.0, "synthetic inconsistent")


if __name__ == "__main__":
    main()
