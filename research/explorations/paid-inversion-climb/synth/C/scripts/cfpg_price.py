#!/usr/bin/env python3
"""cfpg_price.py: independent repricing of candidate `chainfold-pairedgap` (1c = 1a-bf exact-chain fold + P0
paired-gap layout), climb b, checker 2. Units: x1 CPU ms (233 Open blocks, 10t_direct, release 0.5.35). Bar 10.58.

    cd research/explorations/paid-inversion-climb/synth/C/scripts && python3 cfpg_check.py && python3 cfpg_price.py

Inputs: out/cfpg_check.json (my replay; stock == production on 8/8 x1 blocks, 12 counters), the M1 all-block census
(research/composition-probes/open-strip-chain-precollapse/raw/census_strip_chain.txt), the P0 / M1P VM stage
diagnostics (same probe, raw/diag_w1.txt), vocab/prices.md and synth/INV1/wiring.md. Writes out/cfpg_price.{txt,json}.

Section R reproduces the inventor's figures from my counts at the inventor's prices. Section M is my pricing:
every correction is itemised with its source. Evidence class: PRICED (derived); no term here is MEASURED wall time.
"""
import json
import re
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[5]
PROBE = REPO / "research/composition-probes/open-strip-chain-precollapse/raw"
J = json.loads((HERE / "out/cfpg_check.json").read_text())["captures"]["totals"]
BAR, MISS = 10.58, 3.65
ARENA, ELIM_STALE, SEAL, WIRE = 9.819, 32.666, 10.766, 13.312
ELIM_LO, ELIM_MID, ELIM_HI = 18.2, 22.4, 24.6        # prices.md corrections table (PRICED, derived)
PUT, PUT_BYTE = 5.55, 0.095
WIRE_BAND, SEAL_BAND, WIRE_LIT_MEAS, SEAL_LIT_M1 = 8.65, 9.3, 3.75, 6.6
EMIT = 4.12                                          # inventor's gap-node emission price (arena split 7.29/4.12)
OUT = []


def log(s=""):
    print(s)
    OUT.append(s)


def census():
    t = (PROBE / "census_strip_chain.txt").read_text()
    row = lambda tag: {k: float(v) for k, v in re.findall(r"(\w+)=\s*([\d.]+)", re.search(tag + r"\s*:(.*)", t).group(1))}
    hist = {int(a): int(b) for a, b in re.findall(r"len\s+(\d+)\s*:\s*(\d+) chains", t)}
    return row("STOCK"), row("M1_EXACT"), hist


def diag():
    """Median over reps of each W=1 VM stage (ms x4 VM) per arm; M1P has one rep."""
    t = (PROBE / "diag_w1.txt").read_text()
    arms = {}
    for arm, body in re.findall(r"DIAG arm=(\w+) .*?\| ms: (.*?) \|", t):
        for k, v in re.findall(r"(\w+)=([\d.]+)", body):
            arms.setdefault(arm, {}).setdefault(k, []).append(float(v))
    med = lambda xs: sorted(xs)[len(xs) // 2]
    return {a: {k: med(v) for k, v in d.items()} for a, d in arms.items()}


ST, M1, HIST = census()
DG = diag()
X1_STEPS, X1_PUTS, X1_NODES, X1_NS = ST["steps"], ST["puts"], ST["nodes"], ST["strips"]
GAPS_ALL = ST["dom_g"] + ST["img_g"]


def counts(name):
    """All-block x1 counts from the census (scaled capture ratios only where the census has none); dev by bytes."""
    t = J[name]
    d = lambda k: t[f"stock_{k}"] - t[f"fold_{k}"]
    c = dict(cap_ns=t["ns"], cap_abs=t["links"])
    if name == "x1":
        c.update(ns=X1_NS, ab=X1_NS - M1["strips"], rm_nodes=X1_NODES - M1["nodes"], rm_steps=X1_STEPS - M1["steps"],
                 rm_puts=X1_PUTS - M1["puts"], steps=X1_STEPS, puts=X1_PUTS, nodes=X1_NODES,
                 chains2=M1["strips"] - HIST[1], gaps_all=GAPS_ALL)
        c["k_step"] = c["rm_steps"] / d("steps")
        c["k_ns"] = c["ns"] / t["ns"]
        rm_eq = d("eq") / d("init") * c["rm_nodes"]
        c["rm_bands"] = (c["rm_nodes"] - rm_eq) * d("bands") / d("final")
        c["p_scale"] = (c["ab"] / c["ns"]) / (t["links"] / t["ns"])
    else:
        s = 209_697_662 / t["n"]
        c.update(ns=t["ns"] * s, ab=t["links"] * s, rm_nodes=d("init") * s, rm_steps=d("steps") * s,
                 rm_puts=d("puts") * s, steps=t["stock_steps"] * s, puts=t["stock_puts"] * s,
                 nodes=t["stock_init"] * s, chains2=t["fold_chain_words"] * s,
                 gaps_all=(t["stock_dgaps"] + t["stock_igaps"]) * s, k_step=s, k_ns=s, rm_bands=d("bands") * s,
                 p_scale=1.0)
    c["rm_gaps"] = c["rm_nodes"] - c["ab"]
    c["word_bytes"] = c["ab"] + c["chains2"]
    c["frac_nodes"] = 1 - c["rm_nodes"] / c["nodes"]
    c["frac_steps"] = 1 - c["rm_steps"] / c["steps"]
    c["frac_final"] = t["fold_final"] / t["stock_final"]
    c["frac_bands"] = t["fold_bands"] / t["stock_bands"]
    mean = lambda a, b: (a + b) / 2
    c["misp_step"] = mean(t["stock_elim_mb"], t["stock_elim_mg"]) / t["stock_steps"]
    c["rm_misp"] = mean(d("elim_mb"), d("elim_mg")) * c["k_step"]
    sb = lambda k: t.get(f"stock_b{k}_mb", 0), lambda k: t.get(f"stock_b{k}_mg", 0)
    fb = lambda k: t.get(f"fold_b{k}_mb", 0), lambda k: t.get(f"fold_b{k}_mg", 0)
    fa = lambda k: t.get(f"fold_alt{k}_mb", 0), lambda k: t.get(f"fold_alt{k}_mg", 0)
    stock_b = [sb[j](101) + sb[j](102) for j in (0, 1)]
    c["stock_build_mb"] = stock_b[0]
    # the inventor's survivor-only model (gap test only at survivors, skip as a select) and the consistent select
    # model (the gap-emission branch runs on every strip, its condition `survivor && gap > 0`)
    c["m_inv"] = [(fa[j](105) + fa[j](106) + fa[j](107) - stock_b[j]) / t["ns"] for j in (0, 1)]
    c["m_sel"] = [(fb[j](103) + fb[j](104) + fb[j](105) - stock_b[j]) / t["ns"] for j in (0, 1)]
    L = {k[6:]: v for k, v in t.items() if k.startswith("lines_")}
    scale = c["ns"] / t["ns"]
    c["lines_seq_delta"] = (L["fold_seq"] - L["stock_seq"]) * scale
    c["lines_scat"] = L["fold_scattered"] * scale
    c["aa_delta"] = (t["stock_aa_flagged"] - t["fold_aa_flagged"]) * scale
    return c


def elim_saving(c, elim):
    e_misp = c["steps"] * c["misp_step"] * MISS * 1e-6 * (X1_STEPS / c["steps"])   # misp part of the x1 stage
    link_ns = (elim - e_misp - X1_PUTS * PUT * 1e-6) / X1_STEPS * 1e6
    return (c["rm_puts"] * PUT + c["rm_steps"] * link_ns + c["rm_misp"] * MISS) * 1e-6, link_ns


def reproduce(c, name):
    """The inventor's price_chainfold.py formulas on my counts (my predictor proxies; census chains2)."""
    S2R, link = elim_saving(c, ELIM_MID)
    S2C = max(ELIM_STALE * c["rm_steps"] / c["steps"], S2R * ELIM_STALE / ELIM_MID)
    share = c["stock_build_mb"] * c["k_ns"] * MISS * 1e-6 / ARENA if name == "x1" else 0.146
    S1R, S1C = c["rm_nodes"] * EMIT * (1 - share) * 1e-6, c["rm_nodes"] * EMIT * 1e-6
    S3R, S3C = c["rm_bands"] * SEAL_LIT_M1 * 1e-6, c["rm_bands"] * 13.0 * 1e-6
    S4R = c["rm_bands"] * WIRE_LIT_MEAS * 1e-6
    S4C = max(c["rm_bands"] * WIRE_BAND * 1e-6, 0.164 * WIRE * c["rm_bands"] / 188_000)
    ms = lambda per: c["ns"] * per * MISS * 1e-6
    costR = c["ns"] * (0.40 + 1.0 + 0.40) * 1e-6 + ms(c["m_inv"][0]) * c["p_scale"] + c["ab"] * 1.5e-6 \
        + c["chains2"] * PUT * 1e-6
    costF = c["ns"] * (0.20 + 0.5 + 0.20) * 1e-6 + ms(c["m_inv"][0]) + c["ab"] * 1.024e-6 \
        + (c["word_bytes"] * PUT_BYTE + c["chains2"] * 0.3) * 1e-6
    gR, gC = S1R + S2R + S3R + S4R, S1C + S2C + S3C + S4C
    p0 = 2.53 * (1 - c["rm_gaps"] / c["gaps_all"])
    return dict(S1=(S1R, S1C), S2=(S2R, S2C), S3=(S3R, S3C), S4=(S4R, S4C), gross=(gR, gC), cost=(costR, costF),
                net=gR - costR, ceil=gC - costF, c1_net=gR - costR + p0, c1_ceil=gC - costF + 3.04,
                c1_free=gR + p0, share=share, link=link)


def p0_increment(c):
    """P0 on what the fold leaves. Ratios from the W=1 VM diag medians (Q vs P0); each scaled by the driver it acts on.
    The VM `build` column excludes strip_ord, which the arena stage includes (map/code.md 5.5)."""
    q, p = DG["Q"], DG["P0"]
    build_r = (q["build"] - p["build"]) / (q["build"] + q["strip_ord"])
    build_c = (q["build"] - p["build"]) / q["build"]
    elim_r = (q["elim"] - p["elim"]) / q["elim"]
    seal_r = (p["seal"] - q["seal"]) / q["seal"]
    wire_r = (p["wire"] - q["wire"]) / q["wire"]
    R = dict(build=build_r * ARENA * c["frac_nodes"], elim=0.0,
             seal=-seal_r * SEAL * c["frac_final"], wire=-wire_r * WIRE * c["frac_bands"])
    C = dict(build=build_c * ARENA * c["frac_nodes"], elim=elim_r * ELIM_HI * c["frac_steps"],
             seal=-seal_r * SEAL * c["frac_final"], wire=0.0)
    # M1P (one noisy rep): P0's increment measured on top of M1 (disc folded into M1P's build)
    m1, m1p = DG["M1"], DG["M1P"]
    inc = dict(build=(m1["disc"] + m1["build"] - m1p["build"]), elim=m1["elim"] - m1p["elim"],
               seal=m1["seal"] - m1p["seal"], wire=m1["wire"] - m1p["wire"])
    P0inc = dict(build=q["build"] - p["build"], elim=q["elim"] - p["elim"], seal=q["seal"] - p["seal"],
                 wire=q["wire"] - p["wire"])
    m1p_x1 = dict(build=inc["build"] / (q["build"] + q["strip_ord"]) * ARENA, elim=inc["elim"] / q["elim"] * ELIM_MID,
                  seal=inc["seal"] / q["seal"] * SEAL, wire=inc["wire"] / q["wire"] * WIRE)
    return R, C, dict(ratios=dict(build_r=build_r, build_c=build_c, elim=elim_r, seal=seal_r, wire=wire_r),
                      m1p_vm=inc, p0_vm=P0inc, m1p_x1=m1p_x1)


def mine(c, name):
    t = J[name]
    S2R, link = elim_saving(c, ELIM_MID)
    S2lo, _ = elim_saving(c, ELIM_LO)
    S2hi, _ = elim_saving(c, ELIM_HI)
    share = c["stock_build_mb"] * c["k_ns"] * MISS * 1e-6 / ARENA if name == "x1" else 0.146
    sav = [("arena: removed node emissions (inventor's model, 4.12 ns a node net of the misp share)",
            c["rm_nodes"] * EMIT * (1 - share) * 1e-6, c["rm_nodes"] * EMIT * 1e-6),
           ("eliminate: puts + link work + misp at the corrected 22.4 (range %.2f-%.2f); ceiling 24.6 x step share"
            % (S2lo, S2hi), S2R, max(ELIM_HI * c["rm_steps"] / X1_STEPS, S2hi)),
           ("seal: removed literal bands, M1 measured 6.6 ns; ceiling elim_seal_band 9.3",
            c["rm_bands"] * SEAL_LIT_M1 * 1e-6, c["rm_bands"] * SEAL_BAND * 1e-6),
           ("wire: removed literal bands, measured coalescing 3.75 (dead-ends.tsv:251); ceiling wire_band 8.65",
            c["rm_bands"] * WIRE_LIT_MEAS * 1e-6, c["rm_bands"] * WIRE_BAND * 1e-6),
           ("RLE1: %.0f fewer aa bands flagged (hits identical); ceiling ~30 ns a flagged band" % c["aa_delta"],
            0.0, c["aa_delta"] * 30e-6)]
    ms = lambda per: c["ns"] * per * MISS * 1e-6
    msel = (ms(c["m_sel"][0]) + ms(c["m_sel"][1])) / 2 * c["p_scale"]
    cost = [("tile fill, L order (inventor 0.40 / 0.20 ns a strip)", c["ns"] * 0.40e-6, c["ns"] * 0.20e-6),
            ("probe + validate fused in the image pass (inventor 1.0 / 0.5)", c["ns"] * 1.0e-6, c["ns"] * 0.5e-6),
            ("selects for the skip, both passes (inventor 0.40 / 0.20)", c["ns"] * 0.40e-6, c["ns"] * 0.20e-6),
            ("build misp, consistent select model: gap branch on every strip (bimodal %.3f, gshare %.3f a strip; "
             "inventor's survivor-only %.3f)" % (c["m_sel"][0], c["m_sel"][1], c["m_inv"][0]),
             msel, min(ms(c["m_sel"][0]), ms(c["m_sel"][1]))),
            ("head-walk hops (dependent, L1; inventor 1.5 / 1.024 ns)", c["ab"] * 1.5e-6, c["ab"] * 1.024e-6),
            ("chain words: one put a chain >= 2 (census %.0f chains)" % c["chains2"], c["chains2"] * PUT * 1e-6,
             (c["word_bytes"] * PUT_BYTE + c["chains2"] * 0.3) * 1e-6),
            ("first-touch order: table + survivors' slots first written scattered in image order, minus the stock's "
             "sequential slot/gap lines (seq 2.22 / 0.67 ns, scattered 4.85 / 2.22 ns a line)",
             (c["lines_seq_delta"] * 2.22 + c["lines_scat"] * 4.85) * 1e-6,
             (c["lines_seq_delta"] * 0.67 + c["lines_scat"] * 2.22) * 1e-6),
            ("chain-node writes off the sequential stream (L2, 1.33 / 0.5 ns)", c["chains2"] * 1.33e-6,
             c["chains2"] * 0.5e-6),
            ("invariant I for never-written absorbed slots (B5; zero 2 link words, if the proof needs it)",
             c["ab"] * 0.37e-6, 0.0)]
    gR, gC = sum(x[1] for x in sav), sum(x[2] for x in sav)
    cR, cF = sum(x[1] for x in cost), sum(x[2] for x in cost)
    R, C, ev = p0_increment(c)
    pR, pC = sum(R.values()), sum(C.values())
    # optimistic P0 ceiling from the single disturbed M1P rep: no shrink on the fold, wire penalty ignored
    mx = ev["m1p_x1"]
    pC_m1p = mx["build"] + mx["elim"] * ELIM_HI / ELIM_MID + mx["seal"]
    # 1b: separate probe and compaction passes; survivors compact (sequential ids); gap tests at survivors only
    ab_loop = c["ab"] * 7.29 + c["rm_gaps"] * EMIT
    sav_b = [("arena: absorbed strips leave every build loop (7.29 ns) + removed gaps (4.12), net of the misp share",
              ab_loop * (1 - share) * 1e-6, ab_loop * 1e-6)] + sav[1:]
    mi = (ms(c["m_inv"][0]) + ms(c["m_inv"][1])) / 2 * c["p_scale"]
    lines_b = c["lines_seq_delta"] + (c["ns"] - c["ab"]) / 4
    stream = c["ns"] * 8 / 64
    cost_b = [cost[0],
              ("probe pass (image order) -> succ, absorbed, compacted image stream (inventor 1.3 / 0.7)",
               c["ns"] * 1.3e-6, c["ns"] * 0.7e-6),
              ("compaction pass (L order) -> survivors + merged domain gaps + ret_start (inventor 1.2 / 0.6)",
               c["ns"] * 1.2e-6, c["ns"] * 0.6e-6),
              cost[4],
              ("build misp, survivor-only gap tests (consistent here): mean / min of bimodal %.3f, gshare %.3f"
               % (c["m_inv"][0], c["m_inv"][1]), mi, min(ms(c["m_inv"][0]), ms(c["m_inv"][1]))),
              cost[5],
              ("first-touch: table + compact survivor slots (sequential) - stock lines (2.22 / 0.67 ns a line)",
               lines_b * 2.22e-6, lines_b * 0.67e-6),
              ("the two intermediate streams, 8 B a strip, a block old (2.22 / 0.67 ns a line)",
               stream * 2.22e-6, stream * 0.67e-6)]
    gbR, gbC = sum(x[1] for x in sav_b), sum(x[2] for x in sav_b)
    cbR, cbF = sum(x[1] for x in cost_b), sum(x[2] for x in cost_b)
    return dict(sav=sav, cost=cost, gross=(gR, gC), costs=(cR, cF), fold=(gR - cR, gC - cF), p0=(R, C, pR, pC),
                c1=(gR - cR + pR, gC - cF + pC), free=gR + pR, ev=ev, link=link, p0_c_m1p=pC_m1p,
                c1_m1p_ceil=gC - cF + pC_m1p, sav_b=sav_b, cost_b=cost_b, fold_b=(gbR - cbR, gbC - cbF),
                c1b=(gbR - cbR + pR, gbC - cbF + pC), c1b_m1p_ceil=gbC - cbF + pC_m1p, free_b=gbR + pR)


def main():
    res = {}
    for name in ("x1", "dev"):
        c = counts(name)
        r = reproduce(c, name)
        m = mine(c, name)
        res[name] = dict(counts=c, reproduce=r, mine={k: v for k, v in m.items() if k != "ev"}, ev=m["ev"])
        log(f"== {name}: ns {c['ns']:,.0f} absorbed {c['ab']:,.0f} rm_nodes {c['rm_nodes']:,.0f} "
            f"rm_gaps {c['rm_gaps']:,.0f} rm_steps {c['rm_steps']:,.0f} rm_puts {c['rm_puts']:,.0f} "
            f"rm_bands {c['rm_bands']:,.0f} chains2 {c['chains2']:,.0f} rm_misp {c['rm_misp']:,.0f} "
            f"p_scale {c['p_scale']:.3f}")
        log(f"   remaining: nodes {c['frac_nodes']:.3f} steps {c['frac_steps']:.3f} final {c['frac_final']:.3f} "
            f"bands {c['frac_bands']:.3f}; build misp a strip: inventor model {c['m_inv'][0]:.3f}/{c['m_inv'][1]:.3f}, "
            f"select model {c['m_sel'][0]:.3f}/{c['m_sel'][1]:.3f} (bimodal/gshare)")
        log(f"   first-touch lines (x1-scaled): sequential delta {c['lines_seq_delta']:,.0f}, scattered "
            f"{c['lines_scat']:,.0f}")
        log(f" R (inventor's formulas on my counts): arena {r['S1'][0]:.2f}/{r['S1'][1]:.2f} elim {r['S2'][0]:.2f}/"
            f"{r['S2'][1]:.2f} seal {r['S3'][0]:.2f}/{r['S3'][1]:.2f} wire {r['S4'][0]:.2f}/{r['S4'][1]:.2f} "
            f"gross {r['gross'][0]:.2f}/{r['gross'][1]:.2f} cost {r['cost'][0]:.2f}/{r['cost'][1]:.2f} "
            f"1a-bf NET {r['net']:.2f} ceiling {r['ceil']:.2f}; 1c NET {r['c1_net']:.2f} ceiling {r['c1_ceil']:.2f} "
            f"free {r['c1_free']:.2f} (link {r['link']:.3f} ns, misp share {r['share']:.3f})")
        log(" M savings (realistic / ceiling):")
        for w, a, b in m["sav"]:
            log(f"    {w:<118s} {a:6.2f} / {b:6.2f}")
        log(" M costs (realistic / floor):")
        for w, a, b in m["cost"]:
            log(f"    {w:<118s} {a:6.2f} / {b:6.2f}")
        R, C, pR, pC = m["p0"]
        log(" M P0 increment on the fold (realistic / ceiling): " +
            " ".join(f"{k} {R[k]:.2f}/{C[k]:.2f}" for k in R) + f"  total {pR:.2f} / {pC:.2f}")
        ev = m["ev"]
        log("   P0 VM ratios: " + " ".join(f"{k} {v:.4f}" for k, v in ev["ratios"].items()))
        log("   P0 on Q (VM ms x4, medians): " + " ".join(f"{k} {-v:+.2f}" for k, v in ev["p0_vm"].items()) +
            "; P0 on M1 = M1P - M1 (one rep): " + " ".join(f"{k} {-v:+.2f}" for k, v in ev["m1p_vm"].items()))
        mx = ev["m1p_x1"]
        log("   M1P-based increment at stage prices (elim at 22.4 if it transferred to BM8): " +
            " ".join(f"{k} {v:.2f}" for k, v in mx.items()) + f"  total {sum(mx.values()):.2f}, "
            f"without elim {sum(mx.values()) - mx['elim']:.2f}")
        log(f" M gross {m['gross'][0]:.2f} / {m['gross'][1]:.2f}  costs {m['costs'][0]:.2f} / {m['costs'][1]:.2f}  "
            f"fold NET {m['fold'][0]:.2f} ceiling {m['fold'][1]:.2f}")
        log(f" M 1c NET realistic {m['c1'][0]:.2f}  ceiling {m['c1'][1]:.2f}  free-fold realistic {m['free']:.2f}  "
            f"(bar {BAR}); ceiling without P0's elim transfer {m['c1'][1] - C['elim']:.2f}; with the optimistic "
            f"M1P-rep P0 ceiling ({m['p0_c_m1p']:.2f}) {m['c1_m1p_ceil']:.2f}")
        log(" M 1b variant, changed items (realistic / ceiling or floor):")
        for w, a, b in m["sav_b"][:1] + m["cost_b"]:
            log(f"    {w:<118s} {a:6.2f} / {b:6.2f}")
        log(f" M 1b fold NET {m['fold_b'][0]:.2f} ceiling {m['fold_b'][1]:.2f}; 1c/1b NET {m['c1b'][0]:.2f} "
            f"ceiling {m['c1b'][1]:.2f} (M1P-rep P0 ceiling {m['c1b_m1p_ceil']:.2f}) free-fold {m['free_b']:.2f}")
    (HERE / "out/cfpg_price.json").write_text(json.dumps(res, indent=1, default=float))
    (HERE / "out/cfpg_price.txt").write_text("\n".join(OUT) + "\n")


if __name__ == "__main__":
    main()
