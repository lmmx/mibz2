from bargain import solver,insert,np,HighsStatus,HighsModelStatus
from integral import readcuts
import sys
from collections import Counter


def certify(h,rows,i,b):
    # Remove all clauses that are already covered if b=1.
    y=np.rint(np.maximum(0.,np.asarray(h.getSolution().row_dual))*10**7).astype(np.int64)
    w=Counter()
    for j in np.flatnonzero(y):
        q,_=rows[j]
        if i in q and b:
            y[j]=0
            continue
        for k in q:
            if k!=i:w[k]+=int(y[j])
    return b+(int(sum(y))-1)//max(w.values())+1,y


def test(file):
    rows=list(readcuts(file))
    h=solver(max(max(a) for a,w in rows)+1)
    assert insert(h,rows) and h.run()==HighsStatus.kOk
    x=h.getSolution().col_value
    target=47
    print('base',h.getObjectiveValue(),flush=True)
    # Probe both fixed values, restoring before the next candidate.
    for i in sorted((j for j,v in enumerate(x) if 1e-5<v<.99999),key=lambda j:abs(x[j]-.5)):
        a=[]
        for b in [0,1]:
            h.changeColBounds(i,b,b)
            assert h.run()==HighsStatus.kOk and h.getModelStatus()==HighsModelStatus.kOptimal
            v=h.getObjectiveValue()
            k,y=certify(h,rows,i,b)
            a.append((v,k,y))
        print(i,*(r[:2] for r in a),flush=True)
        if min(r[1] for r in a)>=target:
            with open(file+'.proof','w') as f:
                print(i,file=f)
                for b,(_,k,y) in enumerate(a):
                    for j in np.flatnonzero(y):
                        print(b,y[j],*rows[j][1],file=f)
            return
        h.changeColBounds(i,0,h.getInfinity())


if __name__=='__main__':test(sys.argv[1])
