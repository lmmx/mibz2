#!/usr/bin/env python3
"""Per-block attribution of the pool's decode excess to held output and concurrency.

Usage: attribute.py TIMELINE_RUN POOLTRACE_RUN POOL8_FIT_RUN POOL8_HELDOUT_RUN
Each argument is an extracted bundle directory containing raw_runs.jsonl. Reads only.
"""
import bisect
import json
import math
import random
import statistics
import sys

MIN_REF_NS = 50_000
BOOT = 2000
SEED = 20261208


def runs(path):
    with open(f"{path}/raw_runs.jsonl") as f:
        for line in f:
            r = json.loads(line)
            ch = r.get("child") or {}
            if ch.get("timeline"):
                yield r


def worker_blocks(timeline):
    """Per worker: list of dicts with job, start, end, ready, cpu decode, block."""
    out = []
    taken = {}
    for th in timeline:
        if th["name"] == "main":
            for t, kind, blk, _cpu, _rq in th["marks"]:
                if kind == "Taken":
                    taken[blk] = t
            continue
        cur = {}
        for t, kind, blk, cpu, _rq in th["marks"]:
            if kind == "JobGot":
                cur = {"block": blk, "job": t}
            elif kind == "DecodeStart":
                cur["start"], cur["cpu0"] = t, cpu
                cur.setdefault("job", t)
                cur["block"] = blk
            elif kind == "DecodeEnd":
                cur["end"], cur["cpu"] = t, cpu - cur["cpu0"]
            elif kind == "Ready":
                cur["ready"] = t
                cur["worker"] = th["name"]
                out.append(cur)
                cur = {}
    for b in out:
        b["taken"] = taken[b["block"]]
    return out


def reference(timeline_dir):
    per = {}
    for r in runs(timeline_dir):
        if r["child"]["arm"] != "Ca0nLt":
            continue
        for b in worker_blocks(r["child"]["timeline"]):
            per.setdefault(b["block"], []).append(b["cpu"])
    return {k: statistics.median(v) for k, v in per.items()}


def overlap_avg(intervals, lo, hi, weights=None):
    """Time-average over [lo, hi] of the summed weight of intervals overlapping it."""
    span = hi - lo
    if span <= 0:
        return 0.0
    s = 0.0
    for i, (a, b) in enumerate(intervals):
        o = min(b, hi) - max(a, lo)
        if o > 0:
            s += o * (weights[i] if weights else 1.0)
    return s / span


def features(blocks, ref):
    rows = []
    held = [(b["ready"], b["taken"]) for b in blocks]
    heldw = [ref.get(b["block"], 0) / 1e6 for b in blocks]  # ms of reference decode
    dec = [(b["start"], b["end"]) for b in blocks]
    huf = [(b["job"], b["start"]) for b in blocks]
    # delivery is in block order, so 'taken' rises with block number
    srt = sorted(range(len(blocks)), key=lambda i: blocks[i]["block"])
    takens = [blocks[i]["taken"] for i in srt]
    assert takens == sorted(takens)
    taken_of = {b["block"]: b["taken"] for b in blocks}
    for i, b in enumerate(blocks):
        rb = ref.get(b["block"])
        if rb is None:
            continue
        lo, hi = b["start"], b["end"]
        # candidates: anything whose interval can overlap; all intervals end by 'taken'
        k = bisect.bisect_right(takens, lo)
        idx = []
        miss = 0
        for p in range(k, len(srt)):
            j = srt[p]
            if blocks[j]["job"] < hi:
                if j != i:
                    idx.append(j)
                miss = 0
            else:
                miss += 1
                if miss > 256:
                    break
        F = overlap_avg([held[j] for j in idx], lo, hi)
        F0 = sum(1 for j in idx if held[j][0] <= lo < held[j][1])
        # head of line: every lower block already taken before this block finished decoding
        prev = taken_of.get(b["block"] - 1, 0)
        hol = max(0, hi - max(lo, prev)) / (hi - lo) if hi > lo else 0.0
        FW = overlap_avg([held[j] for j in idx], lo, hi, [heldw[j] for j in idx])
        A = overlap_avg([dec[j] for j in idx], lo, hi)
        H = overlap_avg([huf[j] for j in idx], lo, hi)
        rows.append({"block": b["block"], "cpu": b["cpu"], "ref": rb, "F": F, "F0": F0, "hol": hol, "FW": FW, "A": A, "H": H})
    return rows


def wls(X, y, w):
    """Weighted least squares via normal equations (small k)."""
    k = len(X[0])
    XtX = [[0.0] * k for _ in range(k)]
    Xty = [0.0] * k
    for xi, yi, wi in zip(X, y, w):
        for a in range(k):
            Xty[a] += wi * xi[a] * yi
            for c in range(k):
                XtX[a][c] += wi * xi[a] * xi[c]
    # Gaussian elimination
    M = [row[:] + [Xty[i]] for i, row in enumerate(XtX)]
    for c in range(k):
        p = max(range(c, k), key=lambda r: abs(M[r][c]))
        M[c], M[p] = M[p], M[c]
        for r in range(k):
            if r != c:
                f = M[r][c] / M[c][c]
                for cc in range(c, k + 1):
                    M[r][cc] -= f * M[c][cc]
    return [M[i][k] / M[i][i] for i in range(k)]


def corr(a, b):
    ma, mb = statistics.fmean(a), statistics.fmean(b)
    sa = math.sqrt(sum((x - ma) ** 2 for x in a))
    sb = math.sqrt(sum((x - mb) ** 2 for x in b))
    return sum((x - ma) * (y - mb) for x, y in zip(a, b)) / (sa * sb)


def design(rows, fkey):
    X = [[1.0, r[fkey], r["A"], r["H"]] for r in rows]
    y = [math.log(r["cpu"] / r["ref"]) for r in rows]
    w = [r["ref"] for r in rows]
    return X, y, w


def implied_ms(rounds, bF, fkey):
    out = []
    for workers, rows, _wall in rounds:
        s = sum(r["cpu"] * (1 - math.exp(-bF * r[fkey])) for r in rows)
        out.append(s / 1e6 / workers)
    return statistics.median(out)


def load(path, tag):
    rounds = []
    for r in runs(path):
        ch = r["child"]
        if not ch["arm"].startswith("P"):
            continue
        workers = 8 if ch["arm"].startswith("P8") else 9
        rounds.append((tag, ch["arm"], workers, r["round"], ch["timeline"], ch["wall"]))
    return rounds


def main():
    tl, ptrace, p8a, p8b = sys.argv[1:5]
    ref = reference(tl)
    fit_raw = load(ptrace, "pooltrace") + load(p8a, "pool8a")
    held_raw = load(p8b, "pool8b")
    excluded = 0

    def build(raw):
        nonlocal excluded
        out = []
        for tag, arm, workers, rnd, timeline, wall in raw:
            rows = features(worker_blocks(timeline), ref)
            keep = [r for r in rows if r["ref"] >= MIN_REF_NS]
            excluded += len(rows) - len(keep)
            out.append((workers, keep, wall, tag, arm, rnd))
        return out

    fit = build(fit_raw)
    held = build(held_raw)
    allfit = [r for rd in fit for r in rd[1]]
    report = {"blocks_fit": len(allfit), "rounds_fit": len(fit), "rounds_held": len(held), "excluded_small": excluded}
    for k in ("A", "H"):
        report[f"corr_F_{k}"] = corr([r["F"] for r in allfit], [r[k] for r in allfit])
        report[f"corr_FW_{k}"] = corr([r["FW"] for r in allfit], [r[k] for r in allfit])
    report["corr_A_H"] = corr([r["A"] for r in allfit], [r["H"] for r in allfit])

    rng = random.Random(SEED)
    for fkey in ("F", "FW"):
        X, y, w = design(allfit, fkey)
        beta = wls(X, y, w)
        boots = []
        for _ in range(BOOT):
            pick = [fit[rng.randrange(len(fit))] for _ in fit]
            rows = [r for rd in pick for r in rd[1]]
            Xb, yb, wb = design(rows, fkey)
            boots.append(wls(Xb, yb, wb))
        lo = [sorted(b[i] for b in boots)[int(0.025 * BOOT)] for i in range(4)]
        hi = [sorted(b[i] for b in boots)[int(0.975 * BOOT) - 1] for i in range(4)]
        hrounds = [(wk, rows, wall) for wk, rows, wall, *_ in held]
        d = implied_ms(hrounds, beta[1], fkey)
        dlo = implied_ms(hrounds, lo[1], fkey)
        dhi = implied_ms(hrounds, hi[1], fkey)
        # held-out prediction error (weighted RMS of log ratio)
        hrows = [r for _, rows, _ in hrounds for r in rows]
        Xh, yh, wh = design(hrows, fkey)
        pred = [sum(a * b for a, b in zip(xx, beta)) for xx in Xh]
        rms = math.sqrt(sum(wi * (p - yy) ** 2 for p, yy, wi in zip(pred, yh, wh)) / sum(wh))
        base = sum(wi * yy for yy, wi in zip(yh, wh)) / sum(wh)
        rms0 = math.sqrt(sum(wi * (base - yy) ** 2 for yy, wi in zip(yh, wh)) / sum(wh))
        report[fkey] = {
            "beta[c,F,A,H]": beta, "lo": lo, "hi": hi,
            "heldout_delta_ms": [d, dlo, dhi],
            "heldout_rms_log": rms, "heldout_rms_log_mean_only": rms0,
        }

    # descriptive: excess per round, sums
    desc = []
    for wk, rows, wall, tag, arm, rnd in fit + held:
        cpu = sum(r["cpu"] for r in rows) / 1e6
        rf = sum(r["ref"] for r in rows) / 1e6
        F = sum(r["F"] * r["cpu"] for r in rows) / sum(r["cpu"] for r in rows)
        A = sum(r["A"] * r["cpu"] for r in rows) / sum(r["cpu"] for r in rows)
        H = sum(r["H"] * r["cpu"] for r in rows) / sum(r["cpu"] for r in rows)
        desc.append({"tag": tag, "arm": arm, "round": rnd, "wall_ms": wall * 1e3, "decode_core_ms": cpu, "ref_core_ms": rf, "F": F, "A": A, "H": H})
    report["rounds"] = desc
    # verdict
    F = report["F"]
    sep = max(abs(report["corr_F_A"]), abs(report["corr_F_H"]))
    if sep >= 0.8:
        verdict = "UNSEPARATED"
    elif F["lo"][1] > 0 and F["heldout_delta_ms"][0] >= 4:
        verdict = "WAIT-ACCOUNTS"
    elif max(F["heldout_delta_ms"][1:]) < 2:
        verdict = "WAIT-SMALL"
    else:
        verdict = "WAIT-UNRESOLVED"
    report["verdict"] = verdict
    json.dump(report, sys.stdout, indent=1)
    print()


if __name__ == "__main__":
    main()
