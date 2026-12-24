"""diagnostic: first stuck state of a geo2 policy (no eligible coincidence) on one block"""
import sys, json
import numpy as np
sys.path.insert(0, '.')
import geo2 as G2
G = G2.G
pol = sys.argv[1]
blk = G.B.load(int(sys.argv[2]))
n = blk.n
st, ln, by = blk.runs()
r = len(st)
H = np.zeros(n, bool); H[st] = True
need = ~H
src = open('geo2.py').read()
src = src.replace("            forced += 1\n            cand = None", "            raise StuckE(g, left_out, needL)\n            forced += 1\n            cand = None")
class StuckE(Exception):
    pass
ns = {'__name__': 'geo2_stuck', 'StuckE': StuckE}
exec(compile(src, 'geo2_stuck', 'exec'), ns)
ns['StuckE'] = StuckE
rem = np.full(n, G.BIG, np.int64)
try:
    ns['run_policy'](blk, pol, need, rem)
    print('never stuck'); sys.exit()
except StuckE as e:
    g, left_out, needL = e.args
npl = np.concatenate(([0], np.cumsum(need)))
def nd(lo, hi): return int(npl[hi] - npl[lo])
print(json.dumps({'block': int(sys.argv[2]), 'r': r, 'steps_at_stuck': g.steps, 'steps_over_r': round(g.steps / r, 4), 'left_needed_rows': int(left_out), 'letters': g.left, 'needL': len(needL)}))
xs = [x for x in needL if g.alive[x] and nd(g.ts[x], g.ts[x] + g.lam[x]) + nd(g.bs[x], g.bs[x] + g.lam[x]) > 0]
print('needed letters', len(xs))
for x in xs[:8]:
    t0, w, b0 = g.ts[x], g.lam[x], g.bs[x]
    info = {'x': x, 'top': [t0, t0 + w], 'bot': [b0, b0 + w], 'w': w, 'need_top': nd(t0, t0 + w), 'need_bot': nd(b0, b0 + w)}
    for nm, q in (('topend', t0 + w), ('botend', b0 + w), ('topstart', t0), ('botstart', b0)):
        ab = g.at(q)
        if ab is None:
            info[nm] = None
        else:
            a, b = ab
            la, lb = g.lam[a], g.lam[b]
            land = g.bs[a] + la - lb if la > lb else (g.ts[b] + lb - la if la < lb else None)
            info[nm] = {'a': a, 'b': b, 'la': la, 'lb': lb, 'landing': land}
    print(json.dumps(info))
