#!/usr/bin/env python3
"""cdchk1_reprice.py (independent checker of CD1 `claim-dead-wx`, synth/C/feed-feed-scratch-residency.md s2).

Build-free, my own code: it imports nothing from scr_attr.py / scr_claim.py. It reads the inventor's output
(out/scr_claim.json) only to print the reproduction comparison. Evidence classes: PRICED (counts x recorded
prices), MEASURED (cited bundle values read from the repository's JSON), UNKNOWN (model shares, transfers).

Inputs:
  research/cost-map/results/block-costs.tsv                   233 Open x1 blocks (m, strips, init_nodes, num_pages)
  research/cost-map/results/i9-prices.json                    stage_counters_i9 (#3718, v0.5.33, x4 medians) and
                                                              atlas_primitives (distillate-i9 L3 curve, 10 threads)
  research/explorations/paid-inversion-climb/map/census-data/results/distinct-s20-blocks.tsv   held-out shape
  synth/C/scripts/out/cdchk1_rezero.json                       shipped tape re-zero share (cdchk1_rezero.py, MODEL)

    python3 -I research/explorations/paid-inversion-climb/synth/C/scripts/cdchk1_reprice.py
"""
import csv
import json
import math
import os

HERE = os.path.dirname(os.path.abspath(__file__))
INV = os.path.abspath(os.path.join(HERE, "..", "..", ".."))
REPO = os.path.abspath(os.path.join(INV, "..", "..", ".."))
RES = os.path.join(REPO, "research/cost-map/results")

LINE, BAR, GHZ = 64, 10.58, 4.9
BLOCKS_X4, OUT_X4 = 932, 838_800_784
KB_BPB = 1e3 * BLOCKS_X4 / OUT_X4           # 1 KB a block = this many B/B
WALL_MS, TRAFFIC_BPB, CEIL_GBS = 135.9, 4.121, 33.9
FAULTS_X1 = 218_452 / 4                      # in-situ faults (contended-first-touch extras.txt), x1 share
SLOPE_BELOW = 65.0                           # cycles a fault per GB/s below the operating point (w-composition C.3)
WALL_PER_MSX1 = 0.4126                       # wall ms a x1 ms at fixed traffic (C.3)
RUNT_SHARE_L278 = 186 / 233                  # tape re-zeroed by record(), VM, 4 workers (L278, measured count)
N_ANCH = 96
out = {}


def lines(b):
    return -(-int(b) // LINE)


def say(*a):
    print(*a, flush=True)


# ---------------------------------------------------------------- 1. counts, independently
def counts():
    rows = [r for r in csv.DictReader(open(os.path.join(RES, "block-costs.tsv")), delimiter="\t") if r["is_open"] == "1"]
    assert len(rows) == 233
    res = {}
    for arm, hdr_b in (("master", 16), ("pr3940", 20)):        # hdr: 4 ns words (master) / 5 ns (#3940 head)
        W = X_t = X_c = page_takes = 0
        for r in rows:
            m, ns, init, pages = (int(r[k]) for k in ("m", "strips", "init_nodes", "num_pages"))
            hot = hdr_b * ns + 16 * (init + 1)                 # hdr + arena (nodes only shrink: sc+eq = init-fin)
            W += lines(max(0, 4 * m - hot))
            # tape: 512 B pages (8 lines); 96 lanes end on a partial page, E[ceil(L/32)] = 4.5 of 8 lines used
            X_t += 8 * pages - int(round(N_ANCH * 3.5)) if pages > N_ANCH else 4 * pages
            X_c += 8 * pages + 28                              # claimed in 8-page groups: +3.5 pages a block
            page_takes += pages
        res[arm] = dict(W_lines_block=W / 233, W_lines_x1=W, X_touch_block=X_t / 233, X_claim_block=X_c / 233,
                        page_takes_x1=page_takes)
    return rows, res


# ---------------------------------------------------------------- 2. wiring / chase CPI-type excess, from counters
def cpi_parts():
    d = json.load(open(os.path.join(RES, "i9-prices.json")))
    sc = d["stage_counters_i9"]["default"]
    r = {}
    for st in ("wiring", "chase_or_walk"):
        s, t = sc["10t_stream"]["stages"][st], sc["10t_direct"]["stages"][st]
        x_ins = t["insns_x4_med"] - s["insns_x4_med"]
        x_cyc = t["cycles_x4_med"] - s["cycles_x4_med"]
        ins_cyc = x_ins / s["ipc"]
        r[st] = dict(route_excess_ms_x1=x_cyc / t["ghz"] / 1e6 / 4, insn_part_ms_x1=ins_cyc / t["ghz"] / 1e6 / 4,
                     cpi_part_ms_x1=(x_cyc - ins_cyc) / t["ghz"] / 1e6 / 4)
    a = d["atlas_primitives"]
    lat = {k: a[k]["ns_10t"] for k in ("rand_hop_l2_128k", "rand_hop_l3_1m", "rand_hop_l3_2m", "rand_hop_l3_4m",
                                         "rand_hop_dram_64m")}
    return r, lat


def main():
    rows, cnt = counts()
    say("== 1. counts (my code; block-costs.tsv, 233 Open x1)")
    for arm, c in cnt.items():
        say(f"  {arm}: W tail lines a block {c['W_lines_block']:.0f} (x1 {c['W_lines_x1'] / 1e6:.3f} M); "
            f"X tape touched {c['X_touch_block']:.0f}, claimed {c['X_claim_block']:.0f} a block; page takes x1 "
            f"{c['page_takes_x1']}")
    out["counts"] = cnt
    cm = cnt["master"]

    cpi, lat = cpi_parts()
    say("\n== 2. credit base (i9-prices.json stage_counters_i9 default, 10t_direct - 10t_stream; x1 ms)")
    for st, v in cpi.items():
        say(f"  {st}: route excess {v['route_excess_ms_x1']:.2f} = insns {v['insn_part_ms_x1']:.2f} + CPI-type "
            f"{v['cpi_part_ms_x1']:.2f}")
    say("  wiring topdown backend excess (synth/INV1/wiring.md s1, inventor's base): 7.63; whole 10T-direct backend 9.84, "
        "1T backend 1.33")
    out["cpi"] = cpi
    out["lat_10t_ns"] = lat
    WPOOL_CPI, WPOOL_INV = cpi["wiring"]["cpi_part_ms_x1"], 7.63
    CPOOL = cpi["chase_or_walk"]["cpi_part_ms_x1"]

    # ------------------------------------------------------------ 3. reproduce the inventor's arithmetic
    say("\n== 3. reproduction of the inventor's numbers (its parameters, my code)")
    s_rz = RUNT_SHARE_L278
    f_miss, f_nr = 16_400 / 22_106, (4.01 - 1.05) / 4.01
    wl = cm["W_lines_x1"]
    xl_claim = (1 - s_rz) * cm["X_claim_block"] * 233
    xl_touch = (1 - s_rz) * cm["X_touch_block"] * 233
    calls_W = 233 * 5
    calls_X = (1 - s_rz) * sum(-(-int(r["num_pages"]) // 8) for r in rows)
    call_ns = 35 / GHZ
    c_floor, c_real = 2 / GHZ, LINE / 45.0 * 1.3
    inv = {}
    inv["ceil_cost"] = ((wl + xl_claim) * c_floor + (calls_W + calls_X) * call_ns) * 1e-6
    inv["ceil"] = WPOOL_INV + CPOOL - inv["ceil_cost"]
    inv["real_cost"] = ((wl + xl_claim) * c_real + (calls_W + calls_X) * call_ns + 0.3 * cm["page_takes_x1"]) * 1e-6
    inv["real_stall"] = WPOOL_INV * (1 - 1.0 / 7.49) + CPOOL * 0.2 * 0.8
    inv["real"] = inv["real_stall"] - inv["real_cost"]
    inv["W_ceil"] = WPOOL_INV - wl * c_floor * 1e-6 - calls_W * call_ns * 1e-6
    inv["W_real"] = WPOOL_INV * (1 - 1.0 / 7.49) - (wl * c_real + calls_W * call_ns) * 1e-6
    rd_c = (wl * LINE + xl_touch * LINE) / 233 / 1e3
    rd_r = rd_c * f_miss * f_nr
    wb = (xl_claim - xl_touch) * LINE / 233 / 1e3
    inv["dBpB_ceil"], inv["dBpB_real"] = -(rd_c - wb) * KB_BPB, -(rd_r - wb) * KB_BPB
    try:
        sj = json.load(open(os.path.join(HERE, "out/scr_claim.json")))["arms"]["master"]
        theirs = dict(ceil=sj["WX"]["ceil"]["net_ms_x1"], real=sj["WX"]["real"]["net_ms_x1"],
                      W_ceil=sj["W"]["ceil"]["net_ms_x1"], W_real=sj["W"]["real"]["net_ms_x1"],
                      dBpB_ceil=sj["WX"]["ceil"]["dBpB"], dBpB_real=sj["WX"]["real"]["dBpB"])
    except (OSError, KeyError):
        theirs = {}
    for k in ("ceil", "real", "W_ceil", "W_real", "dBpB_ceil", "dBpB_real"):
        say(f"  {k:10s} mine {inv[k]:8.3f}   inventor {theirs.get(k, float('nan')):8.3f}")
    say(f"  reads removed a block: ceiling {rd_c:.1f} KB, realistic {rd_r:.1f} KB; over-claim write-back +{wb:.1f} KB")
    say("  internal inconsistency: the X claim (and its cost) acts on (1 - 186/233) = %.3f of blocks, but the ceiling "
        "credits the whole chase CPI pool %.2f" % (1 - s_rz, CPOOL))
    out["inventor_reproduced"] = {k: round(v, 3) for k, v in inv.items()}

    # ------------------------------------------------------------ 4. corrected pricing
    say("\n== 4. corrected pricing (x1 ms)")
    try:
        rz = json.load(open(os.path.join(HERE, "out/cdchk1_rezero.json")))
        s_rz_model = rz["w10"]["zeroed_byte_share"]
    except OSError:
        s_rz_model = None
    r_lo = lat["rand_hop_l3_1m"] / lat["rand_hop_dram_64m"]
    r_c = lat["rand_hop_l3_2m"] / lat["rand_hop_dram_64m"]
    r_hi = lat["rand_hop_l3_4m"] / lat["rand_hop_dram_64m"]
    mlp_lo, mlp_hi = 16, 12
    claim_ns = dict(floor=2 / GHZ, lo=lat["rand_hop_l3_1m"] / mlp_lo, c=lat["rand_hop_l3_2m"] / mlp_hi,
                    hi=lat["rand_hop_l3_4m"] / mlp_hi)
    per_line_stall = WPOOL_INV / wl * 1e6                   # ns a tail line, the inventor's measured-base rate
    say(f"  residual of a claimed line stored at an L3 hit (10T L3 hop / 10T DRAM hop): {r_lo:.3f} / {r_c:.3f} / "
        f"{r_hi:.3f} (inventor 1/7.49 = {1 / 7.49:.3f})")
    say(f"  claim price a cold line (ownership round trip at L3, {mlp_lo}-{mlp_hi} in flight): "
        + ", ".join(f"{k} {v:.2f}" for k, v in claim_ns.items()) + " ns (inventor realistic 1.85 = L280 warm 45 GB/s x 1.3)")
    say(f"  shipped tape re-zero share: L278 VM count {s_rz:.3f}; pool model at 10 workers {s_rz_model}")

    def wx(wpool, a_w, fnr, r, cl, s, a_x, r_x, xmode="prop"):
        Wg = wpool * a_w * fnr * (1 - r)
        Wc = (wl * cl + calls_W * call_ns) * 1e-6
        xclaim = (1 - s) * cm["X_claim_block"] * 233
        xtouch = (1 - s) * cm["X_touch_block"] * 233
        if xmode == "prop":
            Xg = CPOOL * (1 - s) * a_x * fnr * (1 - r_x)
        else:                                               # per-line bound at wiring's random-RFO rate
            Xg = min(CPOOL, xtouch * per_line_stall * 1e-6) * a_x * fnr * (1 - r_x)
        Xc = (xclaim * cl + (1 - s) * calls_X / (1 - s_rz) * call_ns + 0.3 * cm["page_takes_x1"] * (cl > 0.5)) * 1e-6
        return dict(W=Wg - Wc, X=Xg - Xc, WX=Wg - Wc + Xg - Xc, W_gross=Wg, X_gross=Xg, cost=Wc + Xc)

    cases = {
        "ceiling, CPI base 7.03, L278 re-zero, X per-line": (WPOOL_CPI, 1, 1, 0, claim_ns["floor"], s_rz, 1, 0, "line"),
        "ceiling, CPI base 7.03, model re-zero, X per-line": (WPOOL_CPI, 1, 1, 0, claim_ns["floor"], s_rz_model, 1, 0, "line"),
        "ceiling, backend 7.63, model re-zero, X per-line": (WPOOL_INV, 1, 1, 0, claim_ns["floor"], s_rz_model, 1, 0, "line"),
        "ceiling, backend 7.63, no re-zero, whole chase pool": (WPOOL_INV, 1, 1, 0, claim_ns["floor"], 0.0, 1, 0, "prop"),
        "realistic central": (WPOOL_CPI, 1.0, f_nr, r_c, claim_ns["c"], s_rz, 0.5, 0.05, "prop"),
        "realistic high": (WPOOL_CPI, 1.0, 1.0, r_lo, claim_ns["lo"], s_rz_model, 1.0, 0.05, "prop"),
        "realistic low (wiring half route confound)": (WPOOL_CPI, 0.5, f_nr, r_hi, claim_ns["hi"], s_rz, 0.3, 0.05, "prop"),
    }
    out["cases"] = {}
    for name, args in cases.items():
        v = wx(*args)
        out["cases"][name] = {k: round(x, 3) for k, x in v.items()}
        say(f"  {name:55s} W {v['W']:6.2f}  X {v['X']:6.2f}  WX {v['WX']:6.2f}   (stall {v['W_gross'] + v['X_gross']:5.2f}"
            f" - claim {v['cost']:4.2f})")
    say("  single-correction ladder from the inventor's realistic 5.09:")
    ladder = []
    base = dict(wpool=WPOOL_INV, a_w=1, fnr=1, r=1 / 7.49, cl=c_real, s=s_rz, a_x=1, r_x=0.2)
    steps = [("inventor parameters", {}), ("+ CPI-type base 7.03", dict(wpool=WPOOL_CPI)),
             ("+ no-RFO share on the stall too (0.738)", dict(fnr=f_nr)), ("+ L3-hit residual %.2f" % r_c, dict(r=r_c)),
             ("+ cold claim price %.2f ns" % claim_ns["c"], dict(cl=claim_ns["c"])),
             ("+ chase attribution 0.5 on non-re-zeroed blocks, residual 0.05", dict(a_x=0.5, r_x=0.05))]
    cur = dict(base)
    for lab, ch in steps:
        cur.update(ch)
        v = wx(cur["wpool"], cur["a_w"], cur["fnr"], cur["r"], cur["cl"], cur["s"], cur["a_x"], cur["r_x"])
        ladder.append((lab, round(v["WX"], 2)))
        say(f"    {lab:62s} WX {v['WX']:6.2f}")
    out["ladder"] = ladder

    # ------------------------------------------------------------ 5. per-removed-line implied prices
    say("\n== 5. implied price per removed DRAM line (cycles at 4.9 GHz) against in-situ measurements")
    rl_ceil = (wl + xl_touch)
    rl_real = rl_ceil * f_miss * f_nr
    for lab, ms, nl in (("inventor ceiling (12.43 stall)", WPOOL_INV + CPOOL, rl_ceil),
                        ("inventor W ceiling (7.63)", WPOOL_INV, wl),
                        ("CPI-type W ceiling (7.03)", WPOOL_CPI, wl),
                        ("inventor realistic (7.38 stall over realistic reads)", inv["real_stall"], rl_real),
                        ("checker realistic central (stall)", out["cases"]["realistic central"]["W_gross"]
                         + out["cases"]["realistic central"]["X_gross"], rl_real)):
        say(f"  {lab:55s} {ms * 1e-3 * GHZ * 1e9 / nl:6.1f} cycles a line ({nl / 1e6:.3f} M lines x1)")
    say("  in situ: L194 res:2/res:0 2.7 / 6.1 / 13.4; #3666 about 3; L189 PRICING-ERROR at ~53; OM1 STOP needed >= 11.9")
    say("  traffic-price frame (1.8 / 4.05 / 9.0 ms x1 per B/B, L194 via E1 check s4.4):")
    for lab, d in (("ceiling", inv["dBpB_ceil"]), ("realistic", inv["dBpB_real"])):
        cr = [-d * p for p in (1.8, 4.05, 9.0)]
        say(f"    {lab:9s} {d:+.3f} B/B -> credit {cr[0]:.2f} / {cr[1]:.2f} / {cr[2]:.2f}; net at the central claim cost "
            f"{out['cases']['realistic central']['cost']:.2f}: {cr[0] - out['cases']['realistic central']['cost']:.2f} / "
            f"{cr[1] - out['cases']['realistic central']['cost']:.2f} / {cr[2] - out['cases']['realistic central']['cost']:.2f}")
    out["per_line"] = dict(l194=[2.7, 6.1, 13.4], m3666=3)

    # ------------------------------------------------------------ 6. fault coupling, traffic, E2, route
    say("\n== 6. fault-rate coupling, traffic and the route")
    for lab, d, sav in (("ceiling", inv["dBpB_ceil"], out["cases"]["ceiling, CPI base 7.03, model re-zero, X per-line"]["WX"]),
                        ("realistic", inv["dBpB_real"], out["cases"]["realistic central"]["WX"])):
        dgbs = -d * OUT_X4 / (WALL_MS * 1e-3) / 1e9
        credit = FAULTS_X1 * SLOPE_BELOW * dgbs / (GHZ * 1e9) * 1e3
        tax = 0.056 * sav
        bpb = TRAFFIC_BPB + d
        wall = bpb * OUT_X4 / CEIL_GBS / 1e6
        say(f"  {lab:9s} dB/B {d:+.3f}: DRAM rate -{dgbs:.2f} GB/s -> fault credit +{credit:.2f} ms x1 (UNKNOWN transfer), "
            f"wall tax -{tax:.2f}; E2 {TRAFFIC_BPB} -> {bpb:.3f} B/B, floor {TRAFFIC_BPB * OUT_X4 / CEIL_GBS / 1e6:.1f} -> "
            f"{wall:.1f} ms = {OUT_X4 / wall / 1e6:.2f} GB/s cap (10 GB/s needs <= 3.39 B/B; cut >= 0.73 B/B: "
            f"{-d / 0.73:.0%} of it)")
        out[f"route_{lab}"] = dict(dBpB=round(d, 3), fault_credit=round(credit, 2), tax=round(tax, 2),
                                   e2_bpb=round(bpb, 3), e2_wall=round(wall, 1), share_of_073=round(-d / 0.73, 3))
    # sub-additivity: OM1 (checked 9.36 / 5.0, removes 0.4935 of induced traffic), #3936 O4 (covers 0.497 of the tail)
    for name, scale, oc, orl in (("OM1 checked", 0.507, 9.36, 5.0), ("#3936 O4", 0.503, None, None)):
        c = out["cases"]["ceiling, CPI base 7.03, model re-zero, X per-line"]["WX"] * scale
        rr = out["cases"]["realistic central"]["WX"] * scale
        extra = f"; with OM1: {oc + c:.2f} / {orl + rr:.2f}" if oc else ""
        say(f"  under {name}: CD1 x {scale}: {c:.2f} / {rr:.2f}{extra}")

    # ------------------------------------------------------------ 7. held-out shape
    say("\n== 7. held-out shape (distinct-s20, 142 blocks; nodes a strip 2.67 from the captures, x1 2.26 alternative)")
    held = list(csv.DictReader(open(os.path.join(INV, "map/census-data/results/distinct-s20-blocks.tsv")), delimiter="\t"))
    x1_nps = sum(int(r["init_nodes"]) for r in rows) / sum(int(r["strips"]) for r in rows)
    for nps in (2.6695, x1_nps):
        hl = [lines(max(0, 4 * int(r["m"]) - 16 * int(r["strips"]) - 16 * (int(nps * int(r["strips"])) + 1))) for r in held]
        hn = sum(int(r["n"]) for r in held) / len(held)
        eq_blocks = 209_697_662 / hn
        hlb = sum(hl) / len(hl)
        per_line = WPOOL_CPI / wl * 1e6
        ceil = hlb * eq_blocks * (per_line - claim_ns["floor"]) * 1e-6
        real = hlb * eq_blocks * (per_line * f_nr * (1 - r_c) - claim_ns["c"]) * 1e-6
        say(f"  nodes/strip {nps:.3f}: tail {hlb:.0f} lines a block; W per x1-equivalent volume: ceiling {ceil:.2f}, "
            f"realistic {real:.2f} (per-line stall carried from x1: UNKNOWN)")
        out[f"heldout_nps_{nps:.2f}"] = dict(tail_lines=round(hlb), ceil=round(ceil, 2), real=round(real, 2))

    # ------------------------------------------------------------ 8. what the bar needs
    say("\n== 8. what the bar needs on x1")
    need_w = BAR + out["cases"]["ceiling, CPI base 7.03, model re-zero, X per-line"]["cost"] \
        - out["cases"]["ceiling, CPI base 7.03, model re-zero, X per-line"]["X_gross"]
    say(f"  at the ceiling's other terms, the wiring pool would have to be >= {need_w:.2f} ms x1 of removable stall; the "
        f"whole 10T-direct wiring backend is 9.84, of which 1.33 is present at one thread with no capacity traffic")
    need_cyc = BAR * 1e-3 * GHZ * 1e9 / rl_real
    say(f"  at the realistic traffic, a removed DRAM line must be worth >= {need_cyc:.0f} cycles to reach the bar on its own")
    json.dump(out, open(os.path.join(HERE, "out/cdchk1_reprice.json"), "w"), indent=1)


if __name__ == "__main__":
    main()
