from statistics import median
import csv,sys
d=[{k:int(v)for k,v in x.items()}for x in csv.DictReader(open(sys.argv[1]))]
assert len(d)==431 and sum(x['n']for x in d)==209706557
big=[x for x in d if x['n']>=500000]
assert len(big)==233
for x in d:assert x['r']==x['ready'] and x['live']==x['reads']
for k in d[0]:
    if k=='id':continue
    print(k,sum(x[k]for x in d),median(x[k] for x in big),max(x[k] for x in d))
for k in 'initial early'.split():
    y=[x[k]/x['total']for x in big];print(k,'rate',min(y),median(y),max(y))
print('fits',sum(x['words']<=32768 and x['live']<=131071 for x in big))
