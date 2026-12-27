"""bzip2 blocks and streams at the bit level: anything a header may say"""
import numpy as np, binascii, heapq
REV = bytes(int(f"{i:08b}"[::-1], 2) for i in range(256))
def crc(d):
    return int(f"{binascii.crc32(bytes(d).translate(REV)):032b}"[::-1], 2)
def rle1(d):
    o = bytearray(); i = 0; n = len(d)
    while i < n:
        j = i
        while j < n and j - i < 255 and d[j] == d[i]: j += 1
        k = j - i
        o += bytes([d[i]]) * min(k, 4)
        if k >= 4: o.append(k - 4)
        i = j
    return bytes(o)
def bwt(s):
    n = len(s); a = np.frombuffer(s, np.uint8)
    r = np.unique(a, return_inverse=True)[1].astype(np.int64); k = 1
    while True:
        key = r * (n + 1) + np.roll(r, -k % n if n else 0)
        p = np.argsort(key, kind="stable"); ks = key[p]
        r2 = np.empty(n, np.int64); r2[p] = np.concatenate(([0], np.cumsum(ks[1:] != ks[:-1])))
        r = r2
        if r[p[-1]] == n - 1 or k >= n: break
        k *= 2
    return a[(p - 1) % n].tobytes(), int(np.nonzero(p == 0)[0][0])
def mtf(last, used):
    """symbols, the end among them"""
    l = list(used); out = []; run = 0
    def flush(run):
        while run:
            if run & 1: out.append(0); run = (run - 1) >> 1
            else: out.append(1); run = (run - 2) >> 1
    for b in last:
        j = l.index(b)
        if j == 0: run += 1; continue
        flush(run); run = 0
        out.append(j + 1); l.insert(0, l.pop(j))
    flush(run); out.append(len(used) + 1)
    return out
def huff(freq, top=17):
    f = [max(1, x) for x in freq]
    while True:
        h = [(x, i, (i,)) for i, x in enumerate(f)]; heapq.heapify(h); lens = [0] * len(f); c = len(f)
        while len(h) > 1:
            a = heapq.heappop(h); b = heapq.heappop(h)
            for i in a[2] + b[2]: lens[i] += 1
            heapq.heappush(h, (a[0] + b[0], c, a[2] + b[2])); c += 1
        if max(lens) <= top: return lens
        f = [x // 2 + 1 for x in f]
def codes(lens):
    c = 0; out = [None] * len(lens)
    for l in range(1, 21):
        for i, x in enumerate(lens):
            if x == l: out[i] = f"{c:0{l}b}"; c += 1
        c <<= 1
    return out
def block(data, used=None, claim=None, pad=0, tables=2, lens=None, sel=None, deep=None, ptr_xor=0):
    """data -> bits. claim: selectors declared; pad: bits of steps up and down in the first code length; used: extra bytes in the alphabet;
    lens: code lengths; sel: list of selectors"""
    s = rle1(data); last, p = bwt(s)
    u = sorted(set(s) | set(used or ()))
    sy = mtf(last, u); a = len(u) + 2
    if lens is None: lens = huff(np.bincount(sy, minlength=a).tolist())
    if deep: lens = deep(a)
    need = (len(sy) + 49) // 50; n = claim or need
    o = [f"{0x314159265359:048b}{crc(data):032b}{0:01b}{p ^ ptr_xor:024b}"]
    o.append("".join("1" if any(x // 16 == h for x in u) else "0" for h in range(16)))
    for h in range(16):
        if any(x // 16 == h for x in u): o.append("".join("1" if h * 16 + l in u else "0" for l in range(16)))
    o.append(f"{tables:03b}{n:015b}")
    o.append("0" * n if sel is None else sel(n))
    for t in range(tables):
        now = lens[0]; o.append(f"{now:05b}")
        if t == 0 and pad: o.append("1011" * (pad // 4) if now < 20 else "1110" * (pad // 4))
        for x in lens:
            o.append(("10" if x > now else "11") * abs(x - now) + "0"); now = x
    c = codes(lens); o.append("".join(c[x] for x in sy))
    return "".join(o), crc(data)
def stream(level, blocks):
    c = 0; o = [f"{0x425a68:024b}{0x30 + level:08b}"]
    for b, k in blocks:
        o.append(b); c = ((c << 1 | c >> 31) & 0xffffffff) ^ k
    o.append(f"{0x177245385090:048b}{c:032b}")
    s = "".join(o); s += "0" * (-len(s) % 8)
    return int(s, 2).to_bytes(len(s) // 8, "big")
