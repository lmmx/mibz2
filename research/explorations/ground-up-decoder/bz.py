"""Minimal executable bzip2 block reader (reference, not fast).
decode_block -> L (BWT last column, bytes), origptr, stored crc, symbol stream
(RLE2 tokens), plus inverse BWT, RLE1 expansion and block CRC for checking."""
import numpy as np

MAGIC = 0x314159265359

def find_blocks(data: bytes):
    """Bit offsets of every 48-bit block magic (candidates; verify by decoding)."""
    pat = MAGIC
    out = set()
    nb = len(data)
    for s in range(8):
        # pattern occupies bits s..s+47 of a window; take its fully covered bytes
        full = []
        # build the 48-bit pattern placed at bit offset s inside a 7-byte window
        w = (pat << (56 - 48 - s))  # 56-bit window, pattern starts at bit s
        wb = w.to_bytes(7, "big")
        lo = 1 if s else 0
        hi = 6 if (s + 48) % 8 == 0 else 6  # bytes fully inside pattern
        first = (s + 7) // 8
        last = (s + 48) // 8
        mid = wb[first:last]
        i = 0
        while True:
            i = data.find(mid, i)
            if i < 0:
                break
            start = i - first
            if start >= 0 and start + 7 <= nb:
                v = int.from_bytes(data[start:start + 7], "big")
                if (v >> (56 - 48 - s)) & ((1 << 48) - 1) == pat:
                    out.add(start * 8 + s)
            i += 1
    return sorted(out)

class Bits:
    def __init__(self, data, pos):
        self.d = data; self.p = pos
    def get(self, n):
        v = 0
        p = self.p
        end = p + n
        b0 = p >> 3; b1 = (end + 7) >> 3
        chunk = int.from_bytes(self.d[b0:b1], "big")
        v = (chunk >> ((b1 << 3) - end)) & ((1 << n) - 1)
        self.p = end
        return v
    def bit(self):
        return self.get(1)

def decode_block(data, bitpos):
    br = Bits(data, bitpos)
    assert br.get(48) == MAGIC
    crc = br.get(32)
    rnd = br.get(1); assert rnd == 0
    orig = br.get(24)
    used16 = br.get(16)
    used = []
    for i in range(16):
        if used16 & (0x8000 >> i):
            m = br.get(16)
            for j in range(16):
                if m & (0x8000 >> j):
                    used.append(i * 16 + j)
    nin = len(used)
    alpha = nin + 2
    ng = br.get(3)
    nsel = br.get(15)
    mtfg = list(range(ng)); sels = []
    for _ in range(nsel):
        j = 0
        while br.bit(): j += 1
        v = mtfg.pop(j); mtfg.insert(0, v); sels.append(v)
    tables = []
    for _ in range(ng):
        cur = br.get(5); lens = []
        for _ in range(alpha):
            while True:
                if cur < 1 or cur > 20: raise ValueError("bad len")
                if not br.bit(): break
                cur += -1 if br.bit() else 1
            lens.append(cur)
        tables.append(lens)
    # canonical decode tables
    dec = []
    for lens in tables:
        mn, mx = min(lens), max(lens)
        perm = [s for l in range(mn, mx + 1) for s in range(alpha) if lens[s] == l]
        limit = {}; base = {}; code = 0; k = 0
        for l in range(mn, mx + 1):
            cnt = sum(1 for x in lens if x == l)
            limit[l] = code + cnt - 1
            base[l] = code - k
            k += cnt; code = (code + cnt) << 1
        dec.append((mn, mx, limit, base, perm))
    # symbols
    syms = []  # RLE2 tokens: ('r', run_len) or ('m', rank)
    eob = nin + 1
    mtf = list(range(nin))
    out = bytearray()
    nsym = 0; gi = 0; run = 0; runbit = 1
    d = data
    pos = br.p
    def getbit(p): return (d[p >> 3] >> (7 - (p & 7))) & 1
    tokens = []
    while True:
        mn, mx, limit, base, perm = dec[sels[nsym // 50]]
        nsym += 1
        l = mn
        code = 0
        for _ in range(l):
            code = (code << 1) | getbit(pos); pos += 1
        while code > limit.get(l, -1) or l not in limit:
            code = (code << 1) | getbit(pos); pos += 1; l += 1
            if l > mx: raise ValueError("bad code")
        s = perm[code - base[l] - 0 + 0] if False else perm[code - base[l]]
        if s <= 1:
            run += runbit << s; runbit <<= 1
            tokens.append(s)
            continue
        if run:
            out.extend(bytes([used[mtf[0]]]) * run); run = 0; runbit = 1
        if s == eob: break
        tokens.append(s)
        k = s - 1
        v = mtf.pop(k); mtf.insert(0, v)
        out.append(used[v])
    # ---- fix: runs flushed before eob handled above
    L = np.frombuffer(bytes(out), dtype=np.uint8)
    return dict(crc=crc, orig=orig, L=L, tokens=tokens, used=used, endbit=pos, nsym=nsym, nin=nin)

def inv_bwt(L, orig):
    n = len(L)
    cnt = np.bincount(L, minlength=256)
    C = np.concatenate(([0], np.cumsum(cnt)[:-1]))
    # psi: stable argsort of L gives row of k-th smallest -> T[F pos]
    order = np.argsort(L, kind="stable")  # order[j] = row i with L[i] in F order j
    # bzip2: tt[order[j]] ... follow: pos = order[orig]; emit L[pos]? use standard:
    out = np.empty(n, dtype=np.uint8)
    p = order[orig]
    for t in range(n):
        out[t] = L[p]
        p = order[p]
    return out, order

def rle1_expand(b):
    out = bytearray(); i = 0; n = len(b); run = 0; prev = -1
    while i < n:
        c = b[i]; i += 1
        out.append(c)
        if c == prev:
            run += 1
            if run == 4:
                k = b[i]; i += 1
                out.extend(bytes([c]) * k); run = 0; prev = -1
        else:
            prev = c; run = 1
    return bytes(out)

_T = None
def crc32_bz(data):
    global _T
    if _T is None:
        _T = []
        for i in range(256):
            c = i << 24
            for _ in range(8):
                c = ((c << 1) ^ 0x04C11DB7) if c & 0x80000000 else (c << 1)
            _T.append(c & 0xFFFFFFFF)
    c = 0xFFFFFFFF
    for x in data:
        c = ((c << 8) & 0xFFFFFFFF) ^ _T[(c >> 24) ^ x]
    return c ^ 0xFFFFFFFF
