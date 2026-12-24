#!/usr/bin/env python3
"""Pricing for the independent check of chainfold-nodebuild (1a-bf), climb C/b.

Reads out/cnb_check.captures.json (this checker's own replay, chainfold_nodebuild_check.py captures) and the
all-block M1 census (research/composition-probes/open-strip-chain-precollapse/raw/census_strip_chain.txt).
1. Reproduces the inventor's arithmetic (price_chainfold.py formulas, re-typed, not imported) from this
   checker's counts: 5.74 realistic / 12.64 ceiling x1.
2. Corrected pricing, every line cited. x1 ms over the 233 Open blocks; dev = 8 held-out-like captures scaled
   by bytes to 209,697,662 B, as the inventor did.
Evidence class: PRICED (counts x prices); no wall time exists for this body.
"""
import json
import math
import pathlib

HERE = pathlib.Path(__file__).resolve().parent
T = json.loads((HERE / "out/cnb_check.captures.json").read_text())["totals"]
BAR = 10.58
MISS = 3.65                       # vocab/prices.md branch_miss
EMIT, STRIP_NODE = 4.12, 7.29     # INV1/induction split of arena 9.819 (65 Ir a gap node, 115 Ir a strip node)
NS_PER_IR = STRIP_NODE / 115      # 0.0634 ns an Ir in the build (same split)
CREATE_IR = 20                    # creation-loop share of a strip node (node(): 4 stores + flat_atom + loop); estimate
PUT, PUT_BYTE = 5.55, 0.095       # put_inline_le16, put_byte
HOP_R, HOP_F = 1.5, 1.024         # dependent L1 hop realistic / rand_hop_l1
SEAL_LIT, SEAL_CEIL, SEAL_AVG = 6.6, 13.0, 9.3      # literal band (M1-derived), stage average, elim_seal_band
WIRE_LIT, WIRE_BAND = 3.75, 8.65                    # dead-ends.tsv:251; wire_band (prices.md currency law)
WIRE_M1 = 0.164 * 13.312                            # inventor's M1 VM ratio (pre-branchless wire kernel)
ELIM_R, ELIM_STALE, ELIM_HI = 22.4, 32.666, 24.6    # derived BM8-era; stale 0.5.33; top of corrected 18.2-24.6
M1_RATIO = 0.76                                     # M1 measured: elim -15.48% for -20.4% steps (pre-BM8)
WR10, WR1, RD10, RD1 = 0.6196, 0.0596, 0.3035, 0.0475   # seq_write/read_dram_byte ns/B, 10t / 1t
FT_NS_B = 41.34e6 / 209.7e6       # first touch 41.34 ms x1 over 209.7 MB fresh output = 0.197 ns/B
X1_STEPS, X1_PUTS = 2_668_970, 1_647_746
X1_OUT_BYTES = 209_697_662        # x1 output bytes (B/B denominator; prices.md "209.7 MB of fresh output")
WORKERS, N_MAX = 10, 900_000
SEARCH_NS, SEARCH_NS_F = 15.0, 5.0   # one cmp2/cmp3_single_hop binary-search step (estimate)


def census():
    """All-block x1 counts from the M1 census (233 blocks, L=16, M1_EXACT)."""
    hist = [368788, 59586, 23586, 12866, 6314, 2878, 2213, 1354, 976, 663, 654, 453, 322, 266, 194, 236]
    chains2 = sum(hist[1:]) + 1185                     # len 2..16 + 17+
    strips_in_chains2 = 755_021 - 368_788
    return dict(ns=755_021, ab=272_487, rm_nodes=1_802_974 - 1_133_943, rm_steps=X1_STEPS - 2_123_725,
                rm_puts=X1_PUTS - 1_285_185, chains2=chains2, chain_bytes=strips_in_chains2, blocks=233,
                gaps=544_612 + 503_341)


def regime(name):
    t = T[name]
    cap_ns, cap_ab = t["ns"], t["fold_absorbed"]
    d = lambda k: t[f"stock_{k}"] - t[f"fold_{k}"]
    site = lambda shape, s, k="b": t[f"site_{shape}_{s}_{k}"]
    if name == "x1":
        C = census()
        ns, ab = C["ns"], C["ab"]
        rm_nodes, rm_steps, rm_puts = C["rm_nodes"], C["rm_steps"], C["rm_puts"]
        k_step = rm_steps / d("steps")
        k_abs = ab / cap_ab
        rm_bands = d("lit") * rm_nodes / d("init_nodes")           # inventor: 187,969
        chains2_inv = t["fold_chains_ge2"] * k_abs                 # inventor: 120,843
        chains2, chain_bytes = C["chains2"], C["chain_bytes"]      # census: 113,746 / 386,233
        p_scale = (ab / ns) / (cap_ab / cap_ns)
        blocks = 233
        steps_all = X1_STEPS
    else:
        s = 209_697_662 / t["n"]
        ns, ab = cap_ns * s, cap_ab * s
        rm_nodes, rm_steps, rm_puts = d("init_nodes") * s, d("steps") * s, d("puts") * s
        k_step = k_abs = s
        rm_bands = d("lit") * s
        chains2_inv = chains2 = t["fold_chains_ge2"] * s
        chain_bytes = t["fold_chain_bytes"] * s
        p_scale = 1.0
        blocks = 8 * s
        steps_all = t["stock_steps"] * s
    rm_gaps = rm_nodes - ab
    out = dict(name=name, ns=ns, ab=ab, rm_nodes=rm_nodes, rm_gaps=rm_gaps, rm_steps=rm_steps, rm_puts=rm_puts,
               rm_bands=rm_bands, chains2=chains2, chain_bytes=chain_bytes, p_scale=p_scale, k_step=k_step)

    # ---------------- 1. inventor's arithmetic, re-typed (price_chainfold.py lines 33-116), on this replay
    misp_step = (t["stock_E_bimodal"] + t["stock_E_gshare"]) / 2 / t["stock_steps"]
    e_misp_ms = X1_STEPS * misp_step * MISS * 1e-6
    link_ns = (ELIM_R - e_misp_ms - X1_PUTS * PUT * 1e-6) / X1_STEPS * 1e6
    rm_misp = (d("E_bimodal") + d("E_gshare")) / 2 * k_step
    S2_R = (rm_puts * PUT + rm_steps * link_ns + rm_misp * MISS) * 1e-6
    S2_C = max(ELIM_STALE * rm_steps / steps_all, S2_R * ELIM_STALE / ELIM_R)
    share = (site("stock", "D_gap") + site("stock", "I_gap")) * (ns / cap_ns) * MISS * 1e-6 / 9.819 \
        if name == "x1" else 0.146
    S1_R, S1_C = rm_nodes * EMIT * (1 - share) * 1e-6, rm_nodes * EMIT * 1e-6
    S3_R, S3_C = rm_bands * SEAL_LIT * 1e-6, rm_bands * SEAL_CEIL * 1e-6
    S4_R = rm_bands * WIRE_LIT * 1e-6
    S4_C = max(rm_bands * WIRE_BAND * 1e-6, WIRE_M1 * rm_bands / 188_000) if name == "x1" \
        else max(rm_bands * WIRE_BAND * 1e-6, WIRE_M1 * rm_bands / 188_000)
    # inventor's mispredict line: branchy-fold gap sites (survivor-only) + head walk, skips free
    branchy_gap = site("branchy", "I_gap") + site("branchy", "D_gap")
    stock_gap = site("stock", "I_gap") + site("stock", "D_gap")
    inv_m = (site("branchy", "D_walk") + branchy_gap - stock_gap) / cap_ns
    inv_misp_R = ns * inv_m * p_scale * MISS * 1e-6
    inv_cost_R = ns * 0.40e-6 + ns * 1.0e-6 + ns * 0.40e-6 + inv_misp_R + ab * HOP_R * 1e-6 + chains2_inv * PUT * 1e-6
    word_F_inv = ((cap_ab + t["fold_chains_ge2"]) * k_abs * PUT_BYTE + chains2_inv * 0.3) * 1e-6
    inv_cost_F = ns * 0.20e-6 + ns * 0.5e-6 + ns * 0.20e-6 + 0.39 * (1 if name == "x1" else inv_misp_R / 0.435) \
        + ab * HOP_F * 1e-6 + word_F_inv
    inv_gross_R, inv_gross_C = S1_R + S2_R + S3_R + S4_R, S1_C + S2_C + S3_C + S4_C
    out["inventor"] = dict(S1=(S1_R, S1_C), S2=(S2_R, S2_C), S3=(S3_R, S3_C), S4=(S4_R, S4_C), share=share,
                           link_ns=link_ns, rm_misp=rm_misp, misp_line=inv_misp_R, inv_m_per_strip=inv_m,
                           gross=(inv_gross_R, inv_gross_C), cost=(inv_cost_R, inv_cost_F),
                           net=(inv_gross_R - inv_cost_R, inv_gross_C - inv_cost_F))

    # ---------------- 2. corrected pricing
    rows = []   # (item, realistic_ms, floor_or_ceiling_ms, class, note)
    # savings
    a_R = (rm_gaps * EMIT * (1 - share) + ab * CREATE_IR * NS_PER_IR) * 1e-6
    rows.append(("saving: arena, removed gap emissions x 4.12 x (1-share) + absorbed strips at the creation-loop "
                 "share only (their two list appends still execute as selects)", a_R, S1_C, "saving"))
    e_M1 = M1_RATIO * rm_steps * ELIM_R / X1_STEPS
    e_R = (e_M1 + S2_R) / 2
    e_C = max(rm_steps * ELIM_HI / X1_STEPS,
              (rm_puts * PUT + rm_steps * (ELIM_HI - X1_STEPS * t["stock_E_bimodal"] / t["stock_steps"] * MISS * 1e-6
                                           - X1_PUTS * PUT * 1e-6) / X1_STEPS * 1e6
               + d("E_bimodal") * k_step * MISS) * 1e-6)
    rows.append(("saving: eliminate, mean of M1 0.76x (%.2f) and component model (%.2f); ceiling at the top of the "
                 "corrected 18.2-24.6 range, not the stale 32.666" % (e_M1, S2_R), e_R, e_C, "saving"))
    rows.append(("saving: seal, removed literal bands x 6.6 (ceiling 13.0 stage average)", S3_R, S3_C, "saving"))
    rows.append(("saving: wire, removed literal bands x 3.75 (ceiling wire_band 8.65)", S4_R,
                 rm_bands * WIRE_BAND * 1e-6, "saving"))
    gross_R = sum(r[1] for r in rows)
    gross_C = sum(r[2] for r in rows)
    # costs
    costs = []
    costs.append(("probe + validate in the image pass, 1.0 ns a strip (floor 0.5)", ns * 1.0e-6, ns * 0.5e-6))
    costs.append(("select skips, 0.40 ns a strip (floor 0.20)", ns * 0.40e-6, ns * 0.20e-6))
    walk = site("bf_v1", "D_walk") + site("bf_v1", "D_hop")
    emit_fold = site("bf_v1", "I_emit") + site("bf_v1", "D_emit")
    fb = site("bf_v1", "D_fb1") + site("bf_v1", "D_fb2") - site("stock", "D_fb1") - site("stock", "D_fb2")
    delta_b = t["scr_bf_v1_bimodal"] - t["scr_stock_bimodal"]
    delta_g = t["scr_bf_v1_gshare"] - t["scr_stock_gshare"]
    misp_R = ns * delta_b / cap_ns * p_scale * MISS * 1e-6
    misp_F = ns * (walk + (emit_fold - stock_gap) / 2 + fb) / cap_ns * p_scale * MISS * 1e-6
    misp_G = ns * delta_g / cap_ns * p_scale * MISS * 1e-6
    costs.append(("net build mispredicts of the consistent select shape bf_v1 (bimodal %+d on the captures: walk+hop "
                  "%d, emission %+d, fb %+d; gshare %+d = %.2f ms)" % (delta_b, walk, emit_fold - stock_gap, fb,
                                                                     delta_g, misp_G), misp_R, misp_F))
    costs.append(("head-walk hops x 1.5 ns (floor 1.024)", ab * HOP_R * 1e-6, ab * HOP_F * 1e-6))
    costs.append(("chain words, one tape append a chain >= 2 x 5.55 (floor byte stores)", chains2 * PUT * 1e-6,
                  (chain_bytes * PUT_BYTE + chains2 * 0.3) * 1e-6))
    costs.append(("cycle guard (no cyclic block in either regime)", 0.0, 0.0))
    # new: StripTileDir line traffic
    fill_l = t["lines_fill"] / cap_ns
    probe_l = (t["lines_union"] - t["lines_fill"]) / cap_ns
    dirty = (fill_l * ns + t["lines_fill"] / 8 * blocks) / 2
    probe_only = (probe_l * ns + (t["lines_union"] - t["lines_fill"]) / 8 * blocks) / 2
    fill1, fill10 = dirty * 64 * WR1 * 1e-6, dirty * 64 * WR10 * 1e-6
    pr1, pr10 = probe_only * 64 * RD1 * 1e-6, probe_only * 64 * RD10 * 1e-6
    tr1, tr10 = fill1 + pr1, fill10 + pr10
    bpb = (dirty * 128 + probe_only * 64) / X1_OUT_BYTES
    # the fold's arena first-writes fewer lines (fewer gap nodes; absorbed slots are holes) and its tape fewer bytes
    ar_scale = (ns / cap_ns + blocks / 8) / 2
    arena_less = (t["arena_lines_stock"] - t["arena_lines_fold"]) * ar_scale
    tape_less = (t["stock_put_bytes"] - t["fold_put_bytes"] - t["fold_chain_bytes"]) * ar_scale
    bpb_net = bpb - (arena_less * 128 + tape_less * 2) / X1_OUT_BYTES
    arena10 = arena_less * 64 * WR10 * 1e-6
    fill_c_R, fill_c_F = ns * 0.40e-6, ns * 0.20e-6
    fill_R, fill_F = max(fill_c_R, 1.5 * fill1) + 1.5 * pr1, max(fill_c_F, fill1) + pr1
    fill_10 = max(fill_c_R, fill10) + pr10
    out["table"] = dict(dirty_lines=dirty, probe_only_lines=probe_only, ms_1t=tr1, ms_10t=tr10, B_per_B=bpb,
                        fill_R=fill_R, fill_F=fill_F, fill_10t=fill_10, arena_lines_less=arena_less,
                        tape_bytes_less=tape_less, B_per_B_net=bpb_net, arena_lines_less_ms_10t=arena10)
    costs.insert(0, ("tile fill (replaces the creation loop) as a bandwidth-bound store loop: max(compute 0.40 ns a "
                     "strip, StripTileDir line traffic) + probe-only line reads. NEW traffic: %.0fk dirtied lines (RFO "
                     "+ writeback) + %.0fk probe-only lines; realistic 1.5 x the 1T DRAM price (floor 1T %.2f; 10t "
                     "saturated %.2f); +%.3f B/B" % (dirty / 1e3, probe_only / 1e3, tr1, tr10, bpb), fill_R, fill_F))
    ft = WORKERS * math.ceil(N_MAX / 16 * 2 / 4096) * 4096 * FT_NS_B * 1e-6
    costs.append(("NEW table first touch in a fresh call (10 workers x 28 pages; floor 0 if pooled)", ft, 0.0))
    costs.append(("NEW zero the unwritten absorbed slots so invariant I (narrow_sound) holds, 0.3 ns a slot", ab * 0.3e-6,
                  0.0))
    # straddling aa-band letters (fold has aa bands where stock had none): J(a,2)+J(a,3) steps on the 8 captures
    st_steps = T[name]["aa_straddle_search_steps"] * (233 / 8 if name == "x1" else 209_697_662 / T[name]["n"])
    costs.append(("NEW RLE1: letters whose merged literal band straddles [lo1,hi1) now run J(a,2)+J(a,3) "
                  "(no hit; exact), %d search steps a regime x 15 ns (floor 5)" % st_steps,
                  st_steps * SEARCH_NS * 1e-6, st_steps * SEARCH_NS_F * 1e-6))
    cost_R = sum(c[1] for c in costs)
    cost_F = sum(c[2] for c in costs)
    out["rows"], out["costs"] = rows, costs
    out["gross"], out["cost"] = (gross_R, gross_C), (cost_R, cost_F)
    out["net_R"], out["ceiling"] = gross_R - cost_R, gross_C - cost_F
    out["net_R_10t"] = gross_R - (cost_R - fill_R + fill_10) + arena10   # saturated: arena lines saved count too
    out["net_R_gshare"] = gross_R - (cost_R - misp_R + misp_G)
    out["free_fold_R"], out["free_fold_C"] = gross_R, gross_C
    out["ceiling_stale_elim"] = gross_C - e_C + S2_C - cost_F
    out["ceiling_inv_seal_wire_stale"] = S1_C + S2_C + S3_C + S4_C - cost_F
    out["no_table_R"] = out["net_R"] + fill_R - fill_c_R + ft
    out["no_table_C"] = out["ceiling"] + fill_F - fill_c_F
    return out


def show(o):
    i = o["inventor"]
    print(f"== {o['name']}: ns={o['ns']:,.0f} absorbed={o['ab']:,.0f} rm_nodes={o['rm_nodes']:,.0f} "
          f"rm_steps={o['rm_steps']:,.0f} rm_puts={o['rm_puts']:,.0f} rm_bands={o['rm_bands']:,.0f} "
          f"chains2={o['chains2']:,.0f} p_scale={o['p_scale']:.3f}")
    print(f"  INVENTOR (re-typed, this replay): arena {i['S1'][0]:.2f}/{i['S1'][1]:.2f} elim {i['S2'][0]:.2f}/"
          f"{i['S2'][1]:.2f} seal {i['S3'][0]:.2f}/{i['S3'][1]:.2f} wire {i['S4'][0]:.2f}/{i['S4'][1]:.2f} "
          f"gross {i['gross'][0]:.2f}/{i['gross'][1]:.2f} cost {i['cost'][0]:.2f}/{i['cost'][1]:.2f} "
          f"NET {i['net'][0]:.2f} realistic / {i['net'][1]:.2f} ceiling (link {i['link_ns']:.3f} ns, rm_misp "
          f"{i['rm_misp']:,.0f}, misp line {i['misp_line']:.2f} from {i['inv_m_per_strip']:+.4f} a strip, share "
          f"{i['share']:.3f})")
    print("  CORRECTED (realistic / ceiling-or-floor):")
    for r in o["rows"]:
        print(f"    {r[1]:6.2f} / {r[2]:6.2f}  {r[0]}")
    print(f"    {o['gross'][0]:6.2f} / {o['gross'][1]:6.2f}  GROSS (free-fold bound)")
    for c in o["costs"]:
        print(f"    {c[1]:6.2f} / {c[2]:6.2f}  {c[0]}")
    print(f"    {o['cost'][0]:6.2f} / {o['cost'][1]:6.2f}  COST")
    print(f"  NET realistic {o['net_R']:.2f}  ceiling {o['ceiling']:.2f}  (bar {BAR}); table and arena lines at 10t saturated: "
          f"{o['net_R_10t']:.2f}; gshare mispredict arm: {o['net_R_gshare']:.2f}; without the table (L1 directory): "
          f"{o['no_table_R']:.2f} / {o['no_table_C']:.2f}; ceiling with the stale eliminate: "
          f"{o['ceiling_stale_elim']:.2f}; with all the inventor's ceiling prices: {o['ceiling_inv_seal_wire_stale']:.2f}")
    tb = o["table"]
    print(f"  table: dirty {tb['dirty_lines']:,.0f} lines, probe-only {tb['probe_only_lines']:,.0f}, 1T {tb['ms_1t']:.2f} ms, "
          f"10t {tb['ms_10t']:.2f} ms, +{tb['B_per_B']:.3f} B/B; arena first-writes {tb['arena_lines_less']:,.0f} fewer "
          f"lines and the tape {tb['tape_bytes_less']:,.0f} fewer bytes, so net {tb['B_per_B_net']:+.3f} B/B; the 10t arm "
          f"credits the arena lines at {tb['arena_lines_less_ms_10t']:.2f} ms")


if __name__ == "__main__":
    res = {}
    for name in ("x1", "dev"):
        o = regime(name)
        show(o)
        res[name] = o
    (HERE / "out/cnb_check.price.json").write_text(json.dumps(res, indent=1, default=float))
