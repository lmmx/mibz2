#!/usr/bin/env python3
"""Recompute every number in this record from files on master and apply the frozen rules.

Run from the repository root: `python3 -I research/synthesis/walk-oracle-exchange-rate/check.py`.
Standard library only. Prints report.txt's content; `--check` compares it with report.txt.
"""

import csv
import os
import sys

ROOT = os.getcwd()
HERE = "research/synthesis/walk-oracle-exchange-rate"


def path(p):
    return os.path.join(ROOT, p)


def tsv(p):
    with open(path(p)) as f:
        return list(csv.DictReader((l for l in f if not l.startswith("#")), delimiter="\t"))


def located(p, needle):
    """Each constant quoted from prose must appear verbatim in its source."""
    with open(path(p)) as f:
        text = f.read()
    if needle not in text:
        raise SystemExit(f"NOT LOCATED: {needle!r} in {p}")
    return needle


out = []


def say(s=""):
    out.append(s)


# --- inputs -----------------------------------------------------------------------------------
comp = {r["arm"]: r for r in tsv("research/composition-probes/oracle-crossing-composition/findings.tsv")}
nocopy = {r["arm"]: r for r in tsv("research/composition-probes/oracle-crossing-composition/nocopy/findings.tsv")}

IC = "research/synthesis/interval-cut-consumer-i9/README.md"
for needle in [
    "| Summed worker walk $E$ (932 blocks) | 503.89 ms | 376.77 ms |",
    "| Edge scratch copy (replay artefact) | 35.32 ms | 9.83 ms |",
    "| Wall, 10 threads | 152.99 ms | 151.27 ms |",
    "The median paired wall difference is 1.28 ms",
    "$C_0$ = **660.9 µs per block**",
]:
    located(IC, needle)
ic = dict(E_A=503.89, E_B=376.77, copy_A=35.32, copy_B=9.83, wall_A=152.99, wall_B=151.27, wall_paired=1.28, C0_us=660.9, blocks=932)

m = {"L": 0, "D": 0}
nblk = {"L": 0, "D": 0}
for f in ["heldout", "train"]:
    for r in tsv(f"research/synthesis/interval-cut-emitter-consumer/data/consumer-{f}.tsv"):
        c = "L" if r["column"] == "L" else "D"
        m[c] += int(r["m"])
        nblk[c] += 1
assert nblk["L"] == 233 and nblk["D"] == 233, nblk
N = 4 * m["L"]
N_D = 4 * m["D"]
dN = N - N_D
assert 4 * N == int(nocopy["SCM"]["edge_copy_bytes"]), (N, nocopy["SCM"]["edge_copy_bytes"])
assert N_D < N

GATHER = "docs/journal/2026-11-24-algorithm-level/computational-permutation-structure/results.md"
located(GATHER, "**4.9–5.8 ns per row**")
located(GATHER, "costs 4.9 ns per visit")
gather_lo, gather_hi, gather_visit = 4.9, 5.8, 4.9

CF = "research/synthesis/clock-fibre-wavefront/README.md"
CFD = "frontier/deltas/2026-12-08-grothendieckian-synthesis--clock-fibre-wavefront.md"
located(CFD, "6,707,182 piece visits")
located(CFD, "1,508,470 non-sequential run-record lines")
located(CFD, "8,244,961 stable-partition appends")
located(CFD, "10,417,084 word bytes")
located(CFD, "Δ = 9,742,899")
cf = dict(pieces=6707182, jumps=1508470, appends=8244961, word_bytes=10417084, delta=9742899)

# --- 1. exchange rates ---------------------------------------------------------------------------
say("# walk-oracle-exchange-rate: report")
say()
say(f"steps: N = 4 x {m['L']:,} = {N:,} Open walk steps on Wikidata x4 (= edge_copy_bytes / 4, checked)")
say(f"residual steps: N_D = 4 x {m['D']:,} = {N_D:,}; removed dN = {dN:,} ({dN / N:.1%} of N)")
say()

f = lambda r, k: float(r[k])
cells = []
# (name, E_open, E_new, copy_open, copy_new, wall_open, wall_new, steps, kind)
cells.append(("SCa vs SC (composition run)", f(comp["SC"], "summed_walk_ms"), f(comp["SCa"], "summed_walk_ms"),
              f(comp["SC"], "summed_edge_copy_ms"), f(comp["SCa"], "summed_edge_copy_ms"),
              f(comp["SC"], "median_wall_ms"), f(comp["SCa"], "median_wall_ms"), N, "de-chained"))
cells.append(("SCMa0 vs SCM (copy-free run)", f(nocopy["SCM"], "summed_walk_ms"), f(nocopy["SCMa0"], "summed_walk_ms"),
              f(nocopy["SCM"], "summed_edge_copy_ms"), f(nocopy["SCMa0"], "summed_edge_copy_ms"),
              f(nocopy["SCM"], "median_wall_ms"), f(nocopy["SCMa0"], "median_wall_ms"), N, "de-chained"))
cells.append(("residual vs Open table (i9 consumer)", ic["E_A"], ic["E_B"], ic["copy_A"], ic["copy_B"],
              ic["wall_A"], ic["wall_B"], dN, "removed"))

say("## 1. Exchange rates (ns per step; share of the same run's Open walk visit)")
say()
say("| cell | Open walk ns/step s | saving ms | steps | rate ns | rate / s | with copy: rate ns | / s |")
say("|---|---:|---:|---:|---:|---:|---:|---:|")
rates = {}
for name, Eo, En, co, cn, wo, wn, steps, kind in cells:
    s = Eo * 1e6 / N
    r = (Eo - En) * 1e6 / steps
    rc = ((Eo + co) - (En + cn)) * 1e6 / steps
    sc = (Eo + co) * 1e6 / N
    rates[name] = (r, r / s, rc, rc / sc, s)
    say(f"| {name} ({kind}) | {s:.3f} | {Eo - En:.2f} | {steps:,} | {r:.3f} | {r / s:.3f} | {rc:.3f} | {rc / sc:.3f} |")
norm = [v[1] for v in rates.values()]
ratio = max(norm) / min(norm)
v1 = "ONE-RATE" if ratio <= 1.5 else "NO-COMMON-RATE"
say()
say(f"normalised walk-only rates: max/min = {ratio:.3f} -> **{v1}** (rule: <= 1.5)")
say()

# --- 2. cross-prediction ---------------------------------------------------------------------------
say("## 2. Cross-prediction of the residual table's saving from supplied-code de-chaining")
say()
meas = ic["E_A"] - ic["E_B"]
lam_a = rates[cells[0][0]][0]
lam_a0 = rates[cells[1][0]][0]
pa = lam_a * dN / 1e6
pa0 = lam_a0 * dN / 1e6
# scale each by the run's own step cost (host state differs between runs)
s_ic = ic["E_A"] * 1e6 / N
pa_n = rates[cells[0][0]][1] * s_ic * dN / 1e6
pa0_n = rates[cells[1][0]][1] * s_ic * dN / 1e6
say(f"measured residual saving: {meas:.2f} ms summed walk")
say(f"predicted, absolute rates: SCa {pa:.2f} ms, SCMa0 {pa0:.2f} ms")
say(f"predicted, normalised rates x residual run's s ({s_ic:.3f} ns): SCa {pa_n:.2f} ms, SCMa0 {pa0_n:.2f} ms")
if v1 == "ONE-RATE":
    lo, hi = min(pa, pa0), max(pa, pa0)
    ok = (lo <= meas <= hi) or any(abs(meas - p) / p <= 0.25 for p in (pa, pa0))
    v2 = "PREDICTS" if ok else "DOES-NOT-PREDICT"
    errs = ", ".join(f"{(meas - p) / p:+.1%}" for p in (pa, pa0))
    say(f"error of measurement against each prediction: {errs} -> **{v2}** (rule: within +-25% of either, or between)")
else:
    v2 = "not applied"
say()

# --- 3. satisfaction ------------------------------------------------------------------------------
say("## 3. Which acquisition currency can pay the rate")
say()
r_max = max(norm)
say(f"r_max = {r_max:.3f} of a walk visit per removed step (largest walk-only normalised rate)")
say()
say("| currency (same-host ratio to a four-lane walk visit) | c visits/item | verdict | max items per removed step |")
say("|---|---:|---|---:|")
C0_ns = ic["C0_us"] * 1e3 / (N / 4 / 233)  # per kept row of Open's construction, i9, same run as s_ic
cur = [
    ("dependent walk visit (Open's own)", 1.0),
    (f"independent gather round (VM, {gather_lo}-{gather_hi} ns vs {gather_visit} ns/visit): low", gather_lo / gather_visit),
    ("independent gather round: high", gather_hi / gather_visit),
    (f"Open's construction per kept row (i9, C0 {ic['C0_us']} us / {N // 4 // 233:,} rows = {C0_ns:.2f} ns vs s {s_ic:.3f})", C0_ns / s_ic),
]
v3 = {}
for nm, c in cur:
    adm = "ITEM-ADMISSIBLE" if c <= r_max else "SUB-ITEM ONLY"
    v3[nm] = adm
    say(f"| {nm} | {c:.3f} | {adm} | {r_max / c:.3f} |")
say("| streamed pass item, stable-partition append, word byte (i9) | unpriced | UNPRICED | - |")
say()
# the clock-fibre wavefront's items, per displaced visit (held-out), as an additive acquisition
per = {k: cf[k] / cf["delta"] for k in ("pieces", "jumps", "appends", "word_bytes")}
say("clock-fibre wavefront items per removed (displaced) step, held-out:")
say(", ".join(f"{k} {v:.3f}" for k, v in per.items()))
jump_share = per["jumps"] * 1.0 / r_max
rest = r_max - per["jumps"] * 1.0
streamed = per["pieces"] + per["appends"] + per["word_bytes"]
say(f"jumps priced at one visit use {jump_share:.0%} of r_max; the remaining {rest:.3f} visit per removed step "
    f"must cover {streamed:.3f} streamed items: at most {rest / streamed:.3f} visit "
    f"({rest / streamed * s_ic:.2f} ns at the residual run's s) per streamed item, as an addition to Open's full construction")
say()

# --- 4. wall --------------------------------------------------------------------------------------
say("## 4. Wall conversion kappa = wall ms saved per summed (walk + copy) ms saved")
say()
kap = {}
for name, Eo, En, co, cn, wo, wn, steps, kind in cells:
    dsum = (Eo + co) - (En + cn)
    dw = wo - wn
    kap[name] = dw / dsum
    say(f"- {name}: wall {wo:.2f} -> {wn:.2f} ms (d {dw:.2f}), summed d {dsum:.2f} ms, kappa {dw / dsum:.4f}")
kp = ic["wall_paired"] / ((ic["E_A"] + ic["copy_A"]) - (ic["E_B"] + ic["copy_B"]))
say(f"- residual, paired median wall difference {ic['wall_paired']} ms: kappa {kp:.4f}")
ideal_min = min(kap[cells[0][0]], kap[cells[1][0]])
real = max(kap[cells[2][0]], kp)
v4 = "CONDITIONAL" if real < ideal_min / 4 else "UNCONDITIONAL"
say(f"real-scanning kappa (larger reading) {real:.4f} against ideal-scanning minimum {ideal_min:.4f} -> **{v4}** (rule: < 1/4)")
say()
say(f"verdicts: {v1}; {v2}; gathers and Open-rate items SUB-ITEM ONLY; wall {v4}")

text = "\n".join(out) + "\n"
if "--check" in sys.argv:
    with open(path(f"{HERE}/report.txt")) as fh:
        if fh.read() != text:
            raise SystemExit("report.txt differs")
    print("report.txt reproduced")
else:
    sys.stdout.write(text)
