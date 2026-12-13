"""Independent reductions of replay histograms and per-witness distances."""
from collections import Counter,defaultdict
from statistics import median
import csv,gzip
import probegrid

sizes=[1,4,8,16,32,64,256,4096,4194304]
objects=['out','pool','ops','marks']
amounts=[209700196,39103923,36091424,96232]
def each(name):
    with gzip.open(name+'.tsv.gz','rt')as f:
        for row in csv.DictReader(f,delimiter='\t'):
            yield {k:(v if k=='name'else int(v))for k,v in row.items()}

def quantiles(h):
    z=sorted(h.items())
    total=sum(h.values())
    def at(target):
        q=0
        for n,m in z:
            q+=m
            if q>=target:return n
        raise AssertionError
    return [at(1),at((total+9)//10),at((total+1)//2),at((9*total+9)//10),at(total)]

def clocks(probes):
    # 49.05e6 aggregate clocks per ms, four independent invocations.
    return [round(probes*4*v/49050000,5)for v in (.5,4)]

def main():
    q=probegrid.load();actual={(i,d['group']):d for i,g in q.items()for d in g if d['twists']}
    n=len(actual)
    controlled={(x['block'],x['group']):x for x in probegrid.pilot() if x['twists']}
    observed=defaultdict(Counter)
    num=Counter();prior={};dynamic=Counter();wires=Counter();last=Counter()
    flips=Counter();lengths=Counter();rows={};separation=10**9;across=10**9;prev=None
    for x in each('probeproof'):
        i=x['block'];t=i,x['group']
        d=actual.pop(t);rows[t]=x
        assert d['first']<=x['lo']<=x['hi']<=d['last']
        if i in last:assert x['lo']>=last[i]+32
        if prev:
            gap=x['lo']-prev['hi']
            assert gap>=32
            separation=min(gap,separation)
            if i!=prev['block']:across=min(across,gap)
        prev=x
        last[i]=x['hi']
        assert 0<x['out_1']and x['out_1']==x['out_common']
        assert x['equal']==(x['ops']==x['otherops'])
        assert x['ops_1']-x['ops_common']==max(0,x['ops']-x['otherops'])
        diff=x['otherops']-x['ops']
        assert not diff%4;lengths[diff//4]+=1;flips[x['flips']]+=1
        if t in controlled:
            y=controlled.pop(t)
            for k,key in zip((1,8,16,32,64,256),('single','byte8','byte16','byte32','byte64','byte256')):
                assert x['out_'+str(k)]==y[key]
        for a in range(x['equal']+1):
            observed[a,i].update(x);num[a,i]+=1
            for code,fields in [('out',objects[:1]),('wire',objects[1:])]:
                distance=sum(x[key+'_common']for key in fields)
                for k in sizes:dynamic[a,code,k]+=(distance+k-1)//k
    assert len(rows)==n and not actual and not controlled
    cost=Counter();seen=Counter()
    aggregate=defaultdict(Counter)
    local=Counter()
    for row in each('probefreq'):
        i,t,a,k=[row[x]for x in ('block','name','subset','size')]
        c,r,f,b=[row[x]for x in ('count','changed','frequency','bytes')]
        assert c==num[a,i]and 0<=r<=c and f
        assert b==prior.setdefault((i,t),b)
        cost[i,t,a,k]+=r*f;seen[i,t,a,k]+=f
        aggregate[a,t,k][r]+=f
        if t!='out':aggregate[a,'wire',k][r]+=f
        if i in q:local[a,t,k]+=r*f
    for t,nbytes in zip(objects,amounts):
        assert sum(prior.get((i,t),0)for i in range(431))==nbytes
        for i in range(431):
            for a in range(2):
                for k in sizes:
                    v=i,t,a,k
                    assert cost[v]==observed[a,i][t+'_'+str(k)],(v,cost[v])
                    assert seen[v]==(prior.get((i,t),0)+k-1)//k
    print('checked',n,'matched',sum(num[1,i]for i in q),'blocks with matched',sum(num[1,i]>0 for i in q))
    print('minimum gap',separation,'between blocks',across)
    print('flips min p10 p50 p90 max total',*quantiles(flips),sum(k*v for k,v in flips.items()))
    print('op_count_delta min p10 p50 p90 max',*quantiles(lengths))
    print('obs subset kind size pinned_tiles probes mean min p10 p50 p90 max issue_ms serial_ms')
    for a in range(2):
        for t in objects+['wire']:
            for k in sizes:
                h=aggregate[a,t,k];p=sum(r*f for r,f in h.items());total=sum(h.values())
                print('tiles',a,t,k,total,p,round(p/total,5),*quantiles(h),*clocks(p))
    print('max propagation in bytes, common positions only')
    for a in range(2):
        for t in ('out','wire'):
            for k in sizes:
                value=dynamic[a,t,k]
                print('spread',a,t,k,value,*clocks(value))
    print('first b not excluded at each conditional budget')
    for t,keys in [('out',objects[:1]),('wire',objects[1:])]:
        dd=[sum(x[j+'_common']for j in keys)for x in rows.values()]
        for metric in range(2):
            for limit in (83.88,62.19,44.1778,40.0,30.0):
                b=1
                def price(b):return clocks(sum((d+b-1)//b for d in dd))[metric]
                while price(b)>limit:b+=1
                print('threshold',t,['issue','serial'][metric],limit,b,price(b-1)if b>1 else None,price(b))
    print('means by large block, 32B output')
    for a in range(2):
        v=[cost[i,'out',a,32]/seen[i,'out',a,32]for i in q]
        print(a,round(min(v),3),round(median(v),3),round(max(v),3),sum(x>=40 for x in v))
    for a in range(2):
        for k in (1,4,32,64):
            averages=[sum(cost[i,t,a,k]for t in objects[1:])/sum(seen[i,t,a,k]for t in objects[1:])for i in q]
            print('wire block means',a,k,round(min(averages),4),round(median(averages),4),round(max(averages),4))
if __name__=='__main__':main()
