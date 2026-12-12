import csv,statistics
d=[{k:int(v) for k,v in z.items()} for z in csv.DictReader(open('exchanges.tsv'),delimiter='\t')]
print('cut total legal not_restored valid balanced iso free early late both unbalanced_both median_free median_early median_late median_both weak strong')
for p in sorted(set(r['cut'] for r in d)):
    a=[z for z in d if z['cut']==p]
    assert len(a)==431 and sum(r['bytes'] for r in a)==209700196
    h=[z for z in a if z['n']>450000]
    print(p,*[sum(z[k] for z in a) for k in 'candidates legal timeout all balanced iso free left right both either'.split()],
          *[statistics.median(z[k] for z in h) for k in 'free left right both'.split()],
          sum(z['both']>=40 for z in h),sum(min(z['left'],z['right'])>=24 for z in h))
print('maxima and minimum available on large rows')
for k in ['left','right','both','free','maxmove']:
 a=[z[k] for z in h]
 print(k,max(a),min(a))
