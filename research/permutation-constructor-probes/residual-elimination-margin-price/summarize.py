#!/usr/bin/env python3
"""Summarise data/margin.tsv under the frozen rule in registration.md. Usage: summarize.py data/margin.tsv"""
import statistics
import sys

ARMS = ["limit_0", "limit_1", "limit_2", "limit_3", "limit_16_prod"]
counts = {}
raw = {a: [] for a in ARMS}
for line in open(sys.argv[1]):
    f = line.rstrip("\n").split("\t")
    if f[0] == "counts" and f[1] in ("all", "held"):
        counts[(f[1], f[2])] = dict(
            zip(["n", "m", "strips", "steps", "bands", "lit", "long", "spell", "dict"], map(int, f[3:]))
        )
    elif f[0] == "raw" and f[1] != "repeat":
        raw[f[2]].append([int(x) for x in f[3:]])

print("validity (C+E max/min over repeats; VALID <= 1.25)")
med = {}
for a in ARMS:
    tot = [r[4] for r in raw[a]]
    spread = max(tot) / min(tot)
    med[a] = [statistics.median(r[i] for r in raw[a]) / 1e6 for i in range(5)]
    print(f"  {a:<14} spread {spread:.3f} {'VALID' if spread <= 1.25 else 'VOID'}"
          f"  median ms A6a {med[a][0]:.1f} A6b {med[a][1]:.1f} A6c {med[a][2]:.1f} A7 {med[a][3]:.1f} C+E {med[a][4]:.1f}")

print("\nper-margin exchange rates (all 233 Open blocks; medians per phase)")
print("margin  d_codes   d_strips  d_steps  steps/strip steps/code  dA6a  dA6b  dA6c  dA7  dCE(ms)"
      "  e(ns/code) w(ns/code)  X=e/w  step_ns  bar_step_ns  F")
for hi, lo in [("limit_16_prod", "limit_3"), ("limit_3", "limit_2"), ("limit_2", "limit_1"), ("limit_1", "limit_0")]:
    c_hi, c_lo = counts[("all", hi)], counts[("all", lo)]
    dm = c_hi["m"] - c_lo["m"]
    ds = c_lo["strips"] - c_hi["strips"]
    dst = c_lo["steps"] - c_hi["steps"]
    d = [med[lo][i] - med[hi][i] for i in range(5)]
    e = (d[0] + d[1] + d[2]) * 1e6 / dm
    w = -d[3] * 1e6 / dm
    x = e / w if w > 0 else float("inf")
    step_ns = d[1] * 1e6 / dst
    # per-step price at which the margin breaks even, crediting A6a, A6c and A7 savings
    bar = -(d[0] + d[2] + d[3]) * 1e6 / dst
    f = step_ns / bar if bar > 0 else float("inf")
    name = f"{hi.split('_')[1]}->{lo.split('_')[1]}"
    print(f"{name:<7} {dm:>9} {ds:>9} {dst:>9} {ds and dst / ds:>10.3f} {dst / dm:>10.3f}"
          f" {d[0]:>+5.1f} {d[1]:>+6.1f} {d[2]:>+5.1f} {d[3]:>+5.1f} {d[4]:>+7.1f}"
          f" {e:>10.2f} {w:>10.2f} {x:>6.2f} {step_ns:>8.2f} {bar:>11.2f} {f:>5.2f}")

print("\nheld-out 116 counts (Open blocks [117..233))")
for a in ARMS:
    c = counts[("held", a)]
    print(f"  {a:<14} m {c['m']:>9} strips {c['strips']:>8} steps {c['steps']:>9} spelling_bytes {c['spell']:>10}")
c1, c0 = counts[("held", "limit_1")], counts[("held", "limit_0")]
print(f"  width-1 margin held-out: codes removed {c1['m'] - c0['m']}, steps added {c0['steps'] - c1['steps']},"
      f" steps/strip {(c0['steps'] - c1['steps']) / (c0['strips'] - c1['strips']):.3f}")

hi, lo = "limit_1", "limit_0"
d = [med[lo][i] - med[hi][i] for i in range(5)]
dm = counts[("all", hi)]["m"] - counts[("all", lo)]["m"]
x = (d[0] + d[1] + d[2]) / -d[3]
valid = all(max(r[4] for r in raw[a]) / min(r[4] for r in raw[a]) <= 1.25 for a in ("limit_1", "limit_0", "limit_2"))
dce21 = med["limit_1"][4] - med["limit_2"][4]
if not valid:
    verdict = "VOID cells; apply counts-only rule"
elif d[4] <= 0 or dce21 <= 0:
    verdict = "OPEN"
elif x >= 2:
    verdict = "CLOSED"
else:
    verdict = "MARGINAL"
print(f"\nfrozen rule, margin 1->0: dCE {d[4]:+.1f} ms, dCE(2->1) {dce21:+.1f} ms, X {x:.2f} -> {verdict}")
