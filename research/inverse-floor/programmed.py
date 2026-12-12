"""Median of paired wall ratios with all rounds shown via TSV, and checks."""
import csv, sys
from statistics import median
names=['D','0linear','0direct','0index','0dense','8linear','8direct','8index','8dense']
def read(path,nm):
    cells = {}
    for r in csv.DictReader(open(path), delimiter='\t'):
        w,m,i=map(int, (r['workers'], r['mode'],r['round']))
        assert int(r['bytes'])==838800784 and int(r['groups'])==933
        assert int(r['fold'])==2207528678264994632
        c = cells.setdefault((w,m),{})
        assert i not in c
        c[i] = float(r['ms']),float(r['wait_ms'])
    assert set(cells)=={(w,m) for w in (0,3) for m in range(nm)}
    assert all(set(v)==set(range(1,8)) for v in cells.values())
    return cells
def report(cells,arms,pairs):
    print('schedule name ms min max wait median/D')
    for (w,m),c in sorted(cells.items()):
        t = [v for v,_ in c.values()]
        print(w,arms[m],*(round(j,4) for j in (median(t),min(t),max(t),median(q for _,q in c.values()),median(v/cells[w,0][i][0] for i,(v,q) in c.items()))))
    print('paired w0 w3 w3/w0')
    for m,n in pairs:
        ratios = [[cells[w,m][i][0]/cells[w,n][i][0] for i in range(1,8)] for w in (0,3)]
        print(arms[m]+'/'+arms[n],*(round(median(r),4) for r in [*ratios,[a/b for a,b in zip(ratios[1],ratios[0])]]))
if __name__=='__main__':
    report(read(sys.argv[1],len(names)),names,[(2,1),(3,2),(4,2),(6,5),(7,6),(8,6),(6,2)])
