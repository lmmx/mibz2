"""Totals and the frozen verdict (README section 5) from fibres' census TSVs.

python3 -I summarise.py heldout.tsv [train.tsv]
"""
import csv
import sys

KEYS = ['V0', 'V', 'Delta', 'S', 'groups', 'W', 'W_guid', 'rows', 'subpieces', 'passes',
        'lines8', 'streamed8', 'jumps8', 'guid_jumps8', 'lines4', 'streamed4', 'jumps4', 'guid_jumps4']


def totals(path):
    out = {}
    with open(path) as f:
        for row in csv.DictReader(f, delimiter='\t'):
            base = row['base']
            t = out.setdefault(base, {'blocks': 0, 'invalid': 0, 'mismatch': 0, 'max_passes': 0,
                                      'min_ratio': None, 'max_ratio': None, **{k: 0 for k in KEYS}})
            t['blocks'] += 1
            if row['valid'] != '1':
                t['invalid'] += 1
                continue
            t['mismatch'] += int(row['mismatch'])
            for k in KEYS:
                t[k] += int(row[k])
            t['max_passes'] = max(t['max_passes'], int(row['passes']))
            r = int(row['jumps8']) / max(1, int(row['Delta']))
            t['min_ratio'] = r if t['min_ratio'] is None else min(t['min_ratio'], r)
            t['max_ratio'] = r if t['max_ratio'] is None else max(t['max_ratio'], r)
    return out


def verdict(t):
    e, d = t['jumps8'], t['Delta']
    if e <= 0.25 * d:
        return 'STREAMS'
    if e >= 0.6 * d:
        return 'OBSTRUCTION'
    return 'MARGINAL'


for path in sys.argv[1:]:
    print(f'== {path}')
    for base, t in totals(path).items():
        print(f'-- {base}: blocks {t["blocks"]}, invalid {t["invalid"]}, mismatching blocks-or-rows {t["mismatch"]}')
        for k in KEYS:
            print(f'   {k:12s} {t[k]:>14,}')
        print(f'   max passes in a block {t["max_passes"]}')
        d, w, s = t['Delta'], t['W'], t['S']
        print(f'   W/S {w / s:.3f}  W/Delta {w / d:.3f}  rows/W {t["rows"] / w:.2f}  subpieces/W {t["subpieces"] / w:.3f}')
        print(f'   R=8: jumps/W {t["jumps8"] / w:.3f}  streamed/lines {t["streamed8"] / t["lines8"]:.3f}  E/Delta {t["jumps8"] / d:.3f}'
              f'  (per block {t["min_ratio"]:.3f}..{t["max_ratio"]:.3f})')
        print(f'   R=4: jumps/W {t["jumps4"] / w:.3f}  streamed/lines {t["streamed4"] / t["lines4"]:.3f}  E/Delta {t["jumps4"] / d:.3f}')
        if t['W_guid']:
            print(f'   GUID: W {t["W_guid"]:,}  jumps8 {t["guid_jumps8"]:,} ({t["guid_jumps8"] / t["W_guid"]:.3f} per GUID piece)')
        print(f'   frozen rule (R=8, E vs Delta): {verdict(t)}')
