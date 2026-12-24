#!/usr/bin/env python3
"""ident_census.py (cell identifiers, INV1): census of the identifier sector on the 16 shared captures.

Identifier visits follow the data-census definition (map/theory-data.md 3.4): maximal streaks of consecutive
literal visits (return word of one byte) in tour order, of length 33..64; classes GUID-like ([0-9A-F$-] with a
'-'), lowercase hex ([0-9a-f], not all digits), other. For every visit, the L run holding its row, the MTF/RLE2
symbols covering that run (decoded from B.syms and checked against B.L), and the run's F-bucket are attributed.

Usage: python3 ident_census.py [--json out.json]   (reads $PIC_CAPTURES, default /home/user/scratch/pic/captures)
"""
import json
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[2] / "captures"))
from load import blocks, load  # noqa: E402

HEX_UP = set(b"0123456789ABCDEF$-")
HEX_LO = set(b"0123456789abcdef")
DIG = set(b"0123456789")


def mtf_decode_cover(syms, L):
    """Decode bzip2 MTF/RLE2 symbols; return (sym_of_pos: index of the symbol that emitted each L position,
    rank_of_pos: MTF rank symbol value for rank-emitted positions else -1). Checks the decode equals L."""
    used = np.flatnonzero(np.bincount(L, minlength=256))
    lst = list(used.tolist())
    n = len(L)
    eob = int(syms.max())
    sym_of_pos = np.empty(n, np.int64)
    out = np.empty(n, np.uint8)
    at = 0
    run = 0
    k = 0
    run_syms = []
    s_list = syms.tolist()
    for si, s in enumerate(s_list):
        if s <= 1:
            run += (1 << k) if s == 0 else (2 << k)
            k += 1
            run_syms.append(si)
            continue
        if run:
            c = lst[0]
            out[at:at + run] = c
            # attribute the run's positions to its first digit symbol (the run is one record unit)
            sym_of_pos[at:at + run] = run_syms[0]
            at += run
            run = 0
            k = 0
            run_syms = []
        if s == eob:
            break
        v = s - 1
        c = lst.pop(v)
        lst.insert(0, c)
        out[at] = c
        sym_of_pos[at] = si
        at += 1
    assert at == n, (at, n)
    assert (out == np.asarray(L)).all()
    return sym_of_pos


def census(b):
    B = load(b)
    L = np.asarray(B.L)
    n = B.n
    S = np.asarray(B.S).astype(np.int64)
    wlen = np.asarray(B.wlen)
    off = np.asarray(B.off).astype(np.int64)
    text = np.asarray(B.text)
    m = len(S)
    lit = wlen == 1
    # streaks of literal visits in tour order (linear, from the tour start)
    d = np.diff(np.concatenate([[0], lit.astype(np.int8), [0]]))
    st = np.flatnonzero(d == 1)
    en = np.flatnonzero(d == -1)
    slen = en - st
    ident = np.zeros(m, bool)
    cls = np.full(m, -1, np.int8)  # 0 guid, 1 lowercase hex, 2 other
    counts = {"guid": [0, 0], "hexlo": [0, 0], "other": [0, 0]}
    for a, e in zip(st[(slen >= 33) & (slen <= 64)].tolist(), en[(slen >= 33) & (slen <= 64)].tolist()):
        bs = set(text[off[a:e]].tolist())
        if bs <= HEX_UP and ord("-") in bs:
            c = 0; k = "guid"
        elif bs <= HEX_LO and not bs <= DIG:
            c = 1; k = "hexlo"
        else:
            c = 2; k = "other"
        ident[a:e] = True
        cls[a:e] = c
        counts[k][0] += 1
        counts[k][1] += e - a
    # L runs
    chg = np.flatnonzero(np.diff(L.astype(np.int16))) + 1
    rs = np.concatenate([[0], chg])
    re = np.concatenate([chg, [n]])
    rlen = re - rs
    run_of = np.repeat(np.arange(len(rs)), rlen)
    rl_of_row = rlen[run_of]
    irows = S[ident]
    irl = rl_of_row[irows]
    hist_rl = np.bincount(np.minimum(irl, 17), minlength=18)
    # runs touched by identifier rows, and runs fully identifier
    iruns = np.unique(run_of[irows])
    row_is_ident = np.zeros(n, bool)
    row_is_ident[irows] = True
    full = np.array([row_is_ident[rs[r]:re[r]].all() for r in iruns.tolist()]) if len(iruns) else np.zeros(0, bool)
    # MTF/RLE2 symbols: attribute each symbol to the run of its first position
    sym_of_pos = mtf_decode_cover(np.asarray(B.syms), L)
    nsym_total = len(B.syms) - 1  # minus EOB
    # symbols per run: a run of length w = one rank symbol + digits of the zero run (w-1 extra), but a run can
    # also be split across a rank symbol boundary only at its first position; count symbols by position range
    first_sym = sym_of_pos[rs]
    nxt = np.concatenate([first_sym[1:], [nsym_total]])
    syms_per_run = nxt - first_sym
    isyms = int(syms_per_run[iruns].sum())
    # F bucket of identifier rows
    cnt = np.bincount(L, minlength=256)
    C = np.concatenate([[0], np.cumsum(cnt)[:-1]])
    Fb = np.searchsorted(C, irows, side="right") - 1
    Lb = L[irows]
    return dict(
        block=f"{b[0]}-b{b[1]}", n=n, m=m, lit=int(lit.sum()), ident=int(ident.sum()),
        classes=counts, runs_total=int(len(rs)), thin_runs=int((rlen <= 16).sum()),
        ident_runs=int(len(iruns)), ident_runs_full=int(full.sum()),
        ident_rl_hist=hist_rl.tolist(), syms_total=int(nsym_total), ident_syms=isyms,
        streak_len_hist=np.bincount(np.minimum(slen, 80), minlength=81).tolist(),
        ident_F=np.bincount(Fb, minlength=256).tolist(), ident_L=np.bincount(Lb, minlength=256).tolist(),
    )


def main():
    rows = []
    for b in blocks():
        r = census(b)
        rows.append(r)
        h = r["ident_rl_hist"]
        print(f"{r['block']:9s} n {r['n']} m {r['m']} ident {r['ident']} ({r['ident']/r['m']:.4f} m) "
              f"guid {r['classes']['guid'][1]} hexlo {r['classes']['hexlo'][1]} other {r['classes']['other'][1]} "
              f"rl1 {h[1]/max(1,r['ident']):.4f} runs {r['ident_runs']}/{r['runs_total']} full {r['ident_runs_full']} "
              f"syms {r['ident_syms']}/{r['syms_total']}")
    for tag in ("x1", "dev"):
        R = [r for r in rows if r["block"].startswith(tag)]
        m = sum(r["m"] for r in R); idn = sum(r["ident"] for r in R)
        rl1 = sum(r["ident_rl_hist"][1] for r in R)
        runs = sum(r["ident_runs"] for r in R); rt = sum(r["runs_total"] for r in R)
        sy = sum(r["ident_syms"] for r in R); st = sum(r["syms_total"] for r in R)
        print(f"{tag}: ident {idn}/{m} = {idn/m:.4f} m; rl1 share {rl1/idn:.4f}; runs {runs}/{rt} = {runs/rt:.4f}; "
              f"syms {sy}/{st} = {sy/st:.4f}; runs per ident visit {runs/idn:.4f}; syms per visit {sy/idn:.4f}")
    if "--json" in sys.argv:
        Path(sys.argv[sys.argv.index("--json") + 1]).write_text(json.dumps(rows) + "\n")


if __name__ == "__main__":
    main()
