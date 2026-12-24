#!/usr/bin/env python3
"""huff_bounds.py: counts for the cell-huffman STOP bound and the composition candidates, on the captures.

Reuses huff_model.py's libbzip2-1.0.8 table emulation. For every block it reports:
  - lookups of a B-bit root with K<=3 packing and with unbounded packing (whole codes that fit B bits),
    B = 10, 11, 12: the chain floor of any one-cursor body is (lookups x chain cycles a lookup);
  - the root-index spread: distinct 64-byte lines of the 4 KiB B=10 root touched per coalesced run, and the
    share of lookups that land on the run's most used line (entropy-coded bits make the index near uniform,
    so a table's whole root is hot: the L1d capacity argument against more than ~6 resident roots);
  - long same-table runs (>= 4 groups): their symbol share (the only place a same-table second cursor can
    work, L112);
  - group-start bit positions are a by-product here, so the share of groups whose 50 symbols fit in 192 bits
    is reported (no mechanism uses it; it bounds how often a whole group could be one or two wide loads).

    python3 huff_bounds.py   # prints per-block and pooled rows; writes ./out/huff_bounds.json
"""
import json
import pathlib
import sys

import numpy as np

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(HERE.parents[2] / "captures"))
from huff_model import G, canonical, encode_tables  # noqa: E402
from load import blocks, load  # noqa: E402


def bitstring(syms, lens, sel):
    """the block's symbol bits as a numpy bit array (MSB-first codes), plus each symbol's bit offset"""
    n = len(syms)
    gsel = np.repeat(sel, G)[:n]
    codes = [canonical(list(map(int, lens[t]))) for t in range(len(lens))]
    sl = np.empty(n, dtype=np.int64)
    sc = np.empty(n, dtype=np.int64)
    for t in range(len(lens)):
        m = gsel == t
        sl[m] = np.asarray(lens[t])[syms[m]]
        sc[m] = np.asarray(codes[t])[syms[m]]
    pos = np.concatenate([[0], np.cumsum(sl)])
    bits = np.zeros(int(pos[-1]) + 64, dtype=np.uint8)
    for k in range(int(sl.max())):
        m = sl > k
        bits[pos[:-1][m] + k] = (sc[m] >> (sl[m] - 1 - k)) & 1
    return bits, pos, sl, gsel


def window(bits, at, B):
    w = 0
    for k in range(B):
        w = (w << 1) | int(bits[at + k])
    return w


def lookups(n, pos, sl, gsel, B, kmax, eob_at):
    """greedy: from symbol i, take whole codes of i's group run (same table, not past the run's end) while
    their total fits B bits, at most kmax (None = unbounded); a code longer than B or the end symbol takes
    one lookup alone. Runs are the coalesced same-table runs. Returns the lookup count."""
    cnt = 0
    i = 0
    # run end for each symbol: next index where table changes at a group start
    gs = np.arange(0, n, G)
    tab = gsel[gs]
    run_end = np.empty(len(gs), dtype=np.int64)
    end = n
    for g in range(len(gs) - 1, -1, -1):
        if g + 1 < len(gs) and tab[g + 1] != tab[g]:
            end = gs[g + 1]
        run_end[g] = end
    while i < n:
        e = run_end[i // G]
        if sl[i] > B or i == eob_at:
            cnt += 1
            i += 1
            continue
        used, k, j = 0, 0, i
        while j < e and j != eob_at and used + sl[j] <= B and (kmax is None or k < kmax):
            used += sl[j]
            k += 1
            j += 1
        cnt += 1
        i = j
    return cnt


def main():
    res, pool = {}, {}
    for b in blocks():
        B_ = load(b)
        syms = np.asarray(B_.syms, dtype=np.int64)
        alpha = int(syms.max()) + 1
        lens, sel = encode_tables(syms, alpha)
        n = len(syms)
        bits, pos, sl, gsel = bitstring(syms, lens, sel)
        row = {"syms": n, "bits": int(pos[-1]), "groups": len(sel)}
        for B in (10, 11, 12):
            row[f"look_B{B}_K3"] = lookups(n, pos, sl, gsel, B, 3, n - 1)
            row[f"look_B{B}_Kinf"] = lookups(n, pos, sl, gsel, B, None, n - 1)
        # root-index spread per coalesced run (B=10), at K<=3 lookup starts
        runs, g0 = [], 0
        for g in range(1, len(sel) + 1):
            if g == len(sel) or sel[g] != sel[g0]:
                runs.append((g0 * G, min(g * G, n)))
                g0 = g
        lines_touched, top_share, nl = 0, 0, 0
        long_syms = 0
        for (a, e) in runs:
            if e - a >= 4 * G:
                long_syms += e - a
            i, idx = a, []
            while i < e:
                idx.append(window(bits, int(pos[i]), 10) >> 4)  # 16 entries of 4 B = one 64 B line
                used, k, j = 0, 0, i
                while j < e and used + sl[j] <= 10 and k < 3 and j != n - 1:
                    used += sl[j]
                    k += 1
                    j += 1
                i = max(j, i + 1)
            u, c = np.unique(idx, return_counts=True)
            lines_touched += len(u)
            top_share += c.max()
            nl += len(idx)
        row["runs"] = len(runs)
        row["lines_per_run"] = lines_touched / len(runs)
        row["lookups_per_run"] = nl / len(runs)
        row["top_line_share"] = top_share / nl
        row["long_run_sym_share"] = long_syms / n
        gb = np.diff(pos[np.minimum(np.arange(0, n + G, G), n)])
        row["groups_le192"] = float((gb[:len(sel)] <= 192).mean())
        res[f"{b[0]}-b{b[1]}"] = row
        print(b, {k: (round(v, 3) if isinstance(v, float) else v) for k, v in row.items()}, flush=True)
        p = pool.setdefault(b[0], {})
        for k, v in row.items():
            p[k] = p.get(k, 0) + (v * len(runs) if k in ("lines_per_run", "lookups_per_run") else
                                  v * n if k in ("top_line_share", "long_run_sym_share") else
                                  v * len(sel) if k == "groups_le192" else v)
    for tag, p in pool.items():
        out = {"syms": p["syms"], "bits_per_sym": p["bits"] / p["syms"]}
        for B in (10, 11, 12):
            out[f"sym_per_look_B{B}_K3"] = p["syms"] / p[f"look_B{B}_K3"]
            out[f"sym_per_look_B{B}_Kinf"] = p["syms"] / p[f"look_B{B}_Kinf"]
        out["lines_per_run"] = p["lines_per_run"] / p["runs"]
        out["lookups_per_run"] = p["lookups_per_run"] / p["runs"]
        out["top_line_share"] = p["top_line_share"] / p["syms"]
        out["long_run_sym_share"] = p["long_run_sym_share"] / p["syms"]
        out["groups_le192"] = p["groups_le192"] / p["groups"]
        print("POOL", tag, {k: round(v, 4) for k, v in out.items()})
        pool[tag]["summary"] = out
    od = HERE / "out"
    od.mkdir(exist_ok=True)
    (od / "huff_bounds.json").write_text(json.dumps({"blocks": res, "pool": pool}, indent=1))


if __name__ == "__main__":
    main()
