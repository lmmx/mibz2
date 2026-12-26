"""ag-reconcile/algebraic-reductions: piece-level event count of the two-level parse S1 -> S2 (TRAIN only).

The checkpoint's 'two-level lower bound' is E_fwd(S1) + V1, where V1 counts S1-ROWS: a row-level count for the second
level. A forward induction of Psi_{S2} from Psi_{S1} processes intervals of X1-ranks, exactly as the first level
processes intervals of rows. This script counts that second level's forward cells:

  coordinates  : X1-ranks (X1 = rows with L in S1, plus p), Psi_{S1} given as label pieces (maximal runs of
                 consecutive X1-ranks with consecutive images and the same word);
  start        : maximal runs of consecutive X1-ranks of X2 elements (X2 = rows with L == ',' plus p);
  step         : split each active interval at label-piece boundaries, map through the piece; a cell terminates iff
                 its image lies in X2 (the word's last byte is ',' -- constant on a label piece -- or the image is p,
                 which is split off);
  E2           : number of cells over all depths (the level-2 analogue of E_fwd).

Checks: every X1 element is visited exactly once over all depths (sum of cell widths == V1), and the cells that
terminate cover exactly V2 elements. usage: python3 two_level_cells.py UC_DATA ID[,ID...]
"""
import json
import pathlib
import sys

import numpy as np

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent / "ckpt"))
import analyze_spi as A  # noqa: E402  (the checkpoint's own oracle, unmodified copy)


def level2(n, p, L, T, lf, psi, s1, s2):
    o1 = A.exact_spi_oracle(n, p, L, T, lf, psi, s1)
    V1 = o1["V"]
    nxt = o1["next_x"]
    wid = o1["wid_of"]
    words = {v: k for k, v in o1["words"].items()}
    last = np.array([words[int(w)][-1] for w in wid], dtype=np.int64)
    xr1 = o1["xr"]  # rows of X1 in rank order
    in_x2 = np.isin(L[xr1], list(s2))
    p_rank = int(np.flatnonzero(xr1 == p)[0])
    in_x2[p_rank] = True
    V2 = int(in_x2.sum())
    # label pieces of Psi_{S1}
    brk = np.ones(V1, dtype=bool)
    brk[1:] = (nxt[1:] != nxt[:-1] + 1) | (wid[1:] != wid[:-1])
    pst = np.flatnonzero(brk)
    pen = np.append(pst[1:], V1)
    pterm = np.isin(last[pst], list(s2))  # image in X2 for the whole piece (word ends with ',')
    # start intervals: maximal runs of consecutive X1-ranks in X2
    x2r = np.flatnonzero(in_x2)
    cuts = np.flatnonzero(np.diff(x2r) != 1) + 1
    starts = np.concatenate([[0], cuts])
    ends = np.concatenate([cuts, [len(x2r)]])
    active = [(int(x2r[a]), int(x2r[b - 1]) + 1) for a, b in zip(starts, ends)]
    cells = visited = terminated = 0
    depth = 0
    while active:
        nxt_active = []
        for a, b in active:
            i = int(np.searchsorted(pst, a, side="right")) - 1
            cur = a
            while cur < b:
                hi = min(b, int(pen[i]))
                ia = int(nxt[int(pst[i])] + (cur - int(pst[i])))
                ib = ia + (hi - cur)
                # split off p's image (p is in X2 but its X1 predecessor's label need not end with ',')
                subs = [(cur, hi, ia, ib)]
                if not pterm[i] and ia <= p_rank < ib:
                    subs = []
                    if ia < p_rank:
                        subs.append((cur, cur + (p_rank - ia), ia, p_rank))
                    subs.append((cur + (p_rank - ia), cur + (p_rank - ia) + 1, p_rank, p_rank + 1))
                    if p_rank + 1 < ib:
                        subs.append((cur + (p_rank + 1 - ia), hi, p_rank + 1, ib))
                for sa, sb, ja, jb in subs:
                    cells += 1
                    visited += sb - sa
                    if pterm[i] or ja == p_rank:
                        terminated += sb - sa
                    else:
                        nxt_active.append((ja, jb))
                cur = hi
                i += 1
        active = nxt_active
        depth += 1
        assert depth <= V1 + 2, "non-terminating level-2 walk"
    return dict(V1=V1, V2=V2, P1_label=len(pst), E2_cells=cells, visited=visited, terminated=terminated,
                depth_max=depth)


def main():
    data = pathlib.Path(sys.argv[1])
    ids = [int(x) for x in sys.argv[2].split(",")]
    s2 = {ord(",")}
    s1 = {ord(c) for c in ',:"{}[]'}
    tot = dict(r=0, E1_s1=0, E1_s2=0, E2=0, V1=0, V2=0, P1=0)
    for bid in ids:
        assert bid < 117
        n, p, L, T, row = A.load_block(data, "x1", bid)
        st, ln, by, C, lfst, lf, psi = A.compute_lf_psi_runs(L)
        r = len(st)
        f1 = A.forward_stats_and_boundaries(n, p, L, st, ln, by, C, lfst, lf, psi, s1)
        f2 = A.forward_stats_and_boundaries(n, p, L, st, ln, by, C, lfst, lf, psi, s2)
        l2 = level2(n, p, L, T, lf, psi, s1, s2)
        assert l2["visited"] == l2["V1"] and l2["terminated"] == l2["V2"], l2
        rec = dict(id=bid, r=r, E_fwd_S1=f1["n_cells_fwd"], E_fwd_S2=f2["n_cells_fwd"], **l2)
        print(json.dumps(rec), flush=True)
        tot["r"] += r
        tot["E1_s1"] += f1["n_cells_fwd"]
        tot["E1_s2"] += f2["n_cells_fwd"]
        tot["E2"] += l2["E2_cells"]
        tot["V1"] += l2["V1"]
        tot["V2"] += l2["V2"]
        tot["P1"] += l2["P1_label"]
    r = tot["r"]
    print(json.dumps({
        "blocks": len(ids), "r": r,
        "E_fwd_S1_over_r": tot["E1_s1"] / r, "E2_cells_over_r": tot["E2"] / r,
        "two_level_forward_events_over_r": (tot["E1_s1"] + tot["E2"]) / r,
        "one_level_E_fwd_comma_over_r": tot["E1_s2"] / r,
        "checkpoint_lb_E_fwd_S1_plus_V1_over_r": (tot["E1_s1"] + tot["V1"]) / r,
        "V1_over_r": tot["V1"] / r, "P1_label_over_r": tot["P1"] / r,
    }))


if __name__ == "__main__":
    main()
