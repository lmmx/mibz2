"""Synthetic exactness of the forward interval tower (ftower.tower) against Open's replay (fsim.open_bands) and the
explicit itinerary brute force (synth.brute_itin), on random columns n <= 160, alphabet 1-4, LIMIT 1..16, random p.
Also counts columns with R-free cycles (a psi cycle containing no retained row).  usage: python3 synth_ft.py COUNT SEED"""
import sys
import numpy as np
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R3/forward-band-sim")
import fsim, ftower, synth

def main(count, seed):
    rng = np.random.default_rng(seed)
    bad = tested = multi = rfree = rfree_cols = 0
    for t in range(count):
        n = int(rng.integers(2, 161)); sig = int(rng.integers(1, 5)); limit = int(rng.integers(1, 17))
        L = []
        while len(L) < n:
            c = int(rng.integers(0, sig)); w = int(rng.geometric(1.0 / max(1.5, rng.uniform(1, 2 * limit + 2))))
            L += [c] * w
        L = L[:n]; p = int(rng.integers(0, n))
        fsim.LIMIT = limit
        b = synth.FakeBlock(L, p, limit)
        T = fsim.piece_table(b)
        tb = sorted(ftower.tower(b, T)[0])
        ob = sorted((dst, wdt, k, wd) for (k, wdt, dst, wd) in fsim.open_bands(b)["bands"])
        bi = synth.brute_itin(b)
        R = b.open_retained(limit); psi = b.psi(); seen = np.zeros(n, bool); cyc = 0; free = 0
        for s0 in range(n):
            if not seen[s0]:
                cyc += 1; x = s0; hasR = False
                while not seen[x]:
                    seen[x] = True; hasR |= bool(R[x]); x = psi[x]
                free += not hasR
        tested += 1; multi += cyc > 1; rfree += free; rfree_cols += free > 0
        if not (tb == ob == bi):
            bad += 1
            if bad <= 3:
                print("MISMATCH", dict(n=n, sig=sig, limit=limit, p=p, L=L, tower=tb, open=ob, itin=bi))
    print(dict(tested=tested, multi_cycle=multi, columns_with_R_free_cycles=rfree_cols, R_free_cycles=rfree,
               mismatches_tower_open_itinerary=bad))

if __name__ == "__main__":
    main(int(sys.argv[1]), int(sys.argv[2]))
