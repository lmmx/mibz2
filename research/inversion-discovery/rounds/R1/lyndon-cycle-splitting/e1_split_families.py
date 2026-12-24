"""E1: blind and oracle-selected cycle-splitting families on captured blocks (ANALYSIS ONLY).

For each block and family: K = rows moved by sigma, cycles of psi' = sigma o psi, cycle length profile,
D = distinct infinite words (bytes a one-copy-per-distinct-cycle decoder would walk), dedup = n - D,
duplicate cycles, max multiplicity.  Also verifies law T1 (cut-and-reconnect) with the oracle sa.

Families (sigma = product of disjoint row swaps in L):
  F1_all      every run boundary (i,i+1), L[i]!=L[i+1], greedy disjoint     (standard, blind: runs only)
  F1_f<p>     random fraction p of F1_all                                     (standard, blind)
  F1_thick    boundaries between two thick runs (> 16)                        (standard, blind)
  F1_thin     boundaries between two thin runs (<= 16)                        (standard, blind)
  F1_lcp32    boundaries with lcp[i+1] >= 32                                  (standard, ORACLE-selected)
  F1_per      boundaries whose split isolates a period: |sa[i+1]-sa[i]| <= lcp[i+1]  (standard, ORACLE)
  N1_head     in-run swap (h, h+1) at the head of every thick run             (non-standard, blind)
"""
import sys, time
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/rounds/R1/lyndon-cycle-splitting')
import blocks as B
import grlib as G


def families(b, rng):
    L = b.L
    n = b.n
    st, ln, by = b.runs()
    allp = G.boundary_pairs(L)  # left rows i of disjoint boundary pairs
    # run index of row i and i+1
    run_of = np.repeat(np.arange(len(st)), ln)
    wl = ln[run_of[allp]]
    wr = ln[run_of[allp + 1]]
    fam = {}
    fam['F1_all'] = allp
    for p in (1e-3, 1e-2, 1e-1):
        fam[f'F1_f{p:g}'] = allp[rng.random(len(allp)) < p]
    fam['F1_thick'] = allp[(wl > 16) & (wr > 16)]
    fam['F1_thin'] = allp[(wl <= 16) & (wr <= 16)]
    lcp = b.lcp.astype(np.int64)
    sa = b.sa.astype(np.int64)
    fam['F1_lcp32'] = allp[lcp[allp + 1] >= 32]
    d = np.abs(sa[allp + 1] - sa[allp])
    d = np.minimum(d, n - d)
    fam['F1_per'] = allp[d <= lcp[allp + 1]]
    thick_heads = st[ln > 16]
    fam['N1_head'] = thick_heads  # swap rows (h, h+1), same letter: non-standard
    return fam


def check_T1(b, pi2, lefts):
    """T1: next position of s under psi' is s+1 unless s+1 is a cut (sa of a moved row)."""
    n = b.n
    sa = b.sa.astype(np.int64)
    isa = b.isa()
    s = np.arange(n)
    nxt = sa[pi2[isa[s]]]
    cut = np.zeros(n, bool)
    moved = np.concatenate([lefts, lefts + 1])
    cut[sa[moved]] = True
    expect_plain = (s + 1) % n
    ok_plain = (nxt == expect_plain) | cut[expect_plain]
    # at cuts: successor = sa[sigma(isa[s+1])]
    sig = np.arange(n)
    sig[lefts], sig[lefts + 1] = lefts + 1, lefts
    ok_cut = nxt[cut[expect_plain]] == sa[sig[isa[expect_plain[cut[expect_plain]]]]]
    return bool(ok_plain.all() and ok_cut.all())


def main(ids):
    rng = np.random.default_rng(7)
    print("id\tfamily\tK_moved\tcycles\tmax_len\tmed_len\tcyc_le64\tbytes_in_le64\tD\tdedup\tdedup_pct\tdup_cycles\tmax_mult\tT1\tsec")
    for i in ids:
        b = B.load(i)
        n = b.n
        F = b.F()
        psi = b.psi()
        lab = G.cycle_labels(psi)
        assert (lab == 0).all(), "block not a single cycle"
        for name, lefts in families(b, rng).items():
            t0 = time.time()
            if name.startswith('N1'):
                sig = np.arange(n)
                sig[lefts], sig[lefts + 1] = lefts + 1, lefts
                pi2 = sig[psi]
            else:
                Lp = G.swap(b.L, lefts)
                pi2 = G.std_perm(Lp)
                # sigma o psi identity for disjoint adjacent boundary swaps
                sig = np.arange(n)
                sig[lefts], sig[lefts + 1] = lefts + 1, lefts
                assert (pi2 == sig[psi]).all()
            t1ok = check_T1(b, pi2, lefts)
            a = G.analyse(pi2, F)
            cl = a['clen']
            le = cl <= 64
            print(f"{i}\t{name}\t{2*len(lefts)}\t{a['cycles']}\t{int(cl.max())}\t{int(np.median(cl))}\t"
                  f"{int(le.sum())}\t{int(cl[le].sum())}\t{a['D']}\t{a['dedup']}\t{100*a['dedup']/n:.4f}\t"
                  f"{a['dup_cycles']}\t{a['max_mult']}\t{t1ok}\t{time.time()-t0:.1f}", flush=True)


if __name__ == '__main__':
    main([int(x) for x in sys.argv[1:]])
