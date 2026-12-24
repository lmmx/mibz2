"""Open against Segmented on every newly admitted block, by m/n."""

import numpy as np
R=[]
for f in('d.tsv','g_text.tsv','g_docs.tsv','g_rs.tsv','g_data.tsv'):
    z=np.loadtxt(f,dtype=np.int64);k=z[:,0].max();a=z[z[:,0]==0][:,1:];b=z[z[:,0]==k][:,1:]
    s=(a[:,16]==0)&(b[:,16]>0)&(a[:,21]>65536)
    for x,y in zip(a[s],b[s]): R.append((y[16]/y[21],y[15]/y[21],f[:-4],int(y[16]),y[:13].sum()/x[:13].sum(), x[:13].sum()/2.1e6))
R.sort()
for r in R: print('m/n %.3f r/n %.3f m/r %.2f %-7s m %d open/seg %.3f seg %.2fms'%(r[0],r[1],r[0]/r[1],r[2],r[3],r[4],r[5]))
