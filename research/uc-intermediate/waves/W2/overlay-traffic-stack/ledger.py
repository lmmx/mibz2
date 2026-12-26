"""Per-structure lifetime ledger, per-block fits and the FROZEN MODEL.md s4 traffic credit for worker-lived overlay
stacks (W2 overlay-traffic-stack).  Extends waves/W1/compressed-permutations-residency/ws_ledger.py (same structure
list, same KiB formulas, same alloc/touched conventions; Open's TRAIN mean reproduces its 1,432.7 KiB).

Overlays (placements are exact byte offsets; see the md for lifetimes and obligations):
  flat  O1 FlatEdges     FlatSlice (put_bytes + 256) at edges byte (17 ns + 12) * 4 (+4 KiB if 5 ns < 1024), the end of
                         the largest arena the block could build; dead edges until wiring
  strip O2 StripsDirect  strips written by the front into edges[0 .. 12 ns) (r.strips and the C1 copy gone)
  lit   O3 LitOneInEdges lit/one at edges byte lo = (262,144 if strip else 0), 2 x al64(lb)
  syms  O4 SymsInEdges   Huffman symbols at edges byte lo + 2 al64(lb)  (fallback hazard: R1 re-decodes)
  qt    QueueTape (W1 C) queue in the Buffer tape span (Buffer-lived; not worker-lived: reported, not in the stack)
A2 (separate Program tape) is in every stack; its credit is its measured -68.6 MB x4 2 MiB DLmw (ledger s4), and it
does not change the frozen WS (the tape stays resident).

Frozen credit (MODEL s4): a removed structure s with cliff C_s (x4 MB of 2 MiB - 16 MiB DLmw) is credited
C_s * sum_b size_s(b) f(b) / sum_b size_s(b), f(b) = min(1, removed(b) / excess(b)), excess = WS_open + 878.9 - 2048
KiB (f = 1 if excess <= 0).  Cliff per structure: ledger functions (twm-LEDGER s2) split by the calibrated replay's
per-group cliff shares (calib.py) where a function writes several structures (front: queue/strips/spill; memcpy:
syms/strips-copy/spelling).  B/B = 2 x MB / 838.8.  CPU value 3 cycles a credited line at 4.85 GHz.
Usage: python3 -B ledger.py > out/ledger.txt  (also writes out/ledger-blocks-<sset>.tsv)
"""
import csv
import os

import model as M

HERE = os.path.dirname(os.path.abspath(__file__))
K = 1024.0
OUT_KIB, L3 = 878.9, 2048.0
SPILL, LENS, SPELL = 4.0, 1.7, 35.1
STRIP_LO = 262144                       # al64(3 * 21,844 * 4 = 262,128)
LEDGER_FN = {"front": 192.02, "memcpy": 129.05, "flat": 69.64 + 42.43, "bitmaps": 23.65, "fill_lut": 21.18,
             "tape": 129.15 + 33.89, "wire": 139.86 + 67.06, "induced": 101.00}
A2_MB = 68.6


def al(x, a=64):
    return (x + a - 1) // a * a


def union_len(iv):
    iv = sorted((a, b) for a, b in iv if b > a)
    tot, cur_a, cur_b = 0, None, None
    for a, b in iv:
        if cur_b is None or a > cur_b:
            if cur_b is not None:
                tot += cur_b - cur_a
            cur_a, cur_b = a, b
        else:
            cur_b = max(cur_b, b)
    if cur_b is not None:
        tot += cur_b - cur_a
    return tot


def sizes(p):
    S, m, ns, N0 = p["S"], p["m"], p["ns"], p["N0"]
    lb = (S // 64 + 3) * 8
    d = dict(syms=S / K, litone=2 * lb / K, strips=12 * ns / K, flat=(p["put_bytes"] + 256) / K, spill=SPILL,
             bands=8 * p["B"] / K, inline16=(256 + p["bands_short"]) * 16 / K, lens=LENS, spell=SPELL,
             q_alloc=p["used_chunks"] * 2048 / K, q_touch=p["q_touch_lines"] * 64 / K,
             tape_res=(m // 256 + 98) * 512 / K, tape_w=p["P"] * 512 / K)
    d["lut"] = 22.0
    d["edges_need_b"] = max(17 * ns + 12, m) * 4
    d["arena_b"] = (5 * ns + 4 * N0) * 4
    d["links_b"] = 4 * m
    d["lb"], d["S_b"] = lb, S
    return d


def edges_layout(p, d, fl):
    """Byte intervals touched in edges by this block under overlay flags, and its required length."""
    ns = p["ns"]
    iv = [(0, max(d["links_b"], d["arena_b"]))]
    need = d["edges_need_b"]
    moved = {}
    if "flat" in fl:
        fs = al((17 * ns + 12) * 4 + (4096 if 5 * ns < 1024 else 0))
        fb = p["put_bytes"] + 256
        iv.append((fs, fs + fb)); need = max(need, fs + fb); moved["flat"] = (fs, fs + fb)
    lo = STRIP_LO if "strip" in fl else 0
    if "strip" in fl:
        need = max(need, 12 * ns); moved["strips"] = (0, 12 * ns)
    if "lit" in fl:
        a, b = lo, lo + 2 * al(d["lb"])
        iv.append((a, b)); need = max(need, b); moved["litone"] = (a, b)
        lo = b
    if "syms" in fl:
        a, b = lo, lo + d["S_b"]
        iv.append((a, b)); need = max(need, b); moved["syms"] = (a, b)
    return iv, need, moved


def ws(p, fl):
    d = sizes(p)
    common_keys = ["syms", "litone", "strips", "flat", "spill", "bands", "inline16", "lens", "spell"]
    if "lutws" in fl:                     # sensitivity: count the Huffman LUTs (22 KiB) in the worker set
        common_keys = common_keys + ["lut"]
    iv, need, moved = edges_layout(p, d, fl)
    if "lut" in fl:                       # O5: the LUTs sit in the dead head of s.rle (the queue overwrites them)
        moved["lut"] = None
    keep = [k for k in common_keys if k not in moved]
    common = sum(d[k] for k in keep)
    # alloc convention (W1): the block's own required extent; touched: union of touched intervals
    edges_alloc = need / K
    edges_touch = union_len(iv) / K
    if "qt" in fl:
        a = common + edges_alloc + max(d["q_alloc"], d["tape_res"])
        t = common + edges_touch + max(d["q_touch"], d["tape_w"])
    else:
        a = common + edges_alloc + d["q_alloc"] + d["tape_res"]
        t = common + edges_touch + d["q_touch"] + d["tape_w"]
    return a, t, d, moved


def cliff_shares():
    """Per-group cliff (2 MiB - 16 MiB write misses) of the calibrated 1w replay of the 0.5.38 layout, FA and SA."""
    _, rows = M.run("1w", [])
    g = {x["name"]: x for x in rows if x["level"] == "group" and x["kind"] == "w"}
    out = {}
    for col2, col16 in (("fa2048", "fa16384"), ("sa2048", "sa16384")):
        c = {k: v[col2] - v[col16] for k, v in g.items()}
        front = c["queue.front"] + c["strips.front"] + c["spill.front"]
        memcpy = c["syms.memcpy"] + c["edges.memcpy"] + c["dict.memcpy"]
        out[col2[:2]] = dict(strips=c["strips.front"] / front, queue=c["queue.front"] / front,
                             syms=c["syms.memcpy"] / memcpy, spelling=c["dict.memcpy"] / memcpy)
    return {k: (out["fa"][k] + out["sa"][k]) / 2 for k in out["fa"]}, out


STACKS = [("A2 only", []), ("A2+O1 flat", ["flat"]), ("A2+O1+O2", ["flat", "strip"]),
          ("A2+O1+O2+O3", ["flat", "strip", "lit"]), ("A2+O1+O2+O3+O4 (syms, hazard)", ["flat", "strip", "lit", "syms"]),
          ("A2+O1+O3 (no strip)", ["flat", "lit"]), ("A2+O1+O3+O4 (no strip)", ["flat", "lit", "syms"]),
          ("QT over A2 (W1 C)", ["qt"]), ("A2+O1+QT", ["flat", "qt"]), ("A2+O1+O2+O3+QT", ["flat", "strip", "lit", "qt"]),
          ("A2+O1+O2+O3+O4+QT", ["flat", "strip", "lit", "syms", "qt"]),
          ("LUT in WS: A2 only", ["lutws"]), ("LUT in WS: A2+O1+O2+O3+O4", ["lutws", "flat", "strip", "lit", "syms"]),
          ("LUT in WS: A2+O1+O2+O3+O4+O5", ["lutws", "flat", "strip", "lit", "syms", "lut"]),
          ("LUT in WS: A2+O1+O2+O3+O5", ["lutws", "flat", "strip", "lit", "lut"]),
          ("LUT in WS: A2+O1+O2+O3+O4+O5+QT", ["lutws", "flat", "strip", "lit", "syms", "lut", "qt"]),
          ("LUT in WS: A2+O1+O2+O3+O5+QT", ["lutws", "flat", "strip", "lit", "lut", "qt"])]


def credit_mb(rows, fl, cl, basis="alloc"):
    """Frozen-rule credit (x4 MB) of the structures the stack removes from the worker set (basis: alloc = the
    frozen convention of MODEL s4 / W1; touched = sensitivity)."""
    num, den = {}, {}
    for r in rows:
        if basis == "alloc":
            exc = r["ws_open"] + OUT_KIB - L3
            rem = r["ws_open"] - r["ws"]
        else:
            exc = r["ws_open_t"] + OUT_KIB - L3
            rem = r["ws_open_t"] - r["ws_t"]
        f = 1.0 if exc <= 0 else min(1.0, max(0.0, rem / exc))
        for s, size in r["removed"].items():
            num[s] = num.get(s, 0.0) + size * f
            den[s] = den.get(s, 0.0) + size
    mb = {s: cl[s] * num[s] / den[s] for s in num if den[s] > 0}
    return mb, {s: num[s] / den[s] for s in num if den[s] > 0}


def main():
    sh, both = cliff_shares()
    cl = {"flat": LEDGER_FN["flat"], "litone": LEDGER_FN["bitmaps"], "lut": LEDGER_FN["fill_lut"], "strips": LEDGER_FN["front"] * sh["strips"],
          "syms": LEDGER_FN["memcpy"] * sh["syms"], "tape": LEDGER_FN["tape"] - A2_MB}
    cl_fa = dict(cl, strips=LEDGER_FN["front"] * both["fa"]["strips"], syms=LEDGER_FN["memcpy"] * both["fa"]["syms"])
    cl_sa = dict(cl, strips=LEDGER_FN["front"] * both["sa"]["strips"], syms=LEDGER_FN["memcpy"] * both["sa"]["syms"])
    print("# cliff attribution (x4 MB): flat 112.07 (put_cold_bm8 + FlatSliceElim); lit/one 23.65 (bitmaps);")
    print(f"#   strips = front 192.02 x {sh['strips']:.3f} = {cl['strips']:.1f} (FA {both['fa']['strips']:.3f}, SA "
          f"{both['sa']['strips']:.3f}); syms = memcpy 129.05 x {sh['syms']:.3f} = {cl['syms']:.1f} (FA "
          f"{both['fa']['syms']:.3f}, SA {both['sa']['syms']:.3f}); queue share of front {sh['queue']:.3f} = "
          f"{LEDGER_FN['front'] * sh['queue']:.1f}; spelling share of memcpy {sh['spelling']:.3f}")
    print(f"#   tape after A2 (QT's removed structure) = 163.04 - 68.6 = {cl['tape']:.2f}")
    for sset in ("x1", "distinct"):
        P = M.rd(M.PARAMS[sset])
        base = {p["ord"]: ws(p, []) for p in P}
        print(f"\n## {sset} ({len(P)} blocks; output {OUT_KIB} KiB, share {L3:.0f} KiB)")
        print("stack\tWS alloc mean\tfit alloc\tmean excess\tWS touched mean\tfit touched\tremoved KiB (alloc)\t"
              "credited MB x4 (frozen, + A2)\tB/B\tnote")
        blocks_out = []
        for name, fl in STACKS:
            rows = []
            for p in P:
                a, t, d, moved = ws(p, fl)
                a0, t0, _, _ = ws(p, ["lutws"]) if "lutws" in fl else base[p["ord"]]
                removed = {}
                for s in ("flat", "strips", "litone", "syms", "lut"):
                    if s in moved:
                        removed[s] = d[s]
                if "qt" in fl:
                    removed["tape"] = d["tape_res"]          # apportioned by tape size, as W1's ws_ledger
                rows.append(dict(ord=p["ord"], ws=a, ws_t=t, ws_open=a0, ws_open_t=t0, removed=removed))
                blocks_out.append((name, p["ord"], round(a, 1), round(t, 1), round(a0, 1), round(t0, 1)))
            n = len(rows)
            fit = sum(1 for r in rows if r["ws"] + OUT_KIB < L3)
            fit_t = sum(1 for r in rows if r["ws_t"] + OUT_KIB < L3)
            exc = sum(max(0, r["ws"] + OUT_KIB - L3) for r in rows) / n
            rem = sum(r["ws_open"] - r["ws"] for r in rows) / n
            note = ""
            if sset == "x1":
                mb, fr = credit_mb(rows, fl, cl)
                tot = sum(mb.values()) + A2_MB
                bb = 2 * tot / 838.8
                note = " ".join(f"{s}:{mb[s]:.1f}@{fr[s]:.3f}" for s in mb)
                alt = []
                for lab, clx, basis in (("FA-attr", cl_fa, "alloc"), ("SA-attr", cl_sa, "alloc"),
                                        ("touched", cl, "touched")):
                    mbx, _ = credit_mb(rows, fl, clx, basis)
                    alt.append(f"{lab} {4.121 - 2 * (sum(mbx.values()) + A2_MB) / 838.8:.3f}")
                note += " | B/B " + ", ".join(alt)
                cred = f"{tot:.1f}\t{-bb:+.3f} (4.121->{4.121 - bb:.3f})"
            else:
                cred = "-\t-"
            print(f"{name}\t{sum(r['ws'] for r in rows)/n:.1f}\t{fit}/{n}\t{exc:.1f}\t"
                  f"{sum(r['ws_t'] for r in rows)/n:.1f}\t{fit_t}/{n}\t{rem:.1f}\t{cred}\t{note}")
        with open(f"{HERE}/out/ledger-blocks-{sset}.tsv", "w") as f:
            f.write("stack\tord\tws_alloc\tws_touched\tws_open_alloc\tws_open_touched\n")
            for b in blocks_out:
                f.write("\t".join(map(str, b)) + "\n")


if __name__ == "__main__":
    main()
