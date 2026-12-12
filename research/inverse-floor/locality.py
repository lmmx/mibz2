from programmed import read,report
from statistics import median
import sys,itertools
names=['D','linear','graph','skip','words','words+skip','pool','pool+skip','both','both+skip']
cells=read(sys.argv[1],10)
report(cells,names,[(i+2+b,i+2) for b in (1,2,4) for i in range(8) if i&b==0]+[(8,2),(9,1),(9,2)])
print('paired discrete log interactions (multiplicative), rounds sorted')
for w in (0,3):
    for bits in (3,5,6,7):
        for i in range(8):
            if bits&i:continue
            terms=[(i+2+j,(-1)**((bits^j).bit_count())) for j in range(8) if j&bits==j]
            x=[]
            for r in range(1,8):
                p=1.
                for k,e in terms:p*=cells[w,k][r][0]**e
                x.append(p)
            print(w,bits,names[2+i],round(median(x),4),[round(j,3) for j in sorted(x)])
