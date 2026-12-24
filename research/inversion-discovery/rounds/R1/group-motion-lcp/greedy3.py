"""Group-aligned parse, D-space link-rewrite variant V5-D (../group-motion-lcp.md), priced work counts.

  python3 greedy3.py OUT.jsonl ID [ID ...]

Same selection as greedy2.py. Extra counts per (block, L0), all over taken members of used groups:
  r0_n, r0_V, r0_spell, r0_long : non-leaders with NO retained visit inside their rigid prefix (R = 0): the
                                   pre-pass cannot locate their first visit, so V5-D drops them
  kept_nl                        : non-leaders with R >= 1
  ps_multi                       : piece-steps of multi-member pieces at retained levels (each needs a tail
                                   link read + band-bitmap test to certify the piece to its next retained level)
  splits                         : consecutive taken pairs that break inside the phrase (sp < l)
  lvl0_ret                       : taken members whose start row is retained


Selection (as greedy.py, with one fix): LCP groups of all greedy LZ77 copy phrases >= L0 with ALL their members;
groups in decreasing order of total member visits; inside a group members in text order; a linear occurrence
[s, s+l) is taken iff it overlaps no taken occurrence; a group is kept only if >= 2 occurrences were taken
(otherwise its single occurrence is released). Leader = first taken member in ROW order (pre-pass chases it and
writes its output); the others (non-leaders) copy the leader's bytes and resume by rank arithmetic:
rigid with the previous taken member (row order) for sp = min brk over the pairs between them levels (G4/G6),
afterwards their own piece is moved by one link read per retained level (no spelling).

Exact per-non-leader accounting against Open's cost model (holes.py weights; see greedy2_price.py):
  V        visits of Open inside [s, s+l)
  chase_sv rigid visits minus one (the last rigid visit's link is read: it gives the resume row or the first
           post-break visit of the non-leader's own piece)
  spell_sv V - 1 (the last visit's word crosses the phrase end and is still spelled from its offset)
  long_sv  long spells (> 16 B words) among the visits except the last
Costs: every taken phrase (leader or not) one jump hop + one detection mispredict; every non-leader one word copy
+ per-byte copy. Oracle analysis only; the parse is a FREE conditional allowance.
"""
import json
import sys

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/map/census-text")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R1/group-motion-lcp")
import blocks as B  # noqa: E402
import ct  # noqa: E402
from gm import brk_pairs, group_bounds  # noqa: E402


def run(i, L0s=(16, 64)):
    b = B.load(i)
    n = b.n
    isa = b.isa()
    sa = b.sa.astype(np.int64)
    lcp = b.lcp.astype(np.int64)
    ret = b.open_retained()
    ret_time = ret[isa].astype(np.int64)
    Rc = np.concatenate(([0], np.cumsum(ret_time)))  # visits with time < t, t in [0, n]
    rt = np.flatnonzero(ret_time)  # visit times, sorted
    wl = np.diff(np.append(rt, rt[0] + n))  # Open word length per visit
    longv = wl > 16
    LSc = np.zeros(n + 1, np.int64)
    LSc[1:] = np.cumsum(np.bincount(rt[longv], minlength=n)[:n])
    LPF, SRC, DIST = ct.lpf(b.sa, b.lcp)
    st, ln = ct.greedy(LPF)
    copy = LPF[st] > 0
    lv = ct.sparse_table(lcp.astype(np.int32))
    brk, _, _ = brk_pairs(b, isa)
    lvb = ct.sparse_table(brk.astype(np.int64))
    out = {"id": i, "n": n, "m": int(ret.sum()), "long_spells": int(longv.sum())}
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
        tend = np.minimum(tm + lm, n)
        vm = Rc[tend] - Rc[tm]
        gv = np.bincount(gid_m, weights=vm)
        order = np.argsort(-gv, kind="stable")
        starts = np.cumsum(gk) - gk
        covered = np.zeros(n + 1, bool)
        NL_s, NL_l, NL_sp, LD_s, LD_l = [], [], [], [], []
        PSM, SPL, L0R = [], [], []
        for g in order.tolist():
            if gk[g] < 2:
                continue
            s0 = starts[g]
            idx = np.arange(s0, s0 + gk[g])
            tt = tm[idx]
            o = np.argsort(tt, kind="stable")
            ll = int(gl[g])
            chosen_idx = []
            for j in o.tolist():
                s = int(tt[j])
                e = s + ll
                if e > n or covered[s:e].any():
                    continue
                covered[s:e] = True
                chosen_idx.append(idx[j])
            if len(chosen_idx) == 1:  # release: a lone occurrence saves nothing
                s = int(tm[chosen_idx[0]])
                covered[s:s + ll] = False
                continue
            if not chosen_idx:
                continue
            ci = np.array(sorted(chosen_idx), np.int64)  # row order
            rows_ = xm[ci]
            sp = np.minimum(ct.rmq(lvb, rows_[:-1], rows_[1:] - 1), ll)
            s_nl = tm[ci[1:]]
            lo = np.concatenate(([0], sp[:-1]))
            up = sp > lo
            PSM.append(int(np.where(up, Rc[np.minimum(s_nl + sp, n)] - Rc[np.minimum(s_nl + lo, n)], 0).sum()))
            SPL.append(int((sp < ll).sum()))
            L0R.append(int(ret_time[tm[ci]].sum()))
            LD_s.append(int(tm[ci[0]]))
            LD_l.append(ll)
            NL_s.append(tm[ci[1:]])
            NL_l.append(np.full(len(ci) - 1, ll, np.int64))
            NL_sp.append(sp)
        rec = {"cand_groups": int(len(uk)), "cand_members": int(gk.sum()), "groups_used": len(LD_s)}
        if NL_s:
            s_ = np.concatenate(NL_s)
            l_ = np.concatenate(NL_l)
            sp_ = np.concatenate(NL_sp)
            e_ = s_ + l_
            V = Rc[e_] - Rc[s_]
            has = V > 0
            last = np.where(has, Rc[e_] - 1, 0)
            tlast = rt[last]
            long_last = has & longv[last]
            rig = Rc[s_ + sp_] - Rc[s_]
            r_last = has & (tlast < s_ + sp_)
            r0 = has & (rig == 0)
            rec.update({
                "r0_n": int(r0.sum()), "r0_V": int(V[r0].sum()), "r0_spell": int(np.maximum(V[r0] - 1, 0).sum()),
                "r0_long": int((LSc[e_] - LSc[s_] - long_last)[r0].sum()), "r0_bytes": int(l_[r0].sum()),
                "v0_n": int((~has).sum()), "v0_bytes": int(l_[~has].sum()),
                "kept_nl": int((has & (rig >= 1)).sum()),
                "ps_multi": int(sum(PSM)), "splits": int(sum(SPL)), "lvl0_ret": int(sum(L0R)),
                "nonleaders": int(len(s_)), "nonleader_bytes": int(l_.sum()),
                "V": int(V.sum()), "rigid_visits": int(rig.sum()),
                "chase_sv": int(np.where(has & (rig >= 1), rig - 1, 0).sum()),  # last rigid visit's link is always read
                "chase_sv_old": int((rig - r_last).sum()),
                "spell_sv": int(np.maximum(V - 1, 0).sum()),
                "long_sv": int((LSc[e_] - LSc[s_] - long_last).sum()),
                "long_in": int((LSc[e_] - LSc[s_]).sum()),
                "leaders": len(LD_s), "leader_bytes": int(sum(LD_l)),
                "leader_visits": int(sum(int(Rc[s + l2] - Rc[s]) for s, l2 in zip(LD_s, LD_l))),
                "covered_bytes": int(covered[:n].sum()),
                "nonleader_len_hist": np.histogram(l_, bins=[0, 32, 64, 128, 256, 1024, 1 << 40])[0].tolist(),
            })
        out[f"L{L0}"] = rec
    return out


if __name__ == "__main__":
    args = sys.argv[1:]
    L0s = (16, 64)
    if args[0].startswith("--L0="):
        L0s = tuple(int(v) for v in args[0][5:].split(","))
        args = args[1:]
    with open(args[0], "a") as f:
        for i in map(int, args[1:]):
            o = run(i, L0s)
            f.write(json.dumps(o) + "\n")
            f.flush()
            print(json.dumps(o)[:300], flush=True)
