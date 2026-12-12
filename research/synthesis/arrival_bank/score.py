from statistics import median
import csv,sys
a=[{k:int(v)for k,v in x.items()} for x in csv.DictReader(open(sys.argv[1]))]
assert len(a)==3017
print('method maxwide maxrecords medianwide medianrecords nonfit worstblock')
for k in range(7):
    d=[x for x in a if x['k']==k]
    assert len(d)==431 and sum(z['live']for z in d)==35995092 and sum(z['words']for z in d)==5015269
    h=max(d,key=lambda x:x['answers'])
    b=[x for x in d if x['n']>500000]
    print(k,max(z['wide']for z in d),h['answers'],median(z['wide']for z in b),median(z['answers']for z in b),sum(z['answers']>16384 or z['wide']>65536 for z in d),h['i'])
