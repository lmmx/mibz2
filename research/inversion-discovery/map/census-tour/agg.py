import json, sys
import numpy as np
rs = [json.loads(l) for l in open(sys.argv[1])]
S = lambda f: sum(f(r) for r in rs)
n = S(lambda r: r['n']); m = S(lambda r: r['m'])
print('blocks', len(rs), 'n', n, 'm', m, 'n/m', round(n/m,3))
v = {k: S(lambda r: r['visits'][k]) for k in rs[0]['visits']}
print('visits', v, {k: round(v[k]/m,4) for k in ['literal','inline','long']}, {k: round(v[k]/n,4) for k in ['bytes_literal','bytes_inline','bytes_long']})
print('pairs', S(lambda r: r['pairs']), 'twin_breaks_ours', S(lambda r: r['twin_breaks_ours']), 'census_conv', S(lambda r: r['twin_breaks_census_conv']))
bc = {k: S(lambda r: r['breaks_by_cause'][k]) for k in rs[0]['breaks_by_cause']}
print('breaks_by_cause', bc)
print('maximal_bands', S(lambda r: r['maximal_bands']), 'literal maximal bands', S(lambda r: r['band_literal']))
print('P1', S(lambda r: r['pieces_P1']))
ks = list(rs[0]['P_k'].keys())
print('P_k', {k: S(lambda r: r['P_k'][k]) for k in ks})
print('P_k/m', {k: round(S(lambda r: r['P_k'][k])/m,4) for k in ks})
print('P_k_out', {k: S(lambda r: r['P_k_out'][k]) for k in ks})
for k in ks:
    a = {f: S(lambda r: r['aligned_nonfirst'][k][f]) for f in rs[0]['aligned_nonfirst'][k]}
    print('aligned k', k, a, 'nonfirst/aligned', round(a['nonfirst']/a['aligned_steps'],4), 'visits frac', round(a['nonfirst_visits']/m,4), 'bytes frac', round(a['nonfirst_bytes']/n,4))
print('literal streaks count', S(lambda r: r['literal_streaks']['count']), 'mean', round(v['literal']/S(lambda r: r['literal_streaks']['count']),3))
h = np.sum([r['literal_streak_hist_log2'] for r in rs], axis=0); print('streak log2 hist', h.tolist())
g = {s: S(lambda r: r['literal_in_streak_ge'][s]) for s in rs[0]['literal_in_streak_ge']}
print('literal visits in streaks >= s', g, {s: round(g[s]/v['literal'],4) for s in g})
print('streak max', max(r['literal_streaks']['max'] for r in rs))
print('nonliteral streaks count', S(lambda r: r['nonliteral_streaks']['count']), 'mean', round((m - v['literal'])/S(lambda r: r['nonliteral_streaks']['count']),3))
lh = np.sum([r['len_hist_1_64_65plus'] for r in rs], axis=0)
print('len hist 1..16', lh[:16].tolist(), '17..32', lh[16:32].sum(), '33..64', lh[32:64].sum(), '65+', lh[64])
print('adjacent literal pairs same F bucket (R-order)', S(lambda r: r['adjacent_literal_pairs_same_Fbucket_Rorder']), 'consecutive literal pairs in bucket', S(lambda r: r['literal_bucket_consecutive_pairs']), 'descents', S(lambda r: r['literal_bucket_descents']), 'step+1', S(lambda r: r['literal_bucket_step_plus1']))
print('distinct words sum', S(lambda r: r['distinct_words']))
print('same band consecutive in tour', S(lambda r: r['tour_same_band_consecutive']))
for d in rs[0]['cotravel']:
    c = lambda f: S(lambda r: r['cotravel'][d][f])
    print('cotravel d', d, 'step frac', round(c(lambda x: 0) if False else S(lambda r: r['cotravel'][d]['step_frac']*r['m'])/m,4),
          'runs', S(lambda r: r['cotravel'][d]['runs']),
          'mean run visits', round(S(lambda r: r['cotravel'][d]['step_frac']*r['m'])/max(1,S(lambda r: r['cotravel'][d]['runs'])),3),
          'mean run bytes', round(S(lambda r: r['cotravel'][d]['run_bytes'].get('mean',0)*r['cotravel'][d]['runs'])/max(1,S(lambda r: r['cotravel'][d]['runs'])),2),
          'mean co visits/step', round(S(lambda r: r['cotravel'][d]['mean_co_visits']*r['m'])/m,4),
          'mean co bytes/step', round(S(lambda r: r['cotravel'][d]['mean_co_bytes']*r['m'])/m,3),
          'visits in runs>=2', S(lambda r: r['cotravel'][d]['visits_in_runs_ge2']), '>=4', S(lambda r: r['cotravel'][d]['visits_in_runs_ge4']), '>=8', S(lambda r: r['cotravel'][d]['visits_in_runs_ge8']),
          'max run', max(r['cotravel'][d]['run_len'].get('max',0) for r in rs),
          'lcp>=word frac', round(S(lambda r: r['cotravel'][d]['lcp_bytes']['frac_ge_word']*r['m'])/m,4),
          'lcp>=64', round(S(lambda r: r['cotravel'][d]['lcp_bytes']['frac_ge_64']*r['m'])/m,4), 'lcp>=256', round(S(lambda r: r['cotravel'][d]['lcp_bytes']['frac_ge_256']*r['m'])/m,4))
if 'lz77' in rs[0]:
    for name in rs[0]['lz77']:
        z = S(lambda r: r['lz77'][name]['phrases'])
        print('lz77', name, 'phrases', z, 'visits/phrase', round(m/z,3), 'bytes/phrase', round(n/z,2))
    print('text phrase starts at visit start', S(lambda r: r['lz77']['text']['phrase_starts_at_visit_start']), 'of', S(lambda r: r['lz77']['text']['phrases']), 'visits with a phrase start', S(lambda r: r['lz77']['text']['visits_with_phrase_start']))
    for name in ['word','band','piece']:
        print('lz77', name, 'literal phrases', S(lambda r: r['lz77'][name]['literal_phrases']))
