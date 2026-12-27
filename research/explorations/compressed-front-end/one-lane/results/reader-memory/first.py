import sys; sys.path.insert(0, __file__.rsplit("/",1)[0])
from bz import *
import bz2, random
R = random.Random(1)
def save(n, d, raw):
    assert bz2.decompress(d) == raw, n
    open(f"/home/user/mibz2/target/cfe-one/readers/memory/in/{n}.bz2", "wb").write(d); print(n, len(d), len(raw))
few = bytes(R.randrange(200) for _ in range(9000))
# 1. a tiny block that claims 18,002 selectors, and a small full one
a, f = block(b"a", claim=18002), block(few)
print("bits", len(f[0]))
for l in (1, 9): save(f"claim-tiny+small-{l}", stream(l, [a, f]), b"a" + few)
# 2. one block: claim, and the bits by steps in the code lengths
for l in (1, 5, 9):
    g = block(b"a", claim=18002, pad=100_000 * l)
    save(f"claim-padded-{l}", stream(l, [g]), b"a")
