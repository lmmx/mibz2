# cycles = claimed * (k * a * (net + F) - F) + 6 k conv ; net + F is what the i9 paid for not having a filled tape line, a the region's absent share over the refill's, k the order
import numpy as np
rng=np.random.default_rng(1); N=400000; U=rng.uniform; T3=rng.triangular
net=rng.normal(13.1,3.8,N); F=T3(4,8,12,N)
def show(n,x): print(f"{n:30} {np.percentile(x,5):6.2f} {np.median(x):6.2f} {np.percentile(x,95):6.2f}  P(>0) {np.mean(x>0):.2f}")
def r(cl,k,a,conv=0,s=1.): return (cl*(k*a*s*(net+F)-F)+6*k*conv)/52500
kt=U(.4,1.1,N); kq=U(.2,1,N); ks=U(0,.4,N)
def tab(tag,L,lock=0):
    print('--',tag); D={n:r(*x) for n,*x in L}
    for n,x in D.items(): show(n,x)
    show('tail + tape',D['tail']+D['tape']); show('all',sum(D.values()))
    show('sequential ones only',sum(v for n,v in D.items() if n not in('tail','tape','queues')))
g=T3(0,.5,1,N)
tab('no pools',[('tail',4200,kt,T3(.6,.95,1.2,N)),('tape',2100,U(.8,1.,N),T3(.58,.75,.9,N)),('queues',5340,kq,T3(.8,.9,1.05,N),820),('head',2700,ks,T3(.23,.6,.65,N),870),('words',2430,ks,T3(.93,1.,1.3,N),536),('strips',750,ks,T3(.65,.7,1.,N),189),('syms',1650,ks,T3(.88,.95,1.2,N),487),('dict',1075,ks,T3(1.,1.05,1.2,N),49),('tables, bands',2220,ks,T3(.7,.75,1.,N),114)])
tab('with stage pools',[('tail',4200,kt,T3(.27,.55,.66,N)),('tape',2100,U(.8,1.,N),T3(.33,.6,.8,N)),('queues',5340,kq,T3(.2,.5,.6,N),820),('head',2700,ks,T3(.1,.35,.46,N),870),('words',2430,ks,T3(.3,.6,.7,N),536),('strips',650,ks,T3(.15,.4,.6,N),189),('syms',1880,ks,T3(.15,.4,.56,N),487),('dict',1075,ks,T3(1.,1.05,1.2,N),49),('tables, bands',1785,ks,T3(.6,.75,.85,N),114)])
for w,a,b,s in ((8,.59/.74,.475/.74,.9),(4,.27/.74,.2/.74,.65),(1,.05/.74,.02/.74,.5)): show(f'{w} workers, tail+tape',r(4200,kt,a,0,s)+r(2100,.9,b,0,s))
show('resident, tail+tape',-F*6300/52500); show('resident, all',-F*22400/52500)
# short claims: text-like long tail
show('tail 9,497 lines, a block',r(9497,kt,T3(.8,1.1,1.3,N)))
