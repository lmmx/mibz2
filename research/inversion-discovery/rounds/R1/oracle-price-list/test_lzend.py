"""brute-force check of lzend.lzend on random small strings (definition in lzend.py docstring)"""
import random, sys
import numpy as np
sys.path.insert(0, '.')
from lzend import lzend

def brute(T):
    n, p, ends, out = len(T), 0, [], []
    while p < n:
        best = 0
        for e in ends:
            l = 0
            while p + l < n and l <= e and T[p + l] == T[e - 0 - l + (l - l)] if False else False:
                pass
            # longest l with T[p:p+l] == T[e-l+1:e+1]
            for l in range(min(e + 1, n - p), 0, -1):
                if T[p:p + l] == T[e - l + 1:e + 1]:
                    best = max(best, l)
                    break
        ln = best + 1 if p + best < n else best
        out.append((p, ln, best))
        ends.append(p + ln - 1)
        p += ln
    return out

random.seed(7)
for trial in range(300):
    n = random.randint(1, 60)
    k = random.choice([1, 2, 3, 4])
    T = [random.randrange(k) for _ in range(n)]
    st, ln, q, cl = lzend(np.array(T, np.uint8))
    got = list(zip(st.tolist(), ln.tolist(), cl.tolist()))
    want = brute(T)
    assert got == want, (T, got, want)
    for s_, l_, q_, c_ in zip(st.tolist(), ln.tolist(), q.tolist(), cl.tolist()):
        if c_:
            assert T[s_:s_ + c_] == T[q_:q_ + c_]
print('lzend brute-force check: 300 random strings OK')
