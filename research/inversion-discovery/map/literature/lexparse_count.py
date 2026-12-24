"""Oracle census (ANALYSIS ONLY, uses sa/lcp): size v of the cyclic lex-parse (Navarro-Ochoa-Prezza
2021, Def. 11: phrase at text pos i copies from the lexicographically previous rotation, length
lcp[isa[i]], explicit if 0), against r (maximal L runs), m (Open retained rows) and n/42.5 (LZ77, BRIEF s4).
Also the phrase-length distribution and the share of output covered by phrases >= 16 B."""
import sys, time
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
import numpy as np
import blocks as B

def lex_parse(b):
    n = b.n
    isa = np.empty(n, np.int64); isa[b.sa] = np.arange(n)
    ell = b.lcp[isa].astype(np.int64)          # ell[i] = lcp of rotation i with previous row
    step = np.maximum(ell, 1)
    i = 0; lens = []
    while i < n:
        s = int(step[i]); s = min(s, n - i); lens.append(s); i += s
    return np.array(lens)

fit, held = B.split()
ids = [fit[0], fit[40], fit[80], held[0], held[50], held[100]]
tot = dict(n=0, r=0, m=0, v=0, lit=0, long16=0)
for k in ids:
    t0 = time.time(); b = B.load(k)
    st, ln, by = b.runs(); r = len(st)
    m = int(b.open_retained().sum()) if hasattr(b, 'open_retained') else -1
    lens = lex_parse(b); v = len(lens)
    ell_lit = int((lens == 1).sum())
    cov16 = int(lens[lens >= 16].sum())
    print(f"blk {k}: n {b.n} r {r} m {m} v {v} v/r {v/r:.3f} v/m {v/m:.3f} n/v {b.n/v:.2f} "
          f"len1 {ell_lit} cover(len>=16) {cov16/b.n:.3f} z~n/42.5 {b.n/42.5:.0f}  ({time.time()-t0:.1f}s)")
    for key, val in (('n', b.n), ('r', r), ('m', m), ('v', v), ('lit', ell_lit), ('long16', cov16)):
        tot[key] += val
print("TOTAL", tot, f"v/r {tot['v']/tot['r']:.3f} v/m {tot['v']/tot['m']:.3f} n/v {tot['n']/tot['v']:.2f}")
