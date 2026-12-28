"""A model of the pool: which buffers are held when, in the shipped decoder and in ours under several ways to share a worker's buffers.
Times in thousands of cycles, sizes in thousands of bytes. usage: poolsim.py POLICY WORKERS SEED SECONDS"""
import heapq, random, sys, time
# kinds of block: per 900,000 rows: huffman, front+inverse shipped, ours, finish; records, table, open's part, pre shipped, pre ours, list
KINDS = {"text": (2500, 9300, 6300, 1120, 1130, 5800, 0, 1800, 900, 200), "cargo": (5000, 15800, 8300, 360, 1300, 5800, 0, 900, 900, 60), "open": (2000, 5000, 5000, 1200, 300, 0, 2000, 900, 900, 0)}
OPEN=True
class Kind:  # one buffer a worker
    def __init__(s, w, policy): s.size=[0]*w; s.busy=[False]*w; s.policy=policy; s.w=w
    def take(s, me, need):
        """bytes more"""
        p=s.policy
        if p!="own" and s.size[me]<need:
            c={"swap32":1+1/32,"swap8":1.125,"swapany":1e9,"swaphalf":None}[p]
            best=me
            if c:
                fits=[i for i in range(s.w) if i!=me and not s.busy[i] and s.size[me]<s.size[i]<=need*c]
                if fits: best=max(fits,key=lambda i:s.size[i])
            else:
                fits=[i for i in range(s.w) if i!=me and not s.busy[i] and s.size[i]>=need and (s.size[i]-need<=need-s.size[me])]
                best=min(fits,key=lambda i:s.size[i]) if fits else max([i for i in range(s.w) if not s.busy[i] and s.size[i]<need],key=lambda i:s.size[i])
            s.size[me],s.size[best]=s.size[best],s.size[me]
        s.busy[me]=True
        more=max(0,need-s.size[me]); s.size[me]+=more
        return more
    def put(s, me): s.busy[me]=False
def run(items, W, ours, policy, late):
    """items: (pad, kind or None, rows/900k). peak"""
    n=len(items); win=4*W
    kinds=[Kind(W, policy if ours and (q<2 or OPEN) else "own") for q in range(3)]
    free=[]; held=1500; peak=held; syms=[False]*W
    nxt=front=0; pending={}; waiting=[]; ev=[]; seq=0
    def grow(x):
        nonlocal held,peak
        held+=x; peak=max(peak,held)
    def need(i):
        pad,k,r=items[i]
        if k is None: return (0,0,0,1,1)
        t=KINDS[k]; return (t[4]*r,t[5]*r,t[6]*r,(t[8] if ours else t[7])*r,t[9]*r)
    def buf(i):
        d=need(i); d=d[3]+d[4]
        if not free: grow(d); return d
        fits=[x for x in free if x>=d]
        if late=="fit": b=min(fits) if fits else max(free)
        elif late=="last": b=free[-1]
        elif late=="lastfit": b=free[-1] if free[-1]>=d or not fits else min(fits)
        elif late=="lastfit2": b=free[-1] if free[-1]>=d else min(fits) if fits else max(free)
        free.remove(b)
        grow(max(0,d-b)); return max(b,d)
    hold={}
    def push(t,what,w,i):
        nonlocal seq
        seq+=1; heapq.heappush(ev,(t,seq,what,w,i))
    def take(t,w):
        nonlocal nxt,front
        if front in pending:
            i=front; front+=1; b=pending.pop(i)
            pad,k,r=items[i]
            push(t+(KINDS[k][3]*r if k else 1),"finished",w,(i,b)); wake(t); return
        if front<n and nxt<n and nxt-front<win:
            i=nxt; nxt+=1
            if not syms[w]: syms[w]=True; grow(1015)
            if not (ours and late) or late=="early": hold[w]=("b",free.pop() if free else 0)
            pad,k,r=items[i]
            push(t+pad+(KINDS[k][0]*r if k else 1),"read",w,i); return
        waiting.append(w)
    def wake(t):
        ws=waiting[:]; waiting.clear()
        for w in ws: take(t,w)
    for w in range(W): take(w*0.1,w)
    while ev:
        t,_,what,w,i=heapq.heappop(ev)
        if what=="read":
            pad,k,r=items[i]; d=need(i)
            for q in range(3):
                if d[q]: grow(kinds[q].take(w,d[q]))
            if ours and late and late!="early": hold[w]=("b",buf(i))
            else:
                x=hold[w][1]
                if ours and late=="early" and x<d[3]+d[4] and free:
                    e=d[3]+d[4]; lim={"swap32":1+1/32,"swap8":1.125}.get(policy,1e9); fits=[q for q in free if q<=e*lim]; b=max(fits) if fits else 0
                    if b>x: free[free.index(b)]=x; x=b
                y=max(x,d[3]+d[4]); grow(y-x); hold[w]=("b",y)
            push(t+(KINDS[k][2 if ours else 1]*r if k else 1),"planned",w,i)
        elif what=="planned":
            for q in range(3): kinds[q].put(w)
            pending[i]=hold.pop(w)[1]
            if i==front: wake(t)
            take(t,w)
        else:
            i,b=i; free.append(b); take(t,w)
    return peak
def ratio(items,W,policy,late): return run(items,W,True,policy,late)/run(items,W,False,"own",False)
def rnd(g):
    if g.random()<.5: return (round(g.choice([0,g.uniform(100,30000),g.uniform(3000,16000)])),None,0)
    return (round(g.choice([0,0,g.uniform(0,20000)])),g.choice(["text","text","cargo","cargo","open"]),g.choice([1,1,1,.5,g.uniform(.1,1)]))
def search(policy,late,W,seed,secs,filt=lambda v:True):
    g=random.Random(seed); best=(0,None); t0=time.time(); pop=[]
    n=0
    while time.time()-t0<secs:
        n+=1
        if len(pop)<12 or g.random()<.05: v=[rnd(g) for _ in range(g.randint(2,6*W))]
        else:
            v=list(g.choice(pop)[1])
            for _ in range(g.randint(1,3)):
                i=g.randrange(len(v)); c=g.random()
                if c<.3: v[i]=rnd(g)
                elif c<.5 and len(v)<10*W: v.insert(i,rnd(g))
                elif c<.6 and len(v)>2: v.pop(i)
                elif c<.9: v[i]=(max(0,round(v[i][0]+g.gauss(0,1500))),)+v[i][1:]
                else: v[i]=v[i][:1]+(v[i][1],v[i][2]) if v[i][1] is None else (v[i][0],v[i][1],g.choice([1,.5,g.uniform(.1,1)]))
        if not filt(v): continue
        r=ratio(v,W,policy,late); pop.append((r,v)); pop.sort(key=lambda x:-x[0]); del pop[12:]
    return pop[0],n
if __name__=="__main__":
    W,seed,secs=int(sys.argv[1]),int(sys.argv[2]),float(sys.argv[3])
    for policy,late in (("own",False),("swap32",True),("swap8",True),("swaphalf",True),("swapany",True)):
        (r,v),n=search(policy,late,W,seed,secs)
        print(f"{policy:9} late {late} {W} workers: worst {100*r-100:+.1f}% in {n}: {v}")
