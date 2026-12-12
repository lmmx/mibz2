import csv,collections
groups=collections.defaultdict(list)
for row in csv.DictReader(open('prices.csv')):
    u={k:int(v) for k,v in row.items()}
    groups[(u['r'],u['step'])].append(u)
print('R step tallies parts occupied_cells word_classes fits[1,2,4,8,16,32] min_worst max_worst')
for (r,h),a in groups.items():
    assert len(a)==233, len(a)
    print(r,h,*(sum(u[k] for u in a)for k in ('tallies','parts','nonempty','types')),
          *(sum(u[f'max{1<<k}']*r<=65536 for u in a) for k in range(6)),
          min(u['max1']*r for u in a),max(u['max1']*r for u in a))
