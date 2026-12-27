import sys; sys.path.insert(0, __file__.rsplit("/",1)[0])
from bz import *
import bz2
D="/home/user/mibz2/target/cfe-one/readers/memory/in/"
def save(n, d, raw=None):
    if raw is not None: assert bz2.decompress(d) == raw, n
    else:
        try: bz2.decompress(d); print("DECODES", n)
        except Exception as e: pass
    open(D+n+".bz2", "wb").write(d); print(n, len(d))
def broken(bits, claim=18002):
    """a header with `bits` bits of steps in its first table, whose second table starts at length 0: nobody takes it"""
    b = block(b"a", claim=claim, pad=bits)[0]
    k = 48+32+25+16+16+3+15+claim + 5 + bits//4*4 + 4+2   # the first table's three lengths follow
    # find the second table: rebuild it by hand
    pre = b[:48+32+25+16+16+3+15+claim]
    first = "00001" + "1011"*(bits//4) + "0" + "100" + "0"
    return pre + first + "00000" + "0"*20, 0
# one worker: a bad header padded, and candidates after it that only add to the room for the output
if __name__=="__main__":
  for extra in (0, 20_000, 24_000, 26_000, 30_000):
      junk = stream(9, [broken(900_000)]) + (stream(9,[(f"{0x314159265359:048b}"+"01"*(extra*4), 0)]) if extra else b"")
      save(f"bad-900000+junk{extra}", junk)
  for w in (2, 4, 10):
      for b in (70_000, 150_000, 250_000, 330_000, 500_000, 900_000):
          save(f"bad-{b}x{w}", stream(9, [broken(b)]) * w)
