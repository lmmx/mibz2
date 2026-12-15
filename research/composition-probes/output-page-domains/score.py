"""Summarise complete paired rounds without discarding slow observations."""
import math
import statistics as st
import sys

critical={6:2.571,8:2.365,10:2.262,12:2.201,16:2.131,20:2.093,24:2.069,40:2.023}

def score(path,base):
    rows=[line.split() for line in open(path) if line.strip()]
    arms=sorted({r[0] for r in rows})
    assert base in arms and len({tuple(r[3:5]) for r in rows})==1
    pairs=[]
    for i in range(0,len(rows),len(arms)):
        r=rows[i:i+len(arms)]
        assert sorted(v[0] for v in r)==arms
        values={}
        for a,ns,wall,n,fold,minor,major,user,system,huge in r:
            values[a]=[int(ns)/1e6,int(wall)/1e6,(int(user)+int(system))*10,
                       int(user)*10,int(system)*10,int(minor),int(huge)/1024]
        pairs.append(values)
    print(path,len(pairs),'pairs vs',base,'bytes/fold',rows[0][3:5])
    print('arm API_ms consumed_ms CPU_ms user_ms system_ms minflt huge_MiB | ratios API consumed CPU (95% lo hi, wins)')
    for arm in arms:
        print(arm,*(round(st.median(r[arm][j] for r in pairs),2) for j in range(7)),end=' |')
        for j in range(3):
            z=[math.log(r[arm][j]/r[base][j]) for r in pairs]
            m=st.mean(z)
            h=critical[len(pairs)]*st.stdev(z)/math.sqrt(len(pairs))
            print(' %.4f (%.4f %.4f, %d)'%(math.exp(m),math.exp(m-h),math.exp(m+h),sum(v<0 for v in z)),end='')
        print()
if __name__=='__main__':
    score(*sys.argv[1:])
