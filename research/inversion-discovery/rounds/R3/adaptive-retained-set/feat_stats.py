"""Feature statistics of individually profitable runs (from out/marg_*.npz)."""
import sys, numpy as np
ids = [int(x) for x in sys.argv[1:]]
key = 'net_s1.433'
agg = {}
def add(name, sel, d):
    a = agg.setdefault(name, [0, 0, 0, 0.0, 0])
    a[0] += int(sel.sum()); a[1] += int((sel & (d[key] < 0)).sum()); a[2] += int(d['w'][sel & (d[key] < 0)].sum())
    a[3] += float(d[key][sel].sum()); a[4] += int(d['w'][sel].sum())
tot_m = 0; tot_prof_vis = 0
for i in ids:
    d = dict(np.load(f'out/marg_{i:03d}.npz'))
    ok = d['ok']
    for k in d:
        d[k] = d[k][ok] if d[k].shape == ok.shape else d[k]
    prof = d[key] < 0
    w = d['w']
    add('all', np.ones(len(w), bool), d)
    for lo, hi in ((1,1),(2,4),(5,8),(9,12),(13,16)):
        ws = (w >= lo) & (w <= hi)
        add(f'w{lo}-{hi}', ws, d)
        add(f'w{lo}-{hi} iso', ws & d['iso'], d)
        add(f'w{lo}-{hi} ~iso', ws & ~d['iso'], d)
        add(f'w{lo}-{hi} predlit', ws & d['pred_lit'], d)
        add(f'w{lo}-{hi} ~predlit', ws & ~d['pred_lit'], d)
        add(f'w{lo}-{hi} pb1', ws & (d['predbands'] == 1), d)
        add(f'w{lo}-{hi} pb>1', ws & (d['predbands'] > 1), d)
        add(f'w{lo}-{hi} prev&nextc thick', ws & d['prevc_thick'] & d['nextc_thick'], d)
        add(f'w{lo}-{hi} Uwhole', ws & d['U_whole_band'], d)
        add(f'w{lo}-{hi} nbU1', ws & (d['nbU'] == 1), d)
        add(f'w{lo}-{hi} ellU<=16', ws & (d['ellU_max'] <= 16), d)
        add(f'w{lo}-{hi} ellU>16', ws & (d['ellU_min'] > 16), d)
        add(f'w{lo}-{hi} pell>16', ws & (d['pell_min'] > 16), d)
    add('aligned', d['U_whole_band'] & d['pred_exact'], d)
    add('pred_exact', d['pred_exact'], d)
    add('Uwhole', d['U_whole_band'], d)
print(f"{'class':32s} {'runs':>8s} {'prof':>7s} {'prof%':>6s} {'profvis':>8s} {'sumnet_ns':>11s} {'mean':>7s} {'vis':>8s}")
for k, (n, p, pv, s, v) in agg.items():
    print(f"{k:32s} {n:8d} {p:7d} {100*p/max(n,1):6.1f} {pv:8d} {s:11.0f} {s/max(n,1):7.2f} {v:8d}")
