"""V5-D with EXACT locatability (../group-motion-lcp.md): only members whose D-rank is derivable are kept.

  python3 greedy4.py [--L0=64,128,256] OUT.jsonl ID [ID ...]      (price with greedy3_price.py [--opt])

Selection identical to greedy2/greedy3. Locatability recurrence over the taken members of a group in row order
(leader index 0; sp_i = rigid prefix of the pair (i-1, i)):
  f_0 = level of the leader's first visit inside its phrase (its start state is part of the FREE parse A1);
  f_i = first retained level of strand i in [max(f_{i-1}, 1), sp_i) else INF (offset location needs the pred
        located and uniform retention, which holds at levels >= 1); INF is absorbing.
Kept non-leader i (f_i finite): copy starts at its first located visit; V' = visits in [f_i, l), R' = visits in
[f_i, sp_i), chase saved R'-1, spell saved V'-1, long saved = long visits in [f_i, l) minus the last visit;
copied bytes l - f_i. Piece-steps: pair i starts a multi-member piece at retained levels [f_1, sp_1) (i = 1) or
[max(f_i, sp_{i-1}), sp_i) (i >= 2). Splits: kept pairs with sp_i < l. Output field names match greedy3 so that
greedy3_price.py prices it (r0_*/v0_* are zero by construction: those members are simply not kept).
Profit filter (upper bound on the FREE-parse optimum): ub_<mode> = sum over groups of max(0, sum over kept members
of max(0, member profit) - leader cost), in ns; member profit = its saved chase/spell/long value minus its phrase
cost, copied bytes, its piece-steps and its split; untaken members are assumed to keep later members locatable for
free (optimistic). Price with greedy4_price.py.
"""

import json
import sys

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/map/census-text")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R1/group-motion-lcp")
import blocks as B  # noqa: E402

# profit filter prices (ns): (h, spell m-part, long spell, piece-step, split) — see greedy3_price.py
_SMPF, _LGPF = 0.4935 * 60.43e6 / 26_567_581, 0.2665 * 60.43e6 / 1_708_133
_SMDI, _LGDI = 0.4846 * 111.45e6 / 26_567_581, 0.1445 * 111.45e6 / 1_708_133
PRF = {"pf": (1.4331, _SMPF, _LGPF, 1.4331 + 0.67, 3.65 + 2 * 1.4331),
       "direct": (1.6051, _SMDI, _LGDI, 1.6051 + 0.67, 3.65 + 2 * 1.6051),
       "pf_opt": (1.4331, _SMPF, _LGPF, 2 * 0.67, 3.65 + 0.745),
       "direct_opt": (1.6051, _SMDI, _LGDI, 2 * 0.67, 3.65 + 0.745)}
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
    M = len(rt)
    INF = 1 << 60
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
        acc = dict.fromkeys(("kept_nl", "V", "rigid_visits", "chase_sv", "spell_sv", "long_sv", "nonleader_bytes",
                             "ps_multi", "splits", "leaders", "leader_bytes", "leader_visits", "leader_f0_sum")
                            + tuple(p_ + k_ for p_ in ("ub_", "ubn_", "ubg_") for k_ in PRF), 0)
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
            sp = np.minimum(ct.rmq(lvb, rows_[:-1], rows_[1:] - 1), ll).tolist()
            sarr = tm[ci].tolist()
            k0 = int(Rc[sarr[0]])
            f_prev = (int(rt[k0]) - sarr[0]) if k0 < M else INF
            if f_prev >= ll:
                continue
            f0 = f_prev
            got = 0
            gpos = dict.fromkeys(PRF, 0.0)
            gcnt = dict.fromkeys(PRF, 0)
            sp_prev = None
            for i2 in range(1, len(sarr)):
                if f_prev >= INF:
                    break
                si = sarr[i2]
                spi = sp[i2 - 1]
                T = si + max(f_prev, 1)
                k = int(Rc[T]) if T <= n else M
                lvl = (int(rt[k]) - si) if k < M else INF
                if lvl >= spi:
                    break
                fi = lvl
                e = si + ll
                Vp = int(Rc[e] - Rc[si + fi])
                Rp = int(Rc[si + spi] - Rc[si + fi])
                kl = int(Rc[e]) - 1  # last visit inside the phrase (exists: fi is a visit level < ll)
                ll_last = 1 if longv[kl] else 0
                ps_i = 0
                lo_ = fi if i2 == 1 else max(fi, sp_prev)
                if spi > lo_:
                    ps_i = int(Rc[si + spi] - Rc[si + lo_])
                spl_i = 1 if spi < ll else 0
                for key_, (h_, sm_, lg_, cps_, cspl_) in PRF.items():
                    pr = ((Rp - 1) * h_ + (Vp - 1) * sm_ + (int(LSc[e] - LSc[si + fi]) - ll_last) * lg_
                          - (2 * h_ + 3.65 + 1.02 + 1.33 + 0.52) - (ll - fi) * 0.017 - ps_i * cps_ - spl_i * cspl_)
                    if pr > 0:
                        gpos[key_] += pr
                        gcnt[key_] += 1
                acc["kept_nl"] += 1
                acc["V"] += Vp
                acc["rigid_visits"] += Rp
                acc["chase_sv"] += Rp - 1
                acc["spell_sv"] += Vp - 1
                acc["long_sv"] += int(LSc[e] - LSc[si + fi]) - ll_last
                acc["nonleader_bytes"] += ll - fi
                lo = fi if i2 == 1 else max(fi, sp_prev)
                if spi > lo:
                    acc["ps_multi"] += int(Rc[si + spi] - Rc[si + lo])
                if spi < ll:
                    acc["splits"] += 1
                got += 1
                f_prev = fi
                sp_prev = spi
            for key_, (h_, sm_, lg_, cps_, cspl_) in PRF.items():
                gnet = gpos[key_] - ((2 * h_ + 3.65 + 1.02 + 1.33 + 0.52) + 2 * ll * 0.017)
                if gnet > 0:
                    acc["ub_" + key_] += gnet
                    acc["ubn_" + key_] += gcnt[key_]
                    acc["ubg_" + key_] += 1
            if got:
                acc["leaders"] += 1
                acc["leader_bytes"] += ll
                acc["leader_visits"] += int(Rc[sarr[0] + ll] - Rc[sarr[0]])
                acc["leader_f0_sum"] += f0
        rec = {"cand_groups": int(len(uk)), "cand_members": int(gk.sum()), "nonleaders": acc["kept_nl"]}
        rec.update(acc)
        out[f"L{L0}"] = rec
    return out


if __name__ == "__main__":
    args = sys.argv[1:]
    L0s = (64, 128, 256)
    if args[0].startswith("--L0="):
        L0s = tuple(int(v) for v in args[0][5:].split(","))
        args = args[1:]
    with open(args[0], "a") as f:
        for i in map(int, args[1:]):
            o = run(i, L0s)
            f.write(json.dumps(o) + "\n")
            f.flush()
            print(json.dumps(o)[:300], flush=True)
