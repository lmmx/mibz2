import math, sys, statistics as st
from pathlib import Path
from bench import EXPECTED

T={12:2.201,16:2.131,20:2.093,24:2.069}
def report(path,key,control):
    _,size,fold=EXPECTED[key]
    rows=[line.split() for line in path.read_text().splitlines()]
    arms=sorted(set(r[1] for r in rows))
    assert control in arms and len(arms)>=2
    pairs=[]
    for start in range(0,len(rows),len(arms)):
        items=rows[start:start+len(arms)]
        assert sorted(r[1] for r in items)==arms
        record={}
        for rn,a,width,api,cons,freed,n,h,cap,minor,major,user,sys_,peak in items:
            assert int(rn)==len(pairs)+1 and int(n)==size and int(h)==fold
            assert (int(width)==0)==(a=="shipped")
            assert int(n)<=int(cap) and 0<int(api)<=int(cons)<=int(freed)
            record[a]=[int(api)/1e6,int(cons)/1e6,10*(int(user)+int(sys_)),int(peak)/1024,int(minor),int(major)]
        pairs.append(record)
    n=len(pairs)
    print(key,n,"pairs vs",control,"medians API_ms consumed_ms CPU_ms peak_MiB minor major | ratios API consumed CPU peak (lo hi wins)")
    for a in arms:
        print(a,*(round(st.median(p[a][j] for p in pairs),2) for j in range(6)),end=" |")
        for j in range(4):
            vs=[math.log(p[a][j]/p[control][j]) for p in pairs]
            m=st.mean(vs)
            r=T[n]*st.stdev(vs)/math.sqrt(n)
            print(" ",*(f"{math.exp(z):.4f}" for z in [m,m-r,m+r]),sum(x<0 for x in vs),end=" |")
        print()
if __name__=="__main__":
    for f in EXPECTED:report(Path(sys.argv[1]+"-"+f+".log"),f,sys.argv[2])
