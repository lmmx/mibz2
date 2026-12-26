# hops needed against hops issued: idle share of a tape of L lanes over K segments, greedy refill at 32-hop
# quanta, and the same with the tail handed to a solo loop when anchors run out
import random,heapq
random.seed(2)
m=113657
def go(K,L,q=32):
    cuts=sorted(random.sample(range(m),K)); seg=[(cuts[(i+1)%K]-cuts[i])%m for i in range(K)]
    random.shuffle(seg)
    h=[0]*L; left=None
    heapq.heapify(h)
    for s in seg:
        t=heapq.heappop(h); last=t; heapq.heappush(h,t-(-s//q)*q)
    full=last  # the round at which the last anchor was taken
    tail=sum(x-full for x in h)
    return max(h)*L/m, full*L/m, tail/m
for K in (96,192,384,768):
    r=[go(K,24) for _ in range(200)]
    print(K,[round(sum(x[i] for x in r)/200,3) for i in range(3)])
