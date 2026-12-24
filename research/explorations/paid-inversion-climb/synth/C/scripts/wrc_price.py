#!/usr/bin/env python3
"""wrc_price.py (climb b, seed-sys-wire-run-contract): charged pricing of the wiring-fused literal pull bodies
from the census counts (out/wrc_census_refined.json, out/wrc_census_refined_litsrc.json; run wrc_census.py
--refined and --refined --litsrc first). PRICED class: counts x measured prices, every item written out.
No new body has a wall time; nothing here is a measurement.

Units: ns per ORIGINAL retained row (shipped m), and x1 CPU ms = ns/row x 26,567,581 / 1e6. The held-out
column uses the held-out per-row ratios at the same m (an x1-equivalent), so the two regimes compare per row.

    python3 wrc_price.py > out/wrc_price.txt
"""
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
M_X1 = 26_567_581
BANDS_X1 = 827_858
BAR = 10.58

# prices (ns, ten threads, i9) and their sources
SAVE_OPT = 2.6 - 0.214   # prices.md:97 optimistic removed visit, less wire_row (the pulled row is still wired)
SAVE_REAL = 1.93         # theory-data.md:116, L249 measured removed visit (chase 1.39 + spelling 0.54)
SAVE_LOW = 1.10 + 0.54   # corrected chase hop (prices.md corrections) + L249 measured spelling per code
BR = 3.65                # branch_miss
L1, L2, L3 = 0.67, 1.33, 4.45        # rand_hop_mlp_open_l1/_l2/_l3
PUT = 5.55               # put_inline_le16 (realistic mint)
MINT_FLOOR = 1.5         # one 16 B load, byte insert, 16 B store, len store, counter: ~8 uops
GATHER_EL = (0.10, 0.15)  # vpgatherdd element, L1 (floor: 8 elements in ~5 cycles at 5.29 GHz)
LINE_FLOOR = 0.26        # independent gathers, ~10 fill buffers over a 14-cycle L2 latency
L249_PATCH = 0.097 / 0.1979   # stops-c.md:428: eligible patch 0.097 ns/row for a 19.79% cut -> per pull
L249_FIXED = 0.088 + 0.057    # stops-c.md:427-428: order and bitset + classification, ns/row
TAX = (0.056, 0.096)     # prices.md whole-call reconciliation: traffic-neutral savings pay 5.6-13.6%
MARGIN = 1.3             # prices.md calibration: checked single-pricer bookkeeping read with a 1.3x margin


def ratios(res, grp, K):
    rows = [r for r in res if r["tag"].startswith(grp) and r["K"] == K]
    s = lambda k: sum(r[k] for r in rows)  # noqa: E731
    m, bands = s("m"), s("bands")
    g = s("g_l1") + s("g_l2") + s("g_miss")
    sp = [r for r in rows if "spell" in r]
    extra_miss = (sum(r["spell"]["l1miss_contr"] - r["spell"]["l1miss_orig"] for r in sp) / m) if sp else None
    lit = sum(r["lit"] * r["m"] for r in rows) / m
    return dict(P=s("pulled") / m, E=s("rows_elig") / m, Eb=s("rows_elig_bands") / m, bands_per_row=bands / m,
                X=s("rows_excl") / m, LIT=lit, RUNS=s("runs") / m,
                LB=s("lit_bands") / bands, BE=s("bands_elig") / bands, SE=s("seg_elig") / bands,
                BWP=s("bands_with_pull") / bands, MP=s("mint_pairs") / bands, MW=s("mint_words") / bands,
                G=1 + s("elig_lit_blocked") / s("pulled"), Lp=s("lines_pulled") / s("pulled"),
                l1=s("g_l1") / g, l2=s("g_l2") / g, l3=s("g_miss") / g, extra_miss=extra_miss,
                depth=[sum(r["pulled_by_depth"][i] for r in rows) / m for i in range(4)])


def price(r, grp, variant):
    """Items in ns per original row: (floor, realistic, realistic_anchored)."""
    B = BANDS_X1 / M_X1 if grp == "x1" else r["bands_per_row"]
    P, E = r["P"], r["E"]
    it = {}
    # Design: the wiring visits byte buckets in descending rank and sets the P bits of a bucket's literal
    # bands once the bucket is wired. Then P[t] = 1 exactly when t is a literal row whose bucket F(t) outranks
    # the current bucket a, i.e. P[t] alone is the eligibility test: no per-band F lookup or rank compare.
    # 1. LitMap (P bits) in wiring: the per-block clear of m/8 bytes and one bit range per literal band
    it["P bits (clear + set)"] = (r["LB"] * B * 1.0 + 0.125 * 0.006, r["LB"] * B * 2.0 + 0.125 * 0.05)
    # 2. descending-rank bucket order (a permutation of the 256-bucket loop; aa_band_starts become per-byte
    #    ranges); locality effect UNKNOWN
    it["bucket order"] = (0.0, 0.5e6 / M_X1)
    # 3. band mask: inline cap (len(w) <= 15) and the quartet-suffix flag, broadcast branch-free
    nb = B if variant == "all" else r["LB"] * B   # litsrc: only literal bands run the pull pass
    it["band mask"] = (nb * 0.3, nb * 0.6)
    # 4. P bit gather and test on every row of a band that passes the mask (all sources: every non-excluded
    #    row; litsrc: the rows of literal bands), plus the "any P lane in this 8-row group" branch, which
    #    mispredicts about once a run of pulls (floor 0.2, realistic 0.5 a run)
    rows_tested = (1 - r["X"]) if variant == "all" else r["LIT"]
    it["P test"] = (rows_tested * GATHER_EL[0] + r["RUNS"] * 0.2 * BR,
                    rows_tested * GATHER_EL[1] + r["RUNS"] * 0.5 * BR)
    # 5. edges[t] gather + blend for every P lane (pulled and blocked); realistic = L249's measured patch
    gfl = P * (r["G"] * GATHER_EL[0] + r["Lp"] * (1 - r["l1"]) * LINE_FLOOR)
    greal = P * (L249_PATCH + (r["G"] - 1) * GATHER_EL[1])
    it["edges[t] gather+patch"] = (gfl, greal)
    # 6. mints
    if variant == "all":
        it["mints (band, c)"] = (r["MP"] * B * MINT_FLOOR + r["SE"] * B * 0.10 * BR,
                                 r["MP"] * B * PUT + r["SE"] * B * 0.30 * BR)
    else:
        it["mints (pair table)"] = (r["BWP"] * B * 0.5 + r["MW"] * B * MINT_FLOOR + r["SE"] * B * 0.10 * BR,
                                    r["BWP"] * B * 1.5 + r["MW"] * B * PUT + r["SE"] * B * 0.30 * BR)
    # 7. RLE1 record restriction (AA and suffix records cut to their J(a,1) sub-range): a few per block
    it["rle1 records"] = (0.0, 0.05e6 / M_X1)
    # 8. dictionary growth in spelling (20 KiB LRU screen, UNKNOWN class) at the L2 MLP price
    it["dictionary growth"] = (0.0, (r["extra_miss"] or 0.0) * L2)
    return it


def main():
    res_all = json.loads((HERE / "out/wrc_census_refined.json").read_text())
    res_lit = json.loads((HERE / "out/wrc_census_refined_litsrc.json").read_text())
    out = {}
    for variant, res in (("all", res_all), ("lit", res_lit)):
        for grp in ("x1", "dev"):
            r = ratios(res, grp, 1)
            it = price(r, grp, variant)
            P = r["P"]
            g_opt, g_real, g_low = P * SAVE_OPT, P * SAVE_REAL, P * SAVE_LOW
            fl = sum(v[0] for v in it.values()) + TAX[0] * g_opt
            single = [k for k in it if k not in ("edges[t] gather+patch",)]
            real = sum(it[k][1] * MARGIN for k in single) + it["edges[t] gather+patch"][1] + TAX[1] * g_real
            real_nomargin = sum(v[1] for v in it.values()) + TAX[1] * g_real
            # anchored: L249's measured fixed classification cost instead of items 1-4, its patch, our mints etc.
            anch = (L249_FIXED + it["edges[t] gather+patch"][1] + [v for k, v in it.items() if k.startswith("mints")][0][1]
                    + it["rle1 records"][1] + it["dictionary growth"][1] + TAX[1] * g_real)
            # pessimistic gather: LRU-weighted MLP hop prices per line
            lru = P * (r["Lp"] * (r["l1"] * L1 + r["l2"] * L2 + r["l3"] * L3) + r["G"] * GATHER_EL[1])
            ms = lambda ns: ns * M_X1 / 1e6  # noqa: E731
            key = f"{variant}-{grp}"
            out[key] = dict(ratios=r, items={k: (ms(a), ms(b)) for k, (a, b) in it.items()},
                            gross_opt=ms(g_opt), gross_real=ms(g_real), gross_low=ms(g_low),
                            floor_costs=ms(fl), ceiling=ms(g_opt - fl), real_costs=ms(real), est=ms(g_real - real),
                            est_nomargin=ms(g_real - real_nomargin), est_anchored=ms(g_real - anch),
                            est_low_anchored=ms(g_low - anch + TAX[1] * (g_real - g_low)),
                            ceiling_corrected_chase=ms(P * (1.10 + 0.557 + 0.22) - (fl - TAX[0] * g_opt)
                                                       - TAX[0] * P * (1.10 + 0.557 + 0.22)),
                            ceiling_l249_chase=ms(P * (1.39 + 0.557 + 0.22) - (fl - TAX[0] * g_opt)
                                                  - TAX[0] * P * (1.39 + 0.557 + 0.22)),
                            est_anchored_no_dict_tax=ms(g_real - (anch - it["dictionary growth"][1] - TAX[1] * g_real)),
                            gather_lru_pessimistic=ms(lru), allowance_real_ns_per_row=(g_real - BAR * 1e6 / M_X1),
                            allowance_opt_ns_per_row=(g_opt - BAR * 1e6 / M_X1))
            print(f"== {key}: K=1, sources={'all bands' if variant == 'all' else 'literal bands only'}, "
                  f"regime={'x1' if grp == 'x1' else 'held-out'}")
            print(f"  pulled {P:.4f} of m; eligible rows {r['E']:.4f} (in bands with an eligible segment {r['Eb']:.4f}); P lanes per pull {r['G']:.3f}; lines per pull "
                  f"{r['Lp']:.3f} (LRU L1 {r['l1']:.3f} / L2 {r['l2']:.3f} / beyond {r['l3']:.3f}); mint pairs/band "
                  f"{r['MP']:.3f}, words/band {r['MW']:.3f}; extra dictionary misses/row {r['extra_miss']:.4f}")
            print(f"  gross saving x1 ms: optimistic {ms(g_opt):.2f} (2.386 ns), realistic {ms(g_real):.2f} (1.93), "
                  f"low {ms(g_low):.2f} (1.64)")
            for k, (a, b) in it.items():
                print(f"    {k:24s} floor {ms(a):6.2f}   realistic {ms(b):6.2f}")
            print(f"    {'first-touch tax':24s} floor {ms(TAX[0] * g_opt):6.2f}   realistic {ms(TAX[1] * g_real):6.2f}")
            print(f"  CEILING (opt gross - floors) {ms(g_opt - fl):6.2f} ms x1; with L249's measured chase removal "
                  f"(1.39 ns, ID-A's optimistic convention) {out[key]['ceiling_l249_chase']:6.2f}; with the corrected "
                  f"chase price (1.10) {out[key]['ceiling_corrected_chase']:6.2f}")
            print(f"  REALISTIC (1.3x margin on single-pricer items) {ms(g_real - real):6.2f}; no margin "
                  f"{ms(g_real - real_nomargin):6.2f}; L249-anchored {ms(g_real - anch):6.2f}; "
                  f"L249-anchored at the low visit price {out[key]['est_low_anchored']:6.2f}; L249-anchored without "
                  f"separate dictionary and tax charges (L249's measured 1.93 already carries its own) "
                  f"{out[key]['est_anchored_no_dict_tax']:6.2f}")
            print(f"  pessimistic gather at LRU-weighted MLP hop prices: {ms(lru):.2f} ms (vs realistic "
                  f"{ms(it['edges[t] gather+patch'][1]):.2f})")
            print(f"  allowance for ALL added costs to clear the bar: realistic {g_real - BAR * 1e6 / M_X1:.3f} ns/row "
                  f"({(g_real - BAR * 1e6 / M_X1) / P:.3f} ns a pull), optimistic {g_opt - BAR * 1e6 / M_X1:.3f} ns/row")
    # K >= 2: the marginal pulls over K = 1 (all sources)
    for grp in ("x1", "dev"):
        r1, r3 = ratios(res_all, grp, 1), ratios(res_all, grp, 3)
        dP = r3["P"] - r1["P"]
        B = BANDS_X1 / M_X1 if grp == "x1" else r1["bands_per_row"]
        dMP = (r3["MP"] - r1["MP"]) * B          # new (band, word(t)) pairs per row
        deep = r3["depth"][1] + r3["depth"][2]    # pulls whose target is itself merged (needs a per-row lookup)
        ms = lambda ns: ns * M_X1 / 1e6  # noqa: E731
        sav_opt, sav_real = dP * SAVE_OPT, dP * SAVE_REAL
        cost_fl = deep * (1.0 + GATHER_EL[0]) + dP * r3["Lp"] * LINE_FLOOR + dMP * MINT_FLOOR
        cost_real = (deep * (1.5 + 0.30 * BR) + dP * L249_PATCH + dMP * PUT
                     + (r3["extra_miss"] - r1["extra_miss"]) * L2)
        print(f"== K=3 over K=1, all sources, {grp}: marginal pulls {dP:.4f} of m, merged-target pulls {deep:.4f}, "
              f"new (band, word) pairs {dMP:.4f}/row")
        print(f"  marginal saving: optimistic {ms(sav_opt):.2f}, realistic {ms(sav_real):.2f}; marginal cost floor "
              f"{ms(cost_fl):.2f}, realistic {ms(cost_real):.2f}; marginal ceiling {ms(sav_opt - cost_fl):.2f}, "
              f"marginal realistic {ms(sav_real - cost_real):.2f} ms x1")
        out[f"k3-{grp}"] = dict(dP=dP, deep=deep, dMP=dMP, marg_ceiling=ms(sav_opt - cost_fl),
                                marg_real=ms(sav_real - cost_real))
    (HERE / "out/wrc_price.json").write_text(json.dumps(out, indent=1) + "\n")


if __name__ == "__main__":
    main()
