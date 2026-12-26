"""Interval-graph floor of the worker-lived working set (E0, exact per-block counts): with disjoint-lifetime overlays
and no other change, no layout can hold fewer worker-lived bytes than the most bytes simultaneously live at any stage.
Stages and lifetimes are map/open-route.md s2 (H Huffman, BM bitmaps, F front, C1 strips copy, C2 arena build, C3
elimination, C5 seal, W wiring, E edited_length, R chase).  The Buffer-lived page tape and dictionary are added as in
the frozen WS (they are not worker-lived and cannot be overlaid onto worker lines).
  hazard  : the Huffman symbols die after the front (R1's re-decode covers late refusals)
  strict  : the symbols stay live until the plan returns (contiguous.rs:178 re-reads them on any R0 refusal)
Usage: python3 -B floor.py > out/floor.txt"""
import model as M
from ledger import sizes, ws, OUT_KIB, L3

K = 1024.0


def floor(p, d, syms_live_all, qkey, qt=False):
    q = 0.0 if qt else d[qkey]
    links = d["links_b"] / K
    arena = d["arena_b"] / K
    S = d["syms"]
    keep = S if syms_live_all else 0.0
    st = {
        "H": S + 22.0,
        "BM": S + d["litone"],
        "F": S + d["litone"] + q + d["strips"] + d["spill"],
        "C1": q + 2 * d["strips"] + d["spill"] + keep,
        "C3": q + arena + d["flat"] + d["spill"] + keep,
        "C5": q + arena + d["flat"] + d["bands"] + d["spill"] + keep,
        "W": q + d["bands"] + links + d["spill"] + keep,
        "R": links + keep,
    }
    peak = max(st, key=st.get)
    buf_key = ("tape_res" if qkey == "q_alloc" else "tape_w")
    if qt:
        buf = max(d[qkey], d[buf_key])
    else:
        buf = d[buf_key]
    buf += d["inline16"] + d["lens"] + d["spell"]
    return st[peak] + buf, peak


if __name__ == "__main__":
    for sset in ("x1", "distinct"):
        P = M.rd(M.PARAMS[sset])
        print(f"## {sset}: {len(P)} blocks")
        print("variant\tbasis\tfloor WS mean KiB\tfit (WS + 878.9 < 2048)\tbinding stage counts\tOpen WS mean\tbest stack WS mean")
        for qt in (False, True):
            for strict in (False, True):
                for basis, qkey in (("alloc", "q_alloc"), ("touched", "q_touch")):
                    vals, peaks = [], {}
                    for p in P:
                        d = sizes(p)
                        v, pk = floor(p, d, strict, qkey, qt)
                        vals.append(v); peaks[pk] = peaks.get(pk, 0) + 1
                    fit = sum(1 for v in vals if v + OUT_KIB < L3)
                    fl = ["flat", "strip", "lit", "lut"] + ([] if strict else ["syms"]) + (["qt"] if qt else [])
                    o = [ws(p, ["lutws"]) for p in P]
                    b = [ws(p, ["lutws"] + fl) for p in P]
                    i = 0 if basis == "alloc" else 1
                    print(f"{'QT ' if qt else ''}{'strict' if strict else 'hazard'}\t{basis}\t{sum(vals)/len(vals):.1f}\t"
                          f"{fit}/{len(P)}\t{peaks}\t{sum(x[i] for x in o)/len(o):.1f}\t{sum(x[i] for x in b)/len(b):.1f}")
