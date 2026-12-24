import json, sys
rows = [json.loads(l) for l in open(sys.argv[1])]
bc = {}
for ln in open('/home/user/mibz2/research/cost-map/results/block-costs.tsv').read().splitlines()[1:]:
    c = ln.split('\t'); bc[int(c[0])] = dict(bands=int(c[23]), m=int(c[6]))
bad = [r['id'] for r in rows if r['p10']['bands'] != bc[r['id']]['bands']]
print('blocks', len(rows), 'band mismatches vs block-costs.tsv:', bad)
keys = [k for k in rows[0] if isinstance(rows[0][k], dict)]
tot = {k: {} for k in keys}
for r in rows:
    for k in keys:
        for kk, v in r[k].items():
            if isinstance(v, int):
                tot[k][kk] = tot[k].get(kk, 0) + v
base = tot['p10']['own']; base_ls = tot['p10']['lanesteps']
print(f"sample bands {tot['p10']['bands']:,} m_rows {sum(r['m_rows'] for r in rows):,}  P10 own {base:,} lanesteps {base_ls:,}")
print(f"{'variant':12s} {'own':>9s} {'own/p10':>8s} {'ls/p10ls':>8s} {'fallback':>8s} {'drops/own':>9s} {'pushed':>7s} {'markers':>7s} {'pops/band':>9s} {'maxstk':>6s} {'gen.rst':>7s}")
for k in keys:
    t = tot[k]
    print(f"{k:12s} {t['own']:9,d} {t['own']/base:8.4f} {t['lanesteps']/base_ls:8.4f} {t.get('fallback',0):8,d} "
          f"{t.get('drops',t.get('pushes',0))/t['own']:9.4f} {t.get('pushed',0):7,d} {t.get('markers',0):7,d} {t.get('pops',0)/t['bands']:9.3f} "
          f"{max(r[k].get('maxstack', r[k].get('maxdepth',0)) for r in rows):6d} {t.get('restart_general',0):7,d}")
