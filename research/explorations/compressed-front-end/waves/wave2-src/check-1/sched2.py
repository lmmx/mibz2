exec(open('/tmp/cfe/wave2/check-1/sched.py').read().split("for f,(h1")[0])
for f,(h1,h2,h4,fr,fi,wk) in P.items():
    hc={'text':3.04,'cargo':4.28,'rustc':4.22}[f]
    r=[list(map(int,l.split())) for l in open(f'/home/user/mibz2/target/cfe/{f}.blocks') if l.strip()]
    rest=[x[4]*(fr+fi)+wk*1e6*x[5]/9e5 for x in r]; s=[x[3] for x in r]
    for w in (1,4,10):
        pc=[(2*min(g)*hc+(max(g)-min(g))*h1 if len(g)==2 else g[0]*h1)+sum(q) for g,q in ((s[i:i+2],rest[i:i+2]) for i in range(0,len(s),2))]
        roll=[sum(s[i:i+4])*h4+sum(rest[i:i+4]) for i in range(0,len(s),4)]
        dum=[4*max(s[i:i+4])*h4+sum(rest[i:i+4]) for i in range(0,len(s),4)]
        b=[(2*min(g)*h2+(max(g)-min(g))*h1 if len(g)==2 else g[0]*h1)+sum(q) for g,q in ((s[i:i+2],rest[i:i+2]) for i in range(0,len(s),2))]
        print(f,w,'pairs B %.1f pairs C %.1f quads dummies %.1f quads rolling %.1f'%tuple(mk(x,w)/1e6 for x in (b,pc,dum,roll)))
