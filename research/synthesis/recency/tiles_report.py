import csv,collections
a=collections.Counter()
for x in csv.DictReader(open('tiles.csv')):
    if x.get('crc') and int(x['n'])>=500000:
        a.update({k:int(v)for k,v in x.items() if k not in ('block','crc')})
        a['blocks']+=1
print(a)
