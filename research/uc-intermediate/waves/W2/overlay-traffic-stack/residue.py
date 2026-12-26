"""What is left in the worker set after the best worker-lived overlay stack (A2+O1+O2+O3+O4), per block: the
wiring-stage live set that no disjoint-lifetime overlay can remove (queue + links/arena extent + bands + spill), the
Buffer-lived tape and dictionary, and the blocks that still miss the 2 MiB share.  E0 counts from the params tables.
Usage: python3 -B residue.py > out/residue.txt"""
import model as M
from ledger import sizes, ws, OUT_KIB, L3

BEST = ["flat", "strip", "lit", "syms"]
for sset in ("x1", "distinct"):
    P = M.rd(M.PARAMS[sset])
    rows = []
    for p in P:
        a, t, d, _ = ws(p, BEST)
        edges = max(d["edges_need_b"], 0) / 1024
        a_ws, _, _, _ = ws(p, BEST)
        rows.append(dict(ord=p["ord"], ws=a, fit=a + OUT_KIB < L3, q=d["q_alloc"], edges=a - (d["spill"] + d["bands"] +
                    d["inline16"] + d["lens"] + d["spell"] + d["q_alloc"] + d["tape_res"]), bands=d["bands"],
                    tape=d["tape_res"], dict=d["inline16"] + d["lens"] + d["spell"], m=p["m"], ns=p["ns"]))
    for lab, sel in (("all", rows), ("fit", [r for r in rows if r["fit"]]), ("miss", [r for r in rows if not r["fit"]])):
        if not sel:
            print(f"{sset}\t{lab}\t0 blocks"); continue
        mean = lambda k: sum(r[k] for r in sel) / len(sel)
        print(f"{sset}\t{lab}\t{len(sel)} blocks\tWS {mean('ws'):.1f}\tqueue {mean('q'):.1f}\tedges(+moved) {mean('edges'):.1f}"
              f"\tbands {mean('bands'):.1f}\ttape {mean('tape'):.1f}\tdict {mean('dict'):.1f}\tm {mean('m'):.0f}\tns {mean('ns'):.0f}")
    miss = sorted((r for r in rows if not r["fit"]), key=lambda r: -r["ws"])
    print(f"{sset}\tnon-fitting ords (WS KiB): " + " ".join(f"{r['ord']}:{r['ws']:.0f}" for r in miss[:40]))
