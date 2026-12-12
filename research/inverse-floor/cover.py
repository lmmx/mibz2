"""Aggregate the rank-sample grid, including retained array headers."""
from collections import defaultdict, Counter
import csv
import sys

def selection(path):
    cells=defaultdict(Counter)
    peaks=defaultdict(int)
    for row in csv.DictReader(open(path),delimiter="\t"):
        g=int(row["g"])
        peaks[g]=max(peaks[g],int(row["work"]))
        cells[g].update({k:int(v) for k,v in row.items() if k!='g'})
    print("g  samples  covered  hits  flags  touches  work  peak   flag% touch%  aux%  tape+flags%")
    valid=[]
    budget=[]
    for g,v in sorted(cells.items()):
        n=v["n"]
        assert n==209706557 and v["block"]==431*216
        f=v['flagged']/v['ops']
        a=v['work']/n
        print(g,*(v[k] for k in "samples covered hits flagged touched work".split()),peaks[g],
            *(round(100*x,4) for x in [f,v['touched']/n,a,(v['tape']+4*v['flagged'])/n]))
        if f<=.05 and a<=.05:
            valid.append(g)
        budget.append((f+a,g))
    print('common', {k:cells[1][k] for k in 'n period actual true_visits ops true_flags header tape'.split()})
    print('selected',max(valid) if valid else min(budget)[1])
if __name__=="__main__":selection(sys.argv[1])
