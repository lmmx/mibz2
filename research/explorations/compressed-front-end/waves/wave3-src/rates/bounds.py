import numpy as np
from fit import counts
# slots and cycles of each part from the 20 simulated Wikidata blocks, fitted on their own counts; bounds for every block
C=counts('w'); P={}
for l in open('many-w-full.txt'):
    c=l.split()
    if c[2]!='SUM': P.setdefault(int(c[2]),{})[int(c[1])]=(float(c[3]),float(c[5]),float(c[7]))
def reg(part,idx,cols,CC):
    ks=sorted(P[part]); A=np.array([[C[k][x] for x in cols]+[1] for k in ks],float); y=np.array([P[part][k][idx] for k in ks]); sc=A.max(0)
    w=np.linalg.lstsq(A/sc,y,rcond=None)[0]/sc
    e=np.abs(A@w-y)/y
    return np.array([[v[x] for x in cols]+[1] for v in CC],float)@w, e.max(), w
for f in 'wh':
    D=[v for v in counts(f).values() if v['taken']=='true']
    S={}
    S['look'],e1,w1=reg(6,1,['quads','ends','odd'],D); S['str'],e2,_=reg(10,1,['sym'],D); S['app'],e3,w3=reg(11,1,['lit','deep','carry'],D); S['strip'],e4,_=reg(12,1,['strips'],D); S['rest'],e5,_=reg(2,1,['strips'],D)
    q=np.array([v['quads'] for v in D],float); ends=np.array([v['ends'] for v in D],float)
    if f=='w':
        ks=sorted(P[6]); print('worst errors of the slot fits',[round(float(x),3) for x in (e1,e2,e3,e4,e5)],'slots a literal %.1f a quad %.1f'%(w3[0],w1[0]))
        mis=np.array([(P[6][k][2],P[11][k][2],C[k]['quads'],C[k]['ends'],C[k]['lit'],C[k]['deep']+C[k]['carry']) for k in ks]); 
        ml=np.linalg.lstsq(mis[:,[3]],mis[:,0],rcond=None)[0]; ma=np.linalg.lstsq(mis[:,[4,5]],mis[:,1],rcond=None)[0]
        print('mispredicts: lookups',ml,'a run end; append',ma,'a literal, a rare one')
    ml_=ml[0]*ends; ma_=ma[0]*np.array([v['lit'] for v in D])+ma[1]*np.array([v['deep']+v['carry'] for v in D])
    mi=ml_+ma_
    chain=28*q
    rest=S['str']+S['strip']+S['rest']
    b={'today':np.maximum(chain,S['look']/4)+(S['app']+rest)/4,
       'append beside':np.maximum(chain,(S['look']+S['app'])/4)+rest/4,
       'structure+strips beside':np.maximum(chain,(S['look']+S['str']+S['strip'])/4)+(S['app']+S['rest'])/4,
       'all three beside':np.maximum(chain,(S['look']+S['app']+S['str']+S['strip'])/4)+S['rest']/4}
    print({'w':'Wikidata','h':'h06'}[f],'means: slots k',{k:round(v.mean()/1e3) for k,v in S.items()},'chain k',round(chain.mean()/1e3),'idle beside the chain k slots',round((4*chain-S['look']).mean()/1e3),'mispredicts',round(mi.mean()))
    for k,v in b.items():
        for nm,c in (('no mispredicts',0),('at 26 cycles',26)):
            t=v+c*mi; print(f'  {k:26s} {nm:16s} file mean {t.mean()/1e3:6.0f} [5% {np.percentile(t,5)/1e3:.0f} 50% {np.percentile(t,50)/1e3:.0f} 95% {np.percentile(t,95)/1e3:.0f}]  less than today {(b["today"]-v).mean()/1e3:.0f}')
