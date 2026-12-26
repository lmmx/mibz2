import random,statistics as S
random.seed(3); g=random.gauss
def tri(l,c,h): return random.triangular(l,h,c)
R={k:[] for k in('v2','fv','fp','fpb','fpl')};RD=[]
for _ in range(200000):
    f=tri(.18,.24,.30)                       # us of wall a scratch page: 0.114 touched + 0.07..0.19 freed alone
    pg=tri(3300,4800,5500); pv=tri(0,750,900)   # pages on ten real cores
    cf=tri(3,8,15); p=(14.5+.777*cf)*tri(.4,.85,1.05)   # cycles a line, tied to A2's wall; discount for lines saved in followed streams
    lv=g(3142,900); lf=g(1445-1250,1000)       # random-victim rows; A2's unexplained residual taken from the arm that drops the fill
    fill=2240*cf
    ov=tri(1000,3500,9000); of=tri(4000,14000,34000)   # instructions/2.2, pool lines, TLB and streams, recycled pages for fresh ones
    noise1=g(0,.25); noise2=g(0,.25)               # layout
    v=pv*f/1e3+(lv*p-ov)/52500+noise1
    w=(pg-pv)*f/1e3+(lf*p+fill-of)/52500+noise2
    R['v2'].append(v);R['fv'].append(w);R['fp'].append(v+w);RD.append((-(lv+lf)*932*64/1e6,v+w))
    R['fpb'].append(v+w+(17651-5391)/2.2/52500); R['fpl'].append(v+w+(17651-8249)/2.2/52500)
for k,v in R.items():
    v=sorted(v);n=len(v);print(k,'p5 %.2f p50 %.2f p95 %.2f'%(v[n//20],v[n//2],v[-n//20]),'P(>.5) %.2f'%(sum(x>.5 for x in v)/n))
for a,b in((-1e9,-240),(-240,-120),(-120,0),(0,1e9)):
    q=[y for x,y in RD if a<=x<b]; print('reads',a,b,'share %.2f'%(len(q)/len(RD)),'mean %.2f P %.2f'%(S.mean(q),sum(y>.5 for y in q)/len(q)))
