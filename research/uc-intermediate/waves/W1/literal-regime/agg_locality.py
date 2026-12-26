"""Aggregate locality_train.jsonl (TRAIN, 117 x1 blocks). Prints the tables used in literal-regime.md."""
import json
import sys

import numpy as np

f = sys.argv[1] if len(sys.argv) > 1 else "locality_train.jsonl"
R = [json.loads(l) for l in open(f)]
R.sort(key=lambda r: r["id"])
n = len(R)
m = sum(r["m"] for r in R)
cls = np.sum([r["cls"] for r in R], axis=0)
print(f"blocks {n}  m {m:,}  classes lit-w1 {cls[0]:,} ({cls[0]/m:.4f})  lit-w>=2 {cls[1]:,} ({cls[1]/m:.4f})  "
      f"non-literal {cls[2]:,} ({cls[2]/m:.4f})")
names = ["lit w=1", "lit w>=2", "non-literal"]
A = np.sum([r["chase"] for r in R], axis=0)
Bm = np.sum([r["compose"] for r in R], axis=0)
print("\nA. chase hop line locality (LRU 32 KiB / 256 KiB, Open 12-lane 96-anchor order), by visited row class")
print("| class | hops | L1 | L2 | L2 miss |")
print("|---|---:|---:|---:|---:|")
for i in range(3):
    t = A[i].sum()
    print(f"| {names[i]} | {t:,} | {A[i,0]/t:.3f} | {A[i,1]/t:.3f} | {A[i,2]/t:.3f} |")
t = A.sum()
print(f"| all | {t:,} | {A[:,0].sum()/t:.3f} | {A[:,1].sum()/t:.3f} | {A[:,2].sum()/t:.3f} |")
print("\nB. composition gather locality (links[y] in wiring order a=L[y], D(y)), by y class, J rows only")
print("| y class | gathers | L1 | L2 | L2 miss |")
print("|---|---:|---:|---:|---:|")
for i in range(2):
    t = Bm[i].sum()
    print(f"| {names[i]} | {t:,} | {Bm[i,0]/t:.3f} | {Bm[i,1]/t:.3f} | {Bm[i,2]/t:.3f} |")
t = Bm.sum()
print(f"| all | {t:,} | {Bm[:,0].sum()/t:.3f} | {Bm[:,1].sum()/t:.3f} | {Bm[:,2].sum()/t:.3f} |")
J = sum(r["J_rows"] for r in R)
dead = np.sum([r["dead"] for r in R], axis=0)
Jip = sum(r["J_inplace"] for r in R)
deadip = np.sum([r["dead_inplace"] for r in R], axis=0)
Js = sum(r["J_short"] for r in R)
dead2 = np.sum([r["dead_with_short"] for r in R], axis=0)
lit = cls[0] + cls[1]
print("\nC/E/F. K=2 skip-wiring with width-1 runs included (W0 = 1), walk parity from p")
print("| variant | J rows | J / m | dead lit-w1 | dead lit-w>=2 | dead | dead / m | dead / literal |")
print("|---|---:|---:|---:|---:|---:|---:|---:|")
for lab, j, d in (("two-phase (all J)", J, dead), ("in-place, increasing D", Jip, deadip), ("two-phase + short-word x", J + Js, dead2)):
    print(f"| {lab} | {j:,} | {j/m:.4f} | {d[0]:,} | {d[1]:,} | {d.sum():,} | {d.sum()/m:.4f} | {d.sum()/lit:.4f} |")
bp = [r["bigram_pairs"] for r in R]
br = [r["bigram_runs"] for r in R]
print(f"\nD. bigram pieces (J sources, wiring order): pairs sum {sum(bp):,} mean {np.mean(bp):.1f} max {max(bp)}; "
      f"runs sum {sum(br):,}; runs == pairs on {sum(1 for a, b in zip(bp, br) if a == b)}/{n} blocks")
Ga = np.sum([r["gather_inplace_all"] for r in R], axis=0)
Gj = np.sum([r["gather_inplace_J"] for r in R], axis=0)
print("\nG. in-place sweep gathers (increasing D of x), by y class: all literal sources / J writers only")
print("| set | y class | gathers | L1 | L2 | L2 miss |")
print("|---|---|---:|---:|---:|---:|")
for lab, G in (("all literal x", Ga), ("J writers", Gj)):
    for i in range(3):
        t = G[i].sum()
        if t:
            print(f"| {lab} | {names[i]} | {t:,} | {G[i,0]/t:.3f} | {G[i,1]/t:.3f} | {G[i,2]/t:.3f} |")
    t = G.sum()
    print(f"| {lab} | all | {t:,} | {G[:,0].sum()/t:.3f} | {G[:,1].sum()/t:.3f} | {G[:,2].sum()/t:.3f} |")
pi = [r["pairs_inplace"] for r in R]
print(f"in-place bigram codes: sum {sum(pi):,} mean {np.mean(pi):.1f} max {max(pi)}")
Jw = sum(r["J_inplace_w2"] for r in R)
dw = np.sum([r["dead_inplace_w2"] for r in R], axis=0)
print(f"in-place W0=2: J {Jw:,} ({Jw/m:.4f}) dead {dw.sum():,} ({dw.sum()/m:.4f} of m)")
al = sum(r["anchors_literal"] for r in R)
print(f"literal anchors {al:,} of {96*n:,}")
ms = np.array([r["m"] for r in R])
bits = np.ceil(np.log2(ms)).astype(int)
stop = np.where(bits <= 17, 32767, 16383)
print(f"m: mean {ms.mean():.0f} max {ms.max()} ; bits 17 on {int((bits<=17).sum())} blocks, 18 on {int((bits==18).sum())}")
per = [(r["id"], r["m"], r["dead_inplace"], r["J_inplace"]) for r in R]
fr = np.array([sum(d)/mm for _, mm, d, _ in per])
print(f"in-place dead/m per block: min {fr.min():.4f} p10 {np.percentile(fr,10):.4f} median {np.median(fr):.4f} max {fr.max():.4f}")
x1 = 26_567_581 / m
print(f"\nscale TRAIN -> x1 (233 blocks) by m: x{x1:.4f}")
print(f"x1-scaled: literal {lit*x1:,.0f}; J two-phase {J*x1:,.0f}; dead two-phase {dead.sum()*x1:,.0f}; "
      f"J in-place {Jip*x1:,.0f}; dead in-place {deadip.sum()*x1:,.0f}; dead +short {dead2.sum()*x1:,.0f}")
json.dump(dict(blocks=n, m=int(m), cls=cls.tolist(), chase=A.tolist(), compose=Bm.tolist(), J=int(J), dead=dead.tolist(),
               J_inplace=int(Jip), dead_inplace=deadip.tolist(), J_short=int(Js), dead_short=dead2.tolist(),
               bigram_pairs=int(sum(bp)), bigram_pairs_max=int(max(bp)), x1_scale=x1,
               gather_inplace_all=Ga.tolist(), gather_inplace_J=Gj.tolist(), pairs_inplace=int(sum(pi)),
               pairs_inplace_max=int(max(pi)), J_inplace_w2=int(Jw), dead_inplace_w2=dw.tolist()),
          open(f.replace(".jsonl", "_summary.json"), "w"), indent=1)
