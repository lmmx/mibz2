import csv,statistics
rows=[{k:float(v) for k,v in r.items()} for r in csv.DictReader(open('blinds.tsv'),delimiter='\t')]
ids={int(r['block']) for r in csv.DictReader(open('alternatives.tsv'),delimiter='\t')}
assert len(ids)==233 and len(rows)==431*9
print("large only. k then totals: windows qualifying classes variants common safe cyclic. Safe min/median/max. Cap bits min/median/max. >=40 >=64. Sizes 2..6.")
for k in sorted(set(int(r['k']) for r in rows)):
    t=[r for r in rows if r['k']==k and r['block'] in ids]
    assert len(t)==233
    def vec(s):return [r[s] for r in t]
    def total(s):return int(sum(vec(s)))
    def profile(s):
        v=vec(s);return ['%.2f'%x for x in [min(v),statistics.median(v),max(v)]]
    print(k,*map(total,'windows qualify classes variants common safe rotatable'.split()),*profile('safe'),*profile('cap_bits'),*[sum(v>=q for v in vec('cap_bits')) for q in [40,64]],*map(total,'23456'))
print('smallest large n',min(r['n'] for r in rows if r['block'] in ids),'largest small n',max(r['n'] for r in rows if r['block'] not in ids))
