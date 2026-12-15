"""Paired wall, CPU and persistent-process peak memory."""
import math, statistics as st, sys
t={12:2.201,16:2.131,20:2.093,24:2.069,40:2.023}
def score(file,base):
    rows=[l.split() for l in open(file)]
    arms=sorted({r[0] for r in rows})
    assert len(arms)>1 and base in arms
    assert len({tuple(r[2:4]) for r in rows})==1
    paired=[]
    for i in range(0,len(rows),len(arms)):
        r=rows[i:i+len(arms)]
        assert sorted(v[0] for v in r)==arms
        values={}
        for a,ns,n,fold,minor,major,user,system,peak in r:
            values[a]=[int(ns)/1e6,10*(int(user)+int(system)),int(peak)/1024,int(minor),int(major)]
        paired.append(values)
    k=len(paired)
    print(file,k,"rounds vs",base,*rows[0][2:4])
    print("arm median_wall_ms cpu_ms HWM_MiB minor major | ratios wall CPU HWM (95% lo hi wins)")
    for a in arms:
        print(a,*(round(st.median(p[a][j] for p in paired),3) for j in range(5)),end=" |")
        for j in range(3):
            x=[math.log(p[a][j]/p[base][j]) for p in paired]
            m=st.mean(x)
            h=t[k]*st.stdev(x)/math.sqrt(k)
            print('',*(f'{math.exp(r):.4f}' for r in (m,m-h,m+h)),sum(v<0 for v in x),end=" |")
        print()
if __name__=="__main__": score(*sys.argv[1:])
