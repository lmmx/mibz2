import random,heapq
random.seed(1)
def run(m,A,L,q=32,shortest=False):
    cuts=sorted(random.sample(range(m),A)); seg=[(cuts[(i+1)%A]-cuts[i])%m for i in range(A)]
    random.shuffle(seg)
    lanes=[0]*L; heapq.heapify(lanes); 
    for s in seg:
        t=heapq.heappop(lanes); heapq.heappush(lanes,t+-(-s//q)*q)
    return max(lanes)*L/m
for L in (12,24,36,48):
    for k in (96,192,384,768,1536):
        r=sum(run(113657,k,L) for _ in range(60))/60
        print(L,k,round(r,3))
