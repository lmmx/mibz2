"""Front-joint counts on the shared captures (paid-inversion-climb, INV1 cell front-joint).

Build-free. Python 3 + numpy on ../../../captures only. For each of the 16 capture blocks:
  1. decode the MTF/RLE2 symbols (B.syms) with a reference inverse MTF + RLE2 and check the
     result equals the capture's last column B.L byte for byte (exactness of the reference);
  2. count symbols, literals, RUN digits, maximal runs, thin runs by width, strips (LIMIT 16,
     cut at the primary row as in the census), thin rows m, and the literal-rank distribution;
  3. count the structure the candidates in ../../INV1/front-joint.md use:
     - literal streaks (literals with no RUN digit between them) and their lengths,
     - per thin run: whether its byte equals the byte two runs back (rank 1),
     - Huffman-independent per-run work units of the #3940 front (literals, word crossings of
       the 64-symbol literal bitmap, thick runs).

    python3 front_counts.py            # prints a per-block table and pooled x1 / dev totals
    python3 front_counts.py --json OUT # also writes the per-block numbers as JSON

Pins: captures per ../../../captures/MANIFEST.json (decoder origin/master 10ffe9de12b6).
"""
import json
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[2] / "captures"))
from load import blocks, load  # noqa: E402

LIMIT = 16


def decode(syms, used):
    """Reference inverse MTF + RLE2 (bzip2 semantics). Returns (L bytes, runs[(byte, w, rank)])."""
    lst = list(used)
    out_runs = []  # (byte, width, literal rank or -1 for the block's opening run)
    eob = len(used) + 1
    i = 0
    nsym = len(syms)
    cur_byte = lst[0]
    cur_w = 0
    cur_rank = -1
    while i < nsym:
        s = int(syms[i])
        if s == eob:
            break
        if s <= 1:
            # a streak of RUNA/RUNB digits: bijective base 2, digit d contributes (d+1) << k
            k = 0
            acc = 0
            while i < nsym and int(syms[i]) <= 1:
                acc += (int(syms[i]) + 1) << k
                k += 1
                i += 1
            cur_w += acc
            continue
        # a literal: close the current run, move rank s-1 to the front
        if cur_w > 0:
            out_runs.append((cur_byte, cur_w, cur_rank))
        r = s - 1
        c = lst.pop(r)
        lst.insert(0, c)
        cur_byte, cur_w, cur_rank = c, 1, r
        i += 1
    if cur_w > 0:
        out_runs.append((cur_byte, cur_w, cur_rank))
    return out_runs


def runs_of(L):
    """Maximal runs of the capture's last column: (byte, start, width)."""
    L = np.asarray(L)
    change = np.flatnonzero(np.diff(L.astype(np.int16)) != 0) + 1
    starts = np.concatenate(([0], change))
    ends = np.concatenate((change, [len(L)]))
    return L[starts], starts, ends - starts


def block_stats(b):
    B = load(b)
    syms = np.asarray(B.syms)
    L = np.asarray(B.L)
    used = sorted(set(np.unique(L).tolist()))
    runs = decode(syms, used)
    # exactness of the reference decode against the capture
    rb, rs, rw = runs_of(L)
    # bzip2 maximal runs may be split only by the MTF/RLE2 coding: a byte equal to the previous
    # run's byte cannot be a literal (rank >= 1), so the decoded runs are exactly the maximal runs
    dec_b = np.array([r[0] for r in runs], dtype=np.int64)
    dec_w = np.array([r[1] for r in runs], dtype=np.int64)
    exact = (len(runs) == len(rb)) and bool(np.all(dec_b == rb)) and bool(np.all(dec_w == rw))
    p = B.p
    n = B.n
    eob = len(used) + 1
    body = syms[: np.flatnonzero(syms == eob)[0]] if np.any(syms == eob) else syms
    nsym = int(len(body))
    is_lit = body >= 2
    lits = int(is_lit.sum())
    digits = nsym - lits
    ranks = body[is_lit].astype(np.int64) - 1
    # thin / thick by the census rule: runs > LIMIT are strips, the run holding p cut at p
    thin_runs = 0
    thin_rows = 0
    strips = 0
    w1 = w2 = w3_16 = 0
    thick_runs = 0
    x = 0
    for (c, w, r) in runs:
        if w <= LIMIT:
            thin_runs += 1
            thin_rows += w
            if w == 1:
                w1 += 1
            elif w == 2:
                w2 += 1
            else:
                w3_16 += 1
        else:
            thick_runs += 1
            if x <= p < x + w:
                # pieces: [x, p) strip if > 0, p kept (one thin row), (p, x+w) strip if > 0
                if p > x:
                    strips += 1
                thin_rows += 1
                if x + w - p - 1 > 0:
                    strips += 1
            else:
                strips += 1
        x += w
    assert x == n, (x, n)
    # literal streaks: maximal sequences of literals with no digit between them
    lit_idx = np.flatnonzero(is_lit)
    gaps = np.diff(lit_idx)
    # a streak breaks where the next literal is not adjacent
    breaks = np.flatnonzero(gaps != 1)
    streak_lens = np.diff(np.concatenate(([0], breaks + 1, [len(lit_idx)])))
    # rank-1 share and repeat-two-back
    rank1 = int((ranks == 1).sum())
    # #3940 front word crossings: literal-to-literal steps whose next literal is in a later
    # 64-symbol word than the current one
    word = lit_idx // 64
    crossings = int((np.diff(word) != 0).sum())
    # runs whose literal position and next literal position are in different words (as above)
    return dict(
        tag=b[0], idx=b[1], n=n, m=thin_rows, exact=exact, nsym=nsym, literals=lits,
        digits=digits, runs=len(runs), thin_runs=thin_runs, thick_runs=thick_runs, strips=strips,
        w1=w1, w2=w2, w3_16=w3_16,
        rank_lt8=int((ranks < 8).sum()), rank_lt16=int((ranks < 16).sum()),
        rank_lt32=int((ranks < 32).sum()), rank1=rank1,
        streaks=int(len(streak_lens)), streak_mean=float(streak_lens.mean()),
        streak_ge4_lits=int(streak_lens[streak_lens >= 4].sum()),
        word_crossings=crossings,
        used=len(used),
    )


def main():
    rows = [block_stats(b) for b in blocks()]
    keys = ["n", "m", "nsym", "literals", "digits", "runs", "thin_runs", "thick_runs", "strips",
            "w1", "w2", "w3_16", "rank_lt8", "rank_lt16", "rank_lt32", "rank1", "streaks",
            "streak_ge4_lits", "word_crossings"]
    print("block exact " + " ".join(keys))
    for r in rows:
        print(f"{r['tag']}-b{r['idx']} {r['exact']} " + " ".join(str(r[k]) for k in keys))
    for tag in ("x1", "dev"):
        sel = [r for r in rows if r["tag"] == tag]
        tot = {k: sum(r[k] for r in sel) for k in keys}
        print(f"== {tag} pooled ({len(sel)} blocks, all exact: {all(r['exact'] for r in sel)})")
        print("  " + " ".join(f"{k}={tot[k]}" for k in keys))
        L = tot["literals"]
        print(f"  per literal: syms {tot['nsym']/L:.3f}, digits {tot['digits']/L:.3f}; "
              f"thin runs/runs {tot['thin_runs']/tot['runs']:.4f}; w1/thin {tot['w1']/tot['thin_runs']:.4f}; "
              f"m/thin_runs {tot['m']/tot['thin_runs']:.3f}; m/n {tot['m']/tot['n']:.4f}")
        print(f"  ranks: <8 {tot['rank_lt8']/L:.4f} <16 {tot['rank_lt16']/L:.4f} <32 {tot['rank_lt32']/L:.4f} "
              f"rank1 {tot['rank1']/L:.4f}; streak mean {tot['literals']/tot['streaks']:.3f} lits, "
              f"lits in streaks>=4 {tot['streak_ge4_lits']/L:.4f}; word crossings/lit {tot['word_crossings']/L:.4f}")
    if len(sys.argv) > 2 and sys.argv[1] == "--json":
        Path(sys.argv[2]).write_text(json.dumps(rows, indent=1))


if __name__ == "__main__":
    main()
