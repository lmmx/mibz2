"""Open-table identity on the 8 working blocks: analyse(Open R) vs block-costs.tsv (m, bands, bands_long,
long_spells, strips). Also: is Open's band count reproduced by the exact criterion on held-out blocks?"""
import sys, csv, json
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/rounds/R3/adaptive-retained-set')
import arsim as S
costs = {}
with open('/home/user/mibz2/research/cost-map/results/block-costs.tsv') as f:
    for r in csv.DictReader(f, delimiter='\t'):
        costs[int(r['block'])] = r
for i in [int(x) for x in sys.argv[1:]]:
    c = S.Ctx(i)
    a = S.analyse(c, c.open_mask())
    o = costs[i]
    got = dict(m=a['m'], bands=a['bands'], bands_long=a['bands_long'], long_spells=a['long_visits'], strips=a['frags'])
    exp = dict(m=int(o['m']), bands=int(o['bands']), bands_long=int(o['bands_long']), long_spells=int(o['long_spells']), strips=int(o['strips']))
    print(json.dumps(dict(block=i, match={k: got[k] == exp[k] for k in got}, got=got, exp=exp)))
