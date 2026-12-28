"""a file from the model's blocks; the padded ones' levels are set so that the first room for the output is what the file needs"""
from gen import *
from functools import lru_cache
import model
lst = lru_cache(None)(lst); aby = lru_cache(None)(aby); col = lru_cache(None)(col)
STEPS_MS = 625_000
PER = 1 << 20
@lru_cache(None)
def padded(d, ms):
    v = bin(int.from_bytes(b"\1" + d, "big"))[3:]
    at = 32 + 48 + 32 + 1 + 24; m = v[at:at + 16]; at += 16 + 16 * m.count("1")
    sel = int(v[at + 3:at + 18], 2); p = at + 18
    for _ in range(sel):
        while v[p] == "1": p += 1
        p += 1
    a = int(v[p:p + 5], 2); p += 5
    v = v[:p] + ("1011" if a < 18 else "1110") * (int(ms * STEPS_MS) // 2) + v[p:]
    e = v.rindex(f"{0x177245385090:048b}") + 80; v = v[:e]; v += "0" * (-len(v) % 8)
    return int(v, 2).to_bytes(len(v) // 8, "big")
def file(blocks, q=0.1):
    need = sum(map(model.out, blocks)) + 40_000; f = []
    r = lambda ms: round(ms / q) * q
    def est(d, l): return min(PER * l // 9, 4 * len(d) - 44)
    for b in blocks:
        if b[0] == "b": f.append(padded(aby(b[1]), r(b[2])) if b[2] else aby(b[1]))
        elif b[0] == "l": f.append(padded(lst(b[1]), r(b[2])) if b[2] else lst(b[1]))
        elif b[0] == "c": f.append(col(b[1]))
        else: f.append(None)
    left = need - sum(est(d, 9) for d in f if d)
    s = [i for i, b in enumerate(blocks) if b[0] == "s"]
    lev = {i: 1 for i in s}; one = {i: padded(bz2.compress(b"x", 1), r(blocks[i][1])) for i in s}
    left -= sum(est(one[i], 1) for i in s)
    for i in sorted(s, key=lambda i: -len(one[i])):
        while left > 0 and lev[i] < 9 and est(one[i], lev[i] + 1) > est(one[i], lev[i]): left -= est(one[i], lev[i] + 1) - est(one[i], lev[i]); lev[i] += 1
    for i in s: f[i] = one[i][:3] + bytes([48 + lev[i]]) + one[i][4:]
    return b"".join(f), left
