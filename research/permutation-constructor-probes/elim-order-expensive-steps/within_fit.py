"""Within-block price fit: time(block, arm) - time(block, orig) regressed on the count
differences, so block size and layout cancel (block fixed effects)."""
import csv, sys, collections, numpy as np
rows = list(csv.DictReader(open(sys.argv[1]), delimiter='\t'))
by = collections.defaultdict(dict)
for x in rows: by[x['block']][x['arm']] = x
base = sys.argv[2] if len(sys.argv) > 2 else 'orig'
def fit(kern, preds, skip=()):
    X, y = [], []
    for b, d in by.items():
        o = d[base]
        for a, x in d.items():
            if a == base or a in skip: continue
            X.append([float(x[p]) - float(o[p]) for p in preds]); y.append(float(x[kern]) - float(o[kern]))
    X, y = np.array(X), np.array(y)
    c, *_ = np.linalg.lstsq(X, y, rcond=None)
    r2 = 1 - ((y - X @ c) ** 2).sum() / ((y - y.mean()) ** 2).sum()
    return c, r2, len(y)
for kern in ('v6b_ns', 'bm8_ns'):
    for preds in (['steps'], ['bot', 'top'], ['bot', 'top', 'puts'], ['bot', 'top', 'puts', 'put_bytes'], ['bot_put', 'top_put', 'eq_put', 'bot', 'top']):
        c, r2, n = fit(kern, preds)
        print(kern, 'R2 %.3f n %d' % (r2, n), ' '.join('%s=%.2f' % (p, v) for p, v in zip(preds, c)))
