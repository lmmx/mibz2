from bargain import Screen, insert, solver, np, HighsStatus, HighsModelStatus
import sys


def readcuts(file):
    with open(file+'.cuts') as f:
        for line in f:
            a=list(map(int,line.split()))
            i=a.index(-1)
            yield a[:i],a[i+1:]


def main(mode,budget,file):
    s=Screen(mode,budget)
    rows=list(readcuts(file))
    h=solver(s.size)
    h.setOptionValue('solver','choose')
    h.setOptionValue('presolve','on')
    h.setOptionValue('mip_rel_gap',0.0)
    h.setOptionValue('time_limit',60.)
    assert insert(h,rows)
    h.changeColsIntegrality(s.size,np.arange(s.size,dtype=np.int32),np.ones(s.size,np.uint8))
    h.changeColsBounds(s.size,np.arange(s.size,dtype=np.int32),np.zeros(s.size),np.ones(s.size))
    for j in range(35):
        h.run()
        assert h.getModelStatus()==HighsModelStatus.kOptimal
        v=np.rint(h.getSolution().col_value)
        full=s.check(v)
        print(j,len(rows),v.sum(),*full,round(h.getRunTime(),4),flush=True)
        if full[0]<=budget:
            with open(file+'.ub','w') as f:
                for i in np.flatnonzero(v):print(i,*s.which[i],file=f)
            break
        _,a=s.ask(v,1000)
        assert a and insert(h,a)
        rows.extend(a)
    with open(file+'.mip','w') as f:
        for a,b in rows:print(*a,-1,*b,file=f)
    s.close()

if __name__=='__main__':main(int(sys.argv[1]),int(sys.argv[2]),sys.argv[3])
