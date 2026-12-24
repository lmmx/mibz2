#!/usr/bin/env python3
"""P11.1 guided chunking (realisable: chunk sizes from REMAINING RETAINED ROWS only, no durations):
size = clamp(rem / (c * K_per_block), Xmin, Xmax), cut in row order (comp boundary once full, mid-comp seeds as
sched2).  Durations with the published-start straddle saving (sched2.run_span semantics); list scheduling with two
blocks' chunks interleaved (W2) or one block (W1).  Paid = K x makespan / native lane-steps."""
import sys
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/principal/p11-scatter')
import blocks as B
import stair as S
import sched2 as S2
from sched import makespan


def chunks_guided(comps, K, c, Xmin, Xmax):
    tot = sum(ce - cs for cs, ce in comps)
    done = 0
    chunks, cur, acc = [], [], 0
    size = max(Xmin, min(Xmax, tot // (c * K)))
    for cs, ce in comps:
        if acc >= size and cur:
            chunks.append(cur); cur = []; done += acc; acc = 0
            size = max(Xmin, min(Xmax, (tot - done) // (c * K)))
        a = cs
        while a < ce:
            room = size - acc
            if room <= 0:
                chunks.append(cur); cur = []; done += acc; acc = 0
                size = max(Xmin, min(Xmax, (tot - done) // (c * K))); room = size
            b = min(ce, a + room)
            cur.append((a, b, ce, a == cs)); acc += b - a; a = b
    if cur:
        chunks.append(cur)
    return chunks


def main():
    ids = [int(a) for a in sys.argv[1:]]
    blocks = []
    for i in ids:
        b = B.load(i); comps, ends, adds, lfr = S.build(b)
        ref, out = S.sim(comps, ends, adds, lfr, exact_cache=True)
        blocks.append((comps, ends, adds, lfr, set(x for x, _, _, _ in out), ref['lanesteps']))
    tot = sum(bl[5] for bl in blocks)
    print(f'blocks {len(blocks)} native lane-steps {tot:,}')
    orig = S2.chunks_span
    for K, W in ((8, 2), (16, 2), (16, 1)):
        for c in (1, 2, 4):
            for Xmin, Xmax in ((64, 1024), (128, 2048), (128, 1024), (256, 4096)):
                Kb = K // W
                durs = []; seeds = 0
                for comps, ends, adds, lfr, starts, _ in blocks:
                    S2.chunks_span = lambda cm, X, _c=c, _a=Xmin, _b=Xmax: chunks_guided(cm, Kb, _c, _a, _b)
                    d, o, s, sv = S2.run_span(comps, ends, adds, lfr, 0, starts)
                    durs.append(d); seeds += s
                S2.chunks_span = orig
                pay = 0
                if W == 1:
                    for d in durs: pay += K * makespan(d, K)
                else:
                    for a in range(0, len(durs) - 1, 2):
                        p, q = durs[a], durs[a + 1]; mix = []
                        for k in range(max(len(p), len(q))):
                            if k < len(p): mix.append(p[k])
                            if k < len(q): mix.append(q[k])
                        pay += K * makespan(mix, K)
                print(f'K{K}W{W} c{c} X[{Xmin},{Xmax}] chunks/blk {sum(map(len, durs))/len(durs):6.1f} seeds {seeds:5d} '
                      f'sum-dur/native {sum(map(sum, durs))/tot:.3f} paid/native {pay/tot:.3f}')


if __name__ == '__main__':
    main()
