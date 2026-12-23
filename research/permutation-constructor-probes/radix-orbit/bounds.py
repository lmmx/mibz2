"""Conditional prices in CPU ms per x1 pass, never wall times."""
import csv
import json
from pathlib import Path

base = Path('../../cost-map/results')
prices = json.loads((base / 'i9-prices.json').read_text())
p = {k: v['ns_10t'] for k, v in prices['atlas_primitives'].items()}
rows = list(csv.DictReader((base / 'block-costs.tsv').open(), delimiter='\t'))
route = [r for r in csv.DictReader((base / 'all-corpora-blocks.tsv').open(), delimiter='\t')
         if r['corpus'] == 'wikidata']
assert len(rows) == len(route) == 431
for row, r in zip(rows, route):
    assert all(row[k] == r[k] for k in ['block', 'n', 'out_bytes', 'strips'])
    assert not int(row['is_open']) or row['mtf_runs'] == r['records']
    row['maximal'] = r['mtf_runs']
    row.update({k: r[k] for k in ['rows_gt16', 'runs_gt16']})
opened = [r for r in rows if int(r['is_open'])]
assert len(opened) == 233
for k in ['n', 'm', 'mtf_runs', 'strips', 'long_spells', 'bands', 'steps']:
    assert sum(int(r[k]) for r in opened) == prices['counts_x1'][k], k


def price(name, blocks, is_open=True):
    def total(k):
        return sum(int(r[k]) for r in blocks)
    n, runs, maximal = total('n'), total('mtf_runs'), total('maximal')
    print(name, 'blocks', len(blocks), 'n', n, 'priced records', runs, 'r', maximal,
          'r==n', sum(row['n'] == row['maximal'] for row in blocks))
    if not is_open:
        return
    m, s, long = total('m'), total('strips'), total('long_spells')
    deleted = ((runs-s)*p['pass1_thin_run'] + s*p['pass1_thick_strip']
               + total('steps')*p['elim_step_l2_prod'] + total('puts')*p['put_inline_le16']
               + total('put_bytes')*p['put_byte'] + s*p['elim_construct_strip']
               + total('bands')*p['elim_seal_band'] + total('bands_long')*p['elim_seal_long_band']
               + m*p['wire_row'] + total('bands')*p['wire_band']
               + m*p['rand_hop_mlp_open_l2']
               + (m-long)*p['word_copy_le16'] + long*p['word_copy_long_exit'])
    print('pass1-through-spell ms', round(deleted / 1e6, 3),
          'including MTF', round((deleted + runs*p['mtf_run']) / 1e6, 3))
    for count, misses in [(1, n-maximal), (16, total('rows_gt16') - 16*total('runs_gt16'))]:
        print('charts', count, 'min escapes', misses, 'min explicit bytes', 4*misses,
              'break-even ns', round(deleted/misses, 4),
              'L1/L2 ms', *(round(misses*p['rand_hop_mlp_open_'+lev] / 1e6, 3)
                            for lev in ['l1', 'l2']))


price("first", opened[:117])
price("last", opened[117:])
price("all", opened)
price("non-Open", [r for r in rows if not int(r['is_open'])], False)
