#!/usr/bin/env python3
"""Compare my independent recount (recount*.jsonl) with the candidate's per-block cob_cost.py output, field by field;
re-add the candidate's 233-block totals from its own jsonl."""
import glob, json
cand = {}
for f in sorted(glob.glob('/home/user/mibz2/research/inversion-discovery/rounds/R2/cut-orbit-bands/all233.*.jsonl')):
    for l in open(f):
        r = json.loads(l); cand[r['id']] = r
mine = [json.loads(l) for f in ('recount47.jsonl', 'recount14.jsonl') for l in open(f)]
pairs = [('comps', 'n_comp'), ('strips', 'n_strips'), ('rblocks', 'n_rblocks'), ('roots', 'n_roots'),
         ('nested_strips', 'strips_nested'), ('pieces', 'pieces'), ('floors_all', 'floors'), ('bands', 'bands'),
         ('lit', 'bands_literal'), ('short', 'bands_short'), ('long', 'bands_long'), ('multi', 'multi'),
         ('jump', 'jumps'), ('lvl16', 'search_log16_sum'), ('lvl2', 'search_log2_sum'), ('span_gt16', 'search_span_gt16'),
         ('word_bytes', 'band_word_bytes'), ('long_bytes', 'band_word_bytes_long'), ('max_depth', 'max_depth'),
         ('chain_len_max', 'chain_len_max')]
bad = 0
for r in mine:
    c = cand[r['id']]
    for a, bkey in pairs:
        cv = c[bkey]
        if bkey == 'chain_len_max':
            continue  # candidate counts hops (nested strips), mine counts strips in the chain (= hops + 1)
        if r[a] != cv:
            bad += 1; print('MISMATCH', r['id'], a, r[a], bkey, cv)
    if r['search'] != c['searches'] - c['n_roots']:
        bad += 1; print('MISMATCH search', r['id'], r['search'], c['searches'] - c['n_roots'])
    if r['overlay'] != c['strip_span_sum'] + c['root_overlaps']:
        bad += 1; print('MISMATCH overlay', r['id'])
    if r['pushes'] != c['overlaps_multi'] - c['multi']:
        bad += 1; print('MISMATCH pushes', r['id'])
    if r['chain_len_max'] != c['chain_len_max'] + 1:
        print('note chain_len', r['id'], r['chain_len_max'], c['chain_len_max'])
print('blocks compared', len(mine), 'fields', len(pairs) + 2, 'mismatches', bad)
print('all mine exact:', all(r['words_ok'] and r['decode_eq_T'] and r['emitted_in_I_order'] for r in mine))
# candidate totals re-added
S = lambda k: sum(r[k] for r in cand.values())
tot = dict(pieces=S('pieces'), floors=S('floors'), roots=S('n_roots'), searches_nonroot=S('searches') - S('n_roots'),
           jumps=S('jumps'), log16=S('search_log16_sum'), log2=S('search_log2_sum'), gt16=S('search_span_gt16'),
           multi=S('multi'), extra_children=S('overlaps_multi') - S('multi'), overlay=S('strip_span_sum') + S('root_overlaps'),
           bands=S('bands'), lit=S('bands_literal'), short=S('bands_short'), long=S('bands_long'), long_bytes=S('band_word_bytes_long'),
           nested_strips=S('strips_nested'), comps=S('n_comp'), strips=S('n_strips'), word_bytes=S('band_word_bytes'),
           cut_entries=S('strip_span_sum') - S('strips_nested'))
tot['E'] = tot['roots'] + tot['searches_nonroot'] + tot['jumps']
tot['root_plus_search'] = tot['roots'] + tot['searches_nonroot']
tot['floor_overlaps_of_search_pieces'] = tot['searches_nonroot']
print(json.dumps(tot))
json.dump(tot, open('cand_totals_readd.json', 'w'), indent=1)
