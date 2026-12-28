"""blocks with many literals and a list as long as may be: runs of four of random letters, each with a random count"""
import random, bz2
from gen import *
def quad(rows, seed, letters=40, counts=8, level=9):
    g = random.Random(seed); q = rows // 5; raw = bytearray(); last = -1
    for _ in range(q):
        c = g.randrange(letters)
        while c == last: c = g.randrange(letters)
        last = c; raw += bytes([48 + c]) * (4 + g.randrange(counts))
    return bz2.compress(bytes(raw), level)
if __name__ == "__main__":
    for l, c in ((2, 1), (3, 2), (8, 2), (40, 1), (40, 8), (90, 30)):
        d = quad(899_900, 1, l, c); open(f"files/q-{l}-{c}.bz2", "wb").write(d); print(l, c, len(d), len(bz2.decompress(d)))
