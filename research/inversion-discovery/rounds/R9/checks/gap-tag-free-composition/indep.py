#!/usr/bin/env python3
"""Independent check (R9 checks/gap-tag-free-composition). Per block:
 (1) my own d-counts from positions: d_IR = maximal runs of J&R positions (both labels are gaps, so a run of
     consecutive J&R positions is one (I-gap, R-block) cell); d_IS/d_SR/d_SS = runs of constant (top,bot) label
     restricted to the class, computed with my own labelling (strip id = run-split thick component).
 (2) reproduction of the candidate's Open replay + IH on FRESH blocks via its gtf.analyse (asserts LIT=d_IR,
     IH iters = steps - LIT, SS = puts, IH cells == oracle, costs_diff == {}).
 lf/psi used as ANALYSIS oracles only (counting)."""
import sys, json
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/rounds/R9/gap-tag-free-composition')
import blocks as B
import gtf

def mine(b):
    n = b.n
    R = b.open_retained()
    psi = b.psi()
    st, ln, by = b.runs()
    run = np.repeat(np.arange(len(st)), ln)
    th = ~R
    # top label: strip id for thick rows (break on run change or R change), -(R-block id)-1 for retained rows
    brk = np.ones(n, bool); brk[1:] = (R[1:] != R[:-1]) | (th[1:] & (run[1:] != run[:-1]))
    comp = np.cumsum(brk) - 1
    inJ = R[psi]                       # position whose successor row is retained: bottom side is an I-gap
    # bottom label: I-gap id for inJ (maximal J runs), else strip of psi(i)
    jstart = inJ.copy(); jstart[1:] &= ~inJ[:-1]
    jid = np.cumsum(jstart) - 1
    top = comp.astype(np.int64)
    bot = np.where(inJ, -1 - jid, comp[psi]).astype(np.int64)
    new = np.ones(n, bool); new[1:] = (top[1:] != top[:-1]) | (bot[1:] != bot[:-1])
    S_top, S_bot = th, ~inJ
    d = dict(d2=int(new.sum()), dSS=int((new & S_top & S_bot).sum()), dIS=int((new & S_top & ~S_bot).sum()),
             dSR=int((new & ~S_top & S_bot).sum()), dIR=int((new & ~S_top & ~S_bot).sum()))
    lit = inJ & R
    ls_ = lit.copy(); ls_[1:] &= ~lit[:-1]
    d['dIR_runs'] = int(ls_.sum())     # independent: maximal runs of J&R positions
    d['igaps'] = int(jstart.sum()); rs = R.copy(); rs[1:] &= ~R[:-1]; d['rblocks'] = int(rs.sum())
    return d

if __name__ == '__main__':
    for a in sys.argv[1:]:
        i = int(a); b = B.load(i)
        d = mine(b)
        g = gtf.analyse(i)
        chk = dict(id=i, **d,
                   steps=g['open_steps'], SS=g['open_SS'], SS_new=g['open_SS_new'], ST=g['open_ST'], EN=g['open_EN'],
                   LIT=g['open_LIT'], puts_costs=g['puts_costs'], ih_iters=g['ih_iters'],
                   ih_exact=g['ih_cells_equal_oracle'], costs_diff=g['costs_diff'],
                   cand_d2=g['d2'], cand_dSS=g['dSS'])
        chk['ok'] = dict(LIT_eq_dIR=g['open_LIT'] == d['dIR'] == d['dIR_runs'],
                         SS_eq_puts=g['open_SS'] == g['puts_costs'],
                         SSnew_eq_dSS=g['open_SS_new'] == d['dSS'],
                         ih_eq_steps_minus_lit=g['ih_iters'] == g['open_steps'] - g['open_LIT'],
                         d2_match=d['d2'] == g['d2'], d2_sum=d['d2'] == d['dSS'] + d['dIS'] + d['dSR'] + d['dIR'],
                         dIS_eq_STnew=g['open_ST_new'] == d['dIS'], dSR_eq_ENnew=g['open_EN_new'] == d['dSR'])
        print(json.dumps(chk), flush=True)
