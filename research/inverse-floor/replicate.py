import csv,sys
from statistics import median
names=['D','linear','graph','skip','words','words+skip','pool','pool+skip','both','both+skip']
def load(path):
    cells={}
    for r in csv.DictReader(open(path),delimiter='\t'):
        i=(int(r['workers']),int(r['mode']),int(r['round']))
        assert i not in cells
        assert (int(r['bytes']),int(r['groups']),int(r['fold']))==(838800784,933,2207528678264994632)
        cells[i]=[float(r['ms']),float(r['wait_ms']),int(r['cpu_ticks'])*10,int(r['steal_ticks'])*10]
    assert set(cells)=={(w,m,r) for w in (0,3) for m in range(len(names)) for r in range(1,12)}
    return cells
def show(cells):
    print("w arm wall min max wait cpu steal5")
    for w in (0,3):
        for m,n in enumerate(names):
            t,wait,cpu,steal=zip(*(cells[w,m,r] for r in range(1,12)))
            print(w,n,*[round(x,2) for x in (median(t),min(t),max(t),median(wait),median(cpu),median(steal))])
    print('w interventions reference wall min max cpu')
    for w in (0,3):
        for b in (1,2,4,3,5,6,7):
            for i in range(8):
                if b&i:continue
                terms=[(2+i+j,(-1)**((b^j).bit_count())) for j in range(8) if j&b==j]
                t=[]
                for k in (0,2):
                    vals=[]
                    for r in range(1,12):
                        p=1
                        for m,power in terms:p*=cells[w,m,r][k]**power
                        vals.append(p)
                    if k==0:t.extend([median(vals),min(vals),max(vals)])
                    else:t.append(median(vals))
                print(w,b,names[2+i],*(round(x,4) for x in t))
if __name__=='__main__':show(load(sys.argv[1]))
