import csv,heapq,random,statistics as S
r=list(csv.DictReader(open('/home/user/mibz2/research/cost-map/results/block-costs.tsv'),delimiter='\t'))
import sys; A=sys.argv[1]+'/'
full=[x['is_open']=='1' for x in r]; m=[int(x['m']) for x in r]; mm=S.mean(a for a,f in zip(m,full) if f)
# which short blocks take the column path and swap the byte buffer with the decoder's: a quarter of them (13 of 52 traced)
def run(W=10,win=None,seed=0,noise=.05,tiny=True,small=False,stall=0,cpus=None):
    R=random.Random(seed); win=win or 4*W
    seq=[(full[i],m[i]) for _ in range(4) for i in range(len(r)) if tiny or full[i]]
    n=len(seq); nxt=front=0; pend={}; free=[]; sf=[]; mk=0; npre=0; pre={}; ll=[]
    for w in range(W): ll.append(npre); npre+=1
    tape=set(); live=0; ml=0; q=[(0.0,w,None) for w in range(W)]; heapq.heapify(q); wait=[]; end=0; al=[]
    while q:
        t,w,job=heapq.heappop(q); end=max(end,t)
        if job:
            k,i,b=job
            if k=='p':
                f=seq[i][0]
                if f: tape.add(pre[b])
                elif R.random()<.25: ll[w],pre[b]=pre[b],ll[w]
                pend[i]=b
                if i==front:
                    for x in wait: heapq.heappush(q,(t,x,None))
                    wait=[]
            else: (sf if small and not seq[i][0] else free).append(b); live-=1
        if front==n: continue
        i=front
        if i in pend:
            b=pend.pop(i); front+=1; f=seq[i][0]
            for x in wait: heapq.heappush(q,(t,x,None))
            wait=[]
            d=(.55 if f else .0003)*(1+R.gauss(0,noise)); heapq.heappush(q,(t+max(d,1e-4),w,('f',i,b))); continue
        if nxt<n and nxt-front<win:
            i=nxt; nxt+=1; f,mi=seq[i]; L=sf if small and not f else free
            if L: b=L.pop()
            else: b=mk; mk+=1; pre[b]=npre; npre+=1
            live+=1; al.append(live); ml=max(ml,live)
            d=(.73*(.35+.65*mi/mm) if f else .003)*(1+R.gauss(0,noise))
            if stall and R.random()<stall: d+=4
            heapq.heappush(q,(t+max(d,1e-4),w,('p',i,b))); continue
        wait.append(w)
    return mk,len(tape),S.mean(al),ml,end
if __name__=='__main__':
    for lab,k in(('as shipped, real order',{}),('no short blocks',dict(tiny=False)),('short blocks in own buffers',dict(small=True)),('shipped, 1% of plans held 4 ms',dict(stall=.01)),('own buffers, same',dict(small=True,stall=.01))):
        x=[run(seed=s,**k) for s in range(20)]
        print(f"{lab:34} buffers {S.mean(a[0] for a in x):.1f} tapes {S.mean(a[1] for a in x):.1f} [{min(a[1] for a in x)}-{max(a[1] for a in x)}] alive mean {S.mean(a[2] for a in x):.1f} max {S.mean(a[3] for a in x):.1f} wall {S.mean(a[4] for a in x):.2f}")
