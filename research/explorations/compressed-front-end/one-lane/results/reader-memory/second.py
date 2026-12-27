import sys; sys.path.insert(0, __file__.rsplit("/",1)[0])
from bz import *
import bz2, random
R = random.Random(1)
def save(n, d, raw=None):
    if raw is not None: assert bz2.decompress(d) == raw, n
    else:
        try: bz2.decompress(d); print("DECODES", n)
        except Exception as e: print(n, "bad:", e)
    open(f"/home/user/mibz2/target/cfe-one/readers/memory/in/{n}.bz2", "wb").write(d); print(n, len(d))
# one block, padded to 900k bits, with a wrong CRC / a wrong origin / a code that is none / no end
g = block(b"a", claim=18002, pad=900_000)
bad = (g[0][:48] + f"{g[1]^1:032b}" + g[0][80:], g[1])
save("badcrc-padded-9", stream(9, [bad]))
bad = (g[0][:80] + f"{5:025b}" + g[0][105:], g[1])
save("badptr-padded-9", stream(9, [bad]))
# many streams of one block each
for k in (2, 3, 4, 5, 6, 10, 12, 14, 20):
    save(f"streams-padded-9x{k}", stream(9, [g]) * k, b"a" * k)
# tiny claims and one padded
