"""Price the pair-quotient constructions against Strips->Bands (x1 ms = count_x1 x ns / 1e6).
Counts: pooled ratios from fresh8.jsonl / edge4.jsonl (pq.py) scaled by Open's exact x1 counts (map/prices.md s1).
Prices: map/prices.md s3 (stage pf / i9 10T floor) and s4 (i9 primitives), principal P9.3 (realised event price)."""
import json

X1 = dict(steps=2_668_970, init_nodes=1_802_974, bands=827_858, dups=837_753, strips=755_021)
# prices (ns)
P = dict(
    step_pf=11.00, step_floor=5.33, step_v6=4.50,            # s3 elimination row; i9f:162; i9p:5019
    seal_pf=11.68, seal_floor=5.92,                          # s3 elim_seal row
    construct_pf=11.69, construct_floor=7.79,                # s3 elim_construct row (per strip)
    wireband_pf=3.76, wireband_i9=8.65,                      # s3 wiring band_ns (provisional); i9p:5082
    radix=2.9,                                               # radix_pass_4b 10T, i9p:5111
    uf_p93=2.85,                                             # P9.3 realised exact-AVX2 interval-walk event (VM)
)


def pooled(path):
    rows = [json.loads(l) for l in open(path)]
    s = lambda f: sum(f(d) for d in rows)
    o = s(lambda d: d["open"]["steps"])
    return dict(
        blocks=[d["id"] for d in rows],
        ref_steps=s(lambda d: d["heur"]["refined"]["steps"]) / o,
        sgl_steps=s(lambda d: d["heur"]["refined_singletons_only"]["steps"]) / o,
        ref_nodes=s(lambda d: d["heur"]["refined"]["nodes"]) / s(lambda d: d["init_nodes"]),
        sgl_nodes=s(lambda d: d["heur"]["refined_singletons_only"]["nodes"]) / s(lambda d: d["init_nodes"]),
        ref_bands=s(lambda d: d["heur"]["refined"]["bands"]) / s(lambda d: d["open"]["bands"]),
        sgl_bands=s(lambda d: d["heur"]["refined_singletons_only"]["bands"]) / s(lambda d: d["open"]["bands"]),
        cons_per_node=s(lambda d: d["heur"]["constraints"]) / s(lambda d: d["init_nodes"]),
        exc_runs_per_node=s(lambda d: d["heur"]["refined"]["exc_runs"]) / s(lambda d: d["init_nodes"]),
        pairable_share=s(lambda d: d["open"]["mult_pairable"]) / s(lambda d: d["open"]["mult_dups"]),
        dss_share=s(lambda d: d["open"]["dSS"]) / o,
        gapnew_share=s(lambda d: d["open"]["gap_new"]) / o,
        dup_share=s(lambda d: d["open"]["mult_dups"]) / o,
    )


def ms(count, ns):
    return count * ns / 1e6


out = {}
for name, path in (("fresh8", "fresh8.jsonl"), ("edge4", "edge4.jsonl")):
    r = pooled(path)
    res = dict(pooled=r)
    for var, sk, nk, bk in (("refined (pair interiors + exception runs)", "ref_steps", "ref_nodes", "ref_bands"),
                            ("singletons-only split", "sgl_steps", "sgl_nodes", "sgl_bands")):
        dsteps = (r[sk] - 1) * X1["steps"]
        dnodes = (r[nk] - 1) * X1["init_nodes"]
        dbands = (r[bk] - 1) * X1["bands"]
        cons = r["cons_per_node"] * X1["init_nodes"]
        per_node_pf = 8.82 / X1["init_nodes"] * 1e6      # arena 8.82 ms x1 spread over init nodes (s2/s3)
        per_node_fl = X1["strips"] * P["construct_floor"] / X1["init_nodes"]
        tiers = {}
        for tier, ps, pseal, pnode, pwire in (("stage pf", P["step_pf"], P["seal_pf"], per_node_pf, P["wireband_pf"]),
                                              ("i9 floors 10T", P["step_floor"], P["seal_floor"], per_node_fl, P["wireband_i9"]),
                                              ("v6 step", P["step_v6"], P["seal_floor"], per_node_fl, P["wireband_pf"])):
            extra_steps = ms(dsteps, ps)
            extra_nodes = ms(dnodes, pnode)
            extra_bands = ms(dbands, pseal + pwire)
            phases = ms(cons, P["radix"]) + ms(cons, P["uf_p93"]) if var.startswith("refined") else 0.0
            tiers[tier] = dict(extra_steps_ms=round(extra_steps, 2), extra_nodes_ms=round(extra_nodes, 2),
                               extra_bands_ms=round(extra_bands, 2), phase_selection_ms=round(phases, 2),
                               saving_ms=round(-(extra_steps + extra_nodes + extra_bands + phases), 2),
                               saving_steps_only_ms=round(-extra_steps, 2))
        res[var] = dict(steps_x1=round(r[sk] * X1["steps"]), extra_steps_x1=round(dsteps),
                        extra_nodes_x1=round(dnodes), extra_bands_x1=round(dbands),
                        constraints_x1=round(cons), tiers=tiers)
    # generous piece-pairing reading: an involution on duplicate creators, zero overhead
    pair_steps = r["pairable_share"] * X1["dups"]
    res["piece-pairing cap (zero overhead)"] = dict(
        removable_steps_x1=round(pair_steps),
        saving_ms={k: round(ms(pair_steps, P[k]), 2) for k in ("step_v6", "step_floor", "step_pf")})
    out[name] = res
print(json.dumps(out, indent=1))
