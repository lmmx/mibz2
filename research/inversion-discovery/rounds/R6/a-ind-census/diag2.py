"""diagnostic: the stuck state of the head-aware tfl schedule (first forced step) on one block"""
import sys, json
import numpy as np
sys.path.insert(0, '.')
import geo as G
blk = G.B.load(int(sys.argv[1]))
n = blk.n
st, ln, by = blk.runs()
r = len(st)
H = np.zeros(n, bool); H[st] = True
need = ~H
state = {}
orig_step = G.Geo.step
def step(self, c):
    if 'g' not in state:
        state['g'] = self
    return orig_step(self, c)
G.Geo.step = step
# run, but stop at first forced step: emulate by patching pop of heapI via exception
class Stuck(Exception):
    pass
orig_run = G.run_policy
import heapq
real_pop = heapq.heappop
calls = {'n': 0}
rem = np.full(n, G.BIG, np.int64)
# monkeypatch: run_policy uses local pop_heap(heapI) only when heapE empty; detect via forced counter by wrapping Geo.at? simpler: copy logic
src = open('geo.py').read()
src = src.replace("                pick = pop_heap(heapI)\n                forced += 1", "                raise Stuck(g, left_out)\n                pick = pop_heap(heapI)\n                forced += 1")
ns = {}
code = compile(src, 'geo_stuck', 'exec')
ns['__name__'] = 'geo_stuck'
exec(code, ns)
ns['Stuck'] = None
class StuckE(Exception):
    pass
ns['Stuck'] = lambda g, lo: StuckE(g, lo)
try:
    ns['run_policy'](blk, 'tfl', need, rem)
    print('never stuck')
    sys.exit()
except StuckE as e:
    g, left_out = e.args
print(json.dumps({'block': int(sys.argv[1]), 'r': r, 'steps_at_stuck': g.steps, 'steps_over_r': round(g.steps / r, 4), 'left_needed_rows': int(left_out), 'letters': g.left}))
# residual rows
letters = sorted(set(g.top_end.values()), key=lambda a: g.ts[a])
res_rows = np.concatenate([np.arange(g.ts[a], g.ts[a] + g.lam[a]) for a in letters])
nh = res_rows[need[res_rows]]
print('residual rows', len(res_rows), 'non-head residual rows', len(nh), 'quantiles', np.quantile(nh, [0, .25, .5, .75, 1]).astype(int) if len(nh) else None)
# letters containing non-head residual rows (top) and their widths
wid = np.array([g.lam[a] for a in letters])
tops = np.array([g.ts[a] for a in letters])
cnt = np.array([need[g.ts[a]:g.ts[a] + g.lam[a]].sum() for a in letters])
print('top letters with needed rows', int((cnt > 0).sum()), 'their widths q', np.quantile(wid[cnt > 0], [0, .5, .9, 1]) if (cnt > 0).any() else None)
# bottom letters with needed rows
bl = sorted(set(g.bot_end.values()), key=lambda a: g.bs[a])
bcnt = np.array([need[g.bs[a]:g.bs[a] + g.lam[a]].sum() for a in bl])
print('bottom letters with needed rows', int((bcnt > 0).sum()))
# coincidences: count and widths
co = [c for c in g.top_end if g.at(c) is not None]
mus = np.array([g.cell(c) for c in co])
print('coincidences', len(co), 'cell width q', np.quantile(mus, [0, .5, .9, 1]))
# example: a top letter with needed rows: show its neighbourhood
ex = [a for a, k in zip(letters, cnt) if k > 0][:3]
for a in ex:
    s, w = g.ts[a], g.lam[a]
    e = s + w
    print('letter', a, 'top', (s, e), 'width', w, 'bottom', (g.bs[a], g.bs[a] + w), 'needed rows', int(need[s:e].sum()), 'heads', int(H[s:e].sum()),
          'bottom boundary inside top interval:', sorted(x for x in range(s + 1, e + 1) if x in g.bot_end)[:6],
          'top boundaries inside bottom interval:', sorted(x for x in range(g.bs[a] + 1, g.bs[a] + w + 1) if x in g.top_end)[:6])
