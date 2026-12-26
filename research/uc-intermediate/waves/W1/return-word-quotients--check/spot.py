"""Spot-check of the inventor's invariants (independent code): P1/P2 pieces, maximal bands, fanout-1 and coherent
visits, distinct band edges, incidences. Compares with the inventor's q2/q3 rows for the same ids.
Usage: python3 spot.py ID [ID...]"""
import json
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE.rsplit("/waves/", 1)[0] + "/tools")
import blocks as B  # noqa: E402
from c1 import structure  # noqa: E402

INV = os.path.join(HERE, "..", "return-word-quotients")
q2 = {r["id"]: r for r in map(json.loads, open(os.path.join(INV, "q2_train.jsonl")))}
q3 = {r["id"]: r for r in map(json.loads, open(os.path.join(INV, "q3_train.jsonl")))}


def one(i):
    b = B.load(i, "x1")
    s = structure(b)
    m, nr, wl, fb, pb, tR, T = s["m"], s["nr"], s["wl"], s["fb"], s["pb"], s["tR"], s["T"]
    Tb = T.tobytes()
    keys = {}
    wid = np.array([keys.setdefault(Tb[t:t + l], len(keys)) for t, l in zip(tR.tolist(), wl.tolist())], np.int64)
    p1 = 1 + int((~((nr[1:] == nr[:-1] + 1) & (wid[1:] == wid[:-1]))).sum())
    n2 = nr[nr]
    w2 = wid * (len(keys) + 1) + wid[nr]
    p2 = 1 + int((~((n2[1:] == n2[:-1] + 1) & (w2[1:] == w2[:-1]))).sum())
    pred = np.empty(m, np.int64)
    pred[nr] = np.arange(m)
    qo = np.lexsort((np.arange(m), pb[pred]))
    qp = np.empty(m, np.int64)
    qp[qo] = np.arange(m)
    cont = np.zeros(m, bool)
    cont[1:] = (wid[1:] == wid[:-1]) & (qp[nr[1:]] == qp[nr[:-1]] + 1)
    band = np.cumsum(~cont) - 1
    nb = int(band[-1]) + 1
    tb = band[nr]
    e = np.unique(band * nb + tb)
    fan = np.bincount(e // nb, minlength=nb)
    fan1_visits = int((fan[band] == 1).sum())
    inner = cont.copy()
    bad = inner & ~((tb == np.r_[tb[0], tb[:-1]]) & (nr == np.r_[nr[0] - 1, nr[:-1]] + 1))
    badb = np.bincount(band[bad], minlength=nb) > 0
    coh = int((~badb[band]).sum())
    Lr = b.L[s["R"]].astype(np.int64)
    incid = len(np.unique(band * 256 + Lr))
    mine = dict(id=i, m=m, words=len(keys), bands=nb, P1=p1, P2=p2, fan1_visits=fan1_visits, coh_visits=coh,
                edges=len(e), incid=incid)
    inv = dict(m=q2[i]["m"], words=q2[i]["words"], bands=q2[i]["bands"], P1=q2[i]["P1"], P2=q2[i]["P2"],
               fan1_visits=q2[i]["fan1_visits"], coh_visits=q2[i]["coh_visits"], edges=q3[i]["edges"],
               incid=q3[i]["incid"])
    return mine, inv


if __name__ == "__main__":
    tot_m, tot_i = {}, {}
    for i in map(int, sys.argv[1:]):
        a, b_ = one(i)
        for k in b_:
            tot_m[k] = tot_m.get(k, 0) + a[k]
            tot_i[k] = tot_i.get(k, 0) + b_[k]
        diff = {k: (a[k], b_[k]) for k in b_ if a[k] != b_[k]}
        print(json.dumps(dict(id=i, mine=a, differs=diff)), flush=True)
    print("TOTAL checker", json.dumps(tot_m))
    print("TOTAL inventor", json.dumps(tot_i))
    print(f"P2/P1 checker {tot_m['P2']/tot_m['P1']:.4f} inventor {tot_i['P2']/tot_i['P1']:.4f}; "
          f"P1/m {tot_m['P1']/tot_m['m']:.4f}; fan1 {tot_m['fan1_visits']/tot_m['m']:.4f}; coh {tot_m['coh_visits']/tot_m['m']:.4f};"
          f" incid {tot_m['incid']/tot_m['m']:.4f} m")
