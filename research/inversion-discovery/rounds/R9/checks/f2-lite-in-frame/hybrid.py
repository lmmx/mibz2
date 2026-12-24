"""Own sim: superset 'packed D=1 bits + in-line caps d>=2' (text order, readiness upper bound), vs D=1 and LINE.
Tests whether the candidate's LINE-only variant (worse than D=1) is a clipping artifact. Usage: THETA MODE IDS
MODE: d1 | line | hybrid | full (full = D=15 unrestricted)."""
import sys, json
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/rounds/R9/checks/f2-lite-in-frame')
from chk import setup, twins_T
import blocks as B
theta, mode = int(sys.argv[1]), sys.argv[2]
for bid in map(int, sys.argv[3:]):
    b = B.load(bid); rows, t, order, wl, nx, m = setup(b); tw = twins_T(b, t, wl, nx, m)
    D = 15
    up = np.zeros(m, np.int64); dn = np.zeros(m, np.int64)
    for a in range(m - 2, -1, -1): up[a] = min(D, up[a + 1] + 1) if tw[a] else 0
    for a in range(1, m): dn[a] = min(D, dn[a - 1] + 1) if tw[a - 1] else 0
    off = np.arange(m) % 16
    if mode == 'd1': up = np.minimum(up, 1); dn = np.minimum(dn, 1)
    elif mode == 'line': up = np.minimum(up, 15 - off); dn = np.minimum(dn, off)
    elif mode == 'hybrid': up = np.maximum(np.minimum(up, 1), np.minimum(up, 15 - off)); dn = np.maximum(np.minimum(dn, 1), np.minimum(dn, off))
    reg = {}; segs = {}; i = 0; skipped = copies = regs = bad = 0
    while i < m:
        a = int(order[i])
        best = None
        for rec in reg.get(a, ()):
            if rec[2] < i and (best is None or rec[0] > best[0]): best = rec
        if best is not None:
            for k, sg in segs.items():
                if sg[2] >= theta: regs += 1; reg.setdefault(sg[1], []).append((sg[2], sg[0], i, a + k[0] * k[1]))
            segs = {}; h = min(best[0], m - i)
            if i + h < m and int(order[i + h]) != best[3]: bad += 1
            skipped += h; copies += 1; i += h; continue
        new = {}
        for sd, cap in ((1, int(up[a])), (-1, int(dn[a]))):
            for d in range(1, D + 1):
                k = (sd, d); sg = segs.get(k)
                if d <= cap:
                    if sg is None: new[k] = [i, a + sd * d, 1]
                    else: sg[2] += 1; new[k] = sg
                elif sg is not None:
                    if sg[2] >= theta: regs += 1; reg.setdefault(sg[1], []).append((sg[2], sg[0], i, a + sd * d))
                elif d > cap: break
        segs = new; i += 1
    print(json.dumps(dict(id=bid, m=m, mode=mode, theta=theta, skipped=skipped, copies=copies, regs=regs, bad=bad)), flush=True)
