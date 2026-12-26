"""Q6 (body B3, exact counts of the fused greedy construction; analysis only).
Wiring processes byte buckets in decreasing pi. A literal row u (byte a) is patched with its successor v (byte c)
iff v is literal, a, c in S64, pi(a) < pi(c) (so v's bucket is already final), v != root, and v was NOT itself
patched (greedy: v available).  Anchors stay the shipped 96 ranks (root + i*m/96) % m; an anchor row is
made unavailable as v by giving it a literal-alias code >= 256 (<= 96 extra one-byte dictionary entries), so the
compare forms need no per-row anchor test.
Orders: fit (pi.json, needs a bitset 'available'), nat (pi = byte value: test is one compare v > end of bucket a),
rev (pi = reverse byte value: compare v < start of bucket a).
Per block: m, lit, tested (literal S64 u: bitset form tests these), cand_<o> (gathers in compare form:
literal S64 u whose v lies in an already-wired bucket), patched_<o>, jw_<o> (J-walk visits with the moved anchors,
must equal m - patched), pairs_<o> (distinct pair codes used).
Usage: python3 q6.py ID [ID...]   (env SSET=x1 TRAIN or distinct DEV)
"""
import sys, json, os
import numpy as np
HERE = __file__.rsplit("/", 1)[0]
ROOT = HERE.rsplit("/waves/", 1)[0]
sys.path.insert(0, ROOT + "/tools"); sys.path.insert(0, HERE)
import blocks as B
from q3 import jwalk
SSET = os.environ.get("SSET", "x1")


def one(i, orders, S64):
    b = B.load(i, SSET)
    mask = b.open_retained()
    rows, t, lens = b.tour(mask)
    m = len(rows)
    byte = b.T[t].astype(np.int64)
    lit = lens == 1
    srt = np.flatnonzero(mask)
    rank = np.full(b.n, -1, np.int64); rank[srt] = np.arange(m)
    r = rank[rows]                       # r[t] = retained rank of visit t; r[0] = root rank
    tpos = np.empty(m, np.int64); tpos[r] = np.arange(m)
    inS = np.zeros(256, bool); inS[np.array(S64)] = True
    nb = np.roll(byte, -1); nl = np.roll(lit, -1)
    base = lit & inS[byte] & nl & inS[nb]
    root = int(r[0])
    at = np.array([(root + (k * m) // 96) % m for k in range(96)])   # shipped anchors (rank space)
    anchor_t = np.sort(tpos[at])
    base[(anchor_t - 1) % m] = False     # v must not be an anchor (root = anchor 0 included)
    out = dict(id=i, m=m, lit=int(lit.sum()), tested=int((lit & inS[byte]).sum()))
    for name, p in orders.items():
        elig = base & (p[byte] < p[nb])
        patched = np.zeros(m, bool)
        for a in np.argsort(-p):         # decreasing pi: v's bucket (higher pi) is final before u's
            idx = np.flatnonzero(elig & (byte == a))
            if len(idx):
                patched[idx] = ~patched[(idx + 1) % m]
        assert not (patched & np.roll(patched, -1)).any()
        assert not patched[(anchor_t - 1) % m].any()       # no anchor is skipped
        jw = jwalk(patched, anchor_t)
        cand = lit & inS[byte] & (p[nb] > p[byte])
        cand[(anchor_t - 1) % m] = False
        pc = np.unique(byte[patched] * 256 + nb[patched])
        out.update({f"cand_{name}": int(cand.sum()), f"elig_{name}": int(elig.sum()),
                    f"patched_{name}": int(patched.sum()), f"jw_{name}": int(jw),
                    f"pairs_{name}": int(len(pc))})
    return out


if __name__ == "__main__":
    S64 = json.load(open(HERE + "/s64.json"))["S64"]
    pf = np.empty(256, np.int64); pf[np.array(json.load(open(HERE + "/pi.json"))["order"])] = np.arange(256)
    orders = dict(fit=pf, nat=np.arange(256), rev=255 - np.arange(256))
    for i in map(int, sys.argv[1:]):
        print(json.dumps(one(i, orders, S64)), flush=True)
