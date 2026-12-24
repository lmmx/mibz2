#!/usr/bin/env python3
"""c1_agg: pool c1_run.jsonl.  Paid lane-steps / P10-native lane-steps for lockstep K-lane schedules:
  W1 = one block per group (per-block makespan); W2 = two blocks share the group (chunk lists interleaved A1 B1 A2 ..).
  paid = K x makespan over chunk durations (own lane-steps + straddler walks - dropped duplicates).
Also P10/P8 lookup ratio, comp-reset loss, and the inventor's assumed factors (R4 P8 drain: F 1.016, M 1.052, R 1.177)."""
import json, sys, heapq
rows = [json.loads(l) for l in open(sys.argv[1])]

def makespan(d, K):
    h = [0] * K
    for x in d:
        t = heapq.heappop(h); heapq.heappush(h, t + x)
    return max(h)

ids = [r['id'] for r in rows]
print('blocks', ids)
P8L = sum(r['p8']['look'] for r in rows); NAT = sum(r['p10_native']['own'] for r in rows)
NATLS = sum(r['p10_native']['lanesteps'] for r in rows); CR = sum(r['p10_comp_reset']['own'] for r in rows)
bands = sum(r['p8']['bands'] for r in rows)
print(f'bands {bands:,}  P8 lookups {P8L:,}  P10 native own {NAT:,} (ratio {NAT/P8L:.4f}; native x1 0.4110)'
      f'  native lane-steps {NATLS:,}')
print(f'P10 own with cache reset at every comp start: {CR:,} = {CR/NAT:.3f} x native')
for r in rows:
    print(f"  block {r['id']}: comps {r['comps']} bands {r['p8']['bands']} P8 {r['p8']['look']} native {r['p10_native']['own']}"
          f" ({r['p10_native']['own']/r['p8']['look']:.3f}) comp-reset {r['p10_comp_reset']['own']/r['p10_native']['own']:.3f}x"
          f" fresh {r['p10_native']['fresh']} full {r['p10_native']['full']}")
print('\nchunked dynamic schedules: paid / native lane-steps (pooled, weights = native lane-steps)')
print(f"{'X':>5s} {'own/nat':>8s} {'waste':>7s} {'saved':>7s} | {'K8 W1':>6s} {'K8 W2':>6s} {'K16 W1':>6s} {'K16 W2':>6s}")
best = {}
for X in (64, 128, 256, 512, 1024, 4096):
    key = f'chunk_X{X}'
    own = sum(r[key]['lanesteps'] for r in rows); w = sum(r[key]['waste'] for r in rows); s = sum(r[key]['saved'] for r in rows)
    res = {}
    for K in (8, 16):
        # W1
        paid = sum(K * makespan(r[key]['dur'], K) for r in rows)
        res[(K, 1)] = paid / NATLS
        # W2: consecutive pairs of blocks in the given order
        paid2 = 0
        for i in range(0, len(rows) - 1, 2):
            a, b = rows[i][key]['dur'], rows[i + 1][key]['dur']
            mix = []
            for k in range(max(len(a), len(b))):
                if k < len(a): mix.append(a[k])
                if k < len(b): mix.append(b[k])
            paid2 += K * makespan(mix, K)
        if len(rows) % 2:
            paid2 += K * makespan(rows[-1][key]['dur'], K)
        res[(K, 2)] = paid2 / NATLS
    for k, v in res.items():
        if k not in best or v < best[k][0]:
            best[k] = (v, X)
    print(f'{X:5d} {own/NATLS:8.3f} {w/NATLS:7.3f} {s/NATLS:7.3f} | {res[(8,1)]:6.3f} {res[(8,2)]:6.3f} {res[(16,1)]:6.3f} {res[(16,2)]:6.3f}')
print('best per (K, W):', {f'K{k[0]} W{k[1]}': (round(v[0], 3), f'X={v[1]}') for k, v in best.items()})
# per-comp dynamic (no chunking): cache reset per comp
for K in (8, 16):
    paid = sum(K * makespan(r['dur_p10_comp'], K) for r in rows)
    print(f'per-comp dynamic, K{K} W1: paid/native {paid/NATLS:.3f}')
print('inventor applies to 4,961,365 own lookups: F x1.016 (K-T8 W2 X=256), M x1.052 (K-T16 W2 X=128), R x1.177 (K-T8 W1 X=64)')
