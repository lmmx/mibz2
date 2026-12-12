import csv,collections
groups=collections.defaultdict(list)
for row in csv.DictReader(open('cap.csv')):
    u={k:int(v) for k,v in row.items()}
    groups[(u['r'],u['step'])].append(u)
print('R step parts fits[1,2,4,8,16,32] max1 max8 max16 max32')
for (r,h),a in groups.items():
    assert len(a)==233,len(a)
    print(r,h,sum(u['parts'] for u in a),
          *(sum(u[f'max{1<<k}']*r<=65536 for u in a) for k in range(6)),
          *(max(u[f'max{k}']*r for u in a) for k in (1,8,16,32)))
