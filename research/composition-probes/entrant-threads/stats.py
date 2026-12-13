"""Frozen readout for PLAN.md: realisation rho_k and E/N ratios per round, order statistics of 12."""
import sys
from collections import defaultdict
R1, R2, R4 = 22574973, 11395655, 5840969  # model.txt
t = defaultdict(dict)
spins = defaultdict(list)
for line in open(sys.argv[1]):
    if line.startswith(("#", "round", "supplied")):
        continue
    f = line.split("\t")
    t[int(f[0])][f[2]] = int(f[3])
    spins[f[2]].append((int(f[4]), int(f[5])))
rounds = sorted(t)
assert len(rounds) == 12 and all(len(t[r]) == 4 for r in rounds)
def show(name, xs, lo=3, hi=10):
    s = sorted(xs)
    med = (s[5] + s[6]) / 2
    print(f"{name}: median {med:.4f}  3rd {s[lo-1]:.4f}  10th {s[hi-1]:.4f}  min {s[0]:.4f}  max {s[-1]:.4f}")
    return med, s
for a in ["N", "E1", "E2", "E4"]:
    v = sorted(t[r][a] for r in rounds)
    print(f"{a}: median {(v[5]+v[6])/2/1e6:.1f} ms  range {v[0]/1e6:.1f}-{v[-1]/1e6:.1f}")
m4, s4 = show("rho_4 = (E1/E4)/(R1/R4)", [t[r]["E1"] / t[r]["E4"] / (R1 / R4) for r in rounds])
m2, s2 = show("rho_2 = (E1/E2)/(R1/R2)", [t[r]["E1"] / t[r]["E2"] / (R1 / R2) for r in rounds])
show("speedup E1/E4", [t[r]["E1"] / t[r]["E4"] for r in rounds])
show("speedup E1/E2", [t[r]["E1"] / t[r]["E2"] for r in rounds])
e4n = show("E4/N", [t[r]["E4"] / t[r]["N"] for r in rounds])[1]
e1n = show("E1/N", [t[r]["E1"] / t[r]["N"] for r in rounds])[1]
v = "REALISED" if m4 >= 0.80 and s4[2] >= 0.70 else ("NOT REALISED" if m4 < 0.60 else "PARTIAL")
print("primary (k=4):", v)
for nm, s in [("E4/N", e4n), ("E1/N", e1n)]:
    print(f"secondary {nm}:", "FASTER" if s[9] < 1 else ("SLOWER" if s[2] > 1 else "TIED"))
for a in ["E2", "E4"]:
    w = sorted(x[0] for x in spins[a]); sp = sorted(x[1] for x in spins[a])
    print(f"{a} waits median {w[len(w)//2]} spins median {sp[len(sp)//2]}")
