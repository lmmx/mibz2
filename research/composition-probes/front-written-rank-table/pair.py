import random,subprocess,sys,statistics as st,math,os,re,json
# pair.py ROUNDS SEED WORKERS LABEL FILES...
R,seed,W,label=int(sys.argv[1]),int(sys.argv[2]),sys.argv[3],sys.argv[4]; files=sys.argv[5:]
random.seed(seed)
arms={'ship':('./ship',{}),'copy':('./ship.copy',{}),'cand':('./cand',{'REL':'1'})}
names=['scan','front','program','fill','walk','rle_plan','finish']
log=open('pair-%s-w%s.tsv'%(label,W),'w'); log.write('label\tworkers\tround\tpos\tarm\twall_ms\t'+'\t'.join(n+'_ns_b' for n in names)+'\ttables\n')
rows=[]
for r in range(-1,R):
    order=list(arms); random.shuffle(order); d={}
    for p,a in enumerate(order):
        b,e=arms[a]; o=subprocess.run((['taskset','-c','2'] if W=='1' else [])+[b,'2']+files,env=dict(os.environ,W=W,**e),capture_output=True,text=True,check=True).stdout
        w=float(re.search(r'wall ([\d.]+)',o)[1]); s=[float(re.search(n+r' .*ms +([\d.]+)',o)[1]) for n in names]; t=re.search(r'symbols (\d+)',o)[1]
        d[a]=(w,s,t)
        if r>=0: log.write('\t'.join(map(str,[label,W,r,p,a,w]+s+[t]))+'\n')
    if r>=0: rows.append(d)
def ci(num,den,f):
    x=[math.log(f(d[num])/f(d[den])) for d in rows]; m=st.mean(x); h=st.stdev(x)/len(x)**.5*{12:2.201,16:2.131,20:2.093,24:2.069,10:2.262,6:2.571}.get(len(x),2.1)
    return '%.4f [%.4f, %.4f]'%tuple(math.exp(v) for v in(m,m-h,m+h))
print(label,'workers',W,'tables',rows[0]['cand'][2],'whole cand/ship',ci('cand','ship',lambda v:v[0]),'A/A',ci('copy','ship',lambda v:v[0]))
if W=='1':
    print('   front+fill',ci('cand','ship',lambda v:v[1][1]+v[1][3]) ,'walk',ci('cand','ship',lambda v:v[1][4]+1e-9),'R3',ci('cand','ship',lambda v:v[1][1]+v[1][3]+v[1][4]))
    for a in arms: print('   ',a,'wall %.1f'%st.median(d[a][0] for d in rows),' '.join('%s %.3f'%(n,st.median(d[a][1][i] for d in rows)) for i,n in enumerate(names)))
