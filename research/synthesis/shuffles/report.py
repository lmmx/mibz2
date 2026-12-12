from collections import Counter
import csv
a=[{k:int(v) for k,v in r.items()} for r in csv.DictReader(open('fields.csv'))]
old=[r for r in csv.DictReader(open('../placement-against-spelling/data/fields-heldout.tsv'),delimiter='\t') if r['block'].isdigit()]
held=[r for r in a if r['large']>=117]
def show(label,grid):
    tot=Counter()
    for q in grid:
        tot.update(q)
    print(label,len(grid))
    for k in list(a[0])[2:]:
        print(k,tot[k],end='' if k=='dst' else ' ')
    print('\nreverse blocks',sum(q['backward']>0 for q in grid),
          'steps / visit',round((tot['extract']+tot['deposit'])/tot['vs'],3))
show('all',a)
show('large',[r for r in a if r['large']>=0])
show('held',held)
for i,(r,s) in enumerate(zip(held,old,strict=True)):
    for k,l in zip(['n','fields','vs','bands'],['n','fields','V_S','S_intervals']):
        assert r[k]==int(s[l]),(i,k,r[k],s[l])
print('all held-out columns agree')
