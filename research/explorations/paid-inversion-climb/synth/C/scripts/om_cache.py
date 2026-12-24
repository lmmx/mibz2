#!/usr/bin/env python3
"""Witness 2 for synth/INV1/output-memory.md: shared-L3 traffic of the pool's job order, shipped and affine.

MODEL, not measurement (evidence class UNKNOWN). It drives the 16-way, 1/8-scale L3 of the climb-b E1 model
(synth/C/scripts/l3evict_sim.py `Cache`: LRU, SRRIP, QLRU, QLRU-A, ...; unchanged, imported) with the
time-ordered line stream of the jobs om_pool.py scheduled (out/om_pool-<policy>.npz), instead of E1's rigid
"Plan(i) then Finish(i - 10)" schedule:

  Plan(worker w, block i, Buffer b)  reads the block's compressed input (I_i, new lines), then writes its first
                                     kappa x S_i bytes of worker w's own scratch region (the same addresses every
                                     block: syms, run records, ranks, word tape, edges/links, bands), over the
                                     first 80% of the job; then writes B_i bytes of Buffer b (page tape and
                                     dictionary; the chase is the last 19.6% of Plan) over the last 20%.
  Finish(worker w, block i, b)      reads Buffer b's B_i bytes and writes the block's O_i output bytes
                                     (new addresses, zero-fill: the kernel's clear_page, no DRAM read),
                                     interleaved over the job.

One L3-visible access per line per job (L2 hits are invisible to an inclusive L3; E1's convention). The first
touch of every scratch and Buffer line in the call is a fresh page (zero fill, no read). Footprints are
om_pool.footprint (block-costs.tsv counts; code.md section 7). kappa is the one free parameter: per policy it is
calibrated so that the SHIPPED schedule reproduces the measured in-situ induced read traffic (1,282.2 KB a block,
witness 1 of synth/C/b-seed-sys-output-l3-evict.md), and every other schedule is read at that kappa.

Usage (repository root; run om_pool.py first: it writes the job files out/om_pool-*.npz in under a second, and
they are not kept in the repository):
  python3 -I research/explorations/paid-inversion-climb/synth/C/scripts/om_cache.py \
      [--policies LRU,QLRU,QLRU-A,SRRIP] [--kappas 0.6,0.8,1.0,1.2] [--arms shipped,affine4,...] [--tag NAME]
Output: out/om_cache[-TAG].json (per cache policy, schedule arm and kappa: induced KB read/written a block, by kind).
"""
import json
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import l3evict_sim as E  # noqa: E402  (climb-b E1 cache model; SCALE 8, 2,560 sets x 16 ways)
import om_pool as P      # noqa: E402

OUT = os.path.join(HERE, "out")
KIND = {1: "scratch", 2: "tape", 3: "input", 4: "output"}     # E1's kind codes (a >> 40); "tape" = Buffer
UNIT = E.LINE * E.SCALE                                         # bytes a scaled line stands for (512)
MEAS_R, MEAS_W = 1282.2, 1155.8                                 # in-situ induced KB a block (l3evict_imc.json)
PLAN_SPLIT = 0.8


def nl(x):
    return max(1, int(round(x / UNIT)))


def stream(J, seq, kappa):
    ts, ad, kd, wr = [], [], [], []
    nin = nout = 0
    for j in J:
        g = seq[j["blk"]]
        f = P.footprint(g)
        t0, t1 = float(j["t0"]), float(j["t1"])
        if j["kind"] == 0:
            ni, ns, nb = nl(f["I"]), nl(kappa * f["S"]), nl(f["B"])
            tm = t0 + PLAN_SPLIT * (t1 - t0)
            a1 = np.concatenate([(3 << 40) + nin + np.arange(ni, dtype=np.int64),
                                 (1 << 40) + (int(j["w"]) << 28) + np.arange(ns, dtype=np.int64)])
            nin += ni
            # interleave input with scratch over the first part (Huffman reads input while writing symbols)
            order = np.argsort(np.concatenate([np.linspace(0, 1, ni, endpoint=False),
                                               np.linspace(0, 1, ns, endpoint=False)]), kind="stable")
            a1 = a1[order]
            ts.append(np.linspace(t0, tm, a1.size, endpoint=False))
            ad.append(a1)
            kd.append(np.where(a1 >> 40 == 3, 3, 1).astype(np.int8))
            wr.append(a1 >> 40 == 1)
            a2 = (2 << 40) + (int(j["buf"]) << 24) + np.arange(nb, dtype=np.int64)
            ts.append(np.linspace(tm, t1, nb, endpoint=False))
            ad.append(a2)
            kd.append(np.full(nb, 2, np.int8))
            wr.append(np.ones(nb, bool))
        else:
            nb, no = nl(f["B"]), nl(f["O"])
            ab = (2 << 40) + (int(j["buf"]) << 24) + np.arange(nb, dtype=np.int64)
            ao = (4 << 40) + nout + np.arange(no, dtype=np.int64)
            nout += no
            a = np.concatenate([ab, ao])
            order = np.argsort(np.concatenate([np.linspace(0, 1, nb, endpoint=False),
                                               np.linspace(0, 1, no, endpoint=False)]), kind="stable")
            a = a[order]
            ts.append(np.linspace(t0, t1, a.size, endpoint=False))
            ad.append(a)
            k = (a >> 40).astype(np.int8)
            kd.append(k)
            wr.append(k == 4)
    t = np.concatenate(ts)
    a = np.concatenate(ad)
    k = np.concatenate(kd)
    w = np.concatenate(wr)
    o = np.argsort(t, kind="stable")
    t, a, k, w = t[o], a[o], k[o], w[o]
    z = k == 4                                     # output first touch: zero fill
    sb = (k == 1) | (k == 2)
    _, first = np.unique(a, return_index=True)     # first touch of any line in the call: a fresh page
    fz = np.zeros(a.size, bool)
    fz[first] = True
    z |= fz & sb
    return a, k, w, z


def run(policy, J, seq, kappa, seed=1):
    a, k, w, z = stream(J, seq, kappa)
    c = E.Cache(policy, seed)
    E.Cache.kinds = KIND
    acc = c.access
    names = [None, "scratch", "tape", "input", "output"]
    al, kl, wl, zl = a.tolist(), k.tolist(), w.tolist(), z.tolist()
    for i in range(len(al)):
        acc(al[i], names[kl[i]], wl[i], zl[i])
    nopen = sum(1 for g in seq if g["open"])
    per = UNIT / 1e3 / nopen
    by = {x: [round(v[0] * per, 1), round(v[1] * per, 1)] for x, v in c.by.items()}
    ind_r = by.get("scratch", [0, 0])[0] + by.get("tape", [0, 0])[0]
    ind_w = by.get("scratch", [0, 0])[1] + by.get("tape", [0, 0])[1]
    return dict(policy=policy, kappa=kappa, accesses=len(al), induced_read_KB_block=round(ind_r, 1),
                induced_write_KB_block=round(ind_w, 1), by_kind_KB_block=by)


def arg(name, default):
    return sys.argv[sys.argv.index(name) + 1] if name in sys.argv else default


def main():
    pols = arg("--policies", "LRU,QLRU,QLRU-A,SRRIP").split(",")
    kappas = [float(x) for x in arg("--kappas", "0.6,0.8,1.0,1.2").split(",")]
    arms = arg("--arms", "shipped,affine4").split(",")
    tag = arg("--tag", "")
    B, _ = P.blocks()          # OM_REGIME=heldout gives the held-out shape (arms then named h-<policy>)
    seq = [g for _ in range(P.COPIES) for g in B]
    res = []
    name = "om_cache" + (f"-{tag}" if tag else "") + ".json"
    for arm in arms:
        J = np.load(os.path.join(P.OUT, f"om_pool-{arm}.npz"))["jobs"]
        for pol in pols:
            for kp in kappas:
                r = run(pol, J, seq, kp)
                r["arm"] = arm
                res.append(r)
                print(f"{arm:10s} {pol:6s} kappa {kp:4.2f} | induced R {r['induced_read_KB_block']:7.1f} "
                      f"W {r['induced_write_KB_block']:7.1f} KB/block | {r['by_kind_KB_block']}", flush=True)
                with open(os.path.join(OUT, name), "w") as f:      # after every run: resumable, readable
                    json.dump(dict(scale=E.SCALE, sets=E.SETS, ways=E.WAYS, plan_split=PLAN_SPLIT,
                                   measured_induced_KB_block=[MEAS_R, MEAS_W], results=res), f, indent=1)


if __name__ == "__main__":
    main()
