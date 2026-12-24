"""price the stepping-model constructor (tours of R(L) + psi gap steps) against the oracle-copy budgets
(holes.py C_lz77_oracle formula with the measured x1 phrase counts). reads gaps2.jsonl"""
import json
R = [json.loads(l) for l in open('gaps2.jsonl')]
M1 = 26567581; s = M1 / sum(r['m'] for r in R)
hop = {'direct': 42.644 / 26.567581, 'pf': 38.073 / 26.567581}; saved = {'direct': 112.76, 'pf': 84.0}; bar = {'direct': 10.58, 'pf': 8.05}
n1 = 209697662
def budget(route, z): return saved[route] - (z * (hop[route] + 1.02) + n1 * 0.017) / 1e6 - bar[route]
zA = sum(r['zA'] for r in R) * s; zB = sum(r['zB'] for r in R) * s
print('x1 zA %.3fM zB %.3fM; brief z %.3fM' % (zA / 1e6, zB / 1e6, n1 / 42.5 / 1e6))
for route in ('direct', 'pf'):
    print(route, 'budget brief-z %.2f  zA %.2f  zB %.2f' % (budget(route, n1 / 42.5), budget(route, zA), budget(route, zB)))
cv = 0.9326 + 0.2151; cbk = 0.2151
for name, z in (('A', zA), ('B', zB)):
    best = None
    for L in (16, 64, 128, 192, 255, 320, 384, 512, 768, 1024):
        V = sum(r[f'{name}{L}'][0] for r in R) * s; G = sum(r[f'{name}{L}'][1] for r in R) * s
        for gp, gname, fixed in ((5.2, 'rank-op', 0.0), (0.9326, 'psi-array', n1 * 0.2151 / 1e6)):
            c0 = (V * cv + G * gp) / 1e6 + fixed; c1 = c0 + V * cbk / 1e6
            if best is None or c1 < best[0]: best = (c1, c0, L, gname)
    print(name, 'min over L: with time bookkeeping %.1f ms (without %.1f) at L=%d, gap steps by %s; budget direct %.2f pf %.2f'
          % (best[0], best[1], best[2], best[3], budget('direct', z), budget('pf', z)))
