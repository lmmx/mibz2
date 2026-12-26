import sys
sys.path.insert(0,'/tmp/cfe/wave1/runs')
from mix import *
def refill():
    return [ld('v','in'),(2,[(P06,1,('v',),'%a'),(P15,1,('%a',),'v')]),alu('v','v','live',p=P06),alu('buf','buf','v'),alu('t','live',p=P15),alu('t','t',p=P06),alu('in','in','t'),alu('live','live')]
def batch(kind,n=4):
    o=[]
    for i in range(n):
        a,b=f't{i%2}',f't{(i+1)%2}'
        if kind=='const54': o+=[alu('ix','buf',p=P06)]
        else: o+=[alu('ix','buf',a,p=P06)]
        o+=[ld('e','ix',a)]
        rd=[ld(b,'o')]+([] if kind=='u64' else [alu(b,b)])
        if kind=='nosched': rd=[]
        if kind=='sched_first': o+=rd
        o+=[alu('buf','buf','e',p=P06)]
        if kind=='addlate':
            o+=[alu('c','e',p=P06),alu('on','o','c')]+rd+[alu('live','live','e'),alu(None,'c',p=P06),alu('e2','e',p=P06),st('o','e2')]
            o=o[:-6-len(rd)+0]+o[-6-len(rd):]
            o+=[(1,[(P0156,0,('on',),'o')])]
            continue_=True
        else:
            o+=[alu('c','e',p=P06)]
            if kind!='sched_first': o+=rd
            o+=[alu('live','live','e'),alu(None,'c',p=P06),alu('e2','e',p=P06),st('o','e2'),alu('o','o','c')]
        if i==3: o+=refill()
    return o+[alu(None,'o',p=P06)]
for k in ('nosched','sched_first','u16','u64','const54'):
    p=sum((batch(k) for _ in range(60)),[])
    print(k,slots(p)/240,'slots',round(sim(p)/240,2),'cycles a lookup')
