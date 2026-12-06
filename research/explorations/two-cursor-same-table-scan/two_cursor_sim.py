#!/usr/bin/env python3
"""Two-cursor decoding of coalesced same-table selector runs: an offline, exact census.

Usage: python3 two_cursor_sim.py FILE.bz2 [--json OUT] [--max-blocks N]

For every block it parses the header, decodes the true codeword path exactly (failing unless
the block's data ends at the next 48-bit magic), and models the shipped scanner's lookups:
from a codeword boundary, one 10-bit LUT lookup takes up to 3 codewords whose symbols are
bytes (< 256), whose lengths sum to <= 10 bits; any other codeword (length > 10, MTF value
256/257, EOB) is one slow lookup on its own. A lookup is one link of the scanner's serial
dependency chain (load -> shift -> next index).

Then, for each maximal run of consecutive 50-symbol groups using the same table (the unit
`decode_runs` already coalesces), it simulates a second cursor B started speculatively at
bit m inside the run, decoding with the run's table, while cursor A decodes from the run's
start. B's symbols become exact (index known) at the first bit q >= m that is a lookup
boundary of both cursors: from there their lookups coincide. The run's interleaved cost is
max(A's lookups to q, B's lookups from m to the run's end), against A's lookups over the
whole run for one cursor. If B never shares a boundary with A before the run's end it is
wasted: cost = one-cursor lookups (+ B's discarded lookups, counted separately).

m is placed two ways: `oracle` (the true bit midpoint of the run's lookups, an upper bound
on balance) and `prior` (run start + N/2 symbols times the table's Kraft expected length
sum 2^-l * l, which the decoder can compute from the header alone).
"""

import argparse
import json
import sys

import numpy as np

BLOCK_MAGIC = 0x314159265359
END_MAGIC = 0x177245385090
W = 20
LUT_BITS = 10
GROUP = 50


class Bits:
    def __init__(self, data: bytes):
        self.bits = np.unpackbits(np.frombuffer(data, dtype=np.uint8))
        self.n = len(self.bits)
        self.p = 0

    def get(self, k: int) -> int:
        v = 0
        for b in self.bits[self.p : self.p + k]:
            v = (v << 1) | int(b)
        self.p += k
        return v


def peek_array(bits, start, end):
    seg = bits[start : end + W].astype(np.uint32)
    if len(seg) < end - start + W:
        seg = np.concatenate([seg, np.zeros(end - start + W - len(seg), np.uint32)])
    n = end - start
    out = np.zeros(n, np.uint32)
    for i in range(W):
        out |= seg[i : i + n] << (W - 1 - i)
    return out


def canonical(lengths):
    lt = np.zeros(1 << W, np.int32)
    st = np.zeros(1 << W, np.int32)
    code = 0
    for ln in range(1, W + 1):
        for s, l in enumerate(lengths):
            if l == ln:
                lo = code << (W - ln)
                hi = (code + 1) << (W - ln)
                lt[lo:hi] = ln
                st[lo:hi] = s
                code += 1
        code <<= 1
    return lt, st


def parse_block(br):
    br.get(32)
    if br.get(1):
        raise ValueError("randomised block")
    br.get(24)
    used = br.get(16)
    n_in_use = 0
    for i in range(16):
        if used & (0x8000 >> i):
            n_in_use += bin(br.get(16)).count("1")
    alpha = n_in_use + 2
    n_groups = br.get(3)
    n_sel = br.get(15)
    mtf = list(range(n_groups))
    sels = []
    for _ in range(n_sel):
        j = 0
        while br.get(1):
            j += 1
        v = mtf.pop(j)
        mtf.insert(0, v)
        sels.append(v)
    tables, lens_all = [], []
    for _ in range(n_groups):
        cur = br.get(5)
        lens = []
        for _ in range(alpha):
            while br.get(1):
                cur += -1 if br.get(1) else 1
            lens.append(cur)
        tables.append(canonical(lens))
        lens_all.append(lens)
    return alpha - 1, tables, lens_all, sels


def lookups(Lt, St, eob, p, stop, limit=10**9):
    """Greedy shipped-LUT lookups from bit p with one table until a lookup starts at >= stop.

    Returns (list of lookup start bits, end bit, invalid). `Lt`/`St` are python lists of the
    code length / symbol at each bit for this table."""
    starts = []
    n = len(Lt)
    while p < stop and len(starts) < limit:
        if p >= n:
            return starts, p, True
        l = Lt[p]
        if l == 0:
            return starts, p, True
        starts.append(p)
        s = St[p]
        if l > LUT_BITS or s > 255 or s == eob:
            p += l
            continue
        used, c, q = l, 1, p + l
        while c < 3 and q < n:
            l2 = Lt[q]
            s2 = St[q]
            if l2 == 0 or s2 > 255 or s2 == eob or used + l2 > LUT_BITS:
                break
            used += l2
            q += l2
            c += 1
        p = q
    return starts, p, False


def analyse_block(bits, start, eob, tables, lens_all, sels):
    max_syms = GROUP * len(sels)
    end = min(start + W * max_syms + 64, len(bits))
    peek = peek_array(bits, start, end)
    Ll = [t[0][peek].tolist() for t in tables]
    Sl = [t[1][peek].tolist() for t in tables]
    exp_len = [sum(2.0 ** -l * l for l in lens) for lens in lens_all]
    # true path: codeword starts and symbol index
    p, i = 0, 0
    bounds = []
    while True:
        t = sels[i // GROUP]
        l = Ll[t][p]
        if l == 0:
            raise ValueError("invalid code on the true path")
        bounds.append(p)
        s = Sl[t][p]
        p += l
        i += 1
        if s == eob:
            break
    nb, n_syms = p, i
    bounds.append(nb)
    # maximal same-table runs of groups: (table, first symbol, end symbol)
    n_grp = (n_syms + GROUP - 1) // GROUP
    runs = []
    g = 0
    while g < n_grp:
        h = g
        while h + 1 < n_grp and sels[h + 1] == sels[g]:
            h += 1
        runs.append((sels[g], g * GROUP, min((h + 1) * GROUP, n_syms)))
        g = h + 1
    out = []
    for t, s0, s1 in runs:
        a, b = bounds[s0], bounds[s1]
        A, _, bad = lookups(Ll[t], Sl[t], eob, a, b)
        assert not bad
        one = len(A)
        rec = dict(t=t, syms=s1 - s0, bits=b - a, one=one)
        Aset = {x: k for k, x in enumerate(A)}
        for mode in ("oracle", "prior"):
            if mode == "oracle":
                m = A[one // 2] + 1 if one >= 2 else b  # just past a true boundary: worst-ish
            else:
                m = a + int(round((s1 - s0) / 2 * exp_len[t]))
            if m >= b or one < 4:
                rec[mode] = dict(two=one, wasted=0, synced=False, m=m - a)
                continue
            # B's lookups from m until it lands on a lookup boundary of A (sync) or passes b
            Bst, _, bad = lookups(Ll[t], Sl[t], eob, m, b)
            q = None
            for k, x in enumerate(Bst):
                if x in Aset:
                    q = (k, Aset[x])
                    break
            if q is None:
                rec[mode] = dict(two=one, wasted=len(Bst), synced=False, m=m - a)
                continue
            kb, ka = q
            b_total = len(Bst)  # B's lookups from m to the run's end (synced part is exact)
            two = max(ka, b_total)
            rec[mode] = dict(two=two, wasted=kb, synced=True, m=m - a, a_q=ka, b_tot=b_total)
        out.append(rec)
    return out, nb, n_syms


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("file")
    ap.add_argument("--json")
    ap.add_argument("--max-blocks", type=int, default=0)
    a = ap.parse_args()
    data = open(a.file, "rb").read()
    br = Bits(data)
    blocks = []
    while br.p + 32 <= br.n:
        if br.get(24) != 0x425A68:
            raise SystemExit(f"no stream header at bit {br.p - 24}")
        br.get(8)
        while True:
            magic = br.get(48)
            if magic == END_MAGIC:
                br.get(32)
                br.p = (br.p + 7) // 8 * 8
                break
            if magic != BLOCK_MAGIC:
                raise SystemExit(f"bad magic at bit {br.p - 48}")
            eob, tables, lens_all, sels = parse_block(br)
            runs, used, n_syms = analyse_block(br.bits, br.p, eob, tables, lens_all, sels)
            br.p += used
            # exactness: the next 48 bits must be a block or end magic
            nxt = int("".join(map(str, br.bits[br.p : br.p + 48])), 2)
            if nxt not in (BLOCK_MAGIC, END_MAGIC):
                raise SystemExit(f"block {len(blocks)} does not end at a magic")
            blocks.append(dict(runs=runs, bits=used, syms=n_syms, ntab=len(tables)))
            if len(blocks) % 50 == 0:
                print(f"{len(blocks)} blocks", file=sys.stderr)
            if a.max_blocks and len(blocks) >= a.max_blocks:
                break
        if a.max_blocks and len(blocks) >= a.max_blocks:
            break
    summarise(blocks)
    if a.json:
        json.dump(blocks, open(a.json, "w"))


def summarise(blocks):
    runs = [r for b in blocks for r in b["runs"]]
    tot_bits = sum(b["bits"] for b in blocks)
    tot_syms = sum(b["syms"] for b in blocks)
    tot_look = sum(r["one"] for r in runs)
    print(f"blocks {len(blocks)}  symbols {tot_syms}  data bits {tot_bits}  "
          f"runs {len(runs)}  lookups {tot_look}  symbols/lookup {tot_syms / tot_look:.3f}")
    rb = np.array([r["bits"] for r in runs])
    print("run bits: p50 %d p90 %d p99 %d max %d; groups/run mean %.2f" % (
        np.percentile(rb, 50), np.percentile(rb, 90), np.percentile(rb, 99), rb.max(),
        np.mean([r["syms"] for r in runs]) / GROUP))
    for thr in (256, 512, 1024, 2048, 4096, 8192):
        sel = rb >= thr
        print(f"  share of data bits in runs >= {thr:5d} bits: {rb[sel].sum() / tot_bits:.3f}"
              f"  ({sel.sum()} runs)")
    for mode in ("oracle", "prior"):
        print(f"[{mode}] second cursor at m")
        for thr in (0, 512, 1024, 2048, 4096):
            sub = [r for r in runs if r["bits"] >= thr]
            one = sum(r["one"] for r in sub)
            two = sum(r[mode]["two"] for r in sub)
            rest = tot_look - one
            syn = sum(r[mode]["synced"] for r in sub)
            att = sum(1 for r in sub if r["one"] >= 4 and r[mode]["m"] < r["bits"])
            wasted = sum(r[mode]["wasted"] for r in sub)
            print(f"  runs >= {thr:4d} bits: chain links {one} -> {two} ({two / max(one, 1):.3f}x on them), "
                  f"whole corpus {(rest + two) / tot_look:.3f}x; synced {syn}/{att}; "
                  f"B pre-sync lookups {wasted} ({wasted / max(one, 1):.4f} of their links)")


if __name__ == "__main__":
    main()
