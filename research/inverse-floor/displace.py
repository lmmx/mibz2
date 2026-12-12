from paidclock import read,report
names=['Dkeep','Side','Guard','SideRaw','SideFull','GuardRaw','GuardFull']
v=read('displace',7)
report(v,names,[(1,0),(2,0),(3,1),(4,1),(5,2),(6,2),(5,0),(6,0),(3,0),(4,0),(5,3),(6,4),(5,6),(3,4)])
print('raw appended bytes',45167*4,'slots each way',45167*8,
      'guard save/read each',45167*32,'re-read cursors',12029*8,'counts',12029)
for w in (0,3):
    print('w',w,'ms paid mass minus granted mass; GuardRaw minus Guard and Dkeep')
    for i,j in [(5,6),(3,4),(5,2),(5,0)]:
        d=sorted(v[i,w,r][0]-v[j,w,r][0] for r in range(1,16))
        print(names[i],names[j],*(round(d[k],4) for k in (7,3,11)))
