from collections import Counter, defaultdict
import csv
import sys

def grid(path):
    cells=defaultdict(Counter)
    peaks=defaultdict(int)
    with open(path) as f:
        for row in csv.DictReader(f,delimiter="\t"):
            g=(int(row['g']),int(row['j']))
            cells[g].update({k:int(v) for k,v in row.items() if k not in ['g','j']})
            peaks[g]=max(peaks[g],sum(int(row[k]) for k in ['heap','flag_heap','header']))
    trials=[]
    for (g,j),v in sorted(cells.items()):
        n=v["n"]
        assert n==209706557 and v["block"]==431*216
        f=v['flagged']/v['ops']
        a=v['work']/n
        trials.append((f,a,g,j,v,peaks[g,j]))
    print("g J clusters covered flags touched work peak_allocated flag% touch% aux%")
    def show(cell):
        f,a,g,j,v,p=cell
        print(g,j,*(v[k] for k in "clusters covered flagged touches work".split()),p,
            *(round(x*100,4) for x in [f,v['touches']/v['n'],a]))
    minimum=1e9
    for trial in sorted(trials):
        if trial[1]<minimum:
            minimum=trial[1]
            show(trial)
    ok=[v for v in trials if v[0]<=.05 and v[1]<=.05]
    print("passing",len(ok))
    show(min(ok) if ok else min(trials,key=lambda t:t[0]+t[1]))
if __name__=="__main__":grid(sys.argv[1])
