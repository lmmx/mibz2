import glob,os,statistics as st
exec(open('adm.py').read().split("for f in")[0])
A=(27,30,33,36,40); D={}
for p in open('list'):
    f=os.path.basename(p.strip())[:-4]
    try:
        d={a:[load(x) for x in glob.glob(f'k/{f}.{a}.*')] for a in A}
        n=len(d[27][0]); assert all(len(x)==n and all('emit' in b for b in x) for a in A for x in d[a])
    except AssertionError: print('dropped',f); continue
    D[f]={a:[dict(d[a][0][j],t=min(x[j]['plan']+x[j]['emit'] for x in d[a])) for j in range(n)] for a in A}
# m is only logged by a construction attempt; take it from any arm
prev=27
for a in A[1:]:
    ch=[]
    for f,d in D.items():
        for j,b in enumerate(d[a]):
            if b['len']<65536: continue
            m=max(d[x][j]['m'] for x in A)/9e5
            if d[prev][j]['m']==0 and b['m']!=0: ch.append((b['t']/d[27][j]['t'],f,b['i'],round(m,3),b['rt'],d[27][j]['t'],b['t']))
    if ch:
        q=[c[0] for c in ch]; print(f'cap {a}: added {len(ch)} median {st.median(q):.3f} worst {max(q):.2f} sum {sum(c[5] for c in ch):.1f}->{sum(c[6] for c in ch):.1f}')
        for c in sorted(ch): print('     %.2f %-7s blk %3d m/n %.3f -> %s'%c[:5])
    else: print('cap',a,'adds none')
    tot={f:sum(b['t'] for b in d[a])/sum(b['t'] for b in d[27]) for f,d in D.items()}
    print('     corpus totals: max %.3f %s  min %.3f %s'%(max(tot.values()),max(tot,key=tot.get),min(tot.values()),min(tot,key=tot.get)))
    prev=a
