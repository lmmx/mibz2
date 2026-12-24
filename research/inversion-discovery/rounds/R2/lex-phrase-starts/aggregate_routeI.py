"""aggregate routeI233.*.jsonl (+ all233.*.jsonl for B2, v) and price route I at floors (x1 ms)"""
import glob
import json
import sys

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B  # noqa: E402

R = [json.loads(l) for f in sorted(glob.glob("routeI233.*.jsonl")) for l in open(f)]
C = {json.loads(l)["id"]: json.loads(l) for f in sorted(glob.glob("all233.*.jsonl")) for l in open(f)}
fit, held = map(set, B.split())
C_V, C_W, C_P, C_S = 0.9326 + 0.2151, 0.2151, 5.9209, 7.7853   # i9f headroom floors (R1): chase+wire, wire, seal, strip
G_L2 = 1.33                                                   # rand_hop_mlp_open_l2 10T (i9p:4961)
MOVE = 0.9326                                                 # chase floor per dependent move (i9f)
for name, sel in (("all", lambda r: True), ("fit", lambda r: r["id"] in fit), ("held", lambda r: r["id"] in held)):
    rs = [r for r in R if sel(r)]
    t = lambda f: sum(f(r) for r in rs)
    n, r_, v = t(lambda r: r["n"]), t(lambda r: r["r"]), t(lambda r: C[r["id"]]["v"])
    print(f"## {name}: {len(rs)} blocks n {n:,} r {r_:,} v {v:,}")
    for nm in ("H", "HT"):
        V, k, P = t(lambda r: r[nm]["V"]), t(lambda r: r[nm]["k"]), t(lambda r: r[nm]["P_rl_unl"])
        print(f"  tour R={nm}: V {V:,} k {k:,} P_rl_unl {P:,} P_rl_adj {t(lambda r: r[nm]['P_rl_adj']):,}"
              f"  nav floor {V * C_V / 1e6 + P * C_P / 1e6:.2f} ms  +bookkeep {V * C_W / 1e6:.2f}  arena law (k-1) strips {(k - len(rs)) * C_S / 1e6:.2f}")
    keys = ["needed_stretches", "lam_closure", "lam_at_head", "lam_interior", "dep_edges", "dep_strict_decrease",
            "heads_covered_by_needed_ranges", "sum_len_head_starts", "nonhead_starts", "sum_off_nonhead",
            "sum_min_off_nonhead", "moves_nonhead_H", "moves_nonhead_HT"]
    for k in keys:
        print(f"  {k:32s} {t(lambda r: r[k]):>14,}")
    print(f"  lam dep depth max {max(r['lam_dep_depth_max'] for r in rs)}; mean {t(lambda r: r['lam_dep_depth_mean'] * r['r']) / r_:.3f};"
          f" cap hit {any(r['dep_rounds_cap_hit'] for r in rs)}; closure/r {t(lambda r: r['lam_closure']) / r_:.4f};"
          f" closure/needed {t(lambda r: r['lam_closure']) / t(lambda r: r['needed_stretches']):.4f};"
          f" covered heads/r {t(lambda r: r['heads_covered_by_needed_ranges']) / r_:.5f}")
    print(f"  head-start phrase bytes / n {t(lambda r: r['sum_len_head_starts']) / n:.4f}")
    VH = t(lambda r: r["HT"]["V"]); PH = t(lambda r: r["HT"]["P_rl_unl"]); kH = t(lambda r: r["HT"]["k"])
    nav = VH * C_V / 1e6 + PH * C_P / 1e6
    book = VH * C_W / 1e6
    lam = t(lambda r: r["lam_closure"]) * G_L2 / 1e6
    mv = t(lambda r: r["moves_nonhead_HT"]) * MOVE / 1e6
    b2 = sum(C[r["id"]]["B2_HuTails"]["floor_seal"] for r in rs)
    b2p = sum(C[r["id"]]["B2_HuTails"]["price_direct"] for r in rs)
    arena = (kH - len(rs)) * C_S / 1e6
    print(f"  ROUTE I (R = H u Tails tour + L3 lambda + text-order orbit merge + non-head moves), x1 ms:")
    print(f"    nav floor {nav:.2f} + bookkeeping {book:.2f} + lambda closure gathers {lam:.2f} + non-head moves {mv:.2f}"
          f" = {nav + book + lam + mv:.2f}   [B2(HT) lower bound in place of nav: {b2 + book + lam + mv:.2f}]")
    print(f"    + Open arena law (conditional) {arena:.2f} -> {nav + book + lam + mv + arena:.2f};"
          f"  B2(HT) at direct prices {b2p:.2f} (+ lam + moves {b2p + lam + mv:.2f})")
