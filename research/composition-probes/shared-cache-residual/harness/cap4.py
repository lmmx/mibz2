import glob,os,sys,statistics as st
exec(open('adm.py').read().split("for f in")[0])
K=sys.argv[1] if len(sys.argv)>1 else 'k4'; LST=sys.argv[2] if len(sys.argv)>2 else 'list4'
A=(0,27,30,33,36,40); D={}
for p in open(LST):
    f=os.path.basename(p.strip())[:-4]
    d={a:[load(x) for x in glob.glob(f'{K}/{f}.{a}.*')] for a in A}
    n=len(d[0][0]); assert all(len(x)==n and all('emit' in b for b in x) for a in A for x in d[a]),f
    D[f]={a:[dict(d[a][0][j],t=min(x[j]['plan']+x[j]['emit'] for x in d[a])) for j in range(n)] for a in A}
def show(lab,ch,full=True):
    if not ch: print(lab,'none'); return
    q=[c[0] for c in ch]; print(f'{lab}: {len(ch)} blocks median {st.median(q):.3f} worst {max(q):.2f} sum {sum(c[4] for c in ch):.1f}->{sum(c[5] for c in ch):.1f}')
    if full:
        for c in sorted(ch): print('     %.2f %-7s blk %3d m/n %.3f'%c[:4])
def tot(a):
    t={f:sum(b['t'] for b in d[a] if b['len']>=65536)/sum(b['t'] for b in d[0] if b['len']>=65536) for f,d in D.items() if any(b['len']>=65536 for b in d[0])}
    s=sorted(t,key=t.get); print('     corpus totals: max %.3f %s, %.3f %s   min %.3f %s'%(t[s[-1]],s[-1],t[s[-2]],s[-2],t[s[0]],s[0]))
big=[(f,j) for f,d in D.items() for j,b in enumerate(d[0]) if b['len']>=65536]
row=lambda f,j,a:(D[f][a][j]['t']/D[f][0][j]['t'],f,j,round(D[f][a][j]['m']/9e5,3),D[f][0][j]['t'],D[f][a][j]['t'])
show('W alone, captures declined today',[row(f,j,27) for f,j in big if D[f][0][j]['m'] and D[f][0][j]['rt']!='program'])
un=[row(f,j,27) for f,j in big if not D[f][27][j]['m'] or D[f][0][j]['rt']=='program']
show('W alone, blocks it does not touch (noise)',un,False); tot(27)
prev=27
for a in A[2:]:
    show(f'cap {a} added',[row(f,j,a) for f,j in big if D[f][a][j]['m'] and not D[f][prev][j]['m']]); tot(a); prev=a
