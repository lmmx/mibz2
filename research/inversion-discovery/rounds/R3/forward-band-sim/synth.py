"""Synthetic exactness test: forward simulation (fsim.piece_table/simulate) == Open's sealed bands (fsim.open_bands)
== brute-force first return, on random small columns L (n <= 160, alphabets 1-4, random p, LIMIT 1..16),
including multi-cycle columns (psi not a single cycle; cycles without R rows are never visited by the sim and are
popped by selfClose in Open's elimination).  No captures, no oracle: brute force uses psi from L directly.
usage: python3 synth.py COUNT SEED
"""
import sys

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R3/forward-band-sim")
import fsim  # noqa: E402


class FakeBlock:
    def __init__(self, L, p, limit):
        self.L = np.asarray(L, np.uint8); self.n = len(L); self.p = p; self.limit = limit; self._c = {}

    def runs(self):
        L = self.L; head = np.ones(self.n, bool); head[1:] = L[1:] != L[:-1]
        st = np.flatnonzero(head); ln = np.diff(np.append(st, self.n)); return st, ln, L[st]

    def open_retained(self, limit=None):
        st, ln, _ = self.runs(); keep = np.repeat(ln <= self.limit, ln); keep[self.p] = True; return keep

    def psi(self):
        return np.argsort(self.L, kind="stable").astype(np.int64)


def brute(b):
    """first-return bands by brute force: maximal row-adjacent R runs with equal word and G(u+1) = G(u)+1"""
    n, L = b.n, b.L
    psi = b.psi(); F = L[psi]
    R = b.open_retained()
    rows = np.flatnonzero(R)
    lf = np.empty(n, np.int64); lf[psi] = np.arange(n)
    rowsI = rows[np.argsort(lf[rows], kind="stable")]
    I = np.full(n, -1); I[rowsI] = np.arange(len(rows))
    D = np.full(n, -1); D[rows] = np.arange(len(rows))
    W = {}; G = {}
    for u in rows.tolist():
        y = u; wd = []
        while True:
            wd.append(int(F[y])); y = int(psi[y])
            if R[y]:
                break
        W[u] = bytes(wd); G[u] = int(I[y])
    bands = []
    cur = None
    for u in rows.tolist():
        if cur is not None and u == cur[4] + 1 and W[u] == cur[3] and G[u] == cur[2] + (u - cur[5]):
            cur[1] += 1; cur[4] = u
        else:
            if cur is not None:
                bands.append((cur[0], cur[1], cur[2], cur[3]))
            cur = [int(D[u]), 1, G[u], W[u], u, u]
    bands.append((cur[0], cur[1], cur[2], cur[3]))
    return sorted(bands)


def brute_itin(b):
    """itinerary cylinders by explicit per-row walks: merge row-adjacent R rows with equal
    (R-component, F-piece sequence) itineraries; pieces = strip images (by fragment) and LF(R) blocks per bucket"""
    n, L = b.n, b.L
    psi = b.psi(); F = L[psi]
    R = b.open_retained()
    thick = ~R
    head = np.ones(n, bool); head[1:] = (L[1:] != L[:-1]) | (thick[1:] & ~thick[:-1])
    frag = np.cumsum(thick & head) - 1
    lab = np.where(R[psi], -1 - F.astype(np.int64), frag[psi])      # piece label of F-row j (R blocks: by bucket)
    # LF(R) blocks: maximal runs of equal label among F-rows; give each run its own id
    rid = np.cumsum(np.concatenate(([True], lab[1:] != lab[:-1])))
    comp = np.cumsum(np.concatenate(([True], R[1:] != R[:-1])))
    rows = np.flatnonzero(R)
    lf = np.empty(n, np.int64); lf[psi] = np.arange(n)
    rowsI = rows[np.argsort(lf[rows], kind="stable")]
    I = np.full(n, -1); I[rowsI] = np.arange(len(rows))
    D = np.full(n, -1); D[rows] = np.arange(len(rows))
    it = {}; W = {}; G = {}
    for u in rows.tolist():
        y = u; seq = [int(comp[u])]; wd = []
        while True:
            seq.append(int(rid[y])); wd.append(int(F[y])); y = int(psi[y])
            if R[y]:
                break
        it[u] = tuple(seq); W[u] = bytes(wd); G[u] = int(I[y])
    bands = []; cur = None
    for u in rows.tolist():
        if cur is not None and u == cur[4] + 1 and it[u] == cur[5]:
            assert W[u] == cur[3] and G[u] == cur[2] + cur[1]
            cur[1] += 1; cur[4] = u
        else:
            if cur is not None:
                bands.append((cur[0], cur[1], cur[2], cur[3]))
            cur = [int(D[u]), 1, G[u], W[u], u, it[u]]
    bands.append((cur[0], cur[1], cur[2], cur[3]))
    return sorted(bands)


def main(count, seed):
    rng = np.random.default_rng(seed)
    bad = 0; multi = 0; tested = 0; coarse = 0; coarse_multi = 0; coarse_extra = 0
    for t in range(count):
        n = int(rng.integers(2, 161)); sig = int(rng.integers(1, 5)); limit = int(rng.integers(1, 17))
        # runs with geometric widths so that thick runs exist
        L = []
        while len(L) < n:
            c = int(rng.integers(0, sig)); w = int(rng.geometric(1.0 / max(1.5, rng.uniform(1, 2 * limit + 2))))
            L += [c] * w
        L = L[:n]; p = int(rng.integers(0, n))
        fsim.LIMIT = limit
        b = FakeBlock(L, p, limit)
        T = fsim.piece_table(b); S = fsim.simulate(b, T)
        sb = sorted((d, w, i, wd) for (d, w, i, wd, _) in S["bands"])
        OB = fsim.open_bands(b)
        ob = sorted((dst, wdt, k, wd) for (k, wdt, dst, wd) in OB["bands"])
        bb = brute(b); bi = brute_itin(b)
        # cycle structure
        psi = b.psi(); seen = np.zeros(n, bool); cyc = 0
        for s0 in range(n):
            if not seen[s0]:
                cyc += 1; x = s0
                while not seen[x]:
                    seen[x] = True; x = psi[x]
        multi += cyc > 1; tested += 1
        if not (sb == ob == bi):
            bad += 1
            if bad <= 3:
                print("MISMATCH", dict(n=n, sig=sig, limit=limit, p=p, L=L, sim=sb, open=ob, itin=bi))
        if bb != bi:
            coarse += 1; coarse_multi += cyc > 1
            coarse_extra += len(bi) - len(bb)
    print(dict(tested=tested, multi_cycle=int(multi), mismatches_sim_open_itinerary=bad,
               blocks_where_WG_pieces_coarser=coarse, of_them_multicycle=coarse_multi, extra_bands_vs_WG=coarse_extra))


if __name__ == "__main__":
    main(int(sys.argv[1]), int(sys.argv[2]))
