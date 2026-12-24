"""Check of R4 offset-rule-visits: does RIF's stated acceptance test (taken == m* plus the 96-cycle test)
catch multi-cycle inputs?  The file claims "a fully removed cycle is caught by taken != m*".

Case A (VALID periodic block, RIF without the R1 Q1 gcd reduction, i.e. relying on Open's chase-time
rejection as the file states): X = u^6 compressed by real libbzip2 (stdlib bz2), origPtr from the block
header, L = stretch_6(BWT(u)) (R1 law C: any tie order).  Also every in-group offset of p.
Case B (MALFORMED, Law E: g = gcd of max run widths = 1, so Q1 does not reduce): L = L_A ++ L_B on disjoint
alphabets (psi splits), L_A = BWT(v) one cycle containing p, L_B = stretch_6(BWT(u)) six cycles without
anchors.  Reference semantics (libbzip2 / Open's fallback walk): n psi-steps from p.
For each: Open's own acceptance (taken == m over the anchored lanes) and RIF static6 (code test, anchors
protected) acceptance, RIF output vs the reference output, and the repair (walked == |Y|).
usage: python3 synth.py
"""
from __future__ import annotations

import bz2
import json
import math
import sys

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R4/checks/offset-rule-visits")
import openc  # noqa: E402
import rifc  # noqa: E402


def bwt_rot(T):
    """cyclic BWT by prefix doubling (ties broken by index: stable lexsort)"""
    T = np.asarray(T, np.uint8)
    n = len(T)
    idx = np.arange(n)
    rank = T.astype(np.int64)
    k = 1
    while True:
        o = np.lexsort((idx, rank[(idx + k) % n], rank))
        a, b2 = rank[o], rank[(o + k) % n]
        new = np.empty(n, np.int64)
        new[o] = np.concatenate(([0], np.cumsum((a[1:] != a[:-1]) | (b2[1:] != b2[:-1]))))
        rank = new
        k *= 2
        if rank.max() == n - 1 or k >= 2 * n:
            break
    rot = np.lexsort((idx, rank))
    return T[(rot - 1) % n], rot.tolist()


def ref_walk(L, p):
    n = len(L)
    psi = np.argsort(L, kind="stable")
    F = np.sort(L, kind="stable")
    out = np.empty(n, np.uint8)
    x = p
    for t in range(n):
        out[t] = F[x]
        x = psi[x]
    return out


def open_accept(lk, at):
    """Open as shipped: lanes over the uncontracted links, accept iff taken == m and one 96-cycle"""
    m = lk["m"]
    rr = dict(nxt_star=lk["succ"], mstar=m)
    return rifc.lanes(lk, rr, at)


def rif_run(L, p, wmin=6):
    lk = openc.links(L, p)
    m = lk["m"]
    at = rifc.anchors(lk["dp"], m)
    wh = rifc.word_hash_tables(lk["code_word"], lk["n_codes"])
    rr = rifc.rif(lk, "code", wmin, at, wh)
    ln = rifc.lanes(lk, rr, at)
    # RIF output as the chase would spell it: contracted tour from the mark until it returns (closure)
    cw, code, succ = lk["code_word"], lk["code"], lk["succ"]
    heads, gidx, first, depth = rr["heads"], rr["gidx"], rr["first"], rr["depth"]
    gword = {}
    for j in np.flatnonzero(first).tolist():
        h = int(heads[j]); parts = [cw[int(code[h])]]; y = int(succ[h])
        for _ in range(int(depth[j])):
            parts.append(cw[int(code[y])]); y = int(succ[y])
        gword[int(gidx[j])] = b"".join(parts)
    hp = np.full(m, -1, np.int64); hp[heads] = np.arange(len(heads))
    out = bytearray(); x = lk["dp"]; vis = 0
    while True:
        j = hp[x]
        out += gword[int(gidx[j])] if j >= 0 else cw[int(code[x])]
        vis += 1
        x = int(rr["nxt_star"][x])
        if x == lk["dp"] or vis > m:
            break
    return lk, at, rr, ln, bytes(out)


def report(tag, L, p, ref):
    lk, at, rr, ln, out = rif_run(L, p)
    oa = open_accept(lk, at)
    st = rr["stats"]
    g = 0
    for w in openc.runs_of(L)[1].tolist():
        g = math.gcd(g, w)
    rec = dict(case=tag, n=len(L), m=lk["m"], p=int(p), gcd_max_runs=g, removed=st["removed"], mstar=rr["mstar"],
               open_taken=oa.get("taken"), open_accept=oa["accept"],
               rif_taken=ln.get("taken"), rif_accept=ln["accept"], rif_out_len=len(out),
               rif_out_equals_reference=bool(out == ref.tobytes()),
               walked=st["walked"], walked_eq_Y=st["walked_eq_Y"],
               repaired_rif_accept=bool(ln["accept"] and st["walked_eq_Y"]))
    print(json.dumps(rec), flush=True)
    return rec


def no4(X):
    return all(not (X[i] == X[i + 1] == X[i + 2] == X[i + 3]) for i in range(len(X) - 3))


def case_a():
    rng = np.random.default_rng(7)
    found = 0
    for trial in range(200):
        h = 960
        u = rng.integers(1, 201, h).astype(np.uint8)
        X = bytes(u) * 6
        if not no4(X):
            continue
        Lu, rotu = bwt_rot(u)
        L = np.repeat(Lu, 6)
        R = openc.retained(L, 0)
        st, ln, _ = openc.runs_of(L)
        if (ln > 16).any():
            continue                        # keep every group thin (m = 6h, G = h = 96 x 10)
        s = bz2.compress(X, 9)
        bits = int.from_bytes(s[14:18], "big")
        orig = (bits >> 7) & 0xFFFFFF
        r0 = rotu.index(0)
        assert 6 * r0 <= orig < 6 * r0 + 6
        T = np.frombuffer(X, np.uint8)
        ref = ref_walk(L, orig)
        assert (ref == T).all()
        report(f"A_valid_u^6_libbzip2_origPtr_offset{orig - 6 * r0}", L, orig, ref)
        for o in range(6):
            if 6 * r0 + o != orig:
                report(f"A_valid_u^6_offset{o}", L, 6 * r0 + o, ref_walk(L, 6 * r0 + o))
        found += 1
        if found >= 1:
            break


def case_b():
    rng = np.random.default_rng(11)
    v = rng.integers(1, 101, 20000).astype(np.uint8)
    LA, _ = bwt_rot(v)
    u = rng.integers(150, 251, 20).astype(np.uint8)
    Lu, _ = bwt_rot(u)
    LB = np.repeat(Lu, 6)
    L = np.concatenate([LA, LB])
    nA = len(LA)
    # choose p in L_A so that no Open anchor lands in L_B's D-range
    R = openc.retained(L, 0)
    mB = int(R[nA:].sum())
    done = 0
    for p in range(0, nA, 97):
        Rp = openc.retained(L, p)
        m = int(Rp.sum())
        dp = int(Rp[:p].sum())
        at = np.array([(dp + i * m // 96) % m for i in range(96)])
        if (at >= m - mB).any():
            continue
        ref = ref_walk(L, p)
        report("B_malformed_LA+stretch6(LB)", L, p, ref)
        done += 1
        if done >= 2:
            break


if __name__ == "__main__":
    case_a()
    case_b()
