"""Check a complete proof forest using only exact Python integers."""
from pathlib import Path
import sys


def verify(path, proof):
    with path.open() as f:
        k,base = map(int,next(f).split())
        fees = [tuple(map(int, next(f).split())) for _ in range(k)]
        assert all(cost>0 for _,cost in fees)
        paths=[]
        for s in f:
            w,*nodes = map(int,s.split())
            assert w>0 and nodes and nodes==sorted(set(nodes),reverse=True)
            assert 0<=nodes[-1]<=nodes[0]<k
            paths.append((w,nodes))
    with proof.open() as f:
        price,n,*u = map(int,next(f).split())
        assert u==sorted(set(u)) and len(u)==n
        chosen=set(u)
        assert chosen<=set(range(k))
        assert base+sum(fees[i][1] for i in chosen)+sum(w for w,p in paths if chosen.isdisjoint(p))==price
        leaves = []
        def test(opened,closed,cost):
            a,*args=map(int,next(f).split())
            if a>=0:
                assert a<k and not args and a not in opened|closed
                test(opened,closed|{a},cost)
                test(opened|{a},closed,cost+fees[a][1])
                return
            d=-a
            balances = [c*d for j,c in fees]
            assert 2*args[0]+1==len(args)
            total,prev=0,-1
            for j,y in zip(args[1::2],args[2::2]):
                assert prev<j<len(paths)
                prev=j
                w,row=paths[j]
                assert 0<y<=w*d and opened.isdisjoint(row)
                total+=y
                for i in row:
                    if i not in closed:
                        balances[i]-=y
                        assert balances[i]>=0
            assert cost+(total+d-1)//d>=price
            leaves.append((args[0],d))
        test(set(),set(),base)
        assert not f.read().strip()
    return price,len(u),len(leaves),sum(n for n,d in leaves),max(d for n,d in leaves)


if __name__=="__main__":
    print("block,exact,selected,leaves,nonzero,maxden")
    for i in range(int(sys.argv[2]) if len(sys.argv)>2 else 431):
        p=Path(sys.argv[1])/f"{i:03d}"
        print(i,*verify(p.with_suffix('.paths'),p.with_suffix('.cert')),sep=',')
