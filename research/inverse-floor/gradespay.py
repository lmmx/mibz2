from paidclock import read,report
names=['Dkeep','Chron','All','D32','H32','Few','D16','H16','SealedChron','SealedD32','SealedH32']
g=read('gradespay',len(names))
report(g,names,[(i,0)for i in range(1,len(names))]+[(2,1),(3,1),(4,1),(3,2),(4,2),(5,2),(4,3),(6,3),(7,4),(8,1),(9,3),(10,4),(9,8),(10,8)])
for w in (0,3):
    for p in (1,2,3,4,6,7,8,9,10):
        cost=[g[p,w,r][0]-g[0,w,r][0] for r in range(1,16)]
        print(w,names[p],*[round(sorted(cost)[k],4) for k in (7,3,11)])
