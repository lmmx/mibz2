"""Independent exactness and malformed-input check for B2 (desc chain-free sweep) and B1 (parity sweep).

Builds an Open-shaped link map (code, target) in D space from a capture (see ck_counts.model), installs the 96
anchor sentinels, optionally applies a malformed probe, runs the sweep on the link VALUES (codes read from the
links, never from F/T), then runs two chases:
  plain    : Open's acceptance (segment walks to the next sentinel, cumulative taken > m refuses, total == m,
             follower map must be one cycle through all 96 segments from segment 0);
  composed : the same over the swept map with covered = hops + composite hops.
If both accept, the spelled outputs (dictionary words along the path) must be byte-identical, and on the
unprobed map equal to T. Reports per block: accept flags, equality, decision mismatches.
Probes (applied before the sweep, on plain links): swap targets of two literal rows; non-injective merge
(x1 takes x2's target); 2-cycle (a candidate's y points back to x); literal code rewrite (code c -> c' < 256);
self-loop on a literal row; redirect a literal's target into its own bucket below it.
Usage: python3 ck_exact.py SSET MODE(desc|parity) ID [ID ...]
"""
import json
import sys

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/uc-intermediate/tools")
sys.path.insert(0, "/home/user/mibz2/research/uc-intermediate/waves/W1/literal-regime--check")
import blocks as B  # noqa: E402
from ck_counts import model, NA  # noqa: E402

LIT = 256  # codes < 256 are one-byte literal words


def build_links(b):
    m, nxtD, wl, tt, Fb, root, rs, wown, dr = model(b)
    T = b.T
    n = b.n
    # dictionary pool: literals 0..255, then each non-literal row's own word (no dedup needed for checking)
    pool = [np.arange(256, dtype=np.uint8)]
    wstart = list(range(256))
    wlen = [1] * 256
    code = np.empty(m, np.int64)
    off = 256
    nl = np.flatnonzero(wl != 1)
    code[wl == 1] = Fb[wl == 1]
    TT = np.concatenate([T, T[:int(wl.max()) + 1]])
    seen = {}
    for r in nl.tolist():
        w = TT[tt[r]:tt[r] + wl[r]]
        key = w.tobytes()
        if key not in seen:           # one code per distinct word (Open dedups LONG words; ~1.8k codes)
            seen[key] = len(wlen)
            pool.append(w)
            wstart.append(off)
            wlen.append(len(w))
            off += len(w)
        code[r] = seen[key]
    return dict(m=m, tgt=nxtD.copy(), code=code, rs=rs, root=root, pool=pool, wstart=wstart, wlen=wlen,
                off=off, T=T, Fb=Fb)


def anchors(m, root):
    return [(root + i * m // NA) % m for i in range(NA)]


def sweep(L, mode, stop):
    m, tgt, code, rs = L["m"], L["tgt"], L["code"], L["rs"]
    ncode = len(L["wlen"])
    comp_words = []
    sent = L["sent"]
    nt = tgt.copy()
    nc = code.copy()
    J = 0
    if mode == "desc":
        for a in range(255, -1, -1):
            lo, hi = int(rs[a]), int(rs[a + 1])
            prev_b, cur = -1, -1
            for x in range(hi - 1, lo - 1, -1):          # descending suffix scan
                if sent[x] or nc[x] != a:                 # sentinel or non-literal (or a literal code != a)
                    continue
                y = int(nt[x])
                if y < hi:                                # first non-candidate literal: stop
                    break
                if sent[y] or nc[y] >= LIT:               # y not a plain literal link
                    continue
                bb = int(nc[y])
                if bb != prev_b:
                    if ncode + len(comp_words) + 1 >= stop:
                        break
                    comp_words.append((a, bb))
                    cur = ncode + len(comp_words) - 1
                    prev_b = bb
                nc[x] = cur
                nt[x] = nt[y]
                J += 1
    else:  # parity: increasing D over all plain-literal links
        pairs = {}
        for x in range(m):
            if sent[x] or nc[x] >= LIT:
                continue
            y = int(nt[x])
            if sent[y] or nc[y] >= LIT:
                continue
            key = (int(nc[x]), int(nc[y]))
            if key not in pairs:
                if ncode + len(comp_words) + 1 >= stop:
                    break
                comp_words.append(key)
                pairs[key] = ncode + len(comp_words) - 1
            nc[x] = pairs[key]
            nt[x] = nt[y]
            J += 1
    return nt, nc, comp_words, J


def chase(m, tgt, code, at, initial, weight):
    """segment walks; returns (accepted, path order, per-segment code lists) or (False, reason, None)"""
    aidx = {a: i for i, a in enumerate(at)}
    taken = 0
    follower = [None] * NA
    segs = []
    for i in range(NA):
        c, t = initial[i]
        codes = []
        while True:
            codes.append(c)
            taken += weight(c)
            if taken > m:
                return False, "taken>m", None
            if t in aidx:
                follower[i] = aidx[t]
                break
            c, t = int(code[t]), int(tgt[t])
        segs.append(codes)
    if taken != m:
        return False, "taken!=m", None
    seen = [False] * NA
    path = []
    s = 0
    for _ in range(NA):
        if seen[s]:
            return False, "cycle", None
        seen[s] = True
        path.append(s)
        s = follower[s]
    if s != 0 or not all(seen):
        return False, "cycle", None
    return True, path, segs


def spell(L, path, segs, comp_words):
    pool = list(L["pool"])
    wstart = list(L["wstart"])
    wlen = list(L["wlen"])
    off = L["off"]
    for (a, bb) in comp_words:
        pool.append(np.array([a, bb], np.uint8))
        wstart.append(off)
        wlen.append(2)
        off += 2
    P = np.concatenate(pool)
    ws = np.array(wstart, np.int64)
    wln = np.array(wlen, np.int64)
    cs = np.array([c for s in path for c in segs[s]], np.int64)
    st, ln = ws[cs], wln[cs]
    tot = int(ln.sum())
    idx = np.repeat(st - np.concatenate(([0], np.cumsum(ln)[:-1])), ln) + np.arange(tot)
    return P[idx]


def run(L, mode, probe, rng):
    m = L["m"]
    tgt = L["tgt"].copy()
    code = L["code"].copy()
    rs = L["rs"]
    lit_rows = np.flatnonzero(code < LIT)
    if len(lit_rows) == 0:
        probe = "none"
    at = anchors(m, L["root"])
    atset = set(at)
    pick = lambda: int(rng.choice(lit_rows))  # noqa: E731
    if probe == "swap":
        x1, x2 = pick(), pick()
        tgt[x1], tgt[x2] = tgt[x2], tgt[x1]
    elif probe == "merge":
        x1, x2 = pick(), pick()
        tgt[x1] = tgt[x2]
    elif probe == "twocycle":
        # a literal x whose y is a literal in a higher bucket: point y back to x
        for _ in range(1000):
            x = pick()
            y = int(tgt[x])
            if code[y] < LIT and y >= rs[int(code[x]) + 1] and x not in atset and y not in atset:
                tgt[y] = x
                break
    elif probe == "code":
        x = pick()
        code[x] = (int(code[x]) + 1 + int(rng.integers(254))) % 256
    elif probe == "selfloop":
        x = pick()
        tgt[x] = x
    elif probe == "inbucket":
        x = pick()
        a = int(code[x])
        lo = int(rs[a])
        if x > lo:
            tgt[x] = int(rng.integers(lo, x))
    initial = [(int(code[a]), int(tgt[a])) for a in at]
    sent = np.zeros(m, bool)
    sent[at] = True
    L2 = dict(L, tgt=tgt, code=code, sent=sent)
    stop = 16383 if m > 131072 else 32767
    nt, nc, comp_words, J = sweep(L2, mode, stop)
    base = len(L["wlen"])
    okp, pp, sp = chase(m, tgt, code, at, initial, lambda c: 1)
    okc, pc, sc = chase(m, nt, nc, at, initial, lambda c: 2 if c >= base else 1)
    res = {"probe": probe, "ncode0": len(L["wlen"]), "plain": okp if okp else pp, "comp": okc if okc else pc, "J": J,
           "codes": len(comp_words)}
    if okp and okc:
        o1 = spell(L, pp, sp, [])
        o2 = spell(L, pc, sc, comp_words)
        res["equal"] = bool(len(o1) == len(o2) and np.array_equal(o1, o2))
        if probe == "none":
            res["eqT"] = bool(np.array_equal(o2, L["T"]))
    res["agree"] = (okp == okc) and (res.get("equal", True))
    return res


if __name__ == "__main__":
    sset, mode = sys.argv[1], sys.argv[2]
    probes = ["none", "swap", "merge", "twocycle", "code", "selfloop", "inbucket"]
    for i in map(int, sys.argv[3:]):
        b = B.load(i, sset)
        L = build_links(b)
        rng = np.random.default_rng(1000 + i)
        out = []
        for pr in probes:
            for rep in range(1 if pr == "none" else 2):
                out.append(run(L, mode, pr, rng))
        print(json.dumps({"id": i, "mode": mode, "res": out}), flush=True)
