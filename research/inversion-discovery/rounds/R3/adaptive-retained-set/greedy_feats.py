"""Characterise the exact greedy-oracle removed set (out/greedy_removed_<id>_<step>_<p1>.npy) by run-local
features computed on Open's R. Prints class tables: runs, removed share, visit share.
Usage: python3 greedy_feats.py STEP P1 ID [ID ...]"""
import sys
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/rounds/R3/adaptive-retained-set')
import arsim as S

AID = np.zeros(256, bool)
for ch in b'0123456789abcdefABCDEF$-':
    AID[ch] = True


def run_feats(c):
    nr = c.nruns
    thin = c.ln <= 16
    f = {}
    f['w'] = c.ln
    # R-components: maximal sequences of consecutive thin runs
    comp_start = thin & np.concatenate(([True], ~thin[:-1]))
    cid = np.cumsum(comp_start) - 1
    cid = np.where(thin, cid, -1)
    nc = int(comp_start.sum())
    cw = np.bincount(cid[thin], c.ln[thin], nc)
    cn = np.bincount(cid[thin], minlength=nc)
    f['comp_rows'] = np.where(thin, cw[np.maximum(cid, 0)], 0)
    f['comp_runs'] = np.where(thin, cn[np.maximum(cid, 0)], 0)
    lt = np.concatenate(([True], ~thin[:-1]))
    rt = np.concatenate((~thin[1:], [True]))
    f['iso'] = lt & rt
    f['edge'] = (lt | rt) & ~(lt & rt)
    f['aid'] = AID[c.ch]
    # F-side: byte of F at the run's rows (first row)
    f['faid'] = AID[c.F[c.st]]
    # previous / next same-byte run thick?
    o = np.lexsort((c.st, c.ch))
    prev_same = np.full(nr, -1, np.int64); next_same = np.full(nr, -1, np.int64)
    sameb = c.ch[o][1:] == c.ch[o][:-1]
    prev_same[o[1:][sameb]] = o[:-1][sameb]
    next_same[o[:-1][sameb]] = o[1:][sameb]
    f['pc_thick'] = np.where(prev_same >= 0, ~thin[np.maximum(prev_same, 0)], True)
    f['nc_thick'] = np.where(next_same >= 0, ~thin[np.maximum(next_same, 0)], True)
    # F-image rows: LF(U) = [f0, f0+w); L-runs covering f0 and f0+w-1: thin?
    lf = c.b.lf()
    f0 = lf[c.st]
    f1 = f0 + c.ln - 1
    f['img_thick_lo'] = ~thin[c.runid[f0]]
    f['img_thick_hi'] = ~thin[c.runid[f1]]
    f['img_one_run'] = c.runid[f0] == c.runid[f1]
    return f


def table(name, sel, rem, w, out):
    n = int(sel.sum()); r = int((sel & rem).sum())
    v = int(w[sel].sum()); vr = int(w[sel & rem].sum())
    out.append((name, n, r, v, vr))


def main(step, p1, ids):
    rows = {}
    for i in ids:
        c = S.Ctx(i)
        rem = np.load(f'out/greedy_removed_{i:03d}_{step}_{p1}.npy')
        f = run_feats(c)
        thin = (c.ln <= 16)
        thin[c.prun] = False
        w = c.ln
        out = []
        table('all thin', thin, rem, w, out)
        for lo, hi in ((1, 1), (2, 4), (5, 8), (9, 12), (13, 16)):
            ws = thin & (w >= lo) & (w <= hi)
            table(f'w{lo}-{hi}', ws, rem, w, out)
            table(f'w{lo}-{hi} iso', ws & f['iso'], rem, w, out)
            table(f'w{lo}-{hi} edge', ws & f['edge'], rem, w, out)
            table(f'w{lo}-{hi} interior', ws & ~f['iso'] & ~f['edge'], rem, w, out)
            table(f'w{lo}-{hi} aid', ws & f['aid'], rem, w, out)
            table(f'w{lo}-{hi} img thick lo&hi', ws & f['img_thick_lo'] & f['img_thick_hi'], rem, w, out)
            table(f'w{lo}-{hi} img thin lo|hi', ws & ~(f['img_thick_lo'] & f['img_thick_hi']), rem, w, out)
            table(f'w{lo}-{hi} pc&nc thick', ws & f['pc_thick'] & f['nc_thick'], rem, w, out)
        for lo, hi in ((1, 8), (9, 16), (17, 32), (33, 64), (65, 10**9)):
            cs = thin & (f['comp_rows'] >= lo) & (f['comp_rows'] <= hi)
            table(f'comp_rows {lo}-{hi}', cs, rem, w, out)
        table('aid & faid', thin & f['aid'] & f['faid'], rem, w, out)
        table('~(aid & faid)', thin & ~(f['aid'] & f['faid']), rem, w, out)
        for row in out:
            a = rows.setdefault(row[0], [0, 0, 0, 0])
            for k in range(4):
                a[k] += row[k + 1]
    print(f"{'class':30s} {'runs':>8s} {'removed':>8s} {'rem%':>6s} {'visits':>8s} {'remvis':>8s} {'remvis%':>7s}")
    for k, (n, r, v, vr) in rows.items():
        print(f"{k:30s} {n:8d} {r:8d} {100*r/max(n,1):6.1f} {v:8d} {vr:8d} {100*vr/max(v,1):7.1f}")


if __name__ == '__main__':
    main(sys.argv[1], int(sys.argv[2]), [int(x) for x in sys.argv[3:]])
