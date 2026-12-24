"""Paired fresh outputs, excluding the first pair. No wall-time transfer."""
from collections import Counter,defaultdict
import csv,sys
from statistics import median
from pathlib import Path

def report(path):
    times=defaultdict(dict)
    hits=defaultdict(Counter)
    for row in csv.DictReader(open(path)):
        a=row['arm']
        r=row['route']
        rep=int(row['rep'])
        n=int(row['out'])
        assert n==(4*209700196 if path.stem=='primary' else 2671200000)
        if not rep:
            continue
        key=(r,a)
        assert rep not in times[key]
        times[key][rep]=int(row['ns'])/1e6
        hits[key].update([tuple(int(row[i]) for i in ('attempts','built','finished'))])
    for r in ['public','budget']:
        old=times[r,'shipped']
        new=times[r,'moving']
        assert old.keys()==new.keys() and len(new)==(5 if path.stem=='primary' else 1)
        print(path.stem,r,'pairs',len(new),'hits',dict(hits[r,'moving']))
        for name,wall in [('shipped',old),('moving',new)]:
            delay=median(wall.values())
            print(f'{name:8} median {delay:8.2f} ms, {n/1e6/delay:6.3f} GB/s', [round(v,2) for v in wall.values()])
        print('median paired wall ratio',round(median(new[k]/old[k] for k in new),4),
              'median paired saved ms',round(median(old[k]-new[k] for k in new),2))

if __name__=='__main__':
    for file in ('primary.csv','distinct.csv'):
        report(Path(sys.argv[1])/file)
