#!/usr/bin/env python3
"""II-T1 census: RUNA/RUNB streaks per selector group on the Wikidata bench windows.

Independent bzip2 block parser (bit-exact Huffman/selector parse, no MTF/BWT), run on the
12 windows of origin/bench-data:windows/wikidata-20261019 (the 431 whole bench blocks;
Wikidata x4 is four passes of them, so every count here scales by 4).

Step models (lookups on the Huffman dependent chain, per coalesced same-table run, which is
how src/huff.rs::decode_run walks; no step takes a symbol past a coalesced run's end):
  M0  shipped root LUT: B=10, up to K=3 symbols an entry, each symbol <= 255 and not EOB,
      codes > 10 bits one root + one sub lookup (counted as 1 step, as the census does).
  M2  ideal hybrid: each step is the better of the M0 entry or, when the next symbol is a
      RUN digit and the block's RUNA/RUNB codes in this table have equal length l, the whole
      RUN streak to the first non-RUN symbol (bounded by 56 live bits and the run end).
  M2x as M2 but the streak step also allowed for unequal RUN lengths (a hypothetical
      non-SWAR two-code parser): the ceiling of any streak step.
Usage: census.py WINDOW... > out.json
"""
import json, sys
from collections import Counter

MAGIC = 0x314159265359
EOS = 0x177245385090

class Bits:
    def __init__(self, buf, pos):
        self.b = buf + b"\0" * 16
        self.n = len(buf) * 8
        self.p = pos
    def peek(self, n):
        p = self.p
        v = int.from_bytes(self.b[p >> 3:(p >> 3) + 8], "big")
        return (v >> (64 - (p & 7) - n)) & ((1 << n) - 1)
    def get(self, n):
        if self.p + n > self.n:
            raise EOFError
        v = self.peek(n)
        self.p += n
        return v

def find_magic(buf, start_bit):
    best = None
    for sh in range(8):
        # bytes of buf shifted left by sh bits
        if sh == 0:
            s = buf
        else:
            x = int.from_bytes(buf, "big")
            s = ((x << sh) & ((1 << (8 * len(buf))) - 1)).to_bytes(len(buf), "big")
        pat = MAGIC.to_bytes(6, "big")
        i = s.find(pat, max(0, (start_bit - sh + 7) // 8))
        while i >= 0:
            bit = 8 * i + sh
            if bit >= start_bit:
                if best is None or bit < best:
                    best = bit
                break
            i = s.find(pat, i + 1)
    return best

def canon(lens):
    """canonical codes: dict len->(first_code, [syms in order])"""
    out = {}
    code = 0
    maxl = max(lens)
    tab = []
    for l in range(1, maxl + 1):
        syms = [s for s, x in enumerate(lens) if x == l]
        out[l] = (code, syms)
        code = (code + len(syms)) << 1
    return out

def build_lut(lens, B=12):
    c = canon(lens)
    lut = [None] * (1 << B)
    long = {}
    for l, (first, syms) in c.items():
        for k, s in enumerate(syms):
            code = first + k
            if l <= B:
                base = code << (B - l)
                for j in range(1 << (B - l)):
                    lut[base + j] = (s, l)
            else:
                long[(l, code)] = s
    return lut, long

def parse_block(bits):
    bits.get(32)  # crc
    if bits.get(1):
        raise ValueError("randomised")
    bits.get(24)
    used16 = bits.get(16)
    nused = 0
    for i in range(16):
        if used16 & (0x8000 >> i):
            nused += bin(bits.get(16)).count("1")
    alpha = nused + 2
    ng = bits.get(3)
    ns = bits.get(15)
    mtf = list(range(ng))
    sels = []
    for _ in range(ns):
        j = 0
        while bits.get(1):
            j += 1
        v = mtf.pop(j); mtf.insert(0, v); sels.append(v)
    tabs = []
    for _ in range(ng):
        l = bits.get(5)
        lens = []
        for _ in range(alpha):
            while bits.get(1):
                l += -1 if bits.get(1) else 1
            lens.append(l)
        tabs.append(lens)
    luts = [build_lut(t) for t in tabs]
    eob = alpha - 1
    groups = []  # (table, [symbols])
    gi = 0
    done = False
    while not done:
        t = sels[gi]; gi += 1
        lut, long = luts[t]
        syms = []
        for _ in range(50):
            e = lut[bits.peek(12)]
            if e is not None:
                s, l = e
                bits.get(l)
            else:
                l = 12; code = bits.get(12)
                while True:
                    l += 1; code = (code << 1) | bits.get(1)
                    if (l, code) in long:
                        s = long[(l, code)]; break
                    if l > 20:
                        raise ValueError("bad code")
            syms.append(s)
            if s == eob:
                done = True
                break
        groups.append((t, syms))
    return alpha, tabs, groups

def models(alpha, tabs, groups, out):
    eob = alpha - 1
    # coalesce consecutive groups with the same table
    runs = []
    for t, syms in groups:
        if runs and runs[-1][0] == t:
            runs[-1][1].extend(syms)
        else:
            runs.append([t, list(syms)])
    m0 = m2 = m2x = 0
    for t, syms in runs:
        lens = tabs[t]
        eq = lens[0] == lens[1]
        n = len(syms)
        i = 0
        def entry(i):
            # M0: greedy up to 3 symbols within 10 bits, symbols <=255, not eob
            k = 0; tot = 0
            while k < 3 and i + k < n:
                s = syms[i + k]; l = lens[s]
                if tot + l > 10 or s > 255 or s == eob:
                    break
                tot += l; k += 1
            return max(k, 1)
        def streak(i):
            k = 0; tot = 0
            while i + k < n and syms[i + k] <= 1:
                l = lens[syms[i + k]]
                if tot + l > 56:
                    break
                tot += l; k += 1
            return k
        # M0
        i = 0
        while i < n:
            if syms[i] <= 1:
                out["m0_run_first"] += 1
                if eq: out["m0_run_first_eq"] += 1
            i += entry(i); m0 += 1
        # M2 / M2x
        for allow_uneq, which in ((False, "m2"), (True, "m2x")):
            i = 0; c = 0
            while i < n:
                a = entry(i)
                if syms[i] <= 1 and (eq or allow_uneq):
                    b = streak(i)
                    if b > a:
                        out[which + "_streak_steps"] += 1
                        out[which + "_streak_digits"] += b
                    a = max(a, b)
                i += a; c += 1
            if which == "m2": m2 += c
            else: m2x += c
    out["m0"] += m0; out["m2"] += m2; out["m2x"] += m2x

def census_block(alpha, tabs, groups, C):
    eob = alpha - 1
    C["blocks"] += 1
    C["groups"] += len(groups)
    allsyms = []
    tabseq = []
    for t, syms in groups:
        allsyms.extend(syms); tabseq.extend([t] * len(syms))
        lA, lB = tabs[t][0], tabs[t][1]
        C["lenpair"][f"{lA},{lB}"] += sum(1 for s in syms if s <= 1)
        d = abs(lA - lB)
        k = "eq" if d == 0 else ("d1" if d == 1 else "d2+")
        C["digits_by_lendiff"][k] += sum(1 for s in syms if s <= 1)
    C["symbols"] += len(allsyms)
    C["eob"] += 1
    # streaks (whole-block RLE2 runs) and their pieces cut by table changes / group ends
    i = 0; n = len(allsyms)
    while i < n:
        if allsyms[i] <= 1:
            j = i
            while j < n and allsyms[j] <= 1:
                j += 1
            m = j - i
            C["streaks"] += 1
            C["digits"] += m
            C["streak_len"][min(m, 12)] += 1
            # cuts: table change inside the streak
            cuts_t = sum(1 for k in range(i + 1, j) if tabseq[k] != tabseq[k - 1])
            cuts_g = sum(1 for k in range(i + 1, j) if k % 50 == 0)
            C["streaks_cut_by_group_end"] += 1 if cuts_g else 0
            C["streaks_cut_by_table_change"] += 1 if cuts_t else 0
            i = j
        else:
            i += 1
    models(alpha, tabs, groups, C["steps"])

def main():
    C = {"blocks": 0, "groups": 0, "symbols": 0, "eob": 0, "digits": 0, "streaks": 0,
         "streak_len": Counter(), "lenpair": Counter(), "digits_by_lendiff": Counter(),
         "streaks_cut_by_group_end": 0, "streaks_cut_by_table_change": 0,
         "steps": Counter({"m0": 0, "m2": 0, "m2x": 0, "m0_run_first": 0, "m0_run_first_eq": 0, "m2_streak_steps": 0, "m2_streak_digits": 0, "m2x_streak_steps": 0, "m2x_streak_digits": 0})}
    for path in sys.argv[1:]:
        buf = open(path, "rb").read()
        pos = find_magic(buf, 0)
        while pos is not None:
            bits = Bits(buf, pos + 48)
            try:
                alpha, tabs, groups = parse_block(bits)
            except (EOFError, IndexError, ValueError):
                break  # the window's partial last block
            census_block(alpha, tabs, groups, C)
            nxt = bits.peek(48)
            if nxt == MAGIC:
                pos = bits.p
            else:
                pos = find_magic(buf, bits.p)
        print(path, C["blocks"], file=sys.stderr)
    C = {k: (dict(v) if isinstance(v, Counter) else v) for k, v in C.items()}
    json.dump(C, sys.stdout, indent=1, sort_keys=True)

if __name__ == "__main__":
    main()
