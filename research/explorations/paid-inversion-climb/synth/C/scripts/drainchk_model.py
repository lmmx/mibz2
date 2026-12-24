"""Independent check of chase-drain-huff-fill, part 3: sensitivity of the inventor's window model (MODEL OUTPUT,
evidence class UNKNOWN). The model itself (cosched_ooo.py, cosched_run.fused_levels) is the inventor's and is used
as a black box; the scenarios are the checker's. Each row is the drain fill at rate 2 batches a chase step, batches
only in drain quanta, compact drain kernel, 24 park uops a batch while more than `free_k` lanes are live.

    python3 drainchk_model.py [scenario ...]     # default: all; writes out/drainchk_model.json row by row
    python3 drainchk_model.py pool               # scenario A on all 16 capture blocks (after drainchk_bound.py)

Scenarios:
  A  reproduce the inventor's row (x1-b325, L3 61, a run boundary every 18 batches, spill-free at k <= 4)
  B  boundaries every 14 batches (x1 has 2.80M batches in 196.6k runs = 14.2 a run, INV1/huffman.md)
  C  spill-free only at k <= 3 (at k = 4 the 15-GPR budget is exactly full: 4 lanes + links + step + 5 live
     Huffman values = 11 persistent + 4 temporaries; any extra live value parks)
  D  park at every k (no spill-free regime)
  E  L3 = 90 for the shipped chase and the fused body alike (the inventor's own bound on the model's
     under-decoupling; the drain was only run at 61)
  F  L3 = 104 (the atlas 10T dependent L3 hop, rand_hop_l3_1m 21.27 ns at 4.881 GHz)
  G  dev-b25 at the inventor's settings (held-out-like regime, m/n 0.227)
"""
import json
import pathlib
import sys
import time

import numpy as np

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(HERE.parents[2] / "captures"))
from cosched_ooo import build  # noqa: E402
from cosched_run import LANES, Q, fused_levels, real_selectors, run  # noqa: E402

OUT = HERE / "out/drainchk_model.json"
SC = {
    "A": dict(blk=("x1", 325), L3=61, bpr=18, free_k=4),
    "B": dict(blk=("x1", 325), L3=61, bpr=14, free_k=4),
    "C": dict(blk=("x1", 325), L3=61, bpr=18, free_k=3),
    "D": dict(blk=("x1", 325), L3=61, bpr=18, free_k=0),
    "E": dict(blk=("x1", 325), L3=90, bpr=18, free_k=4),
    "F": dict(blk=("x1", 325), L3=104, bpr=18, free_k=4),
    "G": dict(blk=("dev", 25), L3=61, bpr=18, free_k=4),
}


def pool():
    """Scenario A's settings on every capture block (levels from drainchk_bound.py's independent LRU), so the
    x1 share is pooled over the 8 x1 blocks instead of scaled from x1-b325 alone."""
    from load import blocks
    from cosched_cache import chase_program_order
    from load import load
    res = json.loads(OUT.read_text()) if OUT.exists() else {}
    rows = res.get("pool", {})
    for tag, idx in blocks():
        name = f"{tag}-b{idx}"
        if name in rows:
            continue
        t0 = time.time()
        lv = np.load(HERE / f"out/drainchk_levels_{name}.npz")
        LEVELS, LIVE = lv["levels"], lv["live"]
        _r, live_inv, _m = chase_program_order(load((tag, idx)))
        assert np.array_equal(live_inv, LIVE), name
        P, _ = build(LEVELS, LIVE)
        r0 = run(P, 61)["cycles"]
        Pc, _ = build(LEVELS, LIVE, compact_drain=True)
        rc = run(Pc, 61)["cycles"]
        sel, nsym = real_selectors(tag, idx)
        lv_ch, lut = fused_levels(2.0, True, sel, nsym, assoc="fa", blk=(tag, idx))
        P, info = build(lv_ch, LIVE, huff_batches_per_step=2.0, spill_uops=24, drain_only=True, huff_lut_levels=lut,
                        batches_per_run=18, compact_drain=True, compact_spill_free_lanes=4)
        nb = info["batches"]
        rf = run(P, 61)
        Ph, _ = build(np.ones(LANES * Q, np.int8), np.ones(LANES * Q, np.int8), huff_batches_per_step=float(nb),
                      chase=False, step_limit=1, batches_per_run=18)
        rh = run(Ph, 61)
        seq = r0 + rh["cycles"]
        rows[name] = dict(useful=int(LIVE.sum()), chase_alone=r0, compact_alone=rc, batches=nb, fused=rf["cycles"],
                          huff_alone=rh["cycles"], saving_cycles=seq - rf["cycles"],
                          saving_share_of_chase=(seq - rf["cycles"]) / r0,
                          compact_share_of_chase=(r0 - rc) / r0, nsym=int(nsym),
                          seconds=round(time.time() - t0, 1))
        res["pool"] = rows
        OUT.write_text(json.dumps(res, indent=1))
        print(name, json.dumps({k: (round(v, 4) if isinstance(v, float) else v) for k, v in rows[name].items()}),
              flush=True)
    for tag in ("x1", "dev"):
        sel_ = [v for k, v in rows.items() if k.startswith(tag)]
        if not sel_:
            continue
        res[f"pool_{tag}"] = dict(
            saving_share_of_chase=sum(v["saving_cycles"] for v in sel_) / sum(v["chase_alone"] for v in sel_),
            compact_share_of_chase=sum(v["chase_alone"] - v["compact_alone"] for v in sel_)
            / sum(v["chase_alone"] for v in sel_),
            batches_per_block=float(np.mean([v["batches"] for v in sel_])),
            syms_per_block=float(np.mean([v["nsym"] for v in sel_])),
            cycles_per_useful=sum(v["chase_alone"] for v in sel_) / sum(v["useful"] for v in sel_))
        print(tag, json.dumps(res[f"pool_{tag}"]), flush=True)
    OUT.write_text(json.dumps(res, indent=1))


def main():
    if sys.argv[1:] == ["pool"]:
        return pool()
    names = sys.argv[1:] or list(SC)
    res = json.loads(OUT.read_text()) if OUT.exists() else {}
    cache = {}
    for name in names:
        s = SC[name]
        t0 = time.time()
        tag, idx = s["blk"]
        lv = np.load(HERE / f"out/cosched_levels_{tag}-b{idx}.npz")
        LEVELS, LIVE = lv["levels"], lv["live"]
        useful = int(LIVE.sum())
        key0 = (tag, idx, s["L3"])
        if key0 not in cache:
            P, _ = build(LEVELS, LIVE)
            cache[key0] = run(P, s["L3"])["cycles"]
        r0 = cache[key0]
        sel, nsym = real_selectors(tag, idx)
        lv_ch, lut = fused_levels(2.0, True, sel, nsym, assoc="fa", blk=(tag, idx))
        P, info = build(lv_ch, LIVE, huff_batches_per_step=2.0, spill_uops=24, drain_only=True, huff_lut_levels=lut,
                        batches_per_run=s["bpr"], compact_drain=True, compact_spill_free_lanes=s["free_k"])
        nb = info["batches"]
        rf = run(P, s["L3"])
        Ph, _ = build(np.ones(LANES * Q, np.int8), np.ones(LANES * Q, np.int8), huff_batches_per_step=float(nb),
                      chase=False, step_limit=1, batches_per_run=s["bpr"])
        rh = run(Ph, s["L3"])
        seq = r0 + rh["cycles"]
        row = dict(scenario=name, **{k: (list(v) if isinstance(v, tuple) else v) for k, v in s.items()},
                   useful=useful, chase_alone=r0, chase_ns_per_useful=r0 / useful / 4.881, batches=nb,
                   fused=rf["cycles"], huff_alone=rh["cycles"], saving_cycles=seq - rf["cycles"],
                   saving_share_of_chase=(seq - rf["cycles"]) / r0, saving_per_batch=(seq - rf["cycles"]) / nb,
                   saving_share_of_huff=(seq - rf["cycles"]) / rh["cycles"], seconds=round(time.time() - t0, 1))
        res[name] = row
        OUT.write_text(json.dumps(res, indent=1))
        print(json.dumps({k: (round(v, 4) if isinstance(v, float) else v) for k, v in row.items()}), flush=True)


if __name__ == "__main__":
    main()
