import sys
def load(f):
    R=[];
    for l in open(f):
        c=l.rstrip('\n').split('\t')
        if c[0]=='B': R.append(dict(i=int(c[1]),rt=c[2],len=int(c[3]),rec=int(c[5]),m=int(c[6]),plan=float(c[7])))
        elif c[0]=='E': R[-1]['emit']=float(c[1])
    return R
for f in ('wikidata-distinct-1200','text'):
    s=[load(f'{f}.s{r}') for r in(1,2,3)]; o=[load(f'{f}.f{r}') for r in(1,2,3)]
    T0=T1=B=0
    allt=sum(min(x[j]['plan']+x[j]['emit'] for x in s) for j in range(len(s[0])))
    print(f,'total block ms %.1f'%allt)
    for j,b in enumerate(s[0]):
        if b['len']<200000 or b['rt']=='program': continue
        t0=min(x[j]['plan']+x[j]['emit'] for x in s); t1=min(x[j]['plan']+x[j]['emit'] for x in o)
        n=900000; T0+=t0;T1+=t1;B+=min(t0,t1)
        print('  blk %4d rec/n %.3f route %s->%s m/n %.3f  shipped %.2f  open %.2f  ratio %.2f'%(b['i'],b['rec']/n,b['rt'],o[0][j]['rt'],o[0][j]['m']/n,t0,t1,t1/t0))
    print('  sum shipped %.1f open %.1f best %.1f -> %.2f%% of all'%(T0,T1,B,100*(T0-B)/allt))
