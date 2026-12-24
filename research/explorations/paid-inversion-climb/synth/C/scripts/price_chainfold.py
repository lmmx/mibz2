"""Charged pricing of the exact-chain strip fold in four placements (x1 CPU ms, 10t_direct, release 0.5.35).

Run:  cd research/explorations/paid-inversion-climb/synth/C/scripts && python3 chainfold_place.py && python3 price_chainfold.py
Reads out/chainfold_place.json (the replay: stock replay == production on 8/8 x1 blocks; fold exact per row on 16/16).
x1 uses the all-block counts of the M1 record (research/composition-probes/open-strip-chain-precollapse/README.md:13,
raw/census_strip_chain.txt: 233 Open blocks) and capture ratios only where the record has no count. dev (held-out-like)
scales the 8 dev captures by bytes to 209,697,662 B. Every price is cited; R = realistic, F = floor (ceiling arm).
"""
import json
import pathlib

HERE = pathlib.Path(__file__).resolve().parent
T = json.loads((HERE / "out/chainfold_place.json").read_text())["totals"]
BAR = 10.58
MISS = 3.65                   # vocab/prices.md branch_miss
EMIT = 4.12                   # INV1/induction split of arena 9.819: 7.29 ns a strip node (115 Ir), 4.12 a gap node (65 Ir)
STRIP_NODE = 7.29
PUT = 5.55                    # put_inline_le16
PUT_BYTE = 0.095
HOP_L1 = 1.024                # rand_hop_l1_32k (per-block succ array 13 KB)
SEAL_BAND, SEAL_LIT = 13.0, 6.6   # stage 10.766 / 827,858; literal: M1 seal -11.5% for -22.7% bands (0.506 x 13.0)
WIRE_LIT = 3.75               # dead-ends.tsv:251 measured literal-band coalescing 3.5-4.0 ns a removed band
WIRE_M1_CEIL = 0.164 * 13.312 # M1 W=1 wire -16.4% applied to the stage price (ceiling arm)
ELIM_R, ELIM_C = 22.4, 32.666 # BM8-era eliminate (derived 21.6-23.2, UNKNOWN) / stage table (0.5.33-era, stale)
X1_STEPS = 2_668_970
P0_R, P0_C = 2.53, 3.04       # P0 #3449 VM ratios on stage prices: build -24.5%, elim -5.0%, seal +9.3%


def regime(name):
    t = T[name]
    cap_abs, cap_ns = t["absorbed"], t["ns"]
    d = lambda k: t[f"stock_{k}"] - t[f"fold_{k}"]
    if name == "x1":   # all-block record counts
        ns, ab = 755_021, 272_487
        rm_nodes, rm_steps, rm_puts = 669_031, 545_245, 362_561
        rm_gaps = rm_nodes - ab
        k_step = rm_steps / d("steps")                    # capture -> all-block, step-linked counts
        k_abs = ab / cap_abs                              # absorbed-linked counts
        rm_eq = d("eq") / d("init_nodes") * rm_nodes
        rm_bands = (rm_nodes - rm_eq) * d("bands") / d("final")
        steps = X1_STEPS
        p_scale = (ab / ns) / (cap_abs / cap_ns)          # skip-branch base rate 0.361 vs 0.320
    else:              # dev: bytes scaling
        s = 209_697_662 / t["n"]
        ns, ab = cap_ns * s, cap_abs * s
        rm_nodes, rm_steps, rm_puts = d("init_nodes") * s, d("steps") * s, d("puts") * s
        rm_gaps = rm_nodes - ab
        k_step = k_abs = s
        rm_bands = d("bands") * s
        steps = t["stock_steps"] * s
        p_scale = 1.0
    chains2 = t["chains_ge2"] * k_abs
    word_bytes = (cap_abs + t["chains_ge2"]) * k_abs
    # elimination: puts + link work + mispredicts (proxies: removed-step mispredicts, mean of bimodal and gshare)
    misp_step = (t["stock_elim_miss_b"] / t["stock_steps"] + t["stock_elim_miss_g"] / t["stock_steps"]) / 2
    e_misp_ms = X1_STEPS * misp_step * MISS * 1e-6                      # mispredict part of the x1 eliminate
    link_ns = (ELIM_R - e_misp_ms - 1_647_746 * PUT * 1e-6) / X1_STEPS * 1e6
    rm_misp = (d("elim_miss_b") + d("elim_miss_g")) / 2 * k_step
    S2_R = (rm_puts * PUT + rm_steps * link_ns + rm_misp * MISS) * 1e-6
    S2_C = max(ELIM_C * rm_steps / steps, S2_R * ELIM_C / ELIM_R)
    # arena: emission of removed nodes, net of the stock build's mispredict share (counted by the proxy instead)
    arena_misp_share = t["stock_build_miss_b"] * (ns / cap_ns) * MISS * 1e-6 / 9.819 if name == "x1" else 0.146
    S1a_R = rm_nodes * EMIT * (1 - arena_misp_share) * 1e-6
    S1a_C = rm_nodes * EMIT * 1e-6
    S1b_R = (ab * STRIP_NODE + rm_gaps * EMIT) * (1 - arena_misp_share) * 1e-6
    S1b_C = (ab * STRIP_NODE + rm_gaps * EMIT) * 1e-6
    S3_R, S3_C = rm_bands * SEAL_LIT * 1e-6, rm_bands * SEAL_BAND * 1e-6
    S4_R = rm_bands * WIRE_LIT * 1e-6
    S4_C = max(rm_bands * 8.65 * 1e-6, WIRE_M1_CEIL * rm_bands / 188_000)
    # build mispredicts from the proxies (per strip): 1a adds sites 101/103/105 and reduces 102/104; 1b keeps 105 only
    g = lambda arm, s_: t.get(f"{arm}_bsite{s_}_mb", 0)
    gg = lambda arm, s_: t.get(f"{arm}_bsite{s_}_mg", 0)
    gap_b = g("fold", 102) + g("fold", 104) - g("stock", 102) - g("stock", 104)
    gap_g = gg("fold", 102) + gg("fold", 104) - gg("stock", 102) - gg("stock", 104)
    m1a_b = (g("fold", 101) + g("fold", 103) + g("fold", 105) + gap_b) / cap_ns
    m1a_g = (gg("fold", 101) + gg("fold", 103) + gg("fold", 105) + gap_g) / cap_ns
    m1b_b = (g("fold", 105) + gap_b) / cap_ns
    m1b_g = (gg("fold", 105) + gap_g) / cap_ns
    ms = lambda per: ns * per * MISS * 1e-6
    hop_R, hop_F = ab * 1.5e-6, ab * HOP_L1 * 1e-6
    word_R, word_F = chains2 * PUT * 1e-6, (word_bytes * PUT_BYTE + chains2 * 0.3) * 1e-6
    C = {
        "1a": [("tile fill (L order, u16 n/16 table, stale-tolerant)", ns * 0.40e-6, ns * 0.20e-6),
               ("probe+validate fused in the image pass (run first)", ns * 1.0e-6, ns * 0.5e-6),
               ("net build mispredicts: skip 101/103 + head walk 105 - gap 102/104",
                ms(m1a_b) * p_scale, ms(m1a_b)),
               ("head-walk hops (dependent, L1)", hop_R, hop_F),
               ("chain words (one tape append a chain >= 2)", word_R, word_F),
               ("cycle guard (hits == reached per block, else stock build)", 0.0, 0.0)],
        "1a-bf": [("tile fill (replaces the strip-node creation loop; creation moves to survivors)", ns * 0.40e-6, ns * 0.20e-6),
               ("probe+validate fused in the image pass (run first)", ns * 1.0e-6, ns * 0.5e-6),
               ("branch-free skip: cmov list tail and gap carry in both passes (~6 Ir a strip)", ns * 0.40e-6, ns * 0.20e-6),
               ("net build mispredicts: head walk 105 - gap 102/104 (skips are selects)", ms(m1b_b) * p_scale, ms(m1b_b)),
               ("head-walk hops (dependent, L1)", hop_R, hop_F),
               ("chain words (one tape append a chain >= 2)", word_R, word_F),
               ("cycle guard", 0.0, 0.0)],
        "1b": [("tile fill (L order)", ns * 0.40e-6, ns * 0.20e-6),
               ("probe pass (image order) -> succ, absorbed, compacted image stream with merged gaps", ns * 1.3e-6, ns * 0.7e-6),
               ("compaction pass (L order, branch-free) -> survivors + merged domain gaps + ret_start", ns * 1.2e-6, ns * 0.6e-6),
               ("head-walk hops (dependent, L1)", hop_R, hop_F),
               ("net build mispredicts: head walk 105 - gap 102/104", ms(m1b_b) * p_scale, ms(m1b_b)),
               ("chain words", word_R, word_F),
               ("cycle guard", 0.0, 0.0)],
    }
    S = {"1a": [("arena: removed node emissions", S1a_R, S1a_C)],
         "1a-bf": [("arena: removed node emissions", S1a_R, S1a_C)],
         "1b": [("arena: removed nodes incl. absorbed strips' loop work", S1b_R, S1b_C)]}
    for k in S:
        S[k] += [("eliminate: removed steps (puts + link work + mispredicts)", S2_R, S2_C),
                 ("seal: removed literal bands", S3_R, S3_C),
                 ("wire: removed literal bands", S4_R, S4_C)]
    out = {}
    for k in ("1a", "1a-bf", "1b"):
        sR, sC = sum(x[1] for x in S[k]), sum(x[2] for x in S[k])
        cR, cF = sum(x[1] for x in C[k]), sum(x[2] for x in C[k])
        out[k] = dict(save=S[k], cost=C[k], gross_R=sR, gross_C=sC, cost_R=cR, cost_F=cF, net_R=sR - cR, ceil=sC - cF)
    gaps_all = 1_047_953 if name == "x1" else (t["stock_dgaps"] + t["stock_igaps"]) * 209_697_662 / t["n"]
    p0 = P0_R * (1 - rm_gaps / gaps_all)            # P0 acts on the gap nodes the fold leaves
    for base in ("1a-bf", "1b"):
        b = out[base]
        out[f"1c/{base}"] = dict(net_R=b["net_R"] + p0, ceil=b["ceil"] + P0_C, free_R=b["gross_R"] + p0)
        out[f"1d/{base}"] = dict(net_R=b["net_R"] - S4_R, ceil=b["ceil"] - S4_C, free_R=b["gross_R"] - S4_R)
    info = dict(ns=ns, absorbed=ab, rm_nodes=rm_nodes, rm_gaps=rm_gaps, rm_steps=rm_steps, rm_puts=rm_puts,
                rm_bands=rm_bands, chains2=chains2, link_ns=link_ns, misp_step=misp_step, rm_misp=rm_misp,
                m1a_b=m1a_b, m1a_g=m1a_g, m1b_b=m1b_b, m1b_g=m1b_g, p_scale=p_scale,
                gshare_extra_1a=ms(m1a_g) * p_scale - ms(m1a_b) * p_scale, gshare_extra_1b=ms(m1b_g) * p_scale - ms(m1b_b) * p_scale)
    return out, info


if __name__ == "__main__":
    res = {}
    for name in ("x1", "dev"):
        out, info = regime(name)
        res[name] = dict(out=out, info=info)
        print(f"== {name}: " + " ".join(f"{k}={v:,.3f}" if isinstance(v, float) else f"{k}={v:,}" for k, v in info.items()))
        for k in ("1a", "1a-bf", "1b"):
            o = out[k]
            print(f" {k} savings (R / ceiling):")
            for w, r, c in o["save"]:
                print(f"    {w:<70s} {r:6.2f} / {c:6.2f}")
            print(f" {k} costs (R / floor):")
            for w, r, f in o["cost"]:
                print(f"    {w:<70s} {r:6.2f} / {f:6.2f}")
            print(f" {k} gross {o['gross_R']:.2f} / {o['gross_C']:.2f}  cost {o['cost_R']:.2f} / {o['cost_F']:.2f}"
                  f"  NET realistic {o['net_R']:.2f}  ceiling {o['ceil']:.2f}  (bar {BAR})")
        for k in ("1c/1a-bf", "1c/1b", "1d/1a-bf", "1d/1b"):
            o = out[k]
            print(f" {k} NET realistic {o['net_R']:.2f}  ceiling {o['ceil']:.2f}  free-fold realistic {o['free_R']:.2f}")
    (HERE / "out/price_chainfold.json").write_text(json.dumps(res, indent=1, default=float))
