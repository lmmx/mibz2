"""Total, refused and scanned time of each interleaved arm."""

import numpy as np,sys
for f in sys.argv[1:]:
    z=np.loadtxt(f,dtype=np.int64); A=[z[z[:,0]==j][:,1:] for j in range(z[:,0].max()+1)]
    T=lambda x:x[:,:13].sum(1)/2.1e6
    a=A[0]; big=a[:,21]>800000; r=big&(a[:,16]==0); sc=big&~r&(a[:,15]/a[:,21]>=.15)
    print(f,'big',big.sum(),'refused',r.sum(),'scanned+admitted',sc.sum())
    for j,x in enumerate(A): print('  arm',j,'total %.1f ratio %.4f | refused %.1f (%.3f) scanned %.1f (%.3f) other %.1f (%.4f) | wcap %.2f inj %.2f'%(T(x).sum(),T(x).sum()/T(a).sum(),T(x)[r].sum(),T(x)[r].sum()/max(T(a)[r].sum(),1e-9),T(x)[sc].sum(),T(x)[sc].sum()/max(T(a)[sc].sum(),1e-9),T(x)[big&~r&~sc].sum(),T(x)[big&~r&~sc].sum()/T(a)[big&~r&~sc].sum(),x[:,11].sum()/2.1e6,x[:,2].sum()/2.1e6),'still refused',(r&(x[:,16]==0)).sum())
