"""R1 sadic-grammar: right-end Rauzy-Veech(-Zorich) induction of a labelled self-IET with SLP words,
and LZ-style self-copy expansion of the residual tour. Build-free (numpy + pure Python).

Two inputs (both are the hole's legitimate inputs; sa/T/lcp are used ONLY to construct them and to
verify the expansion, never inside the counted mechanism):
  pir : pi_R = links in plain R-rank (D -> D) coordinates (Links->Output hole input); terminal words
        are Open's edge words W(x) = T[sa x, sa x + ret(x)) (band codes). Pieces = maximal D-intervals
        with constant translation and constant word.
  pii : pi_R in I -> I coordinates (I o Psi_R o I^-1), same words (variant).
  psi : the full forward exchange psi on [0, n) (r pieces, 1-byte words F[x]) (Runs->Output variant).

Right-end step (forward convention, derived in sadic-grammar.md): x = last top piece (domain
[W-aw, W)), y = last bottom piece (image [W-bw, W)); every non-self step creates ONE rule
(word(y), word(x)) for the moved/merged piece. botWins aw<bw: x moves after y in top, width(y)-=aw;
topWins bw<aw: y moves after x in bottom, width(x)-=bw; equal: x takes y's top slot, y leaves bottom.
Mark (primary) tracked exactly: if the mark point z* is removed, z* <- f_y^{-1}(z*), off += |word(y)|.

Checkpoints: when the width W first drops to <= K, record counts, walk the residual tour from the
mark, run the self-copy expansion (first occurrence of a rule opened, later occurrences one memcpy
from its first output position; terminals copied from the dictionary), and VERIFY the bytes == T.

usage: python3 sadic.py MODE id [id ...]      MODE in pir pii psi
"""
from __future__ import annotations

import json
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B  # noqa: E402

FRACS = [2, 4, 8, 16, 32, 64]          # K = m/f (pir, pii) or n/f-style list for psi (see below)


def labelled_pieces(f, lab):
    """maximal pieces of an array map f on [0,W) with constant translation and constant label"""
    brk = np.flatnonzero((np.diff(f) != 1) | (np.diff(lab) != 0)) + 1
    st = np.concatenate(([0], brk))
    wd = np.diff(np.append(st, len(f)))
    return st, wd, f[st], lab[st]


def build_retained(b, coord):
    n, p, L = b.n, b.p, b.L
    R = b.open_retained()
    rows_d = np.flatnonzero(R)
    m = len(rows_d)
    trows, tt, lens = b.tour(R)
    succ = np.empty(n, np.int64)
    succ[trows] = np.roll(trows, -1)
    tl = np.empty(n, np.int64)
    tl[trows] = lens
    if coord == "pir":
        order = rows_d
    else:  # I order: (L[x], x)
        order = rows_d[np.argsort(L[rows_d], kind="stable")]
    pos = np.full(n, -1, np.int64)
    pos[order] = np.arange(m)
    f = pos[succ[order]]
    # word identity of each row: same word iff same return length and LCP(rotations) >= length.
    # label = id of distinct (len, content); content compared through the oracle T (construction only)
    sa = b.sa.astype(np.int64)
    T = b.T.tobytes()
    words = {}
    lab = np.empty(m, np.int64)
    wl = tl[order]
    st_t = sa[order]
    for k in range(m):
        w = T[st_t[k]: st_t[k] + wl[k]]
        lab[k] = words.setdefault(w, len(words))
    term_words = [None] * len(words)
    for w, i in words.items():
        term_words[i] = w
    mark = int(pos[p])
    return dict(m=m, f=f, lab=lab, term_words=term_words, mark=mark, n=n, W0=m)


def build_psi(b):
    """forward psi on [0, n): pieces = F-intervals LF(run); word = F byte (1 byte)"""
    n, p = b.n, b.p
    psi = b.psi()
    F = b.F()
    lab = F.astype(np.int64)
    term_words = [bytes([c]) for c in range(256)]
    return dict(m=n, f=psi, lab=lab, term_words=term_words, mark=int(p), n=n, W0=n)


class Induction:
    def __init__(self, f, lab, term_words, mark):
        st, wd, im, lb = labelled_pieces(f, lab)
        P = len(st)
        self.P0 = P
        # piece arrays (python lists for speed in the scalar loop)
        self.width = wd.tolist()
        self.ds = st.tolist()
        self.is_ = im.tolist()
        self.word = lb.tolist()          # symbol ids: terminals 0..nt-1, rules nt..
        self.nt = len(term_words)
        self.term_words = term_words
        self.symlen = [len(w) for w in term_words]
        self.depth = [0] * self.nt
        self.rl = []                      # rule left
        self.rr = []                      # rule right
        # doubly linked lists, sentinel = P
        S = P
        top = list(range(P))              # domain order
        bot = np.argsort(im, kind="stable").tolist()   # image order
        self.prv = [[0] * (P + 1), [0] * (P + 1)]
        self.nxt = [[0] * (P + 1), [0] * (P + 1)]
        for side, lst in ((0, top), (1, bot)):
            prev = S
            nx, pv = self.nxt[side], self.prv[side]
            for u in lst:
                nx[prev] = u
                pv[u] = prev
                prev = u
            nx[prev] = S
            pv[S] = prev
        self.S = S
        self.W = int(wd.sum())
        self.pieces = P
        self.mark = mark
        self.off = 0
        self.cnt = dict(steps=0, self_close=0, bot_wins=0, top_wins=0, equal=0, zorich=0,
                        removed_max=0)
        self.last = 9
        # batch statistics (maximal same-winner strict runs)
        self.batch_len = 0
        self.batch_hist = {}

    def _close_batch(self):
        if self.batch_len:
            self.batch_hist[self.batch_len] = self.batch_hist.get(self.batch_len, 0) + 1
        self.batch_len = 0

    def rule(self, a, c):
        sid = self.nt + len(self.rl)
        self.rl.append(a)
        self.rr.append(c)
        self.symlen.append(self.symlen[a] + self.symlen[c])
        self.depth.append(1 + max(self.depth[a], self.depth[c]))
        return sid

    def run_to(self, K):
        S = self.S
        prv, nxt = self.prv, self.nxt
        ptop, pbot = prv[0], prv[1]
        ntop, nbot = nxt[0], nxt[1]
        width, ds, is_, word = self.width, self.ds, self.is_, self.word
        cnt = self.cnt
        while self.W > K:
            x = ptop[S]
            y = pbot[S]
            aw, bw = width[x], width[y]
            W = self.W
            if x == y:
                kind = 2
            elif aw < bw:
                kind = 0
            elif bw < aw:
                kind = 1
            else:
                kind = 3
            if not (kind < 2 and kind == self.last):
                cnt["zorich"] += 1
                self._close_batch()
            self.last = kind
            self.batch_len += 1
            cnt["steps"] += 1
            mu = aw if aw < bw else bw
            if mu > cnt["removed_max"]:
                cnt["removed_max"] = mu
            if kind == 2:
                cnt["self_close"] += 1
                # whole cycle closes: only legal at the very end of a single-cycle map
                self.W -= aw
                q = ptop[x]; ntop[q] = S; ptop[S] = q
                q = pbot[x]; nbot[q] = S; pbot[S] = q
                self.pieces -= 1
                continue
            # mark tracking (exact): mark point in removed domain [W-mu, W)
            if self.mark >= W - mu:
                self.off += self.symlen[word[y]]
                self.mark = ds[y] + (self.mark - is_[y])
            nw = self.rule(word[y], word[x])
            if kind == 0:  # botWins: x moves right after y in top
                cnt["bot_wins"] += 1
                q = ptop[x]; ntop[q] = S; ptop[S] = q          # pop x from top tail
                nx_ = ntop[y]
                ptop[x] = y; ntop[x] = nx_; ntop[y] = x; ptop[nx_] = x
                ds[x] = ds[y] + bw - aw
                width[y] = bw - aw
                word[x] = nw
            elif kind == 1:  # topWins: y moves right after x in bottom
                cnt["top_wins"] += 1
                q = pbot[y]; nbot[q] = S; pbot[S] = q          # pop y from bottom tail
                nx_ = nbot[x]
                pbot[y] = x; nbot[y] = nx_; nbot[x] = y; pbot[nx_] = y
                is_[y] = is_[x] + aw - bw
                width[x] = aw - bw
                word[y] = nw
            else:  # equal: x takes y's top slot; y leaves bottom
                cnt["equal"] += 1
                q = ptop[x]; ntop[q] = S; ptop[S] = q          # pop x from top tail
                a_, z_ = ptop[y], ntop[y]                      # replace y by x in top
                ntop[a_] = x; ptop[x] = a_; ntop[x] = z_; ptop[z_] = x
                q = pbot[y]; nbot[q] = S; pbot[S] = q          # pop y from bottom tail
                ds[x] = ds[y]
                word[x] = nw
                self.pieces -= 1
            self.W -= mu
        return self.W

    # ---------------------------------------------------------------------------------------------
    def residual(self):
        """arrays of the residual IET: piece of each point, induced map, symbol per point"""
        S = self.S
        W = self.W
        nxt = self.nxt[0]
        u = nxt[S]
        ids = []
        while u != S:
            ids.append(u)
            u = nxt[u]
        ids = np.array(ids, np.int64)
        wd = np.array([self.width[i] for i in ids], np.int64)
        ds = np.array([self.ds[i] for i in ids], np.int64)
        im = np.array([self.is_[i] for i in ids], np.int64)
        sy = np.array([self.word[i] for i in ids], np.int64)
        assert ds[0] == 0 and np.all(ds[1:] == np.cumsum(wd)[:-1]) and wd.sum() == W
        pid = np.repeat(np.arange(len(ids)), wd)
        z = np.arange(W)
        fW = im[pid] + (z - ds[pid])
        return fW, sy[pid], len(ids)

    def tour_symbols(self):
        fW, sym, npieces = self.residual()
        W = len(fW)
        # tour from the mark point
        seq = np.empty(W, np.int64)
        z = self.mark
        fl = fW.tolist()
        sl = sym.tolist()
        for t in range(W):
            seq[t] = sl[z]
            z = fl[z]
        assert z == self.mark, "residual map is not a single cycle through the mark"
        return seq, npieces

    def expand(self, seq, n, T=None):
        """LZ-style self-copy expansion; returns stats (and verifies bytes against T if given)"""
        nt = self.nt
        rl, rr, symlen = self.rl, self.rr, self.symlen
        first = {}
        cursor = 0
        opens = 0
        term_leaves = 0
        term_bytes = 0
        term_long = 0
        rep = []          # (length, distance back)
        maxstack = 0
        out = bytearray(n) if T is not None else None
        tw = self.term_words
        for s0 in seq.tolist():
            stack = [s0]
            while stack:
                if len(stack) > maxstack:
                    maxstack = len(stack)
                s = stack.pop()
                if s < nt:
                    ln = symlen[s]
                    term_leaves += 1
                    term_bytes += ln
                    if ln > 16:
                        term_long += 1
                    if out is not None:
                        out[cursor:cursor + ln] = tw[s]
                    cursor += ln
                    continue
                fp = first.get(s)
                if fp is not None:
                    ln = symlen[s]
                    rep.append((ln, cursor - fp))
                    if out is not None:
                        out[cursor:cursor + ln] = out[fp:fp + ln]
                    cursor += ln
                    continue
                first[s] = cursor
                opens += 1
                k = s - nt
                stack.append(rr[k])
                stack.append(rl[k])
        assert cursor == n, (cursor, n)
        ok = None
        if T is not None:
            o = self.off
            ok = bool(bytes(out[o:]) + bytes(out[:o]) == T)
        rep = np.array(rep, np.int64).reshape(-1, 2)
        return dict(opens=opens, term_leaves=term_leaves, term_bytes=term_bytes,
                    term_long=term_long, rep=rep, maxstack=maxstack, ok=ok)


LEN_CLASSES = [(1, 16), (17, 32), (33, 64), (65, 256), (257, 4096), (4097, 1 << 40)]
DIST_CLASSES = [(0, 32 << 10), (32 << 10, 256 << 10), (256 << 10, 1 << 40)]


def rep_stats(rep):
    out = {}
    if len(rep) == 0:
        return dict(n=0)
    ln, ds = rep[:, 0], rep[:, 1]
    out["n"] = int(len(rep))
    out["bytes"] = int(ln.sum())
    out["len_classes"] = {f"{a}-{b if b < 1 << 39 else 'inf'}": [int(((ln >= a) & (ln <= b)).sum()),
                                                              int(ln[(ln >= a) & (ln <= b)].sum())]
                          for a, b in LEN_CLASSES}
    out["dist_classes"] = {f"{a >> 10}K-{(b >> 10) if b < 1 << 39 else 'inf'}K": int(((ds >= a) & (ds < b)).sum())
                           for a, b in DIST_CLASSES}
    return out


def run(mode, i, verify=True):
    t0 = time.time()
    b = B.load(i)
    if mode in ("pir", "pii"):
        d = build_retained(b, mode)
        Ks = [d["m"] // f for f in FRACS] + [1]
    else:
        d = build_psi(b)
        R = b.open_retained()
        m = int(R.sum())
        Ks = [d["n"] // 2, m, m // 2, m // 4, m // 8, m // 16, m // 32, 1]
    ind = Induction(d["f"], d["lab"], d["term_words"], d["mark"])
    T = b.T.tobytes() if verify else None
    res = dict(block=i, mode=mode, n=d["n"], W0=d["W0"], P0=ind.P0, terminals=ind.nt, t_build=round(time.time() - t0, 1))
    cps = []
    for K in sorted(set(Ks), reverse=True):
        Wnow = ind.run_to(K)
        seq, npieces = ind.tour_symbols()
        ex = ind.expand(seq, d["n"], T)
        G = len(ind.rl)
        cp = dict(K=K, W=Wnow, pieces=npieces, steps=ind.cnt["steps"], zorich=ind.cnt["zorich"],
                  bot_wins=ind.cnt["bot_wins"], top_wins=ind.cnt["top_wins"], equal=ind.cnt["equal"],
                  self_close=ind.cnt["self_close"], rules=G, depth_max=int(max(ind.depth)) if G else 0,
                  opens=ex["opens"], term_leaves=ex["term_leaves"], term_bytes=ex["term_bytes"],
                  term_long=ex["term_long"], maxstack=ex["maxstack"], rep=rep_stats(ex["rep"]),
                  ok=ex["ok"], mark_off=ind.off, secs=round(time.time() - t0, 1))
        cps.append(cp)
    res["checkpoints"] = cps
    ind._close_batch()
    res["batch_hist_top"] = sorted(ind.batch_hist.items())[:12]
    res["batch_mean"] = round(sum(k * v for k, v in ind.batch_hist.items()) / max(1, sum(ind.batch_hist.values())), 3)
    res["secs"] = round(time.time() - t0, 1)
    return res


if __name__ == "__main__":
    mode = sys.argv[1]
    ids = [int(a) for a in sys.argv[2:]]
    for i in ids:
        print(json.dumps(run(mode, i)), flush=True)
