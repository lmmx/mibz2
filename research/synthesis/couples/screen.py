import csv,collections
groups=collections.defaultdict(list)
for row in csv.DictReader(open('cost.csv')):
    r={k:int(v) for k,v in row.items()}
    groups[tuple(r[k] for k in ('r','h','g','sort'))].append(r)
print('r h g sort accepted visits parts names moves reserved_over_packed used_lines_over_packed with_codes')
for k,z in sorted(groups.items()):
    get=lambda col:sum(v[col] for v in z)
    base=sum((v['m']+15)//16 for v in z)
    print(*k,len(z),get('m'),get('parts'),get('names'),get('moves'),
         *(f'{x/base:.4f}' for x in (get('extent')/32,get('lines'),get('lines')+get('code_lines'))))
