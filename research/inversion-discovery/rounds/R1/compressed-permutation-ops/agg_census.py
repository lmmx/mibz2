"""aggregate runs_census.py JSONL: totals and ratios (C233). usage: python3 agg_census.py FILE"""
import sys, json
rows = [json.loads(l) for l in open(sys.argv[1])]
S = lambda k: sum(r[k] for r in rows)
n, r, m = S('n'), S('r'), S('m')
print(f"blocks {len(rows)}  n {n:,}  r {r:,}  m {m:,}  n/r {n/r:.3f}  m/r {m/r:.3f}")
def line(k, unit):
    v = S(k); u = dict(n=n, r=r, m=m)[unit]
    print(f"  {k:26s} {v:>14,}  = {v/u:.4f} {unit}")
for k, u in [('LF_strict','r'),('LF_asc','r'),('psi_strict','r'),('psi_asc','r'),('sigma','r'),
             ('isa_asc','n'),('isa_strict','n'),('isa_arith','n'),('sa_asc','n'),('sa_strict','n'),
             ('tR_asc','m'),('tR_strict','m'),('tR_arith','m'),
             ('psiR_asc','m'),('psiR_strict','m'),('P1','m'),('word_breaks','m'),('psiR_desc_in_equal_word','m'),
             ('tourR_asc','m'),('tourR_strict','m'),('tourR_arith','m'),
             ('Q_asc','m'),('Q_strict','m'),('Qinv_strict','m'),('G_asc','m'),('G_strict','m'),
             ('LFH_asc','r'),('LFH_strict','r'),('psiH_asc','r'),('psiH_strict','r'),('tauH_asc','r'),('tauH_strict','r'),
             ('J_eq1','r'),('LFhead_is_head','r'),('thin_runs','r'),('thin_runs_w_ge2','r'),('thin_nonhead_rows','m'),
             ('width1_runs','r'),('boundary_rows','r')]:
    line(k, u)
print("  J_mean (per block mean of n/r-weighted) ", round(sum(r_['J_mean']*r_['r'] for r_ in rows)/r, 3))
print("  max psiR_asc per block", max(x['psiR_asc'] for x in rows), " max G_strict", max(x['G_strict'] for x in rows),
      " max Q_asc", max(x['Q_asc'] for x in rows), " max psi_asc", max(x['psi_asc'] for x in rows))
print("  per-block psiR_asc/m range", round(min(x['psiR_asc']/x['m'] for x in rows),4), round(max(x['psiR_asc']/x['m'] for x in rows),4))
print("  per-block isa_asc/n range", round(min(x['isa_asc']/x['n'] for x in rows),4), round(max(x['isa_asc']/x['n'] for x in rows),4))
print("  per-block tourR_asc/m range", round(min(x['tourR_asc']/x['m'] for x in rows),4), round(max(x['tourR_asc']/x['m'] for x in rows),4))
print("  blocks with psiR_desc_in_equal_word > 0:", sum(x['psiR_desc_in_equal_word']>0 for x in rows))
print("  blocks with isa_strict < n:", sum(x['isa_strict']<x['n'] for x in rows), " total +1 steps in isa:", sum(x['n']-x['isa_strict'] for x in rows))
