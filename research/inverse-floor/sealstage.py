from paidclock import read, report
names=['Dkeep']+[k+s for k in ['P','Square'] for s in ['','Touch','Back','Copy','Make']]
pairs=[(i,0) for i in range(1,11)]+[(k+i,k+1) for k in (0,5) for i in range(2,6)]+[(k+i,k+2) for k in (0,5) for i in range(3,6)]+[(5,4),(10,9)]+[(5+i,i) for i in range(1,6)]
report(read('sealstage',len(names),7),names,pairs,7)
