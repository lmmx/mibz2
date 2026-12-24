"""Charged budget for orbit-ruling-sets bodies on the Links -> Output hole (map/prices/price_body.py).

Counts: fractions measured on 13 blocks (r12.jsonl, oracle_bound.out) scaled to x1 (233 Open blocks).
Prices (10T, i9-prices.json atlas_primitives via plan.py; stage splits from map/prices.md s3):
  walked visit  = chase 1.433 (pf) / 1.605 (direct) + per-visit spell 0.493*60.427/m = 1.121 (pf) /
                  0.485*111.45/m = 2.035 (direct); + long spell 0.267*60.427/L = 9.45 (pf) / 0.145*111.45/L
                  = 9.46 (direct) per walked long visit (L = long_spells 1,707,792).
  ruler         = rand_hop_l2_128k (offset pass) + 4 x rand_hop_mlp_open_l3 (record map write+read, two
                  phase-3 piece gathers) + 1 branch_miss + 0.5 ns queue (estimate, labelled).
  bytes         = word_copy_chunk32_byte per output byte (scratch -> output; hot-cache price = favourable).
  settle        = 0.24 x spell_settle = 14.50 (pf); rle1 3.63 + crc 12.75 (direct); first touch 41.34 (direct,
                  added by price_body). Per-walked-step probe c_t = 0 here (favourable); break-even reported.
"""
import json, sys
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/map/prices")
import io, contextlib
with contextlib.redirect_stdout(io.StringIO()):
    import price_body as PB

M1, N1, L1 = 26_567_581, 209_697_662, 1_707_792
PF = dict(chase=1.433, visit=0.493 * 60.427 / M1 * 1e6, long=0.267 * 60.427 / L1 * 1e6, settle=0.24 * 60.427, resid=0.16)
DI = dict(chase=1.605, visit=0.485 * 111.45 / M1 * 1e6, long=0.145 * 111.45 / L1 * 1e6, settle=3.628 + 12.752, resid=0.0)

rows = [json.loads(l) for l in open("r12.jsonl")]
m13 = sum(r["m"] for r in rows)
lam13 = sum(r["visits_long"] for r in rows) / m13          # long visits per m (13 blocks) ~ L1/M1


def fam(name):
    S = sum(r["fam"][name]["S"] for r in rows) / m13
    U = sum(r["fam"][name]["U"] for r in rows) / m13
    lg = sum(r["fam"][name]["skip_long"] for r in rows) / m13
    return S, U, lg


def sel(feat, thr):
    g = lambda r, k: next(x[k] for x in r["select"][feat] if x["thr"] == thr)
    return (sum(g(r, "rulers") for r in rows) / m13, sum(g(r, "U") for r in rows) / m13,
            sum(g(r, "skip_long") for r in rows) / m13)


def lazy(L):
    c = sum(r["select"]["lazy"][str(L)]["claims"] for r in rows) / m13
    U = sum(r["select"]["lazy"][str(L)]["U"] for r in rows) / m13
    return c, U, U * 0.10          # skipped-long share not recorded for lazy: 10% of U (all-strand mix 9.3%)


agg = None
for l in open("oracle_bound.out"):
    if l.startswith("AGG "):
        agg = json.loads(l[4:])
orc = agg["cr25.9"]
ORACLE = (orc["sel"] / agg["m"], orc["U"] / agg["m"], None)   # long share folded into net below


def body(Sf, Uf, longf, c_t=0.0, honest=False):
    """favourable: 1 offset hop + 4 L3 hops (record w/r, 2 gathers) + 1 branch miss + 0.5 ns queue per ruler,
    scratch->output at the hot-cache chunk price. honest (static): + 1 branch miss (left-member detection)
    + 0.5 ns queue pop; honest (lazy claim): 2 offset nodes (claim segment + continuation), 3 branch misses
    (claim, stop, break), 1.0 ns push/pop; both honest forms add the 210 MB scratch as a DRAM stream
    (seq_memcpy_dram_byte 0.0307 ns/B 10T wall, i9p:4897) instead of the hot-cache chunk price."""
    S, U, sl = Sf * M1, Uf * M1, longf * M1
    walked, wlong = M1 - U, L1 - sl
    ops = {"rand_hop_l2_128k": S, "rand_hop_mlp_open_l3": 4 * S, "branch_miss": S, "word_copy_chunk32_byte": N1} if S else {}
    extra = 0.0
    if S and honest == "static":
        ops["branch_miss"] += S; extra = S * 0.5 / 1e6
    elif S and honest == "lazy":
        ops["rand_hop_l2_128k"] += S; ops["branch_miss"] += 2 * S; extra = S * 0.5 / 1e6
    if S and honest:
        extra += N1 * (0.0307 - 0.017) / 1e6
    cm = {}
    for route, p in (("par_fused", PF), ("direct", DI)):
        cm[route] = {"walked chase": walked * p["chase"] / 1e6, "walked per-visit spell": walked * p["visit"] / 1e6,
                     "walked long spells": wlong * p["long"] / 1e6, "settle": p["settle"], "resid rle1/crc": p["resid"],
                     "ruler queue 0.5 ns (estimate)": S * 0.5 / 1e6, "probe c_t per walked step": walked * c_t / 1e6,
                     "honest extras (queue pop, DRAM-stream scratch)": extra}
    v = PB.verdict(("Links",), ("Output",), ops, custom_ms=cm, quiet=True)
    return v, walked


out = {}
cases = {
    "OPEN_self_check (S=0,U=0)": (0.0, 0.0, 0.0),
    "static F_top1": fam("F_top1"), "static L_top1": fam("L_top1"), "static stride_8": fam("stride_8"),
    "static strand_starts (all)": fam("strand_starts"),
    "static strand starts ell>=2": sel("ell", 2), "static strand starts ell>=17": sel("ell", 17),
    "static strand starts ell>=32": sel("ell", 32),
    "DYNAMIC lazy claim L=4": lazy(4), "DYNAMIC lazy claim L=8": lazy(8), "DYNAMIC lazy claim L=16": lazy(16),
}
HONEST = {"HONEST static strand starts ell>=2": (sel("ell", 2), "static"),
          "HONEST static strand starts ell>=17": (sel("ell", 17), "static"),
          "HONEST static strand starts ell>=32": (sel("ell", 32), "static"),
          "HONEST lazy claim L=8": (lazy(8), "lazy"), "HONEST lazy claim L=16": (lazy(16), "lazy"),
          "HONEST-hot lazy claim L=8 (hot scratch)": (lazy(8), "lazyhot")}
print(f"{'case':34s} {'S/m':>7s} {'U/m':>6s} | pf body  margin  GB/s | di body  margin | c_t break-even pf/di (ns/walked step)")
for name, (Sf, Uf, lg) in cases.items():
    v, walked = body(Sf, Uf, lg)
    pf, di = v["par_fused"], v["direct"]
    be_pf = pf["margin_ms_x1"] * 1e6 / walked
    be_di = di["margin_ms_x1"] * 1e6 / walked
    out[name] = dict(S_per_m=Sf, U_per_m=Uf, skip_long_per_m=lg, par_fused=pf, direct=di, ct_break_even_pf=be_pf, ct_break_even_di=be_di)
    print(f"{name:34s} {Sf:7.4f} {Uf:6.3f} | {pf['body_ms_x1']:7.2f} {pf['margin_ms_x1']:7.2f} {pf['gb_s']:5.2f} | "
          f"{di['body_ms_x1']:7.2f} {di['margin_ms_x1']:7.2f} | {be_pf:6.3f} / {be_di:6.3f}")
for name, ((Sf, Uf, lg), mode) in HONEST.items():
    if mode == "lazyhot":
        v, walked = body(Sf, Uf, lg, honest="lazy")
        hot_fix = N1 * (0.0307 - 0.017) / 1e6
        for r in ("par_fused", "direct"):
            v[r] = dict(v[r]); v[r]["body_ms_x1"] -= hot_fix; v[r]["margin_ms_x1"] += hot_fix
    else:
        v, walked = body(Sf, Uf, lg, honest=mode)
    pf, di = v["par_fused"], v["direct"]
    be_pf = pf["margin_ms_x1"] * 1e6 / walked
    be_di = di["margin_ms_x1"] * 1e6 / walked
    out[name] = dict(S_per_m=Sf, U_per_m=Uf, skip_long_per_m=lg, par_fused=pf, direct=di, ct_break_even_pf=be_pf, ct_break_even_di=be_di)
    print(f"{name:34s} {Sf:7.4f} {Uf:6.3f} | {pf['body_ms_x1']:7.2f} {pf['margin_ms_x1']:7.2f} {'':5s} | "
          f"{di['body_ms_x1']:7.2f} {di['margin_ms_x1']:7.2f} | {be_pf:6.3f} / {be_di:6.3f}")
# ORACLE-optimal ruler selection (per strand, c_r = 25.9 ns): saving straight from oracle_bound.py (pf prices)
sav = orc["net_ns"] / agg["m"] * M1 / 1e6
fixed_bytes = 0.017 * N1 / 1e6
print(f"ORACLE per-strand optimum (c_r 25.9): selects {ORACLE[0]:.4f} m strands, U {ORACLE[1]:.3f} m; "
      f"saving <= {sav:.2f} ms pf before probes and before the walked-byte share of the scratch pass "
      f"(<= {fixed_bytes:.2f} ms); Links->Output replaced 98.66, bar budget 90.61, 10 GB/s cap 28.92 "
      f"=> needs saving >= 69.74; best possible body >= {98.66 - sav:.2f} ms")
out["ORACLE_optimum_cr25.9"] = dict(sel_per_m=ORACLE[0], U_per_m=ORACLE[1], saving_ms_pf_upper=sav)
json.dump(out, open("price.json", "w"), indent=1)
