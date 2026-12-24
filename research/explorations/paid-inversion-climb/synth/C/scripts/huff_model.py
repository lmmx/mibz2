#!/usr/bin/env python3
"""huff_model.py: a faithful build-free model of the Huffman front (RawRuns -> Syms) on the captures.

The captures hold each block's MTF/RLE2 symbols (Syms) but not its compressed bits (RawRuns). This script
re-derives the coding tables and selectors the way libbzip2 1.0.8's encoder does (sendMTFValues: nGroups by
nMTF, the initial frequency partition, four refinement iterations, BZ2_hbMakeCodeLengths with maxLen 17,
canonical codes), so every count below comes from the captured symbols alone. The corpus is lbzip2-shaped,
but the scanner's lookup counts are encoder-invariant (docs/journal/2026-11-27-explore/encoder-dependence.md:
shipped lookups a symbol 0.5556 for bzip2 -9 and 0.5558 for the dump at B=10 K=2), and we check the model
against the dump's published figures (2.08-2.09 symbols a lookup at B=10 K<=3, 132 symbols a coalesced run,
23.96 lookups a group).

    python3 huff_model.py            # per-block table, pooled x1 and dev rows; writes ./out/huff_model.json

The decode replay mirrors src/huff.rs Huff::decode_run at 10ffe9de12b6: batches of 4 lookups while at least
BATCH_SYMS = 12 symbols remain in the coalesced run (single-symbol tables: 5 lookups while >= 5 remain), then
the run's tail (whole entries while >= 3 remain, then one symbol a lookup), with slow entries (codes > 10
bits, the end symbol) taking one symbol each. It counts lookups by kind, runs, groups and flushes.
"""
import json
import pathlib
import sys

import numpy as np

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[2] / "captures"))
from load import blocks, load  # noqa: E402

G = 50
LUT_BITS = 10


def hb_make_code_lengths(freq, max_len=17):
    """libbzip2 1.0.8 BZ2_hbMakeCodeLengths, exactly (heap with depth tiebreak, weight halving)."""
    a = len(freq)
    weight = [0] * (2 * a + 2)
    for i in range(a):
        weight[i + 1] = (freq[i] if freq[i] else 1) << 8
    while True:
        n_nodes = a
        heap = [0] * (a + 2)
        parent = [0] * (2 * a + 2)
        weight[0] = 0
        parent[0] = -2
        n_heap = 0

        def up(z):
            tmp = heap[z]
            while weight[tmp] < weight[heap[z >> 1]]:
                heap[z] = heap[z >> 1]
                z >>= 1
            heap[z] = tmp

        def down(z):
            tmp = heap[z]
            while True:
                y = z << 1
                if y > n_heap:
                    break
                if y < n_heap and weight[heap[y + 1]] < weight[heap[y]]:
                    y += 1
                if weight[tmp] < weight[heap[y]]:
                    break
                heap[z] = heap[y]
                z = y
            heap[z] = tmp

        for i in range(1, a + 1):
            parent[i] = -1
            n_heap += 1
            heap[n_heap] = i
            up(n_heap)
        while n_heap > 1:
            n1 = heap[1]; heap[1] = heap[n_heap]; n_heap -= 1; down(1)
            n2 = heap[1]; heap[1] = heap[n_heap]; n_heap -= 1; down(1)
            n_nodes += 1
            parent[n1] = parent[n2] = n_nodes
            w1, w2 = weight[n1], weight[n2]
            weight[n_nodes] = ((w1 & 0xFFFFFF00) + (w2 & 0xFFFFFF00)) | (1 + max(w1 & 0xFF, w2 & 0xFF))
            parent[n_nodes] = -1
            n_heap += 1
            heap[n_heap] = n_nodes
            up(n_heap)
        lens, too_long = [0] * a, False
        for i in range(1, a + 1):
            j, k = 0, i
            while parent[k] >= 0:
                k = parent[k]
                j += 1
            lens[i - 1] = j
            too_long |= j > max_len
        if not too_long:
            return lens
        for i in range(1, a + 1):
            j = weight[i] >> 8
            weight[i] = (1 + j // 2) << 8


def encode_tables(syms, alpha):
    """libbzip2 1.0.8 sendMTFValues table selection: (lens[nGroups][alpha], selectors)."""
    n = len(syms)
    ng = 2 if n < 200 else 3 if n < 600 else 4 if n < 1200 else 5 if n < 2400 else 6
    freq = np.bincount(syms, minlength=alpha)
    lens = np.full((ng, alpha), 15, dtype=np.int64)
    n_part, rem_f, gs = ng, n, 0
    while n_part > 0:
        t_freq = rem_f // n_part
        ge, a_freq = gs - 1, 0
        while a_freq < t_freq and ge < alpha - 1:
            ge += 1
            a_freq += int(freq[ge])
        if ge > gs and n_part != ng and n_part != 1 and ((ng - n_part) % 2 == 1):
            a_freq -= int(freq[ge])
            ge -= 1
        lens[n_part - 1, :] = 15
        lens[n_part - 1, gs:ge + 1] = 0
        n_part -= 1
        gs = ge + 1
        rem_f -= a_freq
    n_groups = (n + G - 1) // G
    pad = n_groups * G - n
    gidx = np.concatenate([syms, np.zeros(pad, dtype=syms.dtype)]).reshape(n_groups, G)
    valid = np.ones((n_groups, G), dtype=bool)
    if pad:
        valid[-1, G - pad:] = False
    for _ in range(4):
        cost = np.stack([np.where(valid, lens[t][gidx], 0).sum(axis=1) for t in range(ng)], axis=1)
        sel = np.argmin(cost, axis=1)  # first minimum, as `if (cost[t] < bc)`
        new = np.zeros((ng, alpha), dtype=np.int64)
        for t in range(ng):
            rows = gidx[sel == t][valid[sel == t]]
            rf = np.bincount(rows, minlength=alpha)
            new[t] = hb_make_code_lengths([int(x) for x in rf], 17)
        lens = new
    return lens, sel


def canonical(lens):
    """code[i] for canonical codes (BZ2_hbAssignCodes)."""
    code, vec = [0] * len(lens), 0
    for ln in range(min(lens), max(lens) + 1):
        for i, x in enumerate(lens):
            if x == ln:
                code[i] = vec
                vec += 1
        vec <<= 1
    return code


def root_lut(lens, eob):
    """B=10 K<=3 root: for each 10-bit prefix, (count, bits) of the packed entry; count 0 = slow (code > 10
    bits or the end symbol). Packing as huff.rs fill_lut/fill_triples: whole codes, all within 10 bits, none
    the end symbol (no symbol 256 here: alpha <= 258 blocks have nInUse < 255)."""
    code = canonical(lens)
    by_prefix = {}
    for s, (c, ln) in enumerate(zip(code, lens)):
        if ln <= LUT_BITS:
            lo = c << (LUT_BITS - ln)
            for p in range(lo, lo + (1 << (LUT_BITS - ln))):
                by_prefix[p] = (s, ln)
    first = np.full(1 << LUT_BITS, -1, dtype=np.int64)
    flen = np.zeros(1 << LUT_BITS, dtype=np.int64)
    for p, (s, ln) in by_prefix.items():
        first[p], flen[p] = s, ln
    cnt = np.zeros(1 << LUT_BITS, dtype=np.int64)
    bits = np.zeros(1 << LUT_BITS, dtype=np.int64)
    for p in range(1 << LUT_BITS):
        s1 = first[p]
        if s1 < 0 or s1 == eob:
            continue
        c, used = 1, int(flen[p])
        while c < 3:
            rest = LUT_BITS - used
            if rest <= 0:
                break
            q = (p << used) & ((1 << LUT_BITS) - 1)
            s2, l2 = first[q], flen[q]
            if s2 < 0 or s2 == eob or l2 > rest:
                break
            c, used = c + 1, used + int(l2)
        cnt[p], bits[p] = c, used
    return cnt, bits, code


def replay(syms, lens, sel, alpha):
    """Mirror Huff::decode_run over the block's coalesced runs; count lookups by kind."""
    eob = alpha - 1
    n = len(syms)
    tabs = [root_lut(list(map(int, lens[t])), eob) for t in range(len(lens))]
    L = [np.asarray(lens[t]) for t in range(len(lens))]
    # per-symbol code lengths under its group's table, and the bit stream as per-symbol (code, len)
    gsel = np.repeat(sel, G)[:n]
    sl = np.empty(n, dtype=np.int64)
    for t in range(len(lens)):
        m = gsel == t
        sl[m] = L[t][syms[m]]
    pos = np.concatenate([[0], np.cumsum(sl)])  # bit offset of each symbol
    total_bits = int(pos[-1])
    # bit string as a big integer is too slow; build the 10-bit prefix at each symbol start from codes
    codes = [np.asarray(tabs[t][2]) for t in range(len(lens))]
    sc = np.empty(n, dtype=np.int64)
    for t in range(len(lens)):
        m = gsel == t
        sc[m] = codes[t][syms[m]]

    def prefix(i):
        """the next 10 bits at symbol i's start (concatenating following codes)"""
        v, have, j = 0, 0, i
        while have < LUT_BITS and j < n:
            v = (v << int(sl[j])) | int(sc[j])
            have += int(sl[j])
            j += 1
        if have < LUT_BITS:
            v <<= LUT_BITS - have
            have = LUT_BITS
        return v >> (have - LUT_BITS)

    # coalesced runs
    runs = []
    g0 = 0
    for g in range(1, len(sel) + 1):
        if g == len(sel) or sel[g] != sel[g0]:
            runs.append((int(sel[g0]), g0, g - g0))
            g0 = g
    k = dict(batch=0, tail3=0, single=0, slow=0, runs=len(runs), groups=len(sel), batches=0, syms=n,
             bits=total_bits, slow_long=0, multi_tables=0)
    multi = [bool((tabs[t][0] >= 2).any()) for t in range(len(lens))]
    k["multi_tables"] = sum(multi)
    for t, g, ng in runs:
        cnt, _bits, _ = tabs[t]
        i = g * G
        rem = min(ng * G, n - i)
        most = 12 if multi[t] else 5
        while rem >= most:
            # one batch: 4 (multi) or 5 (single) lookups
            for _ in range(4 if multi[t] else 5):
                c = int(cnt[prefix(i)]) if multi[t] else 1
                if multi[t] and c == 0:
                    k["slow"] += 1
                    if sl[i] > LUT_BITS:
                        k["slow_long"] += 1
                    c = 1
                elif not multi[t] and sl[i] > LUT_BITS:
                    k["slow"] += 1
                    k["slow_long"] += 1
                k["batch"] += 1
                i += c
                rem -= c
            k["batches"] += 1
        while rem >= 3:
            c = int(cnt[prefix(i)])
            if c == 0:
                k["slow"] += 1
                if sl[i] > LUT_BITS:
                    k["slow_long"] += 1
                c = 1
            k["tail3"] += 1
            i += c
            rem -= c
        while rem > 0:
            if sl[i] > LUT_BITS or syms[i] == eob:
                k["slow"] += 1
                if sl[i] > LUT_BITS:
                    k["slow_long"] += 1
            k["single"] += 1
            i += 1
            rem -= 1
    hist = np.bincount(sl, minlength=21)[:21]
    k["len_hist"] = hist.tolist()
    k["run_groups"] = [r[2] for r in runs]
    return k


def main():
    out = {}
    pool = {}
    for b in blocks():
        B = load(b)
        syms = np.asarray(B.syms, dtype=np.int64)
        alpha = int(syms.max()) + 1
        lens, sel = encode_tables(syms, alpha)
        k = replay(syms, lens, sel, alpha)
        rg = k.pop("run_groups")
        k["run_groups_mean"] = float(np.mean(rg))
        k["alpha"] = alpha
        k["n_groups_tables"] = int(len(lens))
        k["max_len"] = int(lens.max())
        key = f"{b[0]}-b{b[1]}"
        out[key] = k
        look = k["batch"] + k["tail3"] + k["single"]
        print(f"{key:9s} syms {k['syms']:7d} bits/sym {k['bits']/k['syms']:.3f} lookups {look:6d} "
              f"sym/lookup {k['syms']/look:.3f} batch {k['batch']/look:.3f} runs {k['runs']:5d} "
              f"sym/run {k['syms']/k['runs']:.1f} slow/sym {k['slow']/k['syms']:.4f} "
              f"long/sym {k['slow_long']/k['syms']:.4f} 1bit {k['len_hist'][1]/k['syms']:.4f} "
              f"lookups/group {look/k['groups']:.2f}", flush=True)
        p = pool.setdefault(b[0], {})
        for kk, v in k.items():
            if isinstance(v, (int, float)) and kk not in ("alpha", "n_groups_tables", "max_len",
                                                          "run_groups_mean"):
                p[kk] = p.get(kk, 0) + v
            elif kk == "len_hist":
                p[kk] = [a + c for a, c in zip(p.get(kk, [0] * 21), v)]
    for tag, p in pool.items():
        look = p["batch"] + p["tail3"] + p["single"]
        print(f"POOL {tag}: syms {p['syms']} bits/sym {p['bits']/p['syms']:.3f} sym/lookup {p['syms']/look:.3f} "
              f"batch-share {p['batch']/look:.3f} tail3 {p['tail3']/look:.3f} single {p['single']/look:.3f} "
              f"sym/run {p['syms']/p['runs']:.1f} lookups/run {look/p['runs']:.1f} slow/sym {p['slow']/p['syms']:.4f} "
              f"long/sym {p['slow_long']/p['syms']:.4f} 1bit {p['len_hist'][1]/p['syms']:.4f} "
              f"lookups/group {look/p['groups']:.2f}")
        p["lookups"] = look
    od = HERE / "out"
    od.mkdir(exist_ok=True)
    (od / "huff_model.json").write_text(json.dumps({"blocks": out, "pool": pool}, indent=1))


if __name__ == "__main__":
    main()
