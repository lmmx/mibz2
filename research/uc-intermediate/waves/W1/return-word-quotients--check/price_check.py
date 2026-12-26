"""Checker re-price of B3 (b3-nat) with frozen MODEL.md prices and the checker's own counts.
All costs in ns per m-row; x1 ms = ns/row x 26.57 (MODEL s1: 26.57 M x1 visits; the inventor's normalisation).
Usage: python3 price_check.py c1_train.jsonl [label] [more.jsonl label ...]"""
import json
import sys

X1 = 26.57
BAR = 9.80
MARGIN = 1.3            # MODEL s3 rule 2: checked bookkeeping of copy/skip bodies
L3 = 4.45               # MODEL s2: rand_hop_mlp_open_l3, already per ~3.15 effective MLP lanes
OPEN_PER_MAXIMAL_LIT_BAND = 1970 / 991   # map s2.4d ~1,970 one-byte Open bands vs 991 maximal (TRAIN, c1.py)


def counts(path):
    R = [json.loads(l) for l in open(path)]
    m = sum(r["m"] for r in R)
    S = lambda k: sum(r.get(k, 0) for r in R)
    base_miss = S("l2base_s_ms") + S("l2base_q_ms")
    return dict(blocks=len(R), m=m, cut=S("P") / m, cand=S("cand_nonanchor") / m,
                l2=S("l2tp_g_ms") / m, l2sp=S("l2sp_g_ms") / m,
                extra=(S("l2tp_s_ms") + S("l2tp_q_ms") - base_miss) / m,
                litb=S("lit_bands") / m * OPEN_PER_MAXIMAL_LIT_BAND)


def price(c, certificate=True, l2price=(1.40, L3, 1.25 * L3), l2count=None):
    lo_c_hi = lambda lo, c_, hi: (lo, c_, hi)
    sav = [c["cut"] * p for p in (1.10, 1.71, 2.17)]
    parts = {
        "order reversal": (0.0, 0.010, 0.030),
        "bucket-end compare": (0.003, 0.005, 0.010),
        "gather edges[v] + cls + pair + blend (0.49 ns/lane)": tuple(c["cand"] * g for g in (0.39, 0.49, 0.64)),
        "gather L2 misses (replay x price/miss)": tuple((l2count if l2count is not None else c["l2"]) * p for p in l2price),
        "popcount |P|": (0.002, 0.003, 0.005),
        "anchor test (arithmetic; replaces aliases)": (0.005, 0.016, 0.035),
        "pair-region template fill": (0.004, 0.010, 0.020),
    }
    if certificate:
        per_band = (3.5 + 0.5 + 0.10 * 3.65 * 1.8, 3.75 + 1.5 + 0.25 * 3.65 * 1.8, 4.0 + 2.0 + 0.40 * 3.65 * 1.8)
        cert = tuple(c["litb"] * b for b in per_band)
        parts["finality certificate (two-phase literal bands; hi = bitset form 0.19)"] = (cert[0], cert[1], max(cert[2], 0.19))
        parts["extra queue/store stream misses of two-phase"] = tuple(c["extra"] * p for p in (0.4, 0.65, 1.33))
        parts["AaBand sub-range from queue values"] = (0.001, 0.003, 0.008)
    con = [sum(v[k] for v in parts.values()) for k in range(3)]
    cons = (0.0, 0.3 / X1, 1.0 / X1)
    raw = (sav[0] - con[2] - cons[2], sav[1] - con[1] - cons[1], sav[2] - con[0] - cons[0])
    chk = (sav[0] - MARGIN * con[2] - cons[2], sav[1] - MARGIN * con[1] - cons[1], sav[2] - MARGIN * con[0] - cons[0])
    return dict(sav=sav, parts=parts, con=con, cons=cons, raw=raw, chk=chk)


def show(label, c, **kw):
    p = price(c, **kw)
    print(f"--- {label}: blocks {c['blocks']} m {c['m']:,}; cut {c['cut']:.4f} cand {c['cand']:.4f} gather-L2-miss {c['l2']:.5f}"
          f" (sp {c['l2sp']:.5f}) extra-stream {c['extra']:+.5f} Open literal bands/row {c['litb']:.4f}")
    for k, v in p["parts"].items():
        print(f"    {k:72s} {v[0]:.4f} {v[1]:.4f} {v[2]:.4f} ns/row")
    f = lambda t: f"{t[1]*X1:+.2f} [{t[0]*X1:+.2f}, {t[2]*X1:+.2f}]"
    print(f"    constructor {p['con'][1]:.3f} [{p['con'][0]:.3f}, {p['con'][2]:.3f}] ns/row = {p['con'][1]*X1:.2f}"
          f" [{p['con'][0]*X1:.2f}, {p['con'][2]*X1:.2f}] x1 ms; x1.3 = {MARGIN*p['con'][1]*X1:.2f}")
    print(f"    removed {p['sav'][1]*X1:.2f} [{p['sav'][0]*X1:.2f}, {p['sav'][2]*X1:.2f}] x1 ms; consumer +{p['cons'][1]*X1:.2f}"
          f" [{p['cons'][0]*X1:.2f}, {p['cons'][2]*X1:.2f}]")
    print(f"    NET raw {f(p['raw'])} x1 ms   NET checked (1.3x constructor) {f(p['chk'])} x1 ms"
          f"  = {p['chk'][1]*X1*0.385:+.2f} ms wall; bar {BAR}")
    return p


if __name__ == "__main__":
    args = sys.argv[1:]
    out = {}
    for k in range(0, len(args), 2):
        c = counts(args[k])
        lab = args[k + 1] if k + 1 < len(args) else args[k]
        p = show(f"{lab} — B3 as corrected (finality certificate, no aliases, AaBand sub-range)", c)
        out[lab] = dict(c=c, raw=[x * X1 for x in p["raw"]], chk=[x * X1 for x in p["chk"]],
                        con=[x * X1 for x in p["con"]])
        if k == 0:
            show(f"{lab} — sensitivity: certificate only (inventor's L2 term 0.3722x0.146x4.45/4)", c,
                 l2count=0.3722 * 0.146, l2price=(L3 / 8, L3 / 4, L3 / 1))
            show(f"{lab} — sensitivity: L2 at MLP 10 for every miss (1.40 ns central)", c, l2price=(1.40, 1.40, 2.34))
            show(f"{lab} — inventor's spec without a certificate (INEXACT; shown only to split the effects)", c,
                 certificate=False)
            # A/B control (psi-closure-decay s6): increment 0.242 (VM-anchored, excludes i9 L2 misses) + its replayed
            # L2 misses 0.029 per retained row at the same MODEL price
            ab = 0.1979
            for lab2, l2p in (("MODEL 4.45", L3), ("MLP 10, 1.40", 1.40)):
                net = ab * 1.71 - 0.242 - 0.029 * l2p - 0.3 / X1
                net_m = ab * 1.71 - MARGIN * (0.242 + 0.029 * l2p) - 0.3 / X1
                print(f"--- A/B control with its L2 misses at {lab2}: raw {net*X1:+.2f}, checked {net_m*X1:+.2f} x1 ms")
    json.dump(out, open("price_check_out.json", "w"), indent=1)
