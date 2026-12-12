from paidclock import read, report
names=['Dkeep','Slice','Guard','Tagged','Ready','Wide','Make','Square','Unroll']
pairs=[(i,0) for i in range(1,9)]+[(2,1),(3,2),(4,1),(5,3),(5,4),(6,5),(7,8),(8,5)]
report(read('sealread',len(names),7),names,pairs,7)
