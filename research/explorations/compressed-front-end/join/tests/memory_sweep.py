#!/usr/bin/env python3
"""usage: memory_sweep.py TO    Files of 24 to 200 blocks of the kinds that hold the most, for `memory.py --files`: from how many blocks on does pairing stay within 5%?"""
import base64
import bz2
import pathlib
import random
import sys

sys.dont_write_bytecode = True
sys.set_int_max_str_digits(0)
from made_files import bits, file

to = pathlib.Path(sys.argv[1])
to.mkdir(exist_ok=True)
r = random.Random(11)
no_zero = lambda n: bytes(r.randrange(1, 256) for _ in range(n))
def whole(raw):
    s = bits(bz2.compress(raw, 9)); return s[32 : s.rindex(f"{0x177245385090:048b}")]
b64 = [whole(base64.encodebytes(r.randbytes(660_000))[:889_000]) for _ in range(8)]
nz = [whole(no_zero(890_000)) for _ in range(4)]
fours = lambda n, k: bytes(x for _ in range(k) for x in [r.randrange(n)] * 4)
q = [whole(fours(60, 175_000)) for _ in range(4)]
for n in (24, 64, 100, 150, 200):
    for name, k in (("b64", b64), ("nz", nz), ("q", q)):
        (to / f"{name}-{n}.bz2").write_bytes(file([k[i % len(k)] for i in range(n)]))
