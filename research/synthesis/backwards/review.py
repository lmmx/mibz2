import csv,statistics as st,sys
from pathlib import Path
phase=Path(sys.argv[1])
if phase.is_dir():
    rows=[]
    for line in (phase/'fused.log').read_text().splitlines():
        tag,*rest=line.split()
        if tag=='reverse': continue
        assert tag=='fused'
        rows.append(list(map(int,rest)))
    assert sorted(row[0] for row in rows)==sorted(int(row['n']) for row in csv.DictReader(open('admitted.csv')))
    print(len(rows),list(map(sum,zip(*rows))),list(map(max,zip(*rows))))
    sys.exit(0)
groups={}
for row in csv.DictReader(phase.open()):
    if int(row['round'])>0:
        assert row['bytes']=='838800784' and row['sum']=='594502867facfb94'
        groups.setdefault(int(row['workers']),{}).setdefault(int(row['round']),{})[row['arm']]=row
for workers,runs in groups.items():
    assert len(runs)==(16 if workers==3 else 8)
    for col in ('ms','cpu'):
        for left,right in [('back_sk','tour_sk'),('short_sk','tour_sk'),('fused_sk','tour_sk'),('fused_sk','back_sk')]:
            vals=lambda arm:[float(run[arm][col]) for run in runs.values()]
            ratios=[a/b for a,b in zip(vals(left),vals(right))]
            print(workers,col,left,right,'%.2f %.2f paired %.4f range %.4f..%.4f below %d/%d'%(st.median(vals(left)),st.median(vals(right)),st.median(ratios),min(ratios),max(ratios),sum(x<1 for x in ratios),len(ratios)))
