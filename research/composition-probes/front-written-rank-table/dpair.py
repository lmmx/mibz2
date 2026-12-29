import random,subprocess,sys,statistics as st,math,os
# dpair.py ROUNDS SEED WORKERS LABEL CALLS FILES... : whole calls of the direct route, one process an arm, best of CALLS
R,seed,W,label,calls=int(sys.argv[1]),int(sys.argv[2]),sys.argv[3],sys.argv[4],sys.argv[5]; files=sys.argv[6:]
random.seed(seed); arms={'ship':'./p_ship','copy':'./p_copy','cand':'./p_cand'}
log=open('prod-%s-w%s.tsv'%(label,W),'w'); log.write('label\tworkers\tround\tpos\tarm\twall_ms\n'); rows=[]
for r in range(-1,R):
    o=list(arms); random.shuffle(o); d={}
    for p,a in enumerate(o):
        d[a]=float(subprocess.run((['taskset','-c','2'] if W=='1' else [])+[arms[a],calls,W]+files,capture_output=True,text=True,check=True).stdout)
        if r>=0: log.write('%s\t%s\t%d\t%d\t%s\t%.3f\n'%(label,W,r,p,a,d[a]))
    if r>=0: rows.append(d)
def ci(a):
    x=[math.log(d[a]/d['ship']) for d in rows]; m=st.mean(x); h=st.stdev(x)/len(x)**.5*{16:2.131,24:2.069,30:2.045,40:2.023}[len(x)]
    return '%.4f [%.4f, %.4f] median %.4f'%(*[math.exp(v) for v in(m,m-h,m+h)],math.exp(st.median(x)))
print(label,'w',W,'cand',ci('cand'),'| A/A',ci('copy'),'| ship ms %.1f'%st.median(d['ship'] for d in rows))
