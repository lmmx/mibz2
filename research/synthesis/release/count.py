import csv
z=list(csv.DictReader(open('streaming.csv')))
print('mode first reads requests transitions unread_last final')
for k in ('0','1','8','32'):
    rows=[v for v in z if v['mode']==k]
    assert len(rows)==233 and all(int(r['initial'])==0 for r in rows)
    print(k,*[sum(int(r[c])for r in rows)for c in ('first','all','ranges','serial')],
          sum(int(r['all'])==int(r['serial'])for r in rows),sum(int(r['decoded'])for r in rows))
