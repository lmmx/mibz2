from pathlib import Path
import csv,statistics as st,sys
w=Path(sys.argv[1])
if w.is_dir():
    writer=csv.writer(sys.stdout,lineterminator='\n')
    writer.writerow('pack n m advances spans name_capacity span_capacity tape_capacity reserved'.split())
    for pack,name in [(1,'pair.log'),(0,'pad.log')]:
        ref=[r for r in csv.DictReader(open('../couples/forward.csv')) if
              int(r['pack'])==pack and (r['r'],r['h'],r['g'])==('8','4096','8')]
        exp=sorted((int(r['n']),int(r['m']),int(r['parts']))for r in ref)
        got=[]
        for line in (w/name).read_text().splitlines():
            tag,*v=line.split()
            assert tag=='paired'
            got.append(tuple(map(int,v)))
        assert len(got)==233 and sorted((r[0],r[1],r[3])for r in got)==exp
        print(pack,'sum',*map(sum,zip(*got)),'max',*map(max,zip(*got)),file=sys.stderr)
        for row in sorted(got):writer.writerow((pack,*row))
    sys.exit(0)
root=w
groups={}
for row in csv.DictReader(root.open()):
    if int(row['round'])>0:
        assert row['bytes']=='838800784' and row['sum']=='594502867facfb94'
        groups.setdefault(int(row['workers']),{}).setdefault(int(row['round']),{})[row['arm']]=row
for workers,runs in groups.items():
    assert len(runs)==(16 if workers==3 else 8)
    for col in ('ms','cpu'):
        for left,right in [('pair_sk','tour_sk'),('pad_sk','tour_sk'),('epoch_sk','tour_sk'),('pair_sk','epoch_sk'),('pad_sk','pair_sk')]:
            vals=lambda arm:[float(run[arm][col]) for run in runs.values()]
            ratios=[a/b for a,b in zip(vals(left),vals(right))]
            print(workers,col,left,right,'%.2f %.2f paired %.4f range %.4f..%.4f below %d/%d'%(st.median(vals(left)),st.median(vals(right)),st.median(ratios),min(ratios),max(ratios),sum(x<1 for x in ratios),len(ratios)))
