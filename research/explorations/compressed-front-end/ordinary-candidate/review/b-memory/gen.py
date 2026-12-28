"""Blocks for `Pool::fit_buffer`: sound streams, joined byte by byte.
lst(rows, level): every five rows a run of four (a list entry of 8 bytes a run), ten different rotations, so hardly any records
col(level): fifty different bytes, the column's route: its buffer gets 100,000 * level + 16 bytes and hardly an output
pad(steps): one byte at level 1, `steps` steps up and down before the first code length: time and nothing else
aby(rows, level): `ab..z` over and over: rows of output, no list"""
import bz2
def lst(rows, level=9, a=b"a", b=b"b"):
    q, r = divmod(rows, 5)
    raw = bytearray((a * 4 + b * 4) * (q // 2 + 1))[: 4 * q] + b"xyzwv"[:r]
    return bz2.compress(bytes(raw), level)
def col(level): return bz2.compress(bytes(range(33, 83)), level)
def aby(rows, level=9): return bz2.compress((b"abcdefghijklmnopqrstuvwxyz" * (rows // 26 + 1))[:rows], level)
def pad(steps, level=1):
    d = bz2.compress(b"x", level)
    v = "".join(f"{x:08b}" for x in d)
    # header 32, magic 48, crc 32, rand 1, ptr 24, map 16 + 16, groups 3, selectors 15, selector mtf bits, then the first table's 5-bit start
    at = 32 + 48 + 32 + 1 + 24 + 32
    groups, sel = int(v[at:at + 3], 2), int(v[at + 3:at + 18], 2)
    p = at + 18
    for _ in range(sel):
        while v[p] == "1": p += 1
        p += 1
    n = int(v[p:p + 5], 2); p += 5
    k = steps // 2
    v = v[:p] + ("1011" if n < 18 else "1110") * k + v[p:]
    # the end's padding is to be made anew: 80 bits after the block
    e = v.rindex(f"{0x177245385090:048b}") + 80
    v = v[:e]; v += "0" * (-len(v) % 8)
    r = int(v, 2).to_bytes(len(v) // 8, "big")
    if steps < 10000: assert bz2.decompress(r) == b"x"
    return r
def bits(d):
    """the one block of a stream as a string of bits, and its sum"""
    v = bin(int.from_bytes(b"\1" + d, "big"))[3:]
    e = v.rindex(f"{0x177245385090:048b}")
    return v[32:e], int(v[80:112], 2)
def join(*ds, level=9):
    """the blocks of streams of one block, in one stream"""
    c, out = 0, f"{0x425a6830 + level:032b}"
    for d in ds:
        b, s = bits(d); out += b; c = (c << 1 | c >> 31) & 0xffffffff ^ s
    out += f"{0x177245385090:048b}{c:032b}"; out += "0" * (-len(out) % 8)
    return int(out, 2).to_bytes(len(out) // 8, "big")
