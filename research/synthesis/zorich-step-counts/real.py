"""T21 on real exchanges: the induction records' initial exchanges (data/induction-records @ 2e4b34e0).

usage: real.py DIR...   (directories of NNNN.irec.xz; prints one JSON line per block)"""
import json, os, sys, time
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, '../../../bench'))
sys.path.insert(0, HERE)
import irec
from zorich import measure

for d in sys.argv[1:]:
    for f in sorted(os.listdir(d)):
        if '.irec' not in f:
            continue
        rec = irec.load(os.path.join(d, f))
        o = irec.Orders(rec)
        o.run_to(0)
        top, bottom = o.top(), o.bottom()
        lengths = {x: o.lam[x] for x in top}
        t = time.time()
        row = dict(corpus=rec.head['corpus'], block=rec.head['block'], kernel_steps=rec.head['steps'])
        for red in (False, True):
            s = measure(lengths, top, bottom, reduce=red)
            row['reduced' if red else 'raw'] = s
        row['seconds'] = round(time.time() - t, 1)
        print(json.dumps(row), flush=True)
