from paidclock import read,report
from statistics import median

names=["S","S4","S16","S64","H","H4","H16k","H64"]
a=read("settlepay",8)
report(a,names,[(j,i) for i in [0,4] for j in range(i+1,i+4)]+[(i+4,i) for i in range(4)])
print("checking cadence interaction")
for w in (0,3):
    for k in (1,2,3):
        x=sorted(a[4+k,w,r][0]*a[0,w,r][0]/(a[4,w,r][0]*a[k,w,r][0]) for r in range(1,16))
        print(w,names[k],*(round(t,4) for t in (median(x),x[3],x[-4])))
