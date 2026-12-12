import csv
from collections import Counter
from tolls import read
from last import check,lower,D
from reverse import assign
def group(values,col):
    n=w=raw=0
    for x in values*4:
        w+=x[col];raw+=x["n"];n+=x["decoded"]
        if raw>=450000:
            yield w,n
            raw=n=w=0
    if raw:yield w,n

def report():
    a=read("just");b=read("reorder")
    assert len(a)==len(b)==431
    s=Counter()
    for x,y in zip(a,b):
        for k in "i n k active m1 m2 work decoded".split():assert x[k]==y[k]
        miss=lambda n:max(0,x['active']-n)
        assert x['fast']==x['work']-8*miss(512)-24*miss(4096)
        assert x['paid']==x['work']+2+x['drain']
        assert x['hot']==x['fast']+2+x['hdrain']
        assert 2<=x['rotate']<=min(x['up'],x['down'])<=2*x["active"]
        assert x['rotate']<=x['hrotate']<=2*x["active"]
        s.update(x)
    print("field x1 peak")
    for k in s:print(k,s[k],max(x[k] for x in a))
    print("code issue",s["active"]*8,"output issue",s["stores"]*4,"output bytes",s["decoded"]*4)
    for col in ['paid','hot']:
        jobs=list(group(a,col))
        print(col,"sum ideal ms",4*s[col]/49050000)
        B=1
        while lower(jobs,B)[0]>D:B+=1
        print(col,"min B lower screen",B)
        print(col,"reverse candidates at B",B)
        for j in [1,2,3,4]:
            value,tail,idle,gap,steps,ass=assign(jobs,B,j)
            print(j,value,idle,D-value)
        for r in csv.DictReader(open('reorder_dispatch.tsv'),delimiter='\t'):
            if r["B"]=="11" and r["width"]=="2":
                done,send,idle=check(jobs,list(map(int,r['assignment'])),11)
                print(col,"reuse",done,idle,D-done,done/4905000)
    for t in [0,4,6,8,12,16,20,24,32,36]:
        print("first",t,(s['fast']+s['active']*(t-4))*4/49050000)
    for label in ["rotate","up","down"]:
        print(label,"large min",min(r[label] for r in a if r['n']>=450000))
if __name__=='__main__':report()
