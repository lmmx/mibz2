import csv,sys
from collections import defaultdict
for p in sys.argv[1:]or['paths.csv']:
    data=defaultdict(list)
    for z in csv.DictReader(open(p)):
        if int(z['n'])>=65536:data[int(z['price']),int(z['depth'])].append({k:int(v)for k,v in z.items()})
    fields='active r chosen equal one both cycles dropped cap parts remaining distinct words references'.split()
    print(p,'price depth count',*fields,'maxpeak','maxword')
    for k,v in sorted(data.items()):
        if k[1] in [0,1,2,3,4,5,6,7,9,11,15]:
            print(*k,len(v),*[sum(z[f] for z in v)for f in fields],max(z['peak']for z in v),max(z['longest']for z in v))
