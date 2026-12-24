#!/usr/bin/env python3
"""fclw2_adv_price.py: charged cost of FCLW2, the inventor's derivation reproduced term by term and the checker's
own charge beside it, x1 (scaled from the 8 x1 captures exactly as the inventor scales) and held-out (per strip on
the 8 dev captures). Counts come from out/fclw2_adv_captures.json (fclw2_adv.py captures, an independent
implementation); prices from vocab/prices.md / tools.atlas() where one exists, else the stated assumption.

    python3 fclw2_adv_price.py         # prints every term; writes out/fclw2_adv_price.json
"""
import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1]))
import tools as T  # noqa: E402

A = {p["primitive"] if "primitive" in p else k: p for k, p in
     (T.atlas().items() if isinstance(T.atlas(), dict) else [(p["primitive"], p) for p in T.atlas()])}


def ns10(name):
    p = A[name]
    for k in ("ns_10t", "ns10t", "ns_10T"):
        if k in p:
            return float(p[k])
    raise KeyError(name)


HOP = ns10("rand_hop_mlp_open_l2")        # 1.33
HOP3 = ns10("rand_hop_mlp_open_l3")       # 4.45
MISP = ns10("branch_miss")                # 3.65
CP32 = ns10("word_copy_le32_avx2")        # 0.72
assert (HOP, HOP3, MISP, CP32) == (1.33, 4.45, 3.65, 0.72), (HOP, HOP3, MISP, CP32)

rows = json.loads((HERE / "out/fclw2_adv_captures.json").read_text())


def tot(tag):
    sel = [r for r in rows if r["tag"].startswith(tag)]
    keys = [k for k, v in sel[0].items() if isinstance(v, (int, float)) and not isinstance(v, bool)]
    return {k: sum(r[k] for r in sel) for k in keys}


X, D = tot("x1"), tot("dev")
N = T.N
S = N["strips"]
fs = S / X["ns"]                       # per-strip scaling (34.39)
fb = N["bands"] / X["bands"]           # per-band scaling (30.40)
ft = 2_668_970 / X["shipped_steps"]    # per-step scaling (31.59)
FINAL_X1 = 816_102                     # block-costs.tsv final_nodes, 233 Open blocks
LONG_X1 = 106_866


def counts(t, x1):
    """unit counts: x1 totals (x1=True, the inventor's scalings) or per strip (x1=False)."""
    if x1:
        c = dict(S=S, C=t["cells"] * fs, roots=t["roots"] * fs, K=t["kids"] * fs, DK=t["dom_kids"] * fs,
                 JP=t["jpieces"] * fb, E=t["entries"] * fb, LIT=t["literal"] * fb, I=t["locates"] * ft,
                 G=t["segments"] * fb, X=t["splits"] * fb, PX=t["pieces_at_split"] * fb,
                 WB=(t["bands"] - t["literal"]) * fb, B=N["bands"], LONG=LONG_X1, FIN=FINAL_X1,
                 lines=N["n"] / 480, noninside=(t["ns"] - t["inside"]) * fs,
                 litfrac=t["literal"] / t["jpieces"], thinkid=(t["kids"] - t["dom_kids"]) * fs,
                 kidroots=t["kid_roots"] * fs)
    else:
        ns = t["ns"]
        c = dict(S=1, C=t["cells"] / ns, roots=t["roots"] / ns, K=t["kids"] / ns, DK=t["dom_kids"] / ns,
                 JP=t["jpieces"] / ns, E=t["entries"] / ns, LIT=t["literal"] / ns, I=t["locates"] / ns,
                 G=t["segments"] / ns, X=t["splits"] / ns, PX=t["pieces_at_split"] / ns,
                 WB=(t["bands"] - t["literal"]) / ns, B=t["bands"] / ns, LONG=t["bands_long"] / ns,
                 FIN=0.985 * t["bands"] / ns, lines=t["n"] / 480 / ns, noninside=(ns - t["inside"]) / ns,
                 litfrac=t["literal"] / t["jpieces"], thinkid=(t["kids"] - t["dom_kids"]) / ns,
                 kidroots=t["kid_roots"] / ns)
    return c


def items(c, who):
    """(name, floor, realistic) in ns-sum units (count x ns); x1: /1e6 -> ms."""
    inv = who == "inventor"
    # shared floors (the inventor's; the checker keeps them, adds a guard floor)
    F = {
        "R1": 28.0e6 / 209.7e6 * c["lines"] * 480 * 0.18 / 28.0e6 * 1e6 * 0 + c["lines"] * 0.5 + c["C"] * 0.7
        + (0.18e6 * c["S"] / S if c["S"] == S else 0.18e6 / S),
        "R2": c["S"] * 2 * HOP,
        "R3": c["S"] * (HOP + 0.5),
        "R4": c["JP"] * 2 * HOP + c["E"] * HOP,
        "R5": c["K"] * 0.5 + c["DK"] * HOP + (0.1e6 if c["S"] == S else 0.1e6 / S),
        "R5b": c["DK"] * (2 * HOP + HOP + 0.5),
        "R6": c["I"] * 2 * HOP,
        "R7": c["G"] * 1.5 + c["X"] * 8,
        "R8": 0.0,
        "R9": c["B"] * 3.0 + c["LONG"] * 8,
        "R10": (0.4e6 if c["S"] == S else 0.4e6 / S),
        "R11": 0.0,
        "guards": 0.0 if inv else c["S"] * 0.07,
    }
    seal_per_band = 10.766e6 / N["bands"]           # 13.0 ns a band (stale stage price)
    Rr = {
        "R1": 0.4e6 * (c["S"] / S if c["S"] == S else 1 / S) + c["lines"] * 1.0 + c["C"] * 2.0,
        "R2": c["S"] * 3.5 if inv else c["S"] * (2 * 1.75 + 0.8) + c["noninside"] * MISP * 0.5,
        "R3": c["S"] * 4.5 + c["S"] * 0.25 * MISP + (0 if inv else c["S"] * (0.5 * CP32 + 0.1)),
        "R4": (c["JP"] * 4 + (0.26e6 + 0.38e6) * (1 if c["S"] == S else 1 / S) * (c["JP"] / (X["jpieces"] / X["ns"])
                                                                               if c["S"] != S else 1))
        + (0 if inv else c["JP"] * 0.8 + c["JP"] * min(c["litfrac"], 1 - c["litfrac"]) * MISP * 0.5),
        "R5": c["K"] * 2 + c["DK"] * HOP + c["roots"] * MISP + (0.3e6 if c["S"] == S else 0.3e6 / S)
        + (0 if inv else c["K"] * min(c["thinkid"] / c["K"], 1 - c["thinkid"] / c["K"]) * MISP * 0.5),
        "R5b": c["DK"] * 9.5 + c["DK"] * 0.25 * MISP
        + (0 if inv else c["kidroots"] * MISP * 0.5 + c["DK"] * (CP32 * 1.0) * 0.5 + c["DK"] * 0.15),
        "R6": c["I"] * (3.8 if inv else 4.3),
        "R7": c["G"] * MISP + c["X"] * 22 + (0 if inv else c["G"] * MISP * 0.2 + c["PX"] * 0.4 * MISP * 0.5),
        "R8": (0.3e6 if c["S"] == S else 0.3e6 / S) * (1 if inv else 1),
        "R9": c["B"] * seal_per_band - c["FIN"] * HOP + (0.4e6 if c["S"] == S else 0.4e6 / S) * (c["B"] / 1.0 if c["S"] != S else 1) / (1 if c["S"] == S else N["bands"] / S)
        - (0 if inv else c["FIN"] * HOP),
        "R10": c["WB"] * 1 + c["E"] * (1 + 0.5 * MISP) + (0 if inv else c["JP"] * (1 + 0.2 * MISP) * 0.6),
        "R11": (0.1e6 if c["S"] == S else 0.1e6 / S),
        "guards": 0.0 if inv else c["S"] * 0.27,
    }
    return F, Rr


def report():
    out = {}
    for who in ("inventor", "checker"):
        cx = counts(X, True)
        F, Rr = items(cx, who)
        fl = {k: v / 1e6 for k, v in F.items()}
        re = {k: v / 1e6 for k, v in Rr.items()}
        floor, real = sum(fl.values()), sum(re.values())
        repl = dict(low=9.819 + 18.2 + 10.766, mid=9.819 + 21.4 + 10.766, high=9.819 + 24.6 + 10.766)
        cd = counts(D, False)
        Fd, Rd = items(cd, who)
        ship_d = 13.0 + (D["shipped_steps"] / D["ns"]) * 8.0 + (D["bands"] / D["ns"]) * 13.0
        fcl_d = sum(Rd.values())
        fcl_d_floor = sum(Fd.values())
        out[who] = dict(floor_items=fl, real_items=re, floor=floor, realistic=real,
                        ceiling=repl["high"] - floor, saving_mid=repl["mid"] - real,
                        saving_low=repl["low"] - real, saving_high=repl["high"] - real,
                        heldout_ns_per_strip=dict(shipped_mid=ship_d, fclw2=fcl_d, fclw2_floor=fcl_d_floor,
                                                  saving=ship_d - fcl_d,
                                                  saving_x1_equiv_ms=(ship_d - fcl_d) * S / 1e6,
                                                  items={k: round(v, 2) for k, v in Rd.items()}))
        print(f"== {who}")
        for k in fl:
            print(f"  {k:6s} floor {fl[k]:6.2f}  realistic {re[k]:6.2f}   held-out ns/strip {Rd[k]:6.2f}")
        print(f"  total floor {floor:.2f} realistic {real:.2f}; ceiling (high {repl['high']:.2f}) "
              f"{repl['high'] - floor:.2f}; realistic saving low/mid/high "
              f"{repl['low'] - real:.2f} / {repl['mid'] - real:.2f} / {repl['high'] - real:.2f}")
        print(f"  held-out per strip: shipped {ship_d:.1f} ns, FCLW2 {fcl_d:.1f} ns -> saving "
              f"{ship_d - fcl_d:+.1f} ns ({(ship_d - fcl_d) / ship_d * 100:+.1f}%), x1-equivalent "
              f"{(ship_d - fcl_d) * S / 1e6:+.2f} ms")
    (HERE / "out").mkdir(exist_ok=True)
    (HERE / "out" / "fclw2_adv_price.json").write_text(json.dumps(out, indent=1) + "\n")


if __name__ == "__main__":
    report()
