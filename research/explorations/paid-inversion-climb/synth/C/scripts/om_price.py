#!/usr/bin/env python3
"""Witness 3 for synth/INV1/output-memory.md: the charged price of the job-order candidates.

Reads the cache-model results (out/om_cache-*.json from om_cache.py), calibrates the one free parameter
(kappa, the scratch footprint scale) per L3 policy so that the SHIPPED job order reproduces the measured
in-situ induced read traffic (1,282.2 KB a block; synth/C/scripts/out/l3evict_imc.json, bundle
contended-first-touch run-20261223T164557Z), reads every arm at that kappa, and prices the removed share
of the induced DRAM traffic against the measured route-excess pool, with the itemised costs below.
PRICED (counts x measured prices) where a price is measured; the attribution of the pool to induced
traffic and the hand-off price on the i9 are UNKNOWN and carried as ranges.

Usage (repository root): python3 -I research/explorations/paid-inversion-climb/synth/C/scripts/om_price.py
Output: out/om_price.json and a table.
"""
import glob
import json
import os

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, "out")
MEAS_R = 1282.2                  # in-situ induced KB read a block (x4, 932 blocks, 10 workers, 0.5.35)
TOTAL_BB, INDUCED_BB = 4.121, 2.709   # in-situ DRAM bytes per output byte: all, induced (l3evict_imc.json)
CEIL_GBS = 33.9                  # IMC ceiling, GB/s (l3evict_imc.json)
N4 = 838_800_784                 # x4 output bytes
POOL = 25.96                     # route excess, direct - stream stage counters, ms x1 (E1 / prices.md)
ATTR = dict(ceiling=1.0, central=17.5 / 25.96, low=0.5)   # share of the pool due to induced traffic
BAR = 10.58
OPEN_X4, X1 = 932, 233


def interp(pts, k):
    """linear interpolation (or extrapolation from the nearest two) of [(kappa, value)]"""
    pts = sorted(pts)
    if len(pts) == 1:
        return pts[0][1]
    for (k0, v0), (k1, v1) in zip(pts, pts[1:]):
        if k0 <= k <= k1:
            return v0 + (v1 - v0) * (k - k0) / (k1 - k0)
    (k0, v0), (k1, v1) = (pts[0], pts[1]) if k < pts[0][0] else (pts[-2], pts[-1])
    return v0 + (v1 - v0) * (k - k0) / (k1 - k0)


def inverse(pts, v):
    pts = sorted(pts)
    for (k0, v0), (k1, v1) in zip(pts, pts[1:]):
        if v0 <= v <= v1:
            return k0 + (k1 - k0) * (v - v0) / (v1 - v0)
    (k0, v0), (k1, v1) = (pts[-2], pts[-1]) if v > pts[-1][1] else (pts[0], pts[1])
    return k0 + (k1 - k0) * (v - v0) / (v1 - v0)


S_MEAN_KB, RUNS_KB = 1101.1, 140.1   # om_pool footprint S (x1 mean, Open blocks) and its run-record term


def load():
    data = {}
    for f in sorted(glob.glob(os.path.join(OUT, "om_cache-*.json"))):
        for r in json.load(open(f))["results"]:
            arm = {"affine4": "affine_4"}.get(r["arm"], r["arm"])
            d = data.setdefault(r["policy"], {}).setdefault(arm, {})
            d[round(r["kappa"], 4)] = (r["induced_read_KB_block"], r["induced_write_KB_block"],
                                       r["by_kind_KB_block"])
    return data


# Itemised costs, ms x1 (floor, realistic, high). Counts from om_pool.json; prices argued in output-memory.md.
def costs(pool, arm):
    base = arm.replace("-late", "")
    sh = pool["policies"]["shipped"]
    a = pool["policies"].get(base.replace("_", ":", 1).replace("_", ":"), None)
    out = {}
    if base != "shipped" and a is not None:
        own_meas = 932 - 290                         # measured own-worker finishes, x4 (local-finish-schedule)
        extra_cross = max(0, own_meas - a["own_finish_open"]) / 4      # x1 blocks
        # tape + dictionary lines still in the planner's 256 KiB L2 at Plan end, read by snoop instead of
        # an L2 hit: floor 0.3 us, realistic 2 us, high 6 us a block (argued in the record, section 2.1)
        out["hand-off (extra cross-worker finishes %.0f x1)" % extra_cross] = (
            extra_cross * 0.3e-3, extra_cross * 2.0e-3, extra_cross * 6.0e-3)
        # Buffers beyond shipped: first touch of a 278 KB reserved tape + Program, once a call, 5,308 cycles
        # a 4 KiB page at 4.9 GHz (prices.md first touch in situ)
        nb = a["late_bind_buffers"] if arm.endswith("-late") else a["buffers"]
        nb0 = sh["late_bind_buffers"] if arm.endswith("-late") else sh["buffers"]
        extra_buf = max(0, nb - nb0)
        ft = extra_buf * (285e3 / 4096) * 5308 / 4.9e9 * 1e3 / 4
        out["extra Buffers (%d), first touch" % extra_buf] = (ft, ft, ft)
        # take(): a role flag and one comparison under the lock already taken, 932 x 2 takes, 20 ns
        out["take() rule"] = (0.0, 932 * 2 * 20e-6 / 4, 932 * 2 * 50e-6 / 4)
        # idle: makespan change of the pool model, shipped job times (wall; not CPU, carried for wall)
    if arm.endswith("-late"):
        # LateBuffer: one more lock round trip at chase start (pop the free list), 932 Plans x 100-300 ns
        out["late bind: free-list pop at chase start"] = (932 * 60e-6 / 4, 932 * 150e-6 / 4, 932 * 400e-6 / 4)
    return out


def main():
    data = load()
    pool = json.load(open(os.path.join(OUT, "om_pool.json")))
    res = dict(measured_induced_read_KB_block=MEAS_R, pool_ms_x1=POOL, attribution=ATTR, policies={})
    for pol, arms in sorted(data.items()):
        sh = arms.get("shipped")
        if not sh:
            continue
        shR = [(k, v[0]) for k, v in sh.items()]
        if max(v for _, v in shR) < MEAS_R * 0.97 or min(v for _, v in shR) > MEAS_R * 1.03:
            if not (min(v for _, v in shR) <= MEAS_R <= max(v for _, v in shR)):
                res["policies"][pol] = dict(note="shipped never brackets the measured read traffic; extrapolated")
        kc = inverse(shR, MEAS_R)
        sR, sW = MEAS_R, interp([(k, v[1]) for k, v in sh.items()], kc)
        row = dict(kappa_cal=round(kc, 4), shipped_KB_block=[round(sR, 1), round(sW, 1)], arms={})
        for arm, pts in sorted(arms.items()):
            if arm == "shipped" or arm.startswith("h-"):
                continue
            ks = sorted(pts)
            near = min(abs(k - kc) for k in ks)
            R = interp([(k, v[0]) for k, v in pts.items()], kc)
            W = interp([(k, v[1]) for k, v in pts.items()], kc)
            f = 1 - (R + W) / (sR + sW)
            row["arms"][arm] = dict(KB_block=[round(R, 1), round(W, 1)], removed=round(f, 4),
                                    kappa_points=ks, nearest_point=round(near, 3))
        res["policies"][pol] = row
    # pricing per arm: ceiling = best policy, attribution 1, cost floor; realistic = QLRU-A (else QLRU),
    # attribution 17.5/25.96, realistic cost; low = worst policy, attribution 0.5, high cost
    arms = sorted({a for p in res["policies"].values() for a in p.get("arms", {})})
    res["arms"] = {}
    for arm in arms:
        fs = {p: v["arms"][arm]["removed"] for p, v in res["policies"].items() if arm in v.get("arms", {})}
        if not fs:
            continue
        c = costs(pool, arm)
        cf = sum(v[0] for v in c.values())
        cr = sum(v[1] for v in c.values())
        ch = sum(v[2] for v in c.values())
        central_pol = "QLRU-A" if "QLRU-A" in fs else ("QLRU" if "QLRU" in fs else max(fs, key=fs.get))
        best, worst = max(fs.values()), min(fs.values())
        rec = dict(ceiling=POOL * ATTR["ceiling"] * best, central=POOL * ATTR["central"] * fs[central_pol],
                   low=POOL * ATTR["low"] * worst)
        sav = dict(ceiling=rec["ceiling"] - cf, realistic=rec["central"] - cr, low=rec["low"] - ch)
        bb = {p: TOTAL_BB - INDUCED_BB * f for p, f in fs.items()}
        res["arms"][arm] = dict(removed_by_policy=fs, central_policy=central_pol,
                                recovered_ms_x1={k: round(v, 2) for k, v in rec.items()},
                                costs_ms_x1={k: [round(x, 3) for x in v] for k, v in c.items()},
                                cost_total_ms_x1=[round(cf, 3), round(cr, 3), round(ch, 3)],
                                saving_ms_x1={k: round(v, 2) for k, v in sav.items()},
                                clears_bar_ceiling=sav["ceiling"] >= BAR,
                                dram_B_per_B={p: round(v, 3) for p, v in bb.items()},
                                dram_wall_bound_ms={p: round(N4 * v / CEIL_GBS / 1e6, 1) for p, v in bb.items()})
    # Footprint-consistent ceiling: only policies whose calibrated kappa keeps the scratch footprint inside
    # the code map's 1.1-1.4 MB a block (kappa x 1,101 KB <= 1.4 MB)
    for arm, v in res["arms"].items():
        ok = {p: f for p, f in v["removed_by_policy"].items()
              if res["policies"][p]["kappa_cal"] * S_MEAN_KB <= 1400}
        if ok:
            cf = v["cost_total_ms_x1"][0]
            v["ceiling_footprint_consistent_ms_x1"] = round(POOL * max(ok.values()) - cf, 2)
            v["ceiling_policies"] = sorted(ok)
    # On #3940's head (3e28f5db; runs/ranks.rs:3-7: "there is no record and no first pass"), the run records
    # (2 B a run, 140.1 KB a block) leave the scratch set: read every arm at kappa_cal x (S - runs) / S.
    # The pool shrinks with the shipped arm's induced traffic there (model-scaled, UNKNOWN).
    res["p3940"] = {}
    for pol, arms in sorted(data.items()):
        if pol not in res["policies"] or "kappa_cal" not in res["policies"][pol]:
            continue
        kc = res["policies"][pol]["kappa_cal"]
        k3 = kc * (S_MEAN_KB - RUNS_KB) / S_MEAN_KB
        sh = arms["shipped"]
        s3 = interp([(k, v[0] + v[1]) for k, v in sh.items()], k3)
        s0 = interp([(k, v[0] + v[1]) for k, v in sh.items()], kc)
        row = dict(kappa=round(k3, 4), shipped_induced_KB_block=round(s3, 1),
                   pool_ms_x1=round(POOL * s3 / s0, 2), arms={})
        for arm, pts in arms.items():
            if arm == "shipped" or arm.startswith("h-"):
                continue
            ks = sorted(pts)
            if min(abs(k - k3) for k in ks) > 0.12:
                continue
            a3 = interp([(k, v[0] + v[1]) for k, v in pts.items()], k3)
            f3 = 1 - a3 / s3
            row["arms"][arm] = dict(removed=round(f3, 4), recovered_attr1_ms_x1=round(POOL * s3 / s0 * f3, 2),
                                    recovered_central_ms_x1=round(POOL * s3 / s0 * f3 * ATTR["central"], 2),
                                    kappa_points=ks)
        res["p3940"][pol] = row
    # Held-out shape (OM_REGIME=heldout runs, arms h-*): same kappa as x1; pool scaled by the model's shipped
    # induced traffic a block against x1's (same output bytes a block), attribution as for x1.
    res["heldout"] = {}
    for pol, arms in sorted(data.items()):
        if "h-shipped" not in arms or pol not in res["policies"]:
            continue
        kc = res["policies"][pol]["kappa_cal"]
        hs = arms["h-shipped"]
        kh = min(hs, key=lambda k: abs(k - kc))
        hsv = hs[kh][0] + hs[kh][1]
        x1v = sum(res["policies"][pol]["shipped_KB_block"])
        row = dict(kappa=kh, shipped_induced_KB_block=round(hsv, 1), x1_shipped_induced_KB_block=round(x1v, 1),
                   pool_ms_x1_equiv=round(POOL * hsv / x1v, 2), arms={})
        for arm, pts in arms.items():
            if not arm.startswith("h-") or arm == "h-shipped" or kh not in pts:
                continue
            f = 1 - (pts[kh][0] + pts[kh][1]) / hsv
            row["arms"][arm] = dict(removed=round(f, 4), KB_block=[pts[kh][0], pts[kh][1]],
                                    recovered_attr1_ms_x1=round(POOL * hsv / x1v * f, 2),
                                    recovered_central_ms_x1=round(POOL * hsv / x1v * f * ATTR["central"], 2))
        res["heldout"][pol] = row
    with open(os.path.join(OUT, "om_price.json"), "w") as f:
        json.dump(res, f, indent=1)
    for pol, row in res["policies"].items():
        if "arms" not in row:
            continue
        print(f"{pol:7s} kappa_cal {row['kappa_cal']:.3f} shipped {row['shipped_KB_block']}")
        for arm, v in row["arms"].items():
            print(f"   {arm:22s} {v['KB_block']} removed {v['removed']:.3f} (points {v['kappa_points']})")
    for arm, v in res["arms"].items():
        print(f"{arm:22s} recovered {v['recovered_ms_x1']} costs {v['cost_total_ms_x1']} -> saving "
              f"{v['saving_ms_x1']} | footprint-consistent ceiling {v.get('ceiling_footprint_consistent_ms_x1')} "
              f"| DRAM B/B {v['dram_B_per_B']}")
    for pol, row in res["p3940"].items():
        print(f"#3940 {pol:7s} kappa {row['kappa']:.3f} shipped {row['shipped_induced_KB_block']} pool "
              f"{row['pool_ms_x1']} | " + "; ".join(f"{a} removed {v['removed']:.3f} -> {v['recovered_attr1_ms_x1']}"
                                                  f" / {v['recovered_central_ms_x1']}" for a, v in row["arms"].items()))
    for pol, row in res["heldout"].items():
        print(f"held-out {pol:7s} shipped {row['shipped_induced_KB_block']} (x1 {row['x1_shipped_induced_KB_block']})"
              f" pool {row['pool_ms_x1_equiv']} | " + "; ".join(f"{a} removed {v['removed']:.3f} -> "
                                                              f"{v['recovered_attr1_ms_x1']} / {v['recovered_central_ms_x1']}"
                                                              for a, v in row["arms"].items()))


if __name__ == "__main__":
    main()
