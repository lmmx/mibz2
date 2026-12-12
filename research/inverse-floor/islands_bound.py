from collections import Counter
from tolls import read
baseline=[x for x in read('together') if x['lambda']==16]
prices=read('pricing')
assert len(prices)==len(baseline)==431
s=Counter()
for a,b in zip(prices,baseline):
    for k in ['i','n','dual','pass']:assert a[k]==b[k]
    assert a['total']-a['rent']==a['dual']
    s.update(a)
def run():
    grid={}
    for a in read('islands_bound'):
        x,t=a['lambda'],a['toll']
        v=4*(a['labels']-s['rent']-a['gain'])
        assert (x,t) not in grid
        grid[x,t]=v
    assert len(grid)==23*32
    assert grid[16*1024,0]==4*(s['dual']-s['loss'])
    for (x,t),v in grid.items():
        assert v>=grid[x,0]
    n=4*s['n']
    print('positions',n,'lines x1',s['lines'],'principal groups',s['groups'],'multiple',s['multi'])
    print('rounded down, lost cycles per position',s['dust']/720720/n/256,'loss at 16 per position',s['loss']*4/n/1024)
    room=83880*4905*10*1024
    print('max skips % | minimum runs | lambda | fee')
    for pct in [48,49,50,52,55,60,70,100]:
        top=n*pct//100
        val=max((-((room+x*top-v)//t),x,t) for (x,t),v in grid.items() if t>0)
        k,x,t=val
        print(pct,max(0,k),x/1024,t/1024)
    print('extra per charged run | minimum skips | % | lambda')
    for t in sorted({q for _,q in grid}):
        k,x=max((-((room-v)//x),x) for (x,p),v in grid.items() if t==p and x>0)
        print(t/1024,k,round(100*k/n,5),x//1024)
if __name__=='__main__':run()
