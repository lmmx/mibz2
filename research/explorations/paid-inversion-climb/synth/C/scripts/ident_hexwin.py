#!/usr/bin/env python3
"""ident_hexwin.py (cell identifiers, INV1): census of rank-certified symbol windows for a 16-entry recency head.

For each capture block: the MTF/RLE2 symbol stream (B.syms; 0 RUNA, 1 RUNB, s >= 2 a literal of MTF rank s-1,
the last symbol EOB). A window of W consecutive symbols (aligned at multiples of W, as the shipped walk's
64-symbol lit/one words are) is *certified* when every symbol in it is < 17, i.e. every literal in it has
MTF rank <= 15, so the literal's move touches only list entries 0..15 (exactness: the move of rank r < 16 is
a permutation of entries 0..r and leaves entries >= 16 unchanged; checked exhaustively in --check).

Reports, per W: certified share of windows and of literals, gate transitions (outcome changes between
consecutive windows: a lower bound on gate mispredicts for any predictor that follows the last outcome, and
the count we charge), literals inside identifier rows (ident_census definition) that fall in certified windows.

Usage: python3 ident_hexwin.py [--check] [--json out.json]
"""
import itertools
import json
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[2] / "captures"))
sys.path.insert(0, str(HERE))
from load import blocks, load  # noqa: E402

WS = (4, 8, 16, 32, 64, 128)


def check_move_exact():
    """Exhaustive: for every rank r in 0..15 and a 32-entry list, MTF-moving rank r equals applying the 16-lane
    shuffle M_r to entries 0..15 and leaving 16..31 alone (content-independent: tested on the identity list
    and on 2,000 random lists)."""
    rng = np.random.default_rng(1)
    lists = [list(range(32))] + [list(rng.permutation(256)[:32]) for _ in range(2000)]
    for r in range(16):
        M = [r] + [i for i in range(16) if i != r]  # pshufb control: out[i] = in[M[i]]
        for lst in lists:
            ref = [lst[r]] + lst[:r] + lst[r + 1:]
            got = [lst[M[i]] for i in range(16)] + lst[16:]
            if ref != got:
                return False
    return True


def ident_literal_mask(B):
    """Boolean per symbol: the symbol is a literal emitting an identifier row (ident_census definition)."""
    from ident_census import mtf_decode_cover  # noqa: E402
    L = np.asarray(B.L)
    S = np.asarray(B.S).astype(np.int64)
    wlen = np.asarray(B.wlen)
    off = np.asarray(B.off).astype(np.int64)
    m = len(S)
    lit = wlen == 1
    d = np.diff(np.concatenate([[0], lit.astype(np.int8), [0]]))
    st = np.flatnonzero(d == 1)
    en = np.flatnonzero(d == -1)
    sl = en - st
    ident = np.zeros(m, bool)
    for a, e in zip(st[(sl >= 33) & (sl <= 64)].tolist(), en[(sl >= 33) & (sl <= 64)].tolist()):
        ident[a:e] = True
    sym_of_pos = mtf_decode_cover(np.asarray(B.syms), L)
    rows = S[ident]
    mask = np.zeros(len(B.syms), bool)
    mask[sym_of_pos[rows]] = True
    return mask


def block_stats(b):
    B = load(b)
    s = np.asarray(B.syms).astype(np.int64)[:-1]  # drop EOB
    islit = s >= 2
    idl = ident_literal_mask(B)[:-1] & islit
    out = {"block": f"{b[0]}-b{b[1]}", "syms": int(len(s)), "lits": int(islit.sum()), "ident_lits": int(idl.sum()),
           "rank_lt16": int(((s >= 2) & (s < 17)).sum())}
    for W in WS:
        nw = (len(s) + W - 1) // W
        pad = np.zeros(nw * W, np.int64)
        pad[:len(s)] = s
        win = pad.reshape(nw, W)
        cert = (win < 17).all(axis=1)
        pure = ((win >= 2) & (win < 17)).all(axis=1)   # also digit-free: every symbol a rank<=15 literal (run 1)
        litw = np.zeros(nw * W, bool)
        litw[:len(s)] = islit
        idw = np.zeros(nw * W, bool)
        idw[:len(s)] = idl
        lit_per = litw.reshape(nw, W).sum(axis=1)
        id_per = idw.reshape(nw, W).sum(axis=1)
        trans = int((cert[1:] != cert[:-1]).sum())
        ptrans = int((pure[1:] != pure[:-1]).sum())
        out[f"W{W}"] = dict(windows=int(nw), cert_windows=int(cert.sum()), cert_lits=int(lit_per[cert].sum()),
                            cert_ident_lits=int(id_per[cert].sum()), transitions=trans,
                            pure_lits=int(lit_per[pure].sum()), pure_transitions=ptrans)
    return out


def main():
    if "--check" in sys.argv:
        print("PROVED 16-entry move exact for r < 16:", check_move_exact())
    rows = [block_stats(b) for b in blocks()]
    for r in rows:
        print(r["block"], "lits", r["lits"], "rank<16", f"{r['rank_lt16']/r['lits']:.4f}", "ident",
              f"{r['ident_lits']/r['lits']:.4f}",
              " ".join(f"W{W}:{r[f'W{W}']['cert_lits']/r['lits']:.3f}/t{r[f'W{W}']['transitions']}" for W in WS))
    for tag in ("x1", "dev"):
        R = [r for r in rows if r["block"].startswith(tag)]
        lits = sum(r["lits"] for r in R)
        idl = sum(r["ident_lits"] for r in R)
        lt16 = sum(r["rank_lt16"] for r in R)
        print(f"{tag}: literals {lits}, rank<16 {lt16/lits:.4f}, identifier literals {idl/lits:.4f}")
        for W in WS:
            cl = sum(r[f"W{W}"]["cert_lits"] for r in R)
            ci = sum(r[f"W{W}"]["cert_ident_lits"] for r in R)
            tr = sum(r[f"W{W}"]["transitions"] for r in R)
            nw = sum(r[f"W{W}"]["windows"] for r in R)
            cw = sum(r[f"W{W}"]["cert_windows"] for r in R)
            print(f"  W{W:<3d} certified windows {cw/nw:.4f}; literals in certified windows f = {cl/lits:.4f}; "
                  f"of identifier literals {ci/max(1,idl):.4f}; transitions per literal {tr/lits:.4f} "
                  f"(per certified literal {tr/max(1,cl):.4f})")
            pl = sum(r[f"W{W}"]["pure_lits"] for r in R)
            pt = sum(r[f"W{W}"]["pure_transitions"] for r in R)
            print(f"        digit-free certified (all symbols 2..16): literals {pl/lits:.4f}; transitions per literal {pt/lits:.4f}")
    if "--json" in sys.argv:
        Path(sys.argv[sys.argv.index("--json") + 1]).write_text(json.dumps(rows) + "\n")


if __name__ == "__main__":
    main()
