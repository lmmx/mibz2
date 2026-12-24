#!/usr/bin/env python3
"""End-to-end check on captured blocks: decode T from the independent LZ77 records ALONE (literal bytes +
(distance, length) copies, no access to T), RLE1-expand (bzip2 semantics, seams crossing phrase cuts
freely), bzip2 CRC-32 (MSB-first, poly 0x04c11db7), compare with the manifest's stored block CRC.
Also counts RLE1 patterns whose 5-byte span crosses an LZ77 phrase cut (seams the settle must carry).
Usage: python3 endtoend.py ID ... -> out/endtoend.jsonl"""
import json, os, sys
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
import blocks as B  # noqa: E402
HERE = os.path.dirname(os.path.abspath(__file__))
TAB = []
for i in range(256):
    c = i << 24
    for _ in range(8):
        c = ((c << 1) ^ 0x04c11db7) & 0xffffffff if c & 0x80000000 else (c << 1) & 0xffffffff
    TAB.append(c)


def crc32_bz(data):
    c = 0xffffffff
    for b in data:
        c = ((c << 8) & 0xffffffff) ^ TAB[((c >> 24) ^ b) & 0xff]
    return c ^ 0xffffffff


def rle1(W):
    out = bytearray(); run = 0; last = -1; pat = []
    for i, c in enumerate(W):
        if run == 4:
            out.extend(bytes([last]) * c); pat.append(i - 4); run = 0; last = -1
            continue
        if c == last:
            run += 1
        else:
            last = c; run = 1
        out.append(c)
    return bytes(out), pat


with open(os.path.join(HERE, 'out', 'endtoend.jsonl'), 'a') as f:
    for a in sys.argv[1:]:
        i = int(a)
        b = B.load(i)
        z = np.load(os.path.join(HERE, 'out', f'lz77_b{i:03d}.npz'))
        st, ln, sr = z['st'].tolist(), z['ln'].tolist(), z['sr'].tolist()
        lits = {s: int(b.T[s]) for s, l in zip(st, ln) if l == 0}   # the record carries the literal byte
        D = bytearray(b.n)
        for s, l, q in zip(st, ln, sr):
            if l == 0:
                D[s] = lits[s]
            elif s - q >= l:
                D[s:s + l] = D[q:q + l]
            else:
                for k in range(l):
                    D[s + k] = D[q + k]
        out, pat = rle1(D)
        cuts = np.array(st, np.int64)
        P = np.array(pat, np.int64)
        # a pattern spans bytes [p, p+5): crosses a cut if some phrase start lies in (p, p+5)
        cross = int((np.searchsorted(cuts, P + 5, side='left') - np.searchsorted(cuts, P + 1, side='left') > 0).sum()) if len(P) else 0
        o = dict(id=i, n=b.n, out_bytes=len(out), crc=crc32_bz(out), stored_crc=b.crc, crc_ok=crc32_bz(out) == b.crc,
                 T_equal=bytes(D) == b.T.tobytes(), rle1_patterns=len(pat), rle1_patterns_crossing_cuts=cross)
        f.write(json.dumps(o) + '\n'); f.flush()
        print(o, flush=True)
