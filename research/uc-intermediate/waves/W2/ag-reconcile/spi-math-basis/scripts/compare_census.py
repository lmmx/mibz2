"""Compare a census rerun (blocks subset) against the checkpoint's 117-block census, field by field.
usage: python3 compare_census.py CHECKPOINT_census_train117.json RERUN.json"""
import json, sys
a = {b['ord']: b for b in json.load(open(sys.argv[1]))['blocks']}
b = json.load(open(sys.argv[2]))
diffs = keys = 0
for y in b['blocks']:
    x = a[y['ord']]
    for k in y:
        keys += 1
        if x[k] != y[k]:
            diffs += 1
            print('block', y['ord'], k, x[k], y[k])
print('compared', keys, 'fields on blocks', [y['ord'] for y in b['blocks']], 'against', sys.argv[1], '; diffs', diffs)
s = b['summary']
a2 = json.load(open(sys.argv[1]))['summary']['synthetic_suite']
print('synthetic_suite identical to checkpoint:', a2 == s['synthetic_suite'])
