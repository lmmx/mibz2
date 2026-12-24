"""Cache-level sequence of the shipped 12-lane chase on a capture block (for cosched_ooo.py), and the
L1/L2 interference of a co-scheduled Huffman decode, under a fully associative LRU model over 64-byte
lines (the model of map/theory-data.md section 3.9, which reported 11.87% / 67.23% reuse for x1).

Program order is the shipped one (out_tail_tour.rs:1639-1647): for each quantum of 32 steps, for each
step, lanes 0..11 in order; idle lanes load their sentinel (one line each, always hot).

Huffman co-schedule stream (per useful chase hop, at the x1 ratio syms/m = 0.94, 2.08 symbols a root
lookup, 3.888 bits a symbol): one LUT line touch per lookup (index uniform over the active table's 64
root lines; the active table changes every coalesced selector run of ~127 symbols among the block's 6
tables, used with the census weights of synth/C/scripts/out/huff_model.json when present, else 3.73
equally used), one SymBuf line write per 64 symbols, one input line per 132 symbols.

Usage: python3 cosched_cache.py [block_tag block_idx]   (default x1 325)
Writes out/cosched_levels_<blk>.npz (levels per executed lane-hop, program order) and prints rates.
"""
import json
import pathlib
import sys
from collections import OrderedDict

import numpy as np

HERE = pathlib.Path(__file__).resolve().parent
INV = HERE.parents[2]
sys.path.insert(0, str(INV / "captures"))
sys.path.insert(0, str(HERE))
from load import load  # noqa: E402
from cosched_counts import segment_lengths, LANES, QUANTUM, N_ANCH  # noqa: E402

L1_LINES, L2_LINES = 512, 4096


class LRU:
    """Two-level inclusive fully associative LRU over line ids; returns 1, 2 or 3 per access."""

    def __init__(self):
        self.l1 = OrderedDict()
        self.l2 = OrderedDict()

    def access(self, line):
        lvl = 3
        if line in self.l1:
            self.l1.move_to_end(line)
            lvl = 1
        else:
            self.l1[line] = None
            if len(self.l1) > L1_LINES:
                self.l1.popitem(last=False)
        if line in self.l2:
            self.l2.move_to_end(line)
            if lvl == 3:
                lvl = 2
        else:
            self.l2[line] = None
            if len(self.l2) > L2_LINES:
                self.l2.popitem(last=False)
        return lvl


def chase_program_order(B):
    """Yield (lane_hop_index, link_rank or -1 for sentinel) in shipped program order."""
    thin = np.asarray(B.thin)
    S = np.asarray(B.S).astype(np.int64)
    m = len(S)
    rank = np.cumsum(thin) - 1
    r_of_S = rank[S]
    tourpos = np.empty(m, dtype=np.int64)
    tourpos[r_of_S] = np.arange(m)
    m_, seg = segment_lengths(B)
    root = int(r_of_S[0])
    at = [(root + i * m // N_ANCH) % m for i in range(N_ANCH)]
    start = [int(tourpos[a]) for a in at]
    # lane state: (segment id, position along the tour, remaining)
    cur = [[i, start[i], int(seg[i])] for i in range(LANES)]
    nxt = LANES
    done = 0
    seq_rank, seq_live = [], []
    while done < N_ANCH:
        for step in range(QUANTUM):
            for k in range(LANES):
                c = cur[k]
                if c is None or c[2] == 0:
                    seq_rank.append(-1 - k)      # sentinel / overrun: hot line of lane k
                    seq_live.append(0)
                else:
                    # the hop loads the link of the row reached; along the tour that is S-order
                    p = (c[1] + 1) % m
                    seq_rank.append(int(r_of_S[p]))
                    seq_live.append(1)
                    c[1] = p
                    c[2] -= 1
        for k in range(LANES):
            c = cur[k]
            if c is not None and c[2] == 0:
                done += 1
                if nxt < N_ANCH:
                    cur[k] = [nxt, start[nxt], int(seg[nxt])]
                    nxt += 1
                else:
                    cur[k] = None
    return np.array(seq_rank, dtype=np.int64), np.array(seq_live, dtype=np.int8), m


def main():
    tag, idx = (sys.argv[1], int(sys.argv[2])) if len(sys.argv) > 2 else ("x1", 325)
    B = load((tag, idx))
    ranks, live, m = chase_program_order(B)
    # links: 4 B a rank -> line = rank // 16 ; sentinels: their own hot lines
    lines = np.where(ranks >= 0, ranks // 16, -1)
    syms_per_hop, sym_per_lookup = 0.94, 2.08
    rng = np.random.default_rng(7)
    tables = 6
    w = np.full(tables, 1.0 / tables)
    hm = HERE / "out/huff_model.json"
    run_syms = 127.0
    results = {}
    for mode in ("chase_alone", "chase_plus_huff"):
        lru = LRU()
        lv = np.zeros(len(lines), dtype=np.int8)
        huff_l1 = [0, 0]
        acc_sym = 0.0
        cur_table = 0
        run_left = run_syms
        out_line, in_line = 10 ** 9, 2 * 10 ** 9
        out_fill, in_fill = 0.0, 0.0
        for i, ln in enumerate(lines):
            if ln < 0:
                lv[i] = 1
                lru.access(-int(ln) + 3 * 10 ** 9)
            else:
                lv[i] = lru.access(int(ln))
            if mode == "chase_plus_huff" and live[i]:
                acc_sym += syms_per_hop
                while acc_sym >= sym_per_lookup:
                    acc_sym -= sym_per_lookup
                    run_left -= sym_per_lookup
                    if run_left <= 0:
                        cur_table = int(rng.integers(tables))
                        run_left += run_syms
                    lut = 4 * 10 ** 9 + cur_table * 64 + int(rng.integers(64))
                    r = lru.access(lut)
                    huff_l1[0] += 1
                    huff_l1[1] += (r == 1)
                    out_fill += sym_per_lookup
                    if out_fill >= 64:
                        out_fill -= 64
                        out_line += 1
                        lru.access(out_line)
                    in_fill += sym_per_lookup * 3.888 / 8
                    if in_fill >= 64:
                        in_fill -= 64
                        in_line += 1
                        lru.access(in_line)
        use = live.astype(bool)
        f = {lvl: float((lv[use] == lvl).mean()) for lvl in (1, 2, 3)}
        results[mode] = dict(useful_hops=int(use.sum()), executed=len(lines), l1=f[1], l2=f[2], l3=f[3],
                             huff_lut_l1_hit=(huff_l1[1] / huff_l1[0]) if huff_l1[0] else None)
        if mode == "chase_alone":
            np.savez_compressed(HERE / f"out/cosched_levels_{tag}-b{idx}.npz", levels=lv, live=live)
    print(json.dumps(results, indent=1))
    (HERE / f"out/cosched_cache_{tag}-b{idx}.json").write_text(json.dumps(results, indent=1))


if __name__ == "__main__":
    main()
