import csv,collections
T=collections.defaultdict(collections.Counter)
rows=[]
for line in csv.DictReader(open('horizon.tsv'),delimiter='\t'):
 d={k:int(v) for k,v in line.items()}
 p=d.pop('permille')
 T[p].update(d)
 assert d['max']<=d['top32']<=d['top128']<=d['top512']<=d['top2048']<=d['top8192']<=d['n']
 assert d['frags']==d['n']-d['x']+(d['n']==d['x'] or d['n']-d['x']<d['frags'])
 for L in (4,8,16,32,64,256,4096,65536):
    assert (d[f'bytes{L}']>0)==(d['max']>=L)
    assert d[f'bytes{L}']>=L*d[f'pieces{L}']
 if p==1000:rows.append(d)
assert len(rows)==431 and all(d['n']==209706557 and d['bytes']==209700196 for d in T.values())
names='x prefix bytes4 bytes8 bytes16 bytes32 bytes64 bytes256 bytes4096 top32 top128 top512 top2048 top8192'.split()
print('permille fractions_of_raw',*names,'mfrags mlive')
for p,d in sorted(T.items()):
 print(p,'v',*(f'{d[k]/d["n"]:.5f}' for k in names),round(d['frags']/1e6,4),round(d['live']/1e6,4))
print('peak non-singletons per block summed',T[1000]['peak'],'max',max(r['peak'] for r in rows))
print('whole',*(f'{k}={T[1000][k]}' for k in ('simple','one','both','adjacent','bulk','grant_ns','init_ns','join_ns')))
print('permille raw_prefix bytes32 num32 bytes64 num64 bytes256 num256')
for p in T:
 print(p,T[p]['prefix'],*(T[p][f'{k}{l}'] for l in [32,64,256] for k in ('bytes','pieces')))
