import subprocess,statistics
B='/home/user/mibz2/target/cfe-fused/memory/bin/peaks-'; F='/home/user/mibz2/target/cfe-fused/review/memory/f/'
for W,f in [(2,'h-w2-m4-3000000.bz2'),(4,'h-w4-m10-4000000.bz2'),(10,'h-w10-m10-3000000.bz2')]:
    R={x:[] for x in('stock','again','final')}
    for _ in range(31):
        for x in R: R[x].append(int(subprocess.run(['nice',B+x,str(W),'1',F+f],capture_output=True,text=True).stdout.split()[1]))
    m=statistics.median; s=R['stock']
    for x in('again','final'): print(W,x,'median %+.2f%% highest %+.2f%%'%(100*m(R[x])/m(s)-100,100*max(R[x])/max(s)-100),m(s),max(s),m(R[x]),max(R[x]),flush=True)
