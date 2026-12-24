"""R6 mtf-window: pool mw_counts.py output over blocks (weights = the population each fraction is over).

usage: python3 mw_agg.py counts8.jsonl
"""
import json
import sys

rows = [json.loads(l) for l in open(sys.argv[1])]
ids = [r['block'] for r in rows]
W = ['0', '1', '2', '4', '8', '16', '32', '64', '128', '256', '1024', '4096', '16384']


def pool(key, wkey):
    tot = sum(r[wkey] for r in rows)
    return {w: sum(r[key][w] * r[wkey] for r in rows) / tot for w in W}


def show(title, d):
    print(f'{title:44s} ' + ' '.join(f'{w}:{d[w]:.4%}' for w in W))


print('blocks', ids)
S = lambda k: sum(r[k] for r in rows)  # noqa: E731
print(f"n {S('n')} runs {S('runs')} records {S('records')} m {S('m')} literal_rows {S('literal_rows')} "
      f"strips(max thick runs) {S('strips_maximal_thick_runs')} open_steps {S('open_steps')} open_bands {S('open_bands')} "
      f"final_nodes {S('open_final_nodes')} maximal_bands {S('maximal_bands')}")
print('exactness: MTF law checked', S('mtf_law_checked'), 'bad', S('mtf_law_bad'),
      '| W0 f_s==lf all', all(r['W0_f_eq_lf_runs'] for r in rows),
      '| W0 I-rank by per-byte counters all', all(r['W0_I_eq'] for r in rows),
      '| LF(R) F-order all', all(r['W0_LF_R_Forder'] for r in rows),
      '| replay bands == oracle Psi_R all', all(r['open_bands_eq_oracle'] for r in rows),
      '| return length 1 == literal all', all(r['retlen_eq1_eq_literal'] for r in rows))
print('rA_id class changes in D order (bucket boundaries only):', S('rAid_class_changes_D'), 'rows', S('rAid_rows'))
print()
print('Fraction of decisions whose deciding content lies within W maximal runs (|run index difference| <= W):')
for r in rows:
    r['_lit_m'] = r['m']
    r['_strips'] = r['strips_maximal_thick_runs']
    r['_nonlit'] = r['m'] - r['literal_rows']
    r['_olit'] = r['BAND_open_literal']
show('LIT  literal(x): run of psi(x) [rows of R]', pool('LIT_run_dist_frac_le', '_lit_m'))
show('LIT  identifier-class literal rows', pool('LIT_rAid_run_dist_frac_le', 'LIT_rAid_literal_rows'))
show('PIDX run holding f_s [strips]', pool('PIDX_run_dist_frac_le', '_strips'))
show('PATH whole return path [rows of R]', pool('PATH_maxdist_frac_le', '_lit_m'))
show('PATH non-literal rows only', pool('PATH_nonliteral_maxdist_frac_le', '_nonlit'))
show('BAND Open sealed bands [bands]', pool('BAND_open_local_frac_le', 'open_bands'))
show('BAND Open sealed, literal bands [bands]', pool('BAND_open_literal_local_frac_le', '_olit'))
show('BAND Open sealed, rows in local bands [rows]', pool('BAND_open_local_rows_frac_le', 'm'))
show('BAND Open steps of all-local nodes [steps]', pool('BAND_open_local_steps_frac_le', 'open_steps'))
show('BAND maximal bands [bands]', pool('BAND_maximal_local_frac_le', 'maximal_bands'))
show('BAND maximal, rows in local bands [rows]', pool('BAND_maximal_local_rows_frac_le', 'm'))
print()
fut = sum(r['LIT_future_frac'] * r['m'] for r in rows) / S('m')
pfut = sum(r['PIDX_future_frac'] * r['strips_maximal_thick_runs'] for r in rows) / S('strips_maximal_thick_runs')
print(f'LIT future share (psi(x) in a later run than x): {fut:.4f}; PIDX future share: {pfut:.4f}')
keys = ['prev1(-1)', 'cur_or_next(0)', 'within+-1', 'within+-2', 'within+-4', 'within+-16']
print('LIT same-byte run offset (psi(x)\'s run among byte-F[x] runs, relative to x):',
      {k: round(sum(r['LIT_samebyte_run_off_frac'][k] * r['m'] for r in rows) / S('m'), 5) for k in keys})
for q in ['LIT_run_dist_q', 'LIT_samebyte_run_off_q', 'PIDX_run_dist_q', 'PATH_maxdist_q']:
    print(q, 'median per block', [round(r[q]['med']) for r in rows], 'runs per block', [r['runs'] for r in rows])
print()
print('Open replay step classes: empty o empty', S('open_steps_empty_empty'), f"({S('open_steps_empty_empty') / S('open_steps'):.4f})",
      '| one empty', S('open_steps_one_empty'), f"({S('open_steps_one_empty') / S('open_steps'):.4f})", '| steps', S('open_steps'))
print('maximal-band breaks', S('maximal_breaks_total'), 'of which at F-bucket changes (window 0)', S('maximal_breaks_at_bucket_change'))
print('D-consecutive pairs in one F bucket', S('pairs_same_bucket'),
      '| both literal', S('pairs_same_bucket_both_literal'), 'breaks', S('breaks_same_bucket_both_literal'),
      '| both literal and row-adjacent', S('pairs_same_bucket_both_literal_adjacent'), 'breaks',
      S('breaks_same_bucket_both_literal_adjacent'),
      '| mixed literal/non-literal', S('pairs_same_bucket_mixed_literal'), 'breaks', S('breaks_same_bucket_mixed_literal'))
