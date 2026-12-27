#!/usr/bin/env python3
"""Orders of the pool's work, by simulation. usage: sim.py BLOCKS COPIES WORKERS [JITTER]
policies: shipped (one block a job) | pairs (the join) | between (a ready finish is done between the blocks of a pair) | apart (reading two blocks' symbols is one job's
start; the second's symbols go to a common list and whoever asks next plans it)"""
import heapq,random,sys
FULL=1<<16
H,F,C,E,h2,h1,f=707,801,1738,825,320,476,444
def sim(blocks,W,policy,costs,window=4,jit=0.0,seed=3,tail=None):
    rng=random.Random(seed); n=len(blocks); win=window*W
    full=[b[0]>=FULL for b in blocks]
    freeb=[i>0 and not full[i] and full[i-1] for i in range(n)] if policy!='shipped' else [False]*n
    before=[0]*(n+1)
    for i in range(n): before[i+1]=before[i]+(not freeb[i])
    left=[0]*(n+1)
    for i in reversed(range(n)): left[i]=left[i+1]+full[i]
    NEW,READING,READ,TAKEN,DONE=range(5)
    st=[NEW]*n; front=0; low=0
    ev=[]; cnt=0
    def push(t,kind,x):
        nonlocal cnt; cnt+=1; heapq.heappush(ev,(t,cnt,kind,x))
    for w in range(W): push(0.0,'ask',w)
    idle=[]; waited=0.0; end=0.0; bufs=[]; pend=[]; wait_lat=[]
    ready_at=[0]*n; fin_at=[0]*n
    sl=lambda:1+jit*rng.random()
    h,fr=costs
    size=[b[1] for b in blocks]; mean=sum(s for s,x in zip(size,full) if x)/sum(full)
    def c(x,i): return x*size[i]/mean*sl() if full[i] else 20
    def wake(now):
        nonlocal idle,waited
        for t,w in idle:
            waited+=now-t; push(now,'ask',w)
        idle=[]
    def fin(i,now):
        nonlocal front,end
        front+=1; t=now+c(E,i); (bufs.append((t,-1)),pend.append((now,-1))) if full[i] else None; fin_at[i]=now; end=max(end,t); wake(now); return t
    script={}  # worker -> list of remaining blocks of its claim
    while ev:
        now,_,kind,x=heapq.heappop(ev)
        if kind=='pub':
            st[x]=DONE; ready_at[x]=now; pend.append((now,1)) if full[x] else None
            if x==front: wake(now)
            continue
        if kind=='read':
            if st[x]==READING: st[x]=READ; wake(now)
            continue
        w=x
        if script.get(w):
            # in a claim: the next block of it
            if policy=='between' and front<n and st[front]==DONE:
                push(fin(front,now),'ask',w); continue
            i=script[w].pop(0); (bufs.append((now,1)) if full[i] else None); t=now+c(fr+C,i); push(t,'pub',i); push(t,'ask',w); continue
        if front==n: continue
        if st[front]==DONE:
            push(fin(front,now),'ask',w); continue
        while low<n and st[low]>=TAKEN: low+=1
        got=False; i=low
        while i<n and before[i]-before[front]<win:
            if st[i]==READ:
                st[i]=TAKEN; (bufs.append((now,1)) if full[i] else None); t=now+c(fr+C,i); push(t,'pub',i); push(t,'ask',w); got=True; break
            if st[i]==NEW:
                j=None
                lim = left[i]>=2 and (W==1 or left[i]>(2*W if tail is None else tail*W))
                if policy!='shipped' and policy!='one' and full[i] and lim:
                    j=next((k for k in range(i+1,n) if full[k]),None)
                    if j is not None and (before[j]-before[front]>=win or st[j]!=NEW): j=None
                if policy=='apart':
                    st[i]=TAKEN; t=now; (bufs.append((now,1)) if full[i] else None)
                    if full[i]:
                        if j is not None:
                            st[j]=READING; t+=c(h,i)+c(h,j); push(t,'read',j)
                        else: t+=c(h1,i)
                    t+=c(fr+C,i); push(t,'pub',i); push(t,'ask',w)
                else:
                    last=j if j is not None else i
                    for k in range(i,last+1): st[k]=TAKEN
                    t=now
                    if full[i]: t+=(c(h,i)+c(h,j)) if j is not None else c(h if policy=='shipped' else h1,i)
                    script[w]=list(range(i,last+1))
                    # the first one's buffer is held from now
                    k=script[w].pop(0); (bufs.append((now,1)) if full[k] else None); t+=c(fr+C,k); push(t,'pub',k); push(t,'ask',w)
                got=True; break
            i+=1
        if not got: idle.append((now,w))
    def most(ev):
        ev=sorted(ev); a=m=0; area=0; last=0
        for t,d in ev: area+=a*(t-last); last=t; a+=d; m=max(m,a)
        return m, area/end
    assert all(s==DONE for s in st) and front==n
    age=[fin_at[i]-ready_at[i] for i in range(n) if full[i]]
    return end,waited,most(bufs),most(pend),sum(age)/len(age)
def main():
    rows=[list(map(int,l.split()[:7])) for l in open(sys.argv[1]) if l.split() and l.split()[0].isdigit()]
    copies,W=int(sys.argv[2]),int(sys.argv[3]); jit=float(sys.argv[4]) if len(sys.argv)>4 else 0.1
    sz=[r[2] for r in rows]; spans=[b-a for a,b in zip(sz,sz[1:])]+[2_000_000]
    blocks=[(s,r[3]) for s,r in zip(spans,rows)]*copies
    nf=sum(b[0]>=FULL for b in blocks)
    print(nf,'full of',len(blocks),W,'workers, jitter',jit)
    base=None
    for p,costs,kw in (('shipped',(H,F),{}),('one',(h1,f),{}),('pairs',(h2,f),{}),('between',(h2,f),{}),('apart',(h2,f),{}),('apart',(h2,f),{'tail':0}),('apart',(h2,f),{'window':3}),('apart',(h2,f),{'window':2}),('pairs',(h2,f),{'window':2})):
        R=[sim(blocks,W,p,costs,jit=jit,seed=s,**kw) for s in range(5)]
        a=[sum(r[k] for r in R)/5 for k in (0,1,4)]
        b=[sum(r[k][q] for r in R)/5 for k,q in ((2,0),(2,1),(3,0),(3,1))]
        base=base or a[0]
        print(f"{p:8} {str(kw):14} end {a[0]:9,.0f} saved a block {(base-a[0])*W/nf:6.0f} waited {a[1]:8,.0f} | buffers out most {b[0]:4.1f} mean {b[1]:5.1f} | waiting plans most {b[2]:4.1f} mean {b[3]:5.2f} | a plan waits {a[2]:6.0f} k")
main()
