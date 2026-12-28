"""A chain whose sizes lie more than a 32nd apart. chain2.py OUT WINDOW MS0 MS STEPS..; a step is r (a buffer of a real block) or 7, 8, 9 (the column's route at that level)"""
from gen import *
import sys
from functools import lru_cache
lst = lru_cache(None)(lst); aby = lru_cache(None)(aby); col = lru_cache(None)(col); padc = lru_cache(None)(lambda ms, l: pad(int(ms * 625_000), l))
joinc = lru_cache(None)(lambda *a: join(*a))
def sizes(steps, n0=655_370):
    """(rows of the list block, buffer) for each step"""
    out, have, over = [], n0 + 16, 0
    for s in steps:
        if s == "r":
            c = have + 1 - 16 if have >= over else over + 1 - 16 - 0
            c = have - 15 + 8          # just larger than what the last one has
            b = (c + 16) + (c + 16) // 32 - 4
            if b <= over: b = over + 4; c = (b * 32 + 32) // 33 - 16 + 8
            real = b - 16
        else:
            b = int(s) * 100_000 + 16; c = max(have - 15 + 8, (b * 32 + 32) // 33 - 16 + 8); real = None
            assert b > over and c <= b - 16 - 20, (s, b, over, c)
        out.append((c, real if real else int(s))); have = b; over = (c + 16) + (c + 16) // 32
    return out
def chain(steps, ms0, ms, window=8, n0=655_370, tail=()):
    z = sizes(steps, n0)
    b = sorted((x[1] for x in z), reverse=True)
    f = [padc(ms0, 9)] + [aby(x, 9) if x > 9 else col(x) for x in b]
    f += [col(1)] * (window - 2 - len(b)) + [lst(n0, 9)]
    for c, _ in z: f += [joinc(padc(ms, 9), lst(c, 9))]
    return b"".join(f)
if __name__ == "__main__":
    print(sizes(sys.argv[5:])); open(sys.argv[1], "wb").write(chain(sys.argv[5:], float(sys.argv[3]), float(sys.argv[4]), int(sys.argv[2])))
