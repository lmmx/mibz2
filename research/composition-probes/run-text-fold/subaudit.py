"""Validate the L accounting repair against the superseded raw counts."""
import csv
from pathlib import Path
import sys

folder=Path(sys.argv[1])
out=csv.writer(open("L1/superseded.csv","w"),lineterminator="\n")
out.writerow(["group","id","t","merge","skip","old_deep","old_area"])
for group in ('train','test','c00','c07'):
    pre=csv.DictReader(open(folder/('subsets-'+group+'.csv')))
    post=csv.DictReader(open('subset-'+group+'.csv'))
    count=deep=area=0
    for x,y in zip(pre,post,strict=True):
        count+=1
        assert all(y[k]==v for k,v in x.items() if k not in ('area','deep'))
        deep+=x['deep']!=y['deep']
        area+=x['area']!=y['area']
        if x["deep"]!=y["deep"] or x["area"]!=y["area"]:
            out.writerow([group]+[x[k] for k in ("id","t","merge","skip","deep","area")])
    print(group,count,'configs',deep,'changed long counts',area,'changed long areas, other common counters identical')
