from collections import defaultdict
import csv,sys
rows=defaultdict(list)
for r in csv.DictReader(open(sys.argv[1])):
    d={k:int(v) for k,v in r.items()}
    rows[d['prior'],d['later']].append(d)
print('longest tables and longest actual code lengths')
for r in rows[0,0]:
    if r['h']>=17: print(*[r[k] for k in ('block','id','bits','h','seen')])
print('past future worst non-ones-worst all-keys-fit unweighted-keys-over16 over8 avg peakstates')
for (p,q),g in rows.items():
    def s(fn):return sum(u['bits']*fn(u) for u in g)/sum(u['bits'] for u in g)
    k=1<<(p+q)
    print(p,q,max(u['rank'] for u in g),max((u['rank'] for u in g if u['hiword']!=k-1),default=0),
          '%.6f %.6f %.6f %.4f'%(s(lambda u:u['rank']<=16),s(lambda u:u['over16'])/k,s(lambda u:u['over8'])/k,s(lambda u:u['total'])/k),
          max(u['peakstates'] for u in g))
for p in range(1,5):
    g=rows[p,0]
    print('after',p,'zeros',max(u['low'] for u in g),'fraction of bits with ranks at most 4 8 12 16',
          *[round(sum(u['bits'] for u in g if u['low']<=a)/sum(u['bits'] for u in g),5) for a in (4,8,12,16)])
