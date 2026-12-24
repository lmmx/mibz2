#!/usr/bin/env python3
"""Checker witness 2 for synth/INV1/output-memory.md OM1 (`om-role-affine-pool`): probes of the inventor's
shared-L3 model.

It imports the inventor's line-stream model `om_cache` (and through it climb b's `l3evict_sim.Cache` and
`om_pool.blocks/footprint`) UNCHANGED, to probe it; the job schedules it feeds are the checker's own
(om1chk_pool.Sim, which reproduces om_pool's schedules exactly: section 1 of om1chk_pool.py). MODEL, not
measurement (evidence class UNKNOWN). Runs in parallel (one process per run).

Probes (out/om1chk_cache.json):
  A. reproduction: QLRU-A at kappa 1.25, shipped and OM1 (affine 4, W 24, LateBuffer) against the inventor's
     out/om_cache-arms-QLRU-A.json rows.
  B. out-of-sample: the shipped schedule at EIGHT workers (window 32, the in-situ `insitu-8` cell of bundle
     contended-first-touch/run-20261223T164557Z) at each policy's calibrated kappa, against the measured
     induced traffic of that cell (1,698.0 KB read, 1,174.6 KB written a block; om1chk_price.py section 4).
  C. identifiability: the one free parameter could equally be the L3's effective capacity (inclusive L2 copies,
     page tables, code, other occupants) at the nominal footprint (kappa 1.0). Shipped and OM1 at kappa 1.0 on
     a 16-way L3 of 20, 17.5, 16 and 14 MiB; the capacity that reproduces the measured 1,282.2 KB read is
     interpolated and OM1's removal read there.

Usage (repository root): python3 -I research/explorations/paid-inversion-climb/synth/C/scripts/om1chk_cache.py
"""
import json
import multiprocessing as mp
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
OUT = os.path.join(HERE, "out")
MEAS_R, MEAS_W = 1282.2, 1155.8
MEAS8_R, MEAS8_W = 1698.0, 1174.6


def schedule(workers, window, policy, late):
    import om1chk_pool as C
    B = C.load_blocks()
    seq = [g for _ in range(4) for g in B]
    s = C.Sim(seq, workers, window, policy, late)
    jobs, mk, busy = s.run()
    J = np.array([(j["w"], 0 if j["kind"] == "P" else 1, j["i"], j["t0"], j["t1"], j["buf"]) for j in jobs],
                 dtype=[("w", "i4"), ("kind", "i1"), ("blk", "i4"), ("t0", "f8"), ("t1", "f8"), ("buf", "i4")])
    return J


ARMS = {
    "shipped": (10, 40, ("shipped",), False),
    "om1": (10, 24, ("affine", 4), True),
    "shipped8": (8, 32, ("shipped",), False),
}


def task(args):
    probe, arm, policy, kappa, sets = args
    import l3evict_sim as E
    import om_cache as OC
    import om_pool as OP
    E.SETS = sets                       # h() and Cache() read the module global
    B, _ = OP.blocks()
    seq = [g for _ in range(OP.COPIES) for g in B]
    J = schedule(*ARMS[arm])
    r = OC.run(policy, J, seq, kappa)
    r.update(probe=probe, arm=arm, sets=sets, l3_MiB=round(sets * E.WAYS * E.LINE * E.SCALE / 2 ** 20, 2))
    print(json.dumps({k: r[k] for k in ("probe", "arm", "policy", "kappa", "l3_MiB", "induced_read_KB_block",
                                         "induced_write_KB_block")}), flush=True)
    return r


def main():
    S20 = 2560
    tasks = [("A", "shipped", "QLRU-A", 1.25, S20), ("A", "om1", "QLRU-A", 1.25, S20)]
    for pol, k in (("LRU", 1.1906), ("QLRU", 1.216), ("QLRU-A", 1.2493)):
        tasks.append(("B", "shipped8", pol, k, S20))
        tasks.append(("B", "shipped", pol, k, S20))
    for pol in ("LRU", "QLRU"):
        for sets in (2240, 2048, 1792):
            tasks.append(("C", "shipped", pol, 1.0, sets))
            tasks.append(("C", "om1", pol, 1.0, sets))
        tasks.append(("C", "om1", pol, 1.0, S20))
        tasks.append(("C", "shipped", pol, 1.0, S20))
    procs = int(os.environ.get("OM1CHK_PROCS", "3"))
    with mp.get_context("fork").Pool(procs) as p:
        res = p.map(task, tasks, chunksize=1)
    out = dict(runs=res)
    # C: interpolate the capacity at which shipped (kappa 1.0) reads the measured 1,282.2 KB a block
    ident = {}
    for pol in ("LRU", "QLRU"):
        sh = sorted((r["l3_MiB"], r["induced_read_KB_block"], r["induced_write_KB_block"]) for r in res
                    if r["probe"] == "C" and r["arm"] == "shipped" and r["policy"] == pol)
        om = sorted((r["l3_MiB"], r["induced_read_KB_block"], r["induced_write_KB_block"]) for r in res
                    if r["probe"] == "C" and r["arm"] == "om1" and r["policy"] == pol)
        cap = None
        for (c0, r0, _), (c1, r1, _) in zip(sh, sh[1:]):
            if min(r0, r1) <= MEAS_R <= max(r0, r1):
                cap = c0 + (c1 - c0) * (MEAS_R - r0) / (r1 - r0)
        row = dict(shipped=sh, om1=om, calibrated_l3_MiB=None if cap is None else round(cap, 2))
        if cap is not None:
            def at(pts, i):
                for p0, p1 in zip(pts, pts[1:]):
                    if p0[0] <= cap <= p1[0]:
                        return p0[i] + (p1[i] - p0[i]) * (cap - p0[0]) / (p1[0] - p0[0])
            sR, sW, oR, oW = at(sh, 1), at(sh, 2), at(om, 1), at(om, 2)
            row.update(shipped_at_cal=[round(sR, 1), round(sW, 1)], om1_at_cal=[round(oR, 1), round(oW, 1)],
                       removed=round(1 - (oR + oW) / (sR + sW), 4))
        ident[pol] = row
    out["identifiability"] = ident
    b = {}
    for pol in ("LRU", "QLRU", "QLRU-A"):
        r8 = [r for r in res if r["probe"] == "B" and r["arm"] == "shipped8" and r["policy"] == pol][0]
        r10 = [r for r in res if r["probe"] == "B" and r["arm"] == "shipped" and r["policy"] == pol][0]
        b[pol] = dict(kappa=r8["kappa"], model_10w=[r10["induced_read_KB_block"], r10["induced_write_KB_block"]],
                      model_8w=[r8["induced_read_KB_block"], r8["induced_write_KB_block"]],
                      measured_10w=[MEAS_R, MEAS_W], measured_8w=[MEAS8_R, MEAS8_W],
                      model_change_read=round(r8["induced_read_KB_block"] / r10["induced_read_KB_block"] - 1, 3),
                      measured_change_read=round(MEAS8_R / MEAS_R - 1, 3))
    out["out_of_sample_8w"] = b
    with open(os.path.join(OUT, "om1chk_cache.json"), "w") as f:
        json.dump(out, f, indent=1)
    print(json.dumps(dict(identifiability=ident, out_of_sample_8w=b), indent=1))


if __name__ == "__main__":
    main()
