"""E1 -> x1 ms. Reads out/cg.{l2,l3}.{base,pre2,ceil,setup}.fn.json (cgsum.py of Cachegrind runs, run_cg.sh) and
out/lit-x1-train.jsonl (E0 counts) and prints the per-group formula prices, the calibration against the MODEL stage
table, and the base -> pre2 / base -> ceil deltas in x1 ms.

Formula (ten-worker clock 4.881 GHz, 0.2049 ns a cycle):
  ns = 0.2049 * Ir/4  +  1.33 * D1miss  +  4.45 * (LLmiss@256K - LLmiss@2M)  +  3.65 * mispredict
  LLmiss@2M (beyond a ten-worker L3 share) is the first touch of the freshly read input file (the strip list is cold
  only because the kernel reads it from disk); it is equal on both paths (base: arena_base, pre2/ceil: p1 or
  make_contracted) and is priced 0 on both.
x1 scaling: TRAIN totals x (x1 units / TRAIN units) per group: arena/constructor by strips (755,021), eliminate by
steps (2,668,970), seal by bands (827,858)."""
import json, os
D = os.path.dirname(os.path.abspath(__file__))
NS = 0.2049
def load(g, m):
    return json.load(open(f"{D}/out/cg.{g}.{m}.fn.json"))
cg = {(g, m): load(g, m) for g in ("l2", "l3") for m in ("base", "pre2", "pre3", "ceil", "setup")}
rows = [json.loads(l) for l in open(f"{D}/out/lit-x1-train.jsonl")]
T = {k: sum(r[k] for r in rows) for k in ("ns", "steps", "bands", "lit_steps", "premerged_bands", "N0", "c_N0")}
X1 = {"strips": 755_021, "steps": 2_668_970, "bands": 827_858}
SC = {"arena": X1["strips"] / T["ns"], "elim": X1["steps"] / T["steps"], "seal": X1["bands"] / T["bands"]}

def ev(m, fn):
    a, b = cg[("l2", m)].get(fn), cg[("l3", m)].get(fn)
    if a is None:
        return dict(Ir=0, D1=0, LL=0, LL3=0, Bm=0)
    return dict(Ir=a["Ir"], D1=a["D1mr"] + a["D1mw"] + a["I1mr"], LL=a["DLmr"] + a["DLmw"] + a["ILmr"],
                LL3=b["DLmr"] + b["DLmw"] + b["ILmr"], Bm=a["Bcm"] + a["Bim"])

def add(*es):
    return {k: sum(e[k] for e in es) for k in es[0]}

def sub(a, b):
    return {k: a[k] - b[k] for k in a}

def ns(e):
    parts = dict(issue=NS * e["Ir"] / 4, d1=1.33 * e["D1"], ll=4.45 * (e["LL"] - e["LL3"]), bm=3.65 * e["Bm"])
    return sum(parts.values()), parts

memx = {m: sub(ev(m, "__memcpy_avx_unaligned_erms"), ev("setup", "__memcpy_avx_unaligned_erms")) for m in ("base", "pre2", "pre3")}
G = {
    "base": {
        "arena": ev("base", "arena_base"),
        "elim": add(ev("base", "eliminate"), ev("base", "put_cold"), memx["base"]),
        "seal": add(ev("base", "assign_bottom"), ev("base", "seal_base")),
    },
    "pre2": {
        "arena": add(*(ev("pre2", f) for f in ("p1_dgaps_scatter", "p2_igaps", "p3_merge", "p4_coalesce", "arena_pre2"))),
        "elim": add(ev("pre2", "eliminate"), ev("pre2", "put_cold"), memx["pre2"]),
        "seal": add(ev("pre2", "assign_bottom_pre"), ev("pre2", "seal_pre")),
    },
    "pre3": {
        "arena": add(*(ev("pre3", f) for f in ("p1_dgaps_scatter", "p2_igaps", "p3_merge_m", "p4_coalesce", "arena_pre2"))),
        "elim": add(ev("pre3", "eliminate"), ev("pre3", "put_cold"), memx["pre3"]),
        "seal": add(ev("pre3", "assign_bottom_pre"), ev("pre3", "seal_pre")),
    },
    "ceil": {
        "arena": ev("ceil", "arena_base"),
        "elim": add(ev("ceil", "eliminate"), ev("ceil", "put_cold"), memx["pre2"]),
        "seal": add(ev("ceil", "assign_bottom_pre"), ev("ceil", "seal_pre")),
    },
}
MODEL = {"arena": (9.8, 9.8), "elim": (18.2, 24.6), "seal": (10.8, 10.8)}

def x1ms(group, e):
    return ns(e)[0] * SC[group] / 1e6

sub_fns = {f: ev("pre3", f) for f in ("p1_dgaps_scatter", "p2_igaps", "p3_merge_m", "p4_coalesce", "arena_pre2")}

print("TRAIN units:", T, "\nx1 scale:", {k: round(v, 4) for k, v in SC.items()})
print("\n-- formula x1 ms per group (issue / D1 / L2miss / mispredict)")
for path in G:
    for grp, e in G[path].items():
        t, p = ns(e)
        s = SC[grp] / 1e6
        print(f"{path:5s} {grp:6s} {t*s:7.3f}  = {p['issue']*s:6.3f} + {p['d1']*s:6.3f} + {p['ll']*s:6.3f} + {p['bm']*s:6.3f}"
              f"   Ir {e['Ir']:>12,} D1 {e['D1']:>9,} L2m {e['LL']-e['LL3']:>8,} Bm {e['Bm']:>9,}")
print("\n-- constructor overhead of the body over the free-contraction ceiling (arena group, x1 ms):")
for path in ("pre2", "pre3"):
    d = sub(G[path]["arena"], G["ceil"]["arena"])
    t, p = ns(d)
    s_ = SC["arena"] / 1e6
    print(f"   {path} raw {t*s_:6.3f} (issue {p['issue']*s_:.3f} d1 {p['d1']*s_:.3f} l2 {p['ll']*s_:.3f} bm {p['bm']*s_:.3f})"
          f"  calibrated x k_arena {t*s_*MODEL['arena'][0]/x1ms('arena', G['base']['arena']):6.3f}   Ir/strip {d['Ir']/T['ns']:.1f}")
print("\n-- pre3 constructor by function (x1 ms, arena scale)")
for f, e in sub_fns.items():
    t, p = ns(e)
    s = SC["arena"] / 1e6
    print(f"   {f:18s} {t*s:6.3f}   Ir/strip {e['Ir']/T['ns']:6.1f}  Bm/strip {e['Bm']/T['ns']:.3f}")
print("\n-- calibration k = MODEL stage / formula(base)")
K = {}
for grp in ("arena", "elim", "seal"):
    f = x1ms(grp, G["base"][grp])
    K[grp] = (MODEL[grp][0] / f, MODEL[grp][1] / f)
    print(f"   {grp:6s} formula {f:6.2f}  MODEL {MODEL[grp]}  k {K[grp][0]:.3f}-{K[grp][1]:.3f}")
print("\n-- deltas (base - path), x1 ms: raw formula | calibrated [lo, hi]")
out = {}
for path in ("ceil", "pre2", "pre3"):
    tot_raw, tot_lo, tot_hi = 0, 0, 0
    for grp in ("arena", "elim", "seal"):
        d = x1ms(grp, G["base"][grp]) - x1ms(grp, G[path][grp])
        lo, hi = sorted((d * K[grp][0], d * K[grp][1]))
        tot_raw += d; tot_lo += lo; tot_hi += hi
        out[(path, grp)] = (d, lo, hi)
        print(f"   {path:5s} {grp:6s} raw {d:+7.3f}  cal [{lo:+7.3f}, {hi:+7.3f}]")
    print(f"   {path:5s} TOTAL  raw {tot_raw:+7.3f}  cal [{tot_lo:+7.3f}, {tot_hi:+7.3f}]")
    out[(path, "total")] = (tot_raw, tot_lo, tot_hi)
e_b, e_p = G["base"]["elim"], G["pre2"]["elim"]
rm = T["lit_steps"]
print("\n-- per removed literal step (TRAIN):", {k: round((e_b[k] - e_p[k]) / rm, 3) for k in e_b},
      " formula ns", round((ns(e_b)[0] - ns(e_p)[0]) / rm, 2),
      " base ns/step", round(ns(e_b)[0] / T["steps"], 2), " Ir/step", round(e_b["Ir"] / T["steps"], 1))
removed_bands = T["bands"] - T["premerged_bands"]
print("-- removed bands TRAIN", removed_bands, "x1", round(removed_bands * SC["seal"]),
      "wire credit 3.5-4.0 ns:", round(removed_bands * SC["seal"] * 3.5e-6, 3), round(removed_bands * SC["seal"] * 4.0e-6, 3))
json.dump({f"{a}.{b}": v for (a, b), v in out.items()}, open(f"{D}/out/price.json", "w"), indent=1)

# ceiling and body summary (x1 ms); wire credit = removed bands x 3.5-4.0 ns (the measured coalesce marginal)
w_lo, w_hi = removed_bands * SC["seal"] * 3.5e-6, removed_bands * SC["seal"] * 4.0e-6
c_lo = out[("ceil", "total")][1] + w_lo
c_hi = out[("ceil", "total")][2] + w_hi
c_raw = out[("ceil", "total")][0] + w_hi
ov = sub(G["pre3"]["arena"], G["ceil"]["arena"])
t, p = ns(ov)
s_ = SC["arena"] / 1e6
ov_central = (p["issue"] + p["bm"]) * s_
ov_hi = t * s_ * MODEL["arena"][0] / x1ms("arena", G["base"]["arena"])
FLOOR_CYC = 1.5 + 1.75 + 6.8 + 5.3 + 2.5
ov_floor = FLOOR_CYC * NS * X1["strips"] / 1e6
print(f"\n== ceiling (free pre-merge, calibrated): [{c_lo:.3f}, {c_hi:.3f}] central {(c_lo + c_hi) / 2:.3f}; generous raw {c_raw:.3f}")
pool = (9.8 + 18.2 + 10.8 + 20.42, 9.8 + 24.6 + 10.8 + 20.42)
print(f"   share of the pool arena+eliminate+seal+wire {pool}: {c_lo / pool[1]:.4f} - {c_hi / pool[0]:.4f}")
print(f"== LBM constructor over the ceiling: central (issue + mispredict, misses prefetched) {ov_central:.3f}; "
      f"floor {FLOOR_CYC:.2f} cycles a strip = {ov_floor:.3f}; as built calibrated {ov_hi:.3f}")
cen = (c_lo + c_hi) / 2 - ov_central
print(f"== LBM net central {cen:+.3f} [{c_lo - ov_hi:+.3f}, {c_hi - ov_floor:+.3f}]")
