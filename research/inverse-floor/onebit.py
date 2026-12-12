from bargain import Screen, insert, solver, np, HighsStatus, HighsModelStatus, price
from integral import readcuts
import sys


def mip(h,n):
    h.setOptionValue('solver','choose')
    h.setOptionValue('presolve','on')
    h.setOptionValue('mip_rel_gap',0.)
    h.setOptionValue('time_limit',120.)
    h.changeColsIntegrality(n,np.arange(n,dtype=np.int32),np.ones(n,np.uint8))
    h.changeColsBounds(n,np.arange(n,dtype=np.int32),np.zeros(n),np.ones(n))


def main(file,target):
    s=Screen(binary=True)
    rows=list(readcuts(file))
    v=np.zeros(s.size)
    with open(file+'.ub') as f:
        for line in f:v[int(line.split()[0])]=1
    h=solver(s.size);assert insert(h,rows)
    for i in range(25):
        w,a=s.ask(v,1000,strength=1)
        if not a and i:break
        assert a and insert(h,a)
        rows.extend(a)
        assert h.run()==HighsStatus.kOk and h.getModelStatus()==HighsModelStatus.kOptimal
        v=np.clip(np.asarray(h.getSolution().col_value),0,1)
        print('lp',i,len(rows),w,h.getObjectiveValue(),flush=True)
    print('packing',price(h,s,rows,target))
    mip(h,s.size)
    for j in range(30):
        h.run()
        assert h.getModelStatus()==HighsModelStatus.kOptimal
        v=np.rint(h.getSolution().col_value)
        w,a=s.ask(v,1000,strength=1)
        print('ip',j,len(rows),int(v.sum()),w,len(a),s.check(v),round(h.getRunTime(),3),flush=True)
        if not a:
            with open(target+'.ub','w') as f:
                for i in np.flatnonzero(v):print(*s.which[i][:2],file=f)
            break
        rows.extend(a);assert insert(h,a)
    with open(target+'.cuts','w') as f:
        for a,b in rows:print(*a,-1,*b,file=f)
    s.close()


if __name__=='__main__':main(*sys.argv[1:])
