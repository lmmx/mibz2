import numpy as np, sys
R='/home/user/mibz2/target/cfe-wave3/rates/'
B={};T={}
for f in ('w','h'):
    for l in open(R+f'count-{f}.txt'):
        c=l.split()
        if c[0]=='B': T[(c[1],int(c[2]))]=[c[3]=='true']+[int(x) for x in c[4:]]
        else: B.setdefault((c[0],int(c[1])),[]).append([int(x) for x in c[2:]])
# columns of B: batch symbols looks idle ends odd odd17 quads lit d32 d64 d96 inner chunk strips rows kept given
q=lambda v,p=(5,25,50,75,95):' '.join(f'{x:.2f}' for x in np.percentile(v,p))
for f,name in (('W','Wikidata'),('H','h06')):
    ks=[k for k in T if k[0]==f]
    t=np.array([T[k][3:] for k in ks],float)  # m looks idle ends odd odd17 quads lit d32 d64 d96 inner chunk strips rows kept
    m,looks,idle,ends,odd,odd17,quads,lit,d32,d64,d96,inner,chunk,strips,rows,kept=t.T
    print(name,len(ks),'blocks; mean a block: symbols %.0f lookups %.0f idle %.0f run ends %.0f odd %.0f (17+ bits %.0f) quads %.0f literals %.0f deep32 %.0f deep64 %.0f deep96 %.0f inner %.0f chunk %.0f strips %.0f'%tuple(x.mean() for x in (m,looks,idle,ends,odd,odd17,quads,lit,d32,d64,d96,inner,chunk,strips)))
    print(' literals a lookup: file %.3f; blocks 5/25/50/75/95:'%(lit.sum()/looks.sum()),q(lit/looks),'min max %.2f %.2f'%((lit/looks).min(),(lit/looks).max()))
    print(' symbols a lookup: file %.3f; blocks:'%(m.sum()/looks.sum()),q(m/looks))
    print(' symbols a literal: file %.3f; blocks:'%(m.sum()/lit.sum()),q(m/lit))
    print(' strips a lookup x16: file %.3f; blocks:'%(16*strips.sum()/looks.sum()),q(16*strips/looks))
    allr=[];w=[];lag=[];spread=[]; diff=[]
    for k in ks:
        b=np.array(B[k],float); b=b[b[:,1]==2048]
        r=b[:,8]/b[:,2]; allr+=list(r); spread.append(r.std()/r.mean())
        diff+=list(abs(np.diff(r))/r[1:])
        # literals of the batch before over this one's lookups
        lag+=list(b[:-1,8]/b[1:,2])
    print(' full batches %d: literals a lookup 5/25/50/75/95'%len(allr),q(allr),'min max %.2f %.2f'%(min(allr),max(allr)))
    print('   lits of the batch before / this one\'s lookups:',q(lag))
    print('   std/mean inside a block: 5/25/50/75/95',q(spread),' change from one batch to the next, relative: ',q(diff))
    v_between=np.var(lit/looks); print('   between blocks: std/mean %.3f'%(np.std(lit/looks)/np.mean(lit/looks)))
    b=np.concatenate([np.array(B[k],float) for k in ks]); b=b[b[:,1]==2048]
    for n,i in (('symbols',1),('looks',2),('idle',3),('ends',4),('odd',5),('lit',8),('d32',9),('d64',10),('inner',12),('chunk',13),('strips',14)):
        print('   a batch, %-7s mean %.1f  5/25/50/75/95 %s'%(n,b[:,i].mean(),q(b[:,i])))
