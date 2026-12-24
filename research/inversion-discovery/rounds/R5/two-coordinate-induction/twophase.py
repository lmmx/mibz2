"""R5 two-coordinate-induction, item 2a: right-end Rauzy(-Zorich) induction on the TWO-PHASE IET Phi.

Phi lives on 2m points = D-space (R in D order) u I-space (R in I order):
  Phi(D-point a) = I-point G(a)  (band step, carries the forward return word W(row a): Open's band word)
  Phi(I-point j) = D-point Q(j)  (thin-queue step, carries the EMPTY word)
Phi^2 restricted to D-space is psi = links = Q o G; restricted to I-space it is G o Q. Phi is a genuine
self-IET (one interval [0, 2m)), so Rauzy induction "alternating G and Q" is right-end induction of Phi, and
every residual is a first return of Phi to a prefix S of the chosen line order. Line orders:
  DI : [D-space, I-space]       (right end eats I-space first: Q absorbed into G -> Q o G at W = m)
  ID : [I-space, D-space]       (eats D-space first -> G o Q at W = m)
  CHc: [D_0, I_0, D_1, I_1, ...] c chunks of each phase interleaved (mixed stopping sets S)
Reuses rounds/R1/sadic-grammar/sadic.py `Induction` unchanged (forward right-end step, one SLP rule per
non-self step, exact mark tracking, self-copy expansion). Inputs = Open's bands (G with words) + thin queues
(Q): the ThinQ+Bands -> Output hole's inputs. sa/T only build the labels and verify bytes (oracle).
usage: python3 twophase.py ORDER OUT.jsonl VERIFY_KS ID [ID ...]   (VERIFY_KS: comma list of W labels to expand+verify, or 'none')
"""
import json
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R1/sadic-grammar")
from sadic import Induction, rep_stats  # noqa: E402
import blocks as B  # noqa: E402  (path inserted by sadic)


def build(b, order_name):
    n, p, L = b.n, b.p, b.L
    mask = b.open_retained()
    R = np.flatnonzero(mask)
    m = len(R)
    rank_of = np.full(n, -1, np.int64)
    rank_of[R] = np.arange(m)
    tr, tt, tl = b.tour(mask)
    trk = rank_of[tr]
    jof = np.empty(m, np.int64)
    jof[trk] = np.arange(m)
    psiR = trk[(jof + 1) % m]
    ell = tl[jof]
    order = np.lexsort((R, L[R]))            # order[j] = D-rank at I-rank j
    qrank = np.empty(m, np.int64)
    qrank[order] = np.arange(m)
    sa = b.sa.astype(np.int64)
    T = b.T.tobytes()
    words = {}
    lab = np.empty(m, np.int64)
    st = sa[R]
    for a in range(m):
        lab[a] = words.setdefault(T[st[a]: st[a] + ell[a]], len(words))
    term_words = [None] * len(words)
    for w, k in words.items():
        term_words[k] = w
    EMPTY = len(term_words)
    term_words.append(b"")
    Gimg = qrank[psiR]                        # G(a)
    if order_name == "DI":
        posD = np.arange(m)
        posI = m + np.arange(m)
    elif order_name == "ID":
        posI = np.arange(m)
        posD = m + np.arange(m)
    elif order_name.startswith("CH"):
        c = int(order_name[2:])
        blk = (np.arange(m) * c) // m          # chunk of each rank
        sizes = np.bincount(blk, minlength=c)
        start = np.concatenate(([0], np.cumsum(2 * sizes)))[:-1]
        within = np.arange(m) - np.concatenate(([0], np.cumsum(sizes)))[:-1][blk]
        posD = start[blk] + within
        posI = start[blk] + sizes[blk] + within
    else:
        raise SystemExit("bad order")
    f2 = np.empty(2 * m, np.int64)
    lab2 = np.empty(2 * m, np.int64)
    f2[posD] = posI[Gimg]
    lab2[posD] = lab
    f2[posI] = posD[order]
    lab2[posI] = EMPTY
    mark = int(posD[rank_of[p]])
    return dict(m=m, n=n, f=f2, lab=lab2, term_words=term_words, mark=mark)


def run(order_name, i, verify_labels):
    t0 = time.time()
    b = B.load(i)
    d = build(b, order_name)
    m = d["m"]
    ind = Induction(d["f"], d["lab"], d["term_words"], d["mark"])
    T = b.T.tobytes()
    res = dict(block=i, order=order_name, n=d["n"], m=m, W0=2 * m, P0=ind.P0, terminals=ind.nt)
    Ks = {"3m/2": 3 * m // 2, "m": m, "m/2": m // 2, "m/4": m // 4, "m/16": m // 16, "1": 1}
    cps = []
    for lbl, K in Ks.items():
        Wnow = ind.run_to(K)
        cp = dict(K=lbl, W=Wnow, pieces=ind.pieces, steps=ind.cnt["steps"], zorich=ind.cnt["zorich"],
                  bot_wins=ind.cnt["bot_wins"], top_wins=ind.cnt["top_wins"], equal=ind.cnt["equal"],
                  self_close=ind.cnt["self_close"], rules=len(ind.rl), mark_off=ind.off)
        if lbl in verify_labels:
            seq, npieces = ind.tour_symbols()
            ex = ind.expand(seq, d["n"], T)
            cp.update(pieces_walk=npieces, opens=ex["opens"], term_leaves=ex["term_leaves"],
                      term_long=ex["term_long"], rep=rep_stats(ex["rep"]), ok=ex["ok"])
        cp["secs"] = round(time.time() - t0, 1)
        cps.append(cp)
    res["checkpoints"] = cps
    ind._close_batch()
    res["batch_mean"] = round(sum(k * v for k, v in ind.batch_hist.items()) / max(1, sum(ind.batch_hist.values())), 3)
    res["secs"] = round(time.time() - t0, 1)
    return res


if __name__ == "__main__":
    order_name, dst, vk = sys.argv[1], sys.argv[2], sys.argv[3]
    verify_labels = set() if vk == "none" else set(vk.split(","))
    with open(dst, "a") as f:
        for i in map(int, sys.argv[4:]):
            o = run(order_name, i, verify_labels)
            f.write(json.dumps(o) + "\n")
            f.flush()
            print(json.dumps(o), flush=True)
