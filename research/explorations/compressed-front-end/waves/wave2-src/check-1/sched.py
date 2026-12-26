import heapq
def mk(jobs,w):
    h=[0]*w
    for j in jobs: heapq.heappush(h,heapq.heappop(h)+j)
    return max(h)
P={'text':(4.35,3.04,3.40,5.7,5.4,6.3),'cargo':(6.9,4.81,3.69,5.8,3.7,4.7),'rustc':(6.9,4.8,3.68,5.8,3.7,4.7)}
for f,(h1,h2,h4,fr,fi,wk) in P.items():
    r=[list(map(int,l.split())) for l in open(f'/home/user/mibz2/target/cfe/{f}.blocks') if l.strip()]
    rest=[x[4]*(fr+fi)+wk*1e6*x[5]/9e5 for x in r]; s=[x[3] for x in r]
    def tail(g,dum):
        # huffman of a group: k lanes while all run
        if len(g)==1: return g[0]*h1
        if len(g)==2: return 2*min(g)*h2+(max(g)-min(g))*h1
        return 4*max(g)*h4
    for w in (1,4,10):
        o=[]
        for k in (1,2,4):
            js=[tail(s[i:i+k],0)+sum(rest[i:i+k]) for i in range(0,len(s),k)]
            o.append(mk(js,w)/1e6)
        # rolling lanes: quads' price without waste, blocks still claimed one by one (ideal)
        o.append(mk([a*h4+b for a,b in zip(s,rest)],w)/1e6)
        print(f,'workers',w,'makespan Mcycles: single %.1f pairs %.1f quads %.1f ideal %.1f'%tuple(o))
