"""Exactness replay for body B1 (in-place parity skip sweep), oracle check only.

Builds Open's retained set R, D-ranks and psi_R from the capture, applies the in-place sweep exactly as
specified in literal-regime.md s4 (increasing D over literal sources; tag the 96 anchors and p first; a source
composes iff its successor's link is still a plain literal code; bigram codes allocated sequentially per
(a, b) change, refusing further composition at the code stop), then runs a segment-faithful chase:
96 anchors as sentinel self-loops, each segment walks links until a stop, covered = hops + composite hops.

Checks per block:
  1. covered == m and the followers form one 96-cycle (the Open acceptance test with the covered count);
  2. spelling all segments in path order with the dictionary (literal = 1 byte, bigram = 2 bytes,
     other codes = the return word) equals T exactly;
  3. code use (256 + Open-free bound + bigram codes) under the 18-bit stop 16,383.
Also a malformed probe: corrupt psi_R into two cycles (swap two successors) and confirm the covered/cycle
test refuses, as Open's does.

Usage: python3 replay.py [x1|distinct] ID [ID ...]
"""
import json
import sys

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/uc-intermediate/tools")
import blocks as B  # noqa: E402

N_ANCH = 96


def build(b):
    mask = b.open_retained()
    srt = np.flatnonzero(mask)
    m = len(srt)
    D = np.full(b.n, -1, np.int64)
    D[srt] = np.arange(m)
    rows, t, lens = b.tour(mask)
    dt = D[rows]
    nxt = np.empty(m, np.int64)
    nxt[dt] = np.roll(dt, -1)
    wl = np.empty(m, np.int64)
    wl[dt] = lens
    tt = np.empty(m, np.int64)
    tt[dt] = t
    F = b.F()
    Fb = F[srt].astype(np.int64)
    return m, nxt, wl, tt, Fb, int(D[b.p])


MODE = "parity"   # "parity" = body B1 (unrestricted in-place sweep); "desc" = body B2 (chain-free descending)


def sweep(m, nxt, wl, Fb, root, stop_codes=16383, base_codes=0):
    """In-place sweep. Returns comp (bool per D: link is a bigram composite) and target per D."""
    if MODE == "desc":
        return sweep_desc(m, nxt, wl, Fb, root, stop_codes, base_codes)
    lit = wl == 1
    tgt = nxt.copy()                 # link targets
    code_lit = lit.copy()            # 'code < 256' state of each link
    at = [(root + i * m // N_ANCH) % m for i in range(N_ANCH)]
    tag = np.zeros(m, bool)
    tag[at] = True
    tag[root] = True
    comp = np.zeros(m, bool)
    next_code = 256 + base_codes
    prev = None
    for x in np.flatnonzero(lit).tolist():          # increasing D
        if tag[x]:
            continue
        y = tgt[x]
        if code_lit[y] and not tag[y]:
            pair = (int(Fb[x]), int(Fb[y]))
            if pair != prev:
                if next_code >= stop_codes:
                    break                           # code stop: remaining sources keep plain links
                next_code += 1
                prev = pair
            tgt[x] = tgt[y]
            comp[x] = True
            code_lit[x] = False
    return comp, tgt, at, next_code - 256 - base_codes


def sweep_desc(m, nxt, wl, Fb, root, stop_codes=16383, base_codes=0):
    """Body B2: bytes descending; inside byte a, literal sources in increasing D; compose x only over a successor
    in a strictly higher byte (D(y) >= ret_start[a+1]) whose link is still a plain literal code (anchors and p carry
    the sentinel stop code, so they read as non-literal). Pair codes are allocated per change of (a, b)."""
    lit = wl == 1
    tgt = nxt.copy()
    code_lit = lit.copy()
    at = [(root + i * m // N_ANCH) % m for i in range(N_ANCH)]
    code_lit[at] = False                      # sentinel installed before the sweep
    code_lit[root] = False
    comp = np.zeros(m, bool)
    rs = np.searchsorted(Fb, np.arange(257))
    next_code = 256 + base_codes
    full = False
    for a in range(255, -1, -1):
        lo, hi = int(rs[a]), int(rs[a + 1])
        prev = None
        for x in range(lo, hi):
            if not code_lit[x]:
                continue
            y = int(tgt[x])
            if y < hi:                         # successor not in a higher byte: not a candidate
                continue
            if code_lit[y]:
                b = int(Fb[y])
                if b != prev:
                    if next_code >= stop_codes:
                        full = True
                        break
                    next_code += 1
                    prev = b
                tgt[x] = tgt[y]
                comp[x] = True
                code_lit[x] = False
        if full:
            break
    return comp, tgt, at, next_code - 256 - base_codes


def chase(m, comp, tgt, at, root, mid=None):
    """Segment-faithful chase. Returns (accepted, segments in path order, covered, expanded).

    expanded[i] = covered row sequence of segment i (a composite x contributes x then its skipped row mid[x]),
    used to compare a composed run against the plain run on arbitrary (also malformed) link maps."""
    anchor_id = {a: i for i, a in enumerate(at)}
    segs, expanded = [], []
    covered = 0
    follower = [None] * N_ANCH
    for i, a in enumerate(at):
        seg, ex = [a], [a]
        cov = 1
        if comp[a]:
            cov += 1
            ex.append(mid[a])
        x = tgt[a]
        while x not in anchor_id:
            seg.append(x)
            ex.append(x)
            cov += 1
            if comp[x]:
                cov += 1
                ex.append(mid[x])
            x = tgt[x]
            if covered + cov > m:                    # Open's taken > m refusal (bounded loop)
                return False, None, covered + cov, None
        follower[i] = anchor_id[x]
        segs.append(seg)
        expanded.append(ex)
        covered += cov
    if covered != m:
        return False, None, covered, expanded
    seen, s, path = set(), 0, []
    for _ in range(N_ANCH):
        if s in seen:
            return False, None, covered, expanded
        seen.add(s)
        path.append(s)
        s = follower[s]
    if s != 0 or len(seen) != N_ANCH:
        return False, None, covered, expanded
    return True, [segs[k] for k in path], covered, expanded


def equivalent(m, nxt_any, wl, Fb, root):
    """Run plain and composed chases on the same (possibly malformed) successor map; return
    (plain_accepted, composed_accepted, same_expanded_sequences)."""
    comp, tgt, at, _ = sweep(m, nxt_any, wl, Fb, root)
    mid = nxt_any                                     # the skipped row of composite x is nxt_any[x]
    zero = np.zeros(m, bool)
    okp, _, covp, exp_p = chase(m, zero, nxt_any, at, root, mid)
    okc, _, covc, exp_c = chase(m, comp, tgt, at, root, mid)
    # equivalence = identical accept/refuse decision, and identical covered row sequences when accepted
    # (on refusal the bounded loop may stop one composite hop apart; both refuse, which is what matters)
    same = (okp == okc) and ((not okp) or (covp == covc and exp_p == exp_c))
    return okp, okc, bool(same)


def one(i, sset):
    b = B.load(i, sset)
    m, nxt, wl, tt, Fb, root = build(b)
    comp, tgt, at, pairs = sweep(m, nxt, wl, Fb, root)
    ok, path, covered, _ = chase(m, comp, tgt, at, root, nxt)
    out = dict(id=i, m=m, accepted=bool(ok), covered=int(covered), composites=int(comp.sum()), pairs=int(pairs))
    if ok:
        T = b.T
        n = b.n
        # spell from the dictionary: literal code -> F byte; bigram code -> (F[x], F[y]); other -> its word
        outb = bytearray()
        hops = 0
        for seg in path:
            for x in seg:
                hops += 1
                if comp[x]:
                    outb.append(int(Fb[x]))
                    outb.append(int(Fb[nxt[x]]))
                elif wl[x] == 1:
                    outb.append(int(Fb[x]))
                else:
                    outb += bytes(T[tt[x]:tt[x] + wl[x]])   # Open's dictionary word (oracle stand-in)
        out.update(hops=hops, dead=m - hops, bytes_equal=bool(len(outb) == n and bytes(outb) == bytes(T)))
    # malformed probes: the composed chase must accept/refuse exactly as the plain chase and, when it accepts,
    # cover the identical row sequence (so it spells the identical bytes)
    rng = np.random.default_rng(i)
    probes = []
    for kind in ("swap", "merge", "swap", "merge"):
        bad = nxt.copy()
        u, v = (int(z) for z in rng.choice(m, 2, replace=False))
        if kind == "swap":
            bad[u], bad[v] = bad[v], bad[u]          # splits (or joins) cycles
        else:
            bad[u] = bad[v]                          # non-injective map
        okp, okc, same = equivalent(m, bad, wl, Fb, root)
        probes.append([kind, bool(okp), bool(okc), same])
    out["probes"] = probes
    out["probes_equivalent"] = all(p[3] for p in probes)
    return out


if __name__ == "__main__":
    args = sys.argv[1:]
    sset = "x1"
    if args and args[0] in ("parity", "desc"):
        MODE = args.pop(0)
    if args and args[0] in ("x1", "distinct"):
        sset = args.pop(0)
    for a in args:
        print(json.dumps(one(int(a), sset)), flush=True)
