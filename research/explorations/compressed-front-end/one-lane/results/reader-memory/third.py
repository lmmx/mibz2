import sys; sys.path.insert(0, __file__.rsplit("/",1)[0])
from bz import *
import bz2, random
def save(n, d, raw=None):
    if raw is not None: assert bz2.decompress(d) == raw, n
    else:
        try: bz2.decompress(d); print("DECODES", n)
        except Exception as e: print(n, "bad:", e)
    open(f"/home/user/mibz2/target/cfe-one/readers/memory/in/{n}.bz2", "wb").write(d); print(n, len(d))
G = b"X"
# garbage before the stream: the pool finds the block, the fallback stops at the first byte
g = block(b"a", claim=18002, pad=900_000)
save("noise-before-padded-9", G + stream(9, [g]))
# and the header is bad after the selectors: a code length of 0
def broken(bits, claim=18002):
    b = block(b"a", claim=claim, pad=4)[0]
    k = 48+32+25+16+16+3+15+claim
    b = b[:k] + "00000" + "0" * (bits - k - 5)
    return b, 0
for n in (65_600, 200_000, 900_000):
    save(f"noise-before-badheader-{n}", G + stream(9, [broken(n)]))
    save(f"badheader-{n}", stream(9, [broken(n)]))
