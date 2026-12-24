#!/usr/bin/env python3
"""INV1 cell mtf: census of the shipped front's work units on the shared captures (build-free).

Decodes every captured block's MTF/RLE2 symbols exactly as `runs::front_avx2_u8` does (bitmaps,
literal walk, bijective run lengths, records cut at CAP = 127), checks the decoded last column
against B.L, and counts what a body for `Syms -> Runs` must handle:

- per literal: rank r = s - 1, run total, record count, thin (<= 16) / strip (> 16) class;
- rank classes and the literal "age" (literals since the byte's previous literal), the history
  distance a history-copy resolution would use (r = 1 always has age 2);
- streaks of equal rank class, word crossings, far moves (s >= 33), long runs (> 127).

    python3 mtf_census.py            # per-block table and pooled x1 / dev summaries
    python3 mtf_census.py --json F   # also write the pooled numbers to F

Pins: captures per ../../../captures/MANIFEST.json (decoder origin/master 10ffe9de12b6).
"""
import argparse
import collections
import json
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
INV = HERE.parents[2]
sys.path.insert(0, str(INV / "captures"))
from load import blocks, load  # noqa: E402

CAP = 127
LIMIT = 16


def decode(B):
    """Exact inverse MTF/RLE2 of one captured block. Returns per-literal arrays and checks L."""
    s = np.asarray(B.syms).astype(np.int64)
    eob = int(s[-1])
    s = s[:-1]
    L = np.asarray(B.L)
    lst = sorted(set(np.unique(L).tolist()))
    in_use = eob - 1
    assert len(lst) == in_use, (len(lst), in_use)
    lit = np.flatnonzero(s >= 2)
    K = len(lit)
    # run totals: 1 + bijective base-2 value of the RUNA/RUNB digits after each literal
    nxt = np.concatenate([lit[1:], [len(s)]])
    gaps = nxt - lit - 1                       # run digits after each literal
    tot = np.ones(K, np.int64)
    for j in range(int(gaps.max()) + 1 if K else 0):
        has = gaps > j
        idx = lit[has] + 1 + j
        tot[has] += (s[idx] + 1) << j
    q0 = int(lit[0]) if K else len(s)
    open_len = sum((int(s[j]) + 1) << j for j in range(q0))
    r = s[lit] - 1
    c = np.empty(K, np.int64)
    age = np.empty(K, np.int64)                # literals since this byte's previous literal
    last = {}
    lst = list(lst)
    if open_len:
        last[lst[0]] = -1
    for k in range(K):
        rk = int(r[k])
        b = lst.pop(rk)
        lst.insert(0, b)
        c[k] = b
        age[k] = k - last[b] if b in last else 1 << 30
        last[b] = k
    parts = []
    if open_len:
        parts.append(np.full(open_len, sorted(set(np.unique(L).tolist()))[0], np.uint8))
    parts.append(np.repeat(c.astype(np.uint8), tot))
    Ld = np.concatenate(parts)
    assert len(Ld) == len(L) and np.array_equal(Ld, L), "decode mismatch"
    return dict(s=s, lit=lit, r=r, c=c, tot=tot, age=age, gaps=gaps, open_len=open_len,
                in_use=in_use, nsym=len(s))


def census(B):
    d = decode(B)
    r, tot, age, lit, gaps = d["r"], d["tot"], d["age"], d["lit"], d["gaps"]
    K = len(r)
    recs = int(((tot + CAP - 1) // CAP).sum()) + ((d["open_len"] + CAP - 1) // CAP)
    out = collections.OrderedDict()
    out["n"] = int(B.n)
    out["nsym"] = d["nsym"]
    out["literals"] = K
    out["records"] = recs
    out["in_use"] = d["in_use"]
    for lab, m in [("r1", r == 1), ("r2", r == 2), ("r3", r == 3), ("rlt4", r < 4), ("rlt8", r < 8),
                   ("rlt16", r < 16), ("rlt32", r < 32), ("rge32", r >= 32)]:
        out[lab] = int(m.sum())
    for a in (2, 3, 4, 8, 16, 32, 64, 128, 256):
        out[f"age_le{a}"] = int((age <= a).sum())
    out["thin_runs"] = int((tot <= LIMIT).sum())
    out["strip_runs"] = int((tot > LIMIT).sum())
    out["long_runs"] = int((tot > CAP).sum())
    out["tot1"] = int((tot == 1).sum())
    out["tot2"] = int((tot == 2).sum())
    out["thin_rows"] = int(tot[tot <= LIMIT].sum())
    # word crossings: next literal in another 64-symbol word
    w = lit // 64
    out["word_cross"] = int((w[1:] != w[:-1]).sum())
    out["far_moves"] = int((r >= 32).sum())
    # rank-1 streaks (maximal runs of consecutive literals with r == 1)
    one = (r == 1).astype(np.int8)
    edges = np.flatnonzero(np.diff(np.concatenate([[0], one, [0]])))
    lens = edges[1::2] - edges[0::2]
    out["r1_streaks"] = int(len(lens))
    out["r1_in_streaks_ge2"] = int(lens[lens >= 2].sum())
    out["r1_streak_extra"] = int((lens - 1).sum())       # literals after a streak's first
    # rank-class transitions (r < 16 vs >= 16) a branch on the class would see
    lo = r < 16
    out["cls16_switch"] = int((lo[1:] != lo[:-1]).sum())
    lo8 = r < 8
    out["cls8_switch"] = int((lo8[1:] != lo8[:-1]).sum())
    out["gaps_hist"] = np.bincount(np.minimum(gaps, 8), minlength=9).tolist()
    return out, d


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--json")
    a = ap.parse_args()
    pooled = {"x1": collections.Counter(), "dev": collections.Counter()}
    gh = {"x1": np.zeros(9, np.int64), "dev": np.zeros(9, np.int64)}
    rh = {"x1": np.zeros(256, np.int64), "dev": np.zeros(256, np.int64)}
    rows = []
    for b in blocks():
        B = load(b)
        o, d = census(B)
        for k, v in o.items():
            if k != "gaps_hist":
                pooled[b[0]][k] += v
        gh[b[0]] += np.array(o["gaps_hist"])
        rh[b[0]] += np.bincount(d["r"], minlength=256)
        rows.append((b, o))
        print(f"{b[0]}-b{b[1]:<4} n {o['n']:7d} syms {o['nsym']:6d} lit {o['literals']:6d} "
              f"rec {o['records']:6d} in_use {o['in_use']:3d} r1 {o['r1'] / o['literals']:.3f} "
              f"r<8 {o['rlt8'] / o['literals']:.3f} r<16 {o['rlt16'] / o['literals']:.3f} "
              f"r<32 {o['rlt32'] / o['literals']:.4f} thin {o['thin_runs'] / o['literals']:.3f} "
              f"xword {o['word_cross'] / o['literals']:.3f}")
    summary = {}
    for tag in ("x1", "dev"):
        P = pooled[tag]
        K = P["literals"]
        sm = {k: v for k, v in P.items()}
        sm["per_literal"] = {k: round(v / K, 4) for k, v in P.items()
                             if k not in ("n", "nsym", "literals", "records", "in_use")}
        sm["syms_per_literal"] = round(P["nsym"] / K, 4)
        sm["records_per_literal"] = round(P["records"] / K, 4)
        sm["rows_per_literal"] = round(P["n"] / K, 3)
        sm["gaps_hist_frac"] = [round(x / K, 4) for x in gh[tag].tolist()]
        sm["rank_hist_frac_0_40"] = [round(x / K, 4) for x in rh[tag][:40].tolist()]
        summary[tag] = sm
        print(f"\n== pooled {tag}: literals {K}, syms/lit {sm['syms_per_literal']}, "
              f"rec/lit {sm['records_per_literal']}, rows/lit {sm['rows_per_literal']}")
        for k, v in sm["per_literal"].items():
            print(f"   {k:20s} {v}")
        print("   run digits after a literal (0..8+):", sm["gaps_hist_frac"])
        print("   rank histogram r = 0..39:", sm["rank_hist_frac_0_40"])
    if a.json:
        Path(a.json).write_text(json.dumps(summary, indent=1))


if __name__ == "__main__":
    main()
