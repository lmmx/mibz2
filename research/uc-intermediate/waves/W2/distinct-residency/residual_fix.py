"""Re-derive W1's unattributed distinct residual (short-context I4) from its raw E3 source.

Source: bundle 4cc6dcbb (origin/evidence:output-reuse/run-20261222T210833Z.tar.gz, sha256 4cc6dcbb60a7...190e,
i9-10900K, ten workers, 0.5.35 release profile de62367f), file default.jsonl, arm "0" (keep nothing), cells
wikidata-x4 and wikidata-distinct-1200. 12 first calls (lap 0) and 60 later calls per cell. Each call row carries
user_ms and sys_ms (getrusage deltas over the call).

W1 residual.py multiplied the measured USER-CPU ratio (1.78-1.82) by a model per byte that includes the kernel's
first-touch time (MODEL s1: 59.2 of the 70.2 ms x1 first touch is kernel). This script compares like with like:
user with user, user+sys with user+sys. It also measures the composition of the measured corpus against the DEV
sample (the measured corpus is the first 1200 blocks of the 3,532-block corpus; 2.2% of its bytes are not on the
Program route).

Usage: python3 residual_fix.py BUNDLE_DIR   (BUNDLE_DIR holds default.jsonl; extract the tarball first)
Inputs also read: ../../W1/short-context-blocks/out/replay-{x1-train,distinct-dev}.jsonl (W1 exact replay counts)
and the captures' runs (Huffman symbol count). TRAIN and DEV only.
"""
import json, statistics as st, sys
from collections import defaultdict
import numpy as np
sys.path.insert(0, __file__.rsplit("/waves/", 1)[0] + "/tools")
import blocks as B

W1 = __file__.rsplit("/W2/", 1)[0] + "/W1/short-context-blocks/out/"
# W1 penalty.py unit prices (0.5.38 stage prices), copied verbatim
PR = dict(huff=38.55e6 / 24_970_843, front=42e6 / 15_141_602, arena=9.8e6 / 755_021, step=21.4e6 / 2_668_970,
          seal=10.8e6 / 827_858, wire_row=0.45, wire_band=9.0, tape_row=4e6 / 26_567_581, chase=29.2e6 / 26_567_581,
          spell_short=0.61, spell_long=9.6, bytewise=(70.2e6 + 19.94e6 + 7e6 + 3.6e6) / 209_697_662)
KERNEL = 59.2e6 / 209_697_662          # MODEL s1: first-touch kernel share of the 70.2 ms x1 (ns/B)
FRONT35 = 67.0 / 42.0                  # W1 residual.py: 0.5.35 front (MTF + Pass 1 = 67.0 ms x1) vs 0.5.38 ~42


def per_block(path, sset, ids):
    rows = {json.loads(l)["id"]: json.loads(l) for l in open(path)}
    out = {}
    for i in ids:
        r = rows[i]; x = r["L16"]
        stt, ln, by = B.load(i, sset).runs()
        S = int(len(ln) + np.floor(np.log2(ln)).sum() + 1)
        t = dict(huff=S * PR["huff"], front=r["r"] * PR["front"] * FRONT35, arena=x["ns"] * PR["arena"],
                 eliminate=x["steps"] * PR["step"], seal=x["bands"] * PR["seal"],
                 wiring=x["m"] * PR["wire_row"] + x["bands"] * PR["wire_band"], tape=x["m"] * PR["tape_row"],
                 chase=x["m"] * PR["chase"],
                 spelling=(x["m"] - x["long_visits"]) * PR["spell_short"] + x["long_visits"] * PR["spell_long"],
                 bytewise=r["n"] * PR["bytewise"])
        out[i] = (r["n"], x["m"], r["r"], sum(t.values()))
    return out


def bundle(path):
    d = defaultdict(list)
    for l in open(path):
        r = json.loads(l)
        if r["arm"] != "0" or r["cell"] not in ("wikidata-x4", "wikidata-distinct-1200"):
            continue
        for c in r["calls"]:
            d[(r["cell"], "first" if c["lap"] == 0 else "later")].append(c)
    res = {}
    for k, v in d.items():
        out = v[0]["out"]
        med = lambda key: st.median(c[key] for c in v)
        res[k] = dict(n=len(v), out=out, user=med("user_ms") / out * 1e6, sys=med("sys_ms") / out * 1e6,
                      flt=med("minflt") / out * 1e6, call=med("call_ms") / out * 1e6)
    return res


if __name__ == "__main__":
    M = bundle(sys.argv[1] + "/default.jsonl")
    print("E3 bundle 4cc6dcbb, arm 0, medians (ns per output byte; faults per MB):")
    for k in sorted(M):
        v = M[k]
        print(f"  {k[0]:24s} {k[1]:5s} calls {v['n']:2d}: call {v['call']:.4f}  user {v['user']:.4f}  sys {v['sys']:.4f}"
              f"  user+sys {v['user'] + v['sys']:.4f}  faults/MB {v['flt']:.1f}")
    x1 = per_block(W1 + "replay-x1-train.jsonl", "x1", B.split("x1")[0])
    dv_ids = B.split("distinct")[0]
    dv = per_block(W1 + "replay-distinct-dev.jsonl", "distinct", dv_ids)
    idx = {m["ord"]: m["idx"] for m in B.manifest("distinct") if m["ord"] in set(dv_ids)}
    pb = lambda D, keys: sum(D[k][3] for k in keys) / sum(D[k][0] for k in keys)
    mx = pb(x1, x1)
    md_all = pb(dv, dv)
    pre = [k for k in dv if idx[k] < 1200]
    md_pre = pb(dv, pre)
    print(f"\nModel per byte (W1 count model, 0.5.35 front), user+sys: x1 TRAIN {mx:.4f}; distinct DEV all-60 {md_all:.4f};"
          f" DEV inside the measured 1200-block prefix ({len(pre)} blocks, idx < 1200) {md_pre:.4f}")
    mean_m = lambda D, keys: sum(D[k][1] for k in keys) / len(keys)
    print(f"  mean m: x1 {mean_m(x1, x1):.0f}; DEV all {mean_m(dv, dv):.0f}; DEV prefix {mean_m(dv, pre):.0f};"
          f" r/n DEV all {sum(dv[k][2] for k in dv) / sum(dv[k][0] for k in dv):.4f}, prefix {sum(dv[k][2] for k in pre) / sum(dv[k][0] for k in pre):.4f}")
    # composition of the measured corpus (census at pin 4d84d9448edd, first-call-output-memory/results/census.md):
    # Program 834,290,099 B (97.78%), RlePlan 24 blocks 18,900,167 B (2.215%), 249 LiteralCopy blocks 9,708 B.
    # x4: Program 100.00%, 784 LiteralCopy + 8 RlePlan tiny blocks.
    rle_share = 18_900_167 / 853_199_974
    seg = dict(lo=4.0, c=6.5, hi=7.32)   # Segmented (RlePlan) ns/B: text-x8 arm 0 in the same bundle is 100% RlePlan
    print(f"\nMeasured-corpus composition: RlePlan (non-Program) share {rle_share:.4f} of bytes")
    for which in ("first", "later"):
        X, D = M[("wikidata-x4", which)], M[("wikidata-distinct-1200", which)]
        xs, ds = X["user"] + X["sys"], D["user"] + D["sys"]
        print(f"\n[{which} calls] measured ratio user {D['user'] / X['user']:.3f}, user+sys {ds / xs:.3f}, sys {D['sys'] / X['sys']:.3f}")
        print(f"  x1 model check: model {mx:.4f} vs measured user+sys {xs:.4f} ({mx / xs - 1:+.2%}); model user {mx - KERNEL:.4f}"
              f" vs measured user {X['user']:.4f} ({(mx - KERNEL) / X['user'] - 1:+.2%})")
        w1 = D["user"] / X["user"] * mx - md_all
        print(f"  W1 formula (user ratio x user+sys model): residual {w1:.3f} ns/B")
        for lab, md in (("DEV all", md_all), ("DEV prefix", md_pre)):
            r_tot = ds / xs * mx - md
            r_abs = ds - md
            print(f"  like-for-like vs {lab}: residual (ratio x model x1) {r_tot:.3f} ns/B; absolute {r_abs:.3f} ns/B;"
                  f" model explains {(md / mx - 1) / (ds / xs - 1):.0%} of the excess ratio")
        # decomposition of the absolute residual (vs DEV prefix model)
        user_res = D["user"] - (md_pre - KERNEL)
        sys_res = D["sys"] - KERNEL
        sys_x = X["sys"] - KERNEL
        print(f"  absolute split: user {user_res:.3f} ns/B; sys {sys_res:.3f} ns/B (x4 sys - model kernel {sys_x:+.3f});"
              f" sys excess over x4 per byte {D['sys'] - X['sys']:+.3f}")
        for k, s in seg.items():
            comp = rle_share * (s - md_pre)
            print(f"    RlePlan term at Segmented {s} ns/B: +{comp:.3f} ns/B (user+sys)")
    n_mean = sum(dv[k][0] for k in pre) / len(pre); m_mean = mean_m(dv, pre)
    print(f"\nper-row conversion (DEV prefix): n {n_mean:.0f}, m {m_mean:.0f}: 0.1 ns/B = {0.1 * n_mean / m_mean:.3f} ns a retained row")
