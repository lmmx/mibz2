"""Reconcile pricing: re-derive the checkpoint's E1 conversions from this reconcile's own Cachegrind outputs,
re-price with the W2 spi--check per-level stream formula, and assemble full-constructor ledgers
(dictionary, head pass, guards, working set) for the checkpoint's reductions. Frozen MODEL prices only."""
import json, subprocess, sys
CG = sys.argv[1]
R_S, HOPS, HEADS = 1_596_718, 1_412_488, 424_730
X1 = 26_567_581 / 13_042_101; RX1 = 7_632_909 * X1
NS_IR = 0.2048 / 4; BCM = 3.65; L2 = 1.33; L3 = 4.45; L3HIT_STREAM = 0.61; DRAM_STREAM = 18.9
REM, CONS, BAR = 110.42, 23.57, 9.80
def parse(path):
    out = subprocess.check_output(["cg_annotate", "--show=Ir,D1mr,D1mw,DLmr,DLmw,Bcm", path], text=True)
    res = {}
    for line in out.splitlines():
        if not line.startswith(">"): continue
        parts = line[1:].split(); vals = []
        for t in parts:
            t2 = t.replace(",", "")
            if t2.isdigit(): vals.append(int(t2))
            if len(vals) == 6: break
        sym = parts[-1].rstrip(":")
        for k in ("merge_compact", "merge_deg_only", "chase_chains_12", "collect_chain_heads"):
            if sym.endswith(k): res[k] = dict(zip(["Ir", "D1mr", "D1mw", "DLmr", "DLmw", "Bcm"], vals))
    return res
a, b = parse(CG + "/cg_core_l2.out"), parse(CG + "/cg_core_l3.out")
ms = lambda ns_run: ns_run * RX1 / 1e6
T = {}
for f in ("merge_deg_only", "merge_compact", "collect_chain_heads", "chase_chains_12"):
    ir, bc = a[f]["Ir"] / R_S, a[f]["Bcm"] / R_S
    l2r, l3r, l3w = a[f]["DLmr"] / R_S, b[f]["DLmr"] / R_S, b[f]["DLmw"] / R_S
    issue, misp = ir * NS_IR, bc * BCM
    ck_stream = l2r * (0.451 / 0.1855)                         # checkpoint: W2 merge3 ratio applied to all L2 misses
    w2_stream = (l2r - l3r) * L3HIT_STREAM + l3r * DRAM_STREAM + l3w * L3HIT_STREAM   # W2 spi--check s2 merge formula
    rand = l2r * L2 + l3r * L3
    T[f] = dict(Ir=round(ir, 3), Bcm=round(bc, 4), D1mr=round(a[f]["D1mr"] / R_S, 4), L2mr=round(l2r, 4), L3mr=round(l3r, 4), L3mw=round(l3w, 4),
                issue_ms=round(ms(issue), 2), misp_ms=round(ms(misp), 2), ck_stream_total=round(ms(issue + misp + ck_stream), 2),
                w2_stream_total=round(ms(issue + misp + w2_stream), 2), rand_total=round(ms(issue + misp + rand), 2), issue_bcm=round(ms(issue + misp), 2))
T["chase_chains_12"].update(Ir_hop=round(a["chase_chains_12"]["Ir"] / HOPS, 3), Bcm_hop=round(a["chase_chains_12"]["Bcm"] / HOPS, 4),
                            L2_hop=round(a["chase_chains_12"]["DLmr"] / HOPS, 4), D1_hop=round(a["chase_chains_12"]["D1mr"] / HOPS, 4))
net = lambda con: dict(net_1x=round(REM - CONS - con, 2), net_checked=round(REM - 1.3 * (CONS + con), 2))
FRONT, FIXED = 3.10, 4.08           # W2 spi--check estimates (front; roots + dict copies + meta + wiring + cheapest guard)
CORE = 0.625 * RX1 * 3.0 / 1e6      # checkpoint's assumed core term (no algorithm, no measurement)
DICT_SEG = 14.66                    # W1 B2 'dictionary by segments' price (9.35 M x 1.5 ns + Lambda x 0.017)
MERGE_FLOOR = 17.51                 # W2 22-Ir merge floor
led = {}
led["A_checkpoint_subtotal_rederived"] = round(FRONT + T["merge_compact"]["ck_stream_total"] + T["collect_chain_heads"]["issue_bcm"] + T["chase_chains_12"]["rand_total"] + FIXED, 2)
led["B_subtotal_W2_formula"] = round(FRONT + T["merge_compact"]["w2_stream_total"] + T["collect_chain_heads"]["rand_total"] + T["chase_chains_12"]["rand_total"] + FIXED, 2)
led["C_B_plus_core_plus_segment_dictionary"] = round(led["B_subtotal_W2_formula"] + CORE + DICT_SEG, 2)
led["D_checkpoint_floor"] = round(MERGE_FLOOR + T["chase_chains_12"]["issue_ms"] + CORE + FRONT + FIXED, 2)
led["E_floor_plus_measured_head_issue"] = round(led["D_checkpoint_floor"] + T["collect_chain_heads"]["issue_ms"], 2)
led["F_floor_plus_head_issue_plus_segment_dictionary"] = round(led["E_floor_plus_measured_head_issue"] + DICT_SEG, 2)
for k in list(led): led[k] = dict(constructor=led[k], **net(led[k]))
ELIM = 0.9931195960336827 * RX1; COMP = 1.5475718295555525 * RX1; OPEN_STEPS = 2_668_970
led["G_elimToSet_at_Open_BM8_step_price"] = dict(elim_steps_x1_M=round(ELIM / 1e6, 2), vs_open=round(ELIM / OPEN_STEPS, 2),
    ms_lo=round(ELIM * 6.8 / 1e6, 1), ms_hi=round(ELIM * 9.2 / 1e6, 1), compositions_x1_M=round(COMP / 1e6, 2))
bud_chk = (REM - BAR) / 1.3 - CONS; bud_1x = REM - CONS - BAR
rest = MERGE_FLOOR + DICT_SEG + FRONT + FIXED
led["H_required_prices"] = dict(budget_checked=round(bud_chk, 2), budget_1x=round(bud_1x, 2),
    elim_step_ns_checked=round((bud_chk - rest) * 1e6 / ELIM, 3), elim_step_ns_1x=round((bud_1x - rest) * 1e6 / ELIM, 3),
    composition_ns_checked=round((bud_chk - rest) * 1e6 / COMP, 3), composition_ns_1x=round((bud_1x - rest) * 1e6 / COMP, 3))
print(json.dumps(dict(functions=T, ledgers=led), indent=1))
