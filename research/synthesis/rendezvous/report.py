"""Compare the compiled address ranges with a separate C++ census."""
from pathlib import Path
import csv,statistics as st,sys
root=Path(sys.argv[1])
if root.is_dir():
    writer=csv.writer(sys.stdout,lineterminator='\n')
    writer.writerow('P n live extent bits strips bands advances hot name_capacity shelf_capacity order_capacity'.split())
    for P,name in [(256,'check.log'),(64,'checks.log')]:
        refs=[r for r in csv.DictReader(open('audit.csv')) if int(r['page'])==P and
              int(r['original'])==(P==256) and int(r['n'])>=65536]
        expected=sorted(tuple(map(int,(r['n'],r['live'],r['extent'],r['heavy']))) for r in refs)
        got=[]
        for line in (root/name).read_text().splitlines():
            tag,*row=line.split()
            assert tag=='sparse'
            got.append(list(map(int,row)))
        assert len(got)==233 and sorted((r[0],r[1],r[2],r[4])for r in got)==expected
        print(P,list(map(sum,zip(*got))),list(map(max,zip(*got))), file=sys.stderr)
        for r in sorted(got):writer.writerow([P]+r)
    sys.exit()
groups={}
for row in csv.DictReader(root.open()):
    if int(row['round'])>0:
        assert row['bytes']=='838800784' and row['sum']=='594502867facfb94'
        groups.setdefault(int(row['workers']),{}).setdefault(int(row['round']),{})[row['arm']]=row
for workers,runs in groups.items():
    assert len(runs)==(16 if workers==3 else 8)
    for col in ('ms','cpu'):
        for left,right in [('large_sk','tour_sk'),('small_sk','tour_sk'),('fused_sk','tour_sk'),('large_sk','fused_sk'),('small_sk','large_sk')]:
            vals=lambda arm:[float(run[arm][col]) for run in runs.values()]
            ratios=[a/b for a,b in zip(vals(left),vals(right))]
            print(workers,col,left,right,'%.2f %.2f paired %.4f range %.4f..%.4f below %d/%d'%(st.median(vals(left)),st.median(vals(right)),st.median(ratios),min(ratios),max(ratios),sum(x<1 for x in ratios),len(ratios)))
