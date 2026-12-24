"""Group-aligned parse (optimistic): can a parse chosen FOR sharing beat the LZ77-induced sharing factor?

  python3 greedy.py OUT.jsonl ID [ID ...]

Candidates: the LCP groups of all greedy LZ77 copy phrases >= L0 (as gm.py), with ALL their members.
Greedy: groups in decreasing order of total member visits; inside a group, members in text order; a member
occurrence [sa[x], sa[x]+l) is selected iff it overlaps no already selected occurrence (any group). The first
selected member of a group is its leader (its visits stay: the pre-pass chases it); every later selected member
is a non-leader whose visits are removed. Counts reported per block:
  sel_phrases, sel_groups (groups with >= 2 selected), nonleader_visits (UPPER bound on removable visits:
  post-break link reads, jumps, copies and detection not subtracted), nonleader_bytes.
Oracle analysis only (sa, lcp, isa); the parse itself is a FREE conditional allowance.
"""
import json
import sys

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/map/census-text")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R1/group-motion-lcp")
import blocks as B  # noqa: E402
import ct  # noqa: E402
from gm import group_bounds  # noqa: E402


def run(i, L0s=(16, 64)):
    b = B.load(i)
    n = b.n
    isa = b.isa()
    sa = b.sa.astype(np.int64)
    lcp = b.lcp.astype(np.int64)
    ret = b.open_retained()
    ret_time = ret[isa].astype(np.int64)
    Rc = np.concatenate(([0], np.cumsum(np.concatenate((ret_time, ret_time)))))
    LPF, SRC, DIST = ct.lpf(b.sa, b.lcp)
    st, ln = ct.greedy(LPF)
    copy = LPF[st] > 0
    lv = ct.sparse_table(lcp.astype(np.int32))
    from gm import brk_pairs
    brk, _, _ = brk_pairs(b, isa)
    lvb = ct.sparse_table(brk.astype(np.int64))
    out = {"id": i, "n": n, "m": int(ret.sum())}
    for L0 in L0s:
        sel = np.flatnonzero(copy & (ln >= L0))
        t = st[sel]
        l = ln[sel].astype(np.int64)
        x = isa[t]
        a, bb = group_bounds(lv, x.copy(), l, n)
        key = a * (n + 1) + l
        uk, first = np.unique(key, return_index=True)
        ga, gl, gk = a[first], l[first], (bb - a)[first]
        gid_m = np.repeat(np.arange(len(uk)), gk)
        off_m = np.arange(int(gk.sum())) - np.repeat(np.cumsum(gk) - gk, gk)
        xm = ga[gid_m] + off_m
        lm = gl[gid_m]
        tm = sa[xm]
        vm = Rc[tm + lm] - Rc[tm]
        gv = np.bincount(gid_m, weights=vm)
        order = np.argsort(-gv, kind="stable")
        starts = np.cumsum(gk) - gk
        covered = np.zeros(n + 1, bool)
        sel_ph = 0
        sel_groups = 0
        nl_vis = 0
        nl_rig = 0
        nl_n = 0
        nl_bytes = 0
        lead_vis = 0
        top = (0, 0, 0, "")
        sel_rows_all = []
        for g in order.tolist():
            s0 = starts[g]
            idx = np.arange(s0, s0 + gk[g])
            tt = tm[idx]
            o = np.argsort(tt, kind="stable")
            ll = int(gl[g])
            chosen = 0
            chosen_idx = []
            for j in o.tolist():
                s = int(tt[j])
                e = s + ll
                if e > n or covered[s:e].any():  # linear phrases only; disjoint from earlier selections
                    continue
                covered[s:e] = True
                chosen_idx.append(idx[j])
                chosen += 1
            if chosen:
                sel_ph += chosen
                ci = np.array(sorted(chosen_idx), np.int64)  # member indices; sorted = row order
                vv = vm[ci]
                lead_vis += int(vv[0])          # first selected member in ROW order pays the full chase
                sel_rows_all.append(xm[ci])
                if chosen >= 2:
                    sel_groups += 1
                    rows_ = xm[ci]
                    sp = np.minimum(ct.rmq(lvb, rows_[:-1], rows_[1:] - 1), ll)  # rigid levels vs previous selected
                    t_ = tm[ci[1:]]
                    rig_v = Rc[t_ + sp] - Rc[t_]
                    tot_v = Rc[t_ + ll] - Rc[t_]
                    nl_vis += int(tot_v.sum())
                    nl_rig += int(rig_v.sum())
                    nl_bytes += ll * (chosen - 1)
                    nl_n += chosen - 1
                    if chosen - 1 > top[0]:
                        top = (chosen - 1, ll, int(gk[g]), bytes(b.T[int(t_[0]):int(t_[0]) + min(ll, 60)]).decode('latin-1'))
        out[f"L{L0}"] = {"cand_groups": int(len(uk)), "cand_members": int(gk.sum()), "sel_phrases": sel_ph,
                         "sel_groups_multi": sel_groups, "leader_visits": lead_vis,
                         "nonleader_n": nl_n, "nonleader_visits": nl_vis, "nonleader_rigid_visits": nl_rig,
                         "nonleader_bytes": nl_bytes, "covered_bytes": int(covered[:n].sum()),
                         "top_group": list(top)}
    return out


if __name__ == "__main__":
    with open(sys.argv[1], "a") as f:
        for i in map(int, sys.argv[2:]):
            o = run(i)
            f.write(json.dumps(o) + "\n")
            f.flush()
            print(json.dumps(o), flush=True)
