"""chain.py OUT K MS0 MS [N0] [STEP]: K list blocks one after another, each longer than the buffer that the last one left behind. MS: the padded blocks' time (1.6 a million steps)"""
from gen import *
import sys
from functools import lru_cache
lst = lru_cache(None)(lst); aby = lru_cache(None)(aby); padc = lru_cache(None)(lambda ms, l: pad(int(ms * 625_000), l))
joinc = lru_cache(None)(lambda *a: join(*a))
def chain(k, ms0, ms, n0=655_370, step=100, window=8, fill=0, last=0):
    b = [aby(n0 + step * (i + 1) + 8, 9) for i in range(k)]
    f = [padc(ms0, 9)] + b[::-1]
    f += [col(1)] * (window - 2 - k)
    f += [lst(n0, 9)]
    for i in range(k):
        f += [joinc(padc(ms, 9), lst(n0 + step * (i + 1), 9))]
    return b"".join(f)
if __name__ == "__main__":
    a = [float(x) if "." in x else int(x) for x in sys.argv[2:]]
    open(sys.argv[1], "wb").write(chain(*a))
