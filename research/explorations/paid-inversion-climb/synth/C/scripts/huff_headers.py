#!/usr/bin/env python3
"""huff_headers.py: parse every bzip2 block header of the real files; replay the captured blocks on their real tables.

1. Finds every block magic (bit-aligned) in a .bz2 file and parses the header: CRC, origPtr, the used map,
   nGroups, nSelectors, the MTF-coded selectors and the delta-coded code lengths (bzip2 1.0.8 format).
2. Census of the Huffman tables the decoder must build: tables, codes <= 10 bits, max length, and exact
   repeats of a table's length vector (a built-table cache keyed on the lengths would hit only these).
3. For each captured block of the same file (captures/load.py, meta idx = 1-based block ordinal), checks the
   reconstruction exactly: the captured symbols coded with the real tables and selectors must fill the bits
   between the header's end and the next magic. Then replays Huff::decode_run (huff_model.replay) on the
   REAL tables, replacing the libbzip2 emulation of huff_model.py.

    python3 huff_headers.py                 # wikidata.bz2 (x1) and pic-distinct-dev.bz2 (dev)
"""
import json
import pathlib
import sys

import numpy as np

HERE = pathlib.Path(__file__).resolve().parent
REPO = HERE.parents[5]
sys.path.insert(0, str(HERE.parents[2] / "captures"))
sys.path.insert(0, str(HERE))
from load import blocks, load  # noqa: E402
from huff_model import replay, G  # noqa: E402

BLOCK = format(0x314159265359, "048b").encode()
EOS = format(0x177245385090, "048b").encode()


def bitstring(path):
    a = np.unpackbits(np.frombuffer(path.read_bytes(), dtype=np.uint8))
    return (a + 48).tobytes()


def parse(bits, p):
    q = p + 48
    crc = int(bits[q:q + 32], 2); q += 32
    q += 1  # randomised
    orig = int(bits[q:q + 24], 2); q += 24
    used16 = int(bits[q:q + 16], 2); q += 16
    n_in_use = 0
    for i in range(16):
        if (used16 >> (15 - i)) & 1:
            n_in_use += bin(int(bits[q:q + 16], 2)).count("1"); q += 16
    alpha = n_in_use + 2
    ng = int(bits[q:q + 3], 2); q += 3
    ns = int(bits[q:q + 15], 2); q += 15
    order, sel = list(range(ng)), []
    for _ in range(ns):
        z = bits.find(b"0", q)
        t = order.pop(z - q)
        order.insert(0, t)
        sel.append(t)
        q = z + 1
    lens = np.zeros((ng, alpha), dtype=np.int64)
    for t in range(ng):
        cur = int(bits[q:q + 5], 2); q += 5
        for i in range(alpha):
            while bits[q] == 49:
                cur += 1 if bits[q + 1] == 48 else -1
                q += 2
            q += 1
            lens[t, i] = cur
    return {"crc": crc, "orig": orig, "alpha": alpha, "ng": ng, "ns": ns, "sel": np.array(sel), "lens": lens,
            "hdr_end": q}


def find_all(bits, pat):
    out, i = [], bits.find(pat)
    while i >= 0:
        out.append(i)
        i = bits.find(pat, i + 1)
    return out


def census(name, path, tag):
    bits = bitstring(path)
    starts, eos = find_all(bits, BLOCK), find_all(bits, EOS)
    nxt = sorted(starts + eos)
    hdrs = []
    for p in starts:
        h = parse(bits, p)
        h["start"] = p
        h["next"] = next(x for x in nxt if x > p) if p < nxt[-1] else len(bits)
        hdrs.append(h)
    seen, rep_glob, rep_prev, rep_in, ntab, short, maxl, big = set(), 0, 0, 0, 0, [], [], 0
    rep_big, ntab_big = 0, 0
    prev = set()
    for h in hdrs:
        keys = [(h["alpha"], h["lens"][t].tobytes()) for t in range(h["ng"])]
        big += h["ns"] >= 48  # nMTF >= 2400 -> 6 tables in libbzip2's thresholds
        inb = set()
        for k, t in zip(keys, range(h["ng"])):
            ntab += 1
            rep_glob += k in seen
            if h["ns"] >= 48:
                ntab_big += 1
                rep_big += k in seen
            rep_prev += k in prev
            rep_in += k in inb
            inb.add(k)
            seen.add(k)
            L = h["lens"][t]
            short.append(float(np.mean(L <= 10)))
            maxl.append(int(L.max()))
        prev = set(keys)
    print(f"{name}: blocks {len(hdrs)} (nSelectors>=48: {big}), streams {len(eos)}, tables {ntab}; "
          f"length-vector repeats: any earlier table {rep_glob} ({rep_glob/ntab:.4f}), previous block {rep_prev}, "
          f"same block {rep_in}; in blocks with nSelectors>=48: {rep_big} of {ntab_big}; mean share of codes <=10 bits {np.mean(short):.3f}; max length "
          f"{max(maxl)}, tables with max>10 {sum(m > 10 for m in maxl)}")
    res = {"blocks": len(hdrs), "tables": ntab, "rep_any": rep_glob, "rep_prev": rep_prev, "rep_same": rep_in,
           "big_blocks": big, "rep_big": rep_big, "tables_big": ntab_big, "captured": {}}
    pool = {}
    for b in blocks():
        if b[0] != tag:
            continue
        B = load(b)
        hs = [h for h in hdrs if h["crc"] == B.meta["crc"]]
        h = hs[0]
        syms = np.asarray(B.syms, dtype=np.int64)
        alpha = int(syms.max()) + 1
        ok_shape = (alpha == h["alpha"]) and (len(h["sel"]) >= -(-len(syms) // G)) and (h["crc"] == B.meta["crc"])
        gsel = np.repeat(h["sel"], G)[:len(syms)]
        data_bits = int(sum(int(h["lens"][t][syms[gsel == t]].sum()) for t in range(h["ng"])))
        exact = ok_shape and (h["hdr_end"] + data_bits == h["next"])
        k = replay(syms, h["lens"], h["sel"], alpha)
        look = k["batch"] + k["tail3"] + k["single"]
        print(f"  {tag}-b{b[1]} block {B.meta['idx']} (file ordinal {hdrs.index(h) + 1}, crc matches {len(hs)}): exact {exact} (alpha {alpha}/{h['alpha']}, groups "
              f"{len(h['sel'])}, crc {'ok' if h['crc'] == B.meta['crc'] else 'NO'}, bits {data_bits} vs "
              f"{h['next'] - h['hdr_end']}); real tables: sym/lookup {k['syms']/look:.3f} batch "
              f"{k['batch']/look:.3f} runs {k['runs']} sym/run {k['syms']/k['runs']:.1f} slow/sym "
              f"{k['slow']/k['syms']:.4f}")
        res["captured"][f"{tag}-b{b[1]}"] = {"exact": bool(exact), "syms": k["syms"], "lookups": look,
                                            "batch": k["batch"], "runs": k["runs"], "slow": k["slow"],
                                            "bits": data_bits}
        for kk in ("syms", "batch", "tail3", "single", "runs", "slow", "groups"):
            pool[kk] = pool.get(kk, 0) + k[kk]
        pool["bits"] = pool.get("bits", 0) + data_bits
        pool["exact"] = pool.get("exact", 0) + int(exact)
        pool["n"] = pool.get("n", 0) + 1
    look = pool["batch"] + pool["tail3"] + pool["single"]
    print(f"  POOL {tag} on real tables: exact {pool['exact']}/{pool['n']}; bits/sym {pool['bits']/pool['syms']:.3f} "
          f"sym/lookup {pool['syms']/look:.3f} batch-share {pool['batch']/look:.3f} sym/run "
          f"{pool['syms']/pool['runs']:.1f} lookups/group {look/pool['groups']:.2f} slow/sym "
          f"{pool['slow']/pool['syms']:.4f}")
    res["pool"] = dict(pool, lookups=look)
    return res


def main():
    out = {}
    for name, tag in (("wikidata.bz2", "x1"), ("pic-distinct-dev.bz2", "dev")):
        out[name] = census(name, REPO / "corpora" / name, tag)
    od = HERE / "out"
    od.mkdir(exist_ok=True)
    (od / "huff_headers.json").write_text(json.dumps(out, indent=1))


if __name__ == "__main__":
    main()
