"""Scenarios for the chase/Huffman co-schedule on the window model (cosched_ooo.py). MODEL OUTPUT.

    python3 cosched_run.py calib            # Huffman alone, two Huffman chains, chase alone vs L3 latency
    python3 cosched_run.py fused [L3]       # chase + Huffman batches at several rates and spill costs
    python3 cosched_run.py drain [L3]       # batches only in the drain quanta (compact drain kernel)

Inputs: out/cosched_levels_x1-b325.npz (cosched_cache.py), the real selectors of x1 block 325 from
corpora/wikidata.bz2 (parsed with huff_headers.parse), captures. Writes out/cosched_run_<mode>.json.
"""
import json
import pathlib
import sys
from collections import OrderedDict

import numpy as np

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(HERE.parents[2] / "captures"))
from cosched_ooo import Core, build  # noqa: E402

REPO = HERE.parents[5]
LV = np.load(HERE / "out/cosched_levels_x1-b325.npz")
LEVELS, LIVE = LV["levels"], LV["live"]
LANES, Q = 12, 32


def real_selectors(tag="x1", idx=325):
    from huff_headers import bitstring, parse, find_all, BLOCK
    from load import load
    B = load((tag, idx))
    bits = bitstring(REPO / "corpora" / ("wikidata.bz2" if tag == "x1" else "pic-distinct-dev.bz2"))
    for p in find_all(bits, BLOCK):
        h = parse(bits, p)
        if h["crc"] == B.meta["crc"]:
            return np.asarray(h["sel"]), len(B.syms)
    raise SystemExit("block not found")


class SetLRU:
    def __init__(self, lines, ways):
        self.sets = [OrderedDict() for _ in range(lines // ways)]
        self.ways = ways

    def access(self, line):
        s = self.sets[line % len(self.sets)]
        if line in s:
            s.move_to_end(line)
            return True
        s[line] = None
        if len(s) > self.ways:
            s.popitem(last=False)
        return False


def fused_levels(rate_batches_per_step, drain_only, sel, nsym, assoc="fa", seed=11):
    """Replay chase lines + Huffman LUT/input/output lines in fused program order through
    L1 (32 KiB) and L2 (256 KiB); returns chase levels (per executed hop) and LUT levels (per lookup)."""
    rng = np.random.default_rng(seed)
    if assoc == "fa":
        l1, l2 = SetLRU(512, 512), SetLRU(4096, 4096)
    else:
        l1, l2 = SetLRU(512, 8), SetLRU(4096, 4)
    # rebuild chase line ids in program order from the cache script's replay
    from cosched_cache import chase_program_order
    from load import load
    ranks, live, m = chase_program_order(load(("x1", 325)))
    lines = np.where(ranks >= 0, ranks // 16, -(1 + 10 ** 6) - (-ranks))
    groups = np.repeat(sel, 50)[:nsym]
    sym_per_lookup = 2.10
    lv_ch = np.zeros(len(lines), dtype=np.int8)
    lut_lv = []
    sym_pos = 0.0
    acc = 0.0
    out_fill = in_fill = 0.0
    out_line, in_line = 2 * 10 ** 9, 3 * 10 ** 9
    nq = len(lines) // (LANES * Q)
    hop = 0

    def acc_line(x):
        h1 = l1.access(x)
        h2 = l2.access(x)
        return 1 if h1 else (2 if h2 else 3)

    for qq in range(nq):
        qlive = live[hop:hop + LANES * Q].reshape(Q, LANES).max(axis=0).sum()
        in_drain = qlive < LANES
        for step in range(Q):
            for l in range(LANES):
                lv_ch[hop] = acc_line(int(lines[hop]))
                hop += 1
            if rate_batches_per_step > 0 and (not drain_only or in_drain):
                acc += rate_batches_per_step
                while acc >= 1.0:
                    acc -= 1.0
                    for k in range(4):
                        g = int(groups[int(sym_pos) % nsym])
                        lut_lv.append(acc_line(5 * 10 ** 9 + g * 64 + int(rng.integers(64))))
                        sym_pos += sym_per_lookup
                        out_fill += sym_per_lookup
                        if out_fill >= 64:
                            out_fill -= 64
                            out_line += 1
                            acc_line(out_line)
                        in_fill += sym_per_lookup * 3.888 / 8
                        if in_fill >= 64:
                            in_fill -= 64
                            in_line += 1
                            acc_line(in_line)
    return lv_ch, np.array(lut_lv if lut_lv else [1], dtype=np.int8)


def run(P, l3, **kw):
    return Core(lat_l3=l3, **kw).run(P)


def calib():
    res = {}
    # Huffman alone and two chains
    for tc in (False, True):
        P, info = build(np.ones(LANES * Q, np.int8), np.ones(LANES * Q, np.int8), huff_batches_per_step=2000.0,
                        chase=False, two_chain=tc, step_limit=1, huff_slow_per_lookup=0.0)
        r = run(P, 70)
        nb = info["batches"] * (2 if tc else 1)
        res[f"huff_{'two' if tc else 'one'}_chain"] = dict(cycles=r["cycles"], batches=nb,
                                                           cycles_per_batch=r["cycles"] / nb,
                                                           uops_per_batch=r["uops"] / nb)
    res["two_over_one"] = res["huff_two_chain"]["cycles_per_batch"] / res["huff_one_chain"]["cycles_per_batch"]
    useful = int(LIVE.sum())
    for l3 in (50, 70, 90, 110):
        P, info = build(LEVELS, LIVE)
        r = run(P, l3)
        res[f"chase_alone_L3_{l3}"] = dict(cycles=r["cycles"], useful=useful, cyc_per_useful=r["cycles"] / useful,
                                           ns_per_useful_4881=r["cycles"] / useful / 4.881, stats=r)
        print(l3, res[f"chase_alone_L3_{l3}"]["cyc_per_useful"], flush=True)
    return res


def fused(l3, drain_only=False):
    sel, nsym = real_selectors()
    useful = int(LIVE.sum())
    base_chase = run(build(LEVELS, LIVE)[0], l3)["cycles"]
    res = dict(L3=l3, chase_alone=base_chase, useful=useful, rows=[])
    rates = (0.25, 0.5, 1.0, 1.36) if not drain_only else (1.0, 2.0, 3.0)
    for rate in rates:
        for assoc in ("fa", "8way"):
            lv_ch, lut = fused_levels(rate, drain_only, sel, nsym, assoc=assoc)
            for spill in ((0, 12, 24, 44) if not drain_only else (0, 12)):
                P, info = build(lv_ch, LIVE, huff_batches_per_step=rate, spill_uops=spill, drain_only=drain_only,
                                huff_lut_levels=lut)
                nb = info["batches"]
                rf = run(P, l3)
                # Huffman alone, same batches, same slow rate, all-L1 LUT (its standalone state)
                Ph, _ = build(np.ones(LANES * Q, np.int8), np.ones(LANES * Q, np.int8),
                              huff_batches_per_step=float(nb), chase=False, step_limit=1)
                rh = run(Ph, l3)
                seq = base_chase + rh["cycles"]
                row = dict(rate=rate, assoc=assoc, spill=spill, batches=nb, fused=rf["cycles"],
                           huff_alone=rh["cycles"], sequential=seq, saving_cycles=seq - rf["cycles"],
                           saving_share_of_chase=(seq - rf["cycles"]) / base_chase,
                           saving_share_of_huff=(seq - rf["cycles"]) / rh["cycles"],
                           lut_l1=float((lut == 1).mean()), chase_l3=float((lv_ch[LIVE.astype(bool)] == 3).mean()),
                           flushes=rf["flushes"], rob_full=rf["rob_full_cycles"], rs_full=rf["rs_full_cycles"])
                res["rows"].append(row)
                print(json.dumps(row), flush=True)
    return res


if __name__ == "__main__":
    mode = sys.argv[1] if len(sys.argv) > 1 else "calib"
    l3 = int(sys.argv[2]) if len(sys.argv) > 2 else 70
    if mode == "calib":
        out = calib()
    elif mode == "fused":
        out = fused(l3)
    else:
        out = fused(l3, drain_only=True)
    (HERE / f"out/cosched_run_{mode}{'' if mode == 'calib' else '_' + str(l3)}.json").write_text(json.dumps(out, indent=1))
    print(json.dumps({k: v for k, v in out.items() if k != "rows"}, indent=1, default=str)[:3000])
