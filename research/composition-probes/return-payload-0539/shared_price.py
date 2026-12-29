"""Process counters under two user-space thread interleavings, cache model only."""
from pathlib import Path
import gzip,re,sys
from traffic_price import cg

arms=['stock','fr','f1','fj1']
def get(p,q,arm):
    name='shared-'+str(q)+'-'+arm
    z=p/(name+'.cg.gz')
    s=gzip.open(z,'rt').read()
    assert all(line in s for line in [
        'desc: LL cache: 20971520 B, 64 B, 20-way associative',
        'desc: Trigger: Program termination',
        '/'+arm+'-direct ', '/train.bz2 - 1 10 1',
        ' ILdmr DLdmr DLdmw '])
    assert re.fullmatch(r'ok 0 10 [0-9]+ 105300105 fe5074d5654dddc1\n',(p/(name+'.out')).read_text())
    r=cg(z)
    for rec in ('totals','summary'):
        c=r[rec]
        c['all']=c['ILmr']+c['data']
        c['dirty']=c['ILdmr']+c['DLdmr']+c['DLdmw']
        c['ops']=c['Ir']+c['Dr']+c['Dw']
    # Callgrind attributes some counts differently to D and I between these.
    # Always publish both views, and check all LL misses vs the simulator's log.
    t=r['totals']
    log=(p/(name+'.log')).read_text()
    x=re.search(r'LL misses:\s+([0-9,]+)',log)
    assert t['all']==int(x.group(1).replace(',',''))
    return r
def score(p):
    keep=True
    for q in (25000,100000):
        raw={a:get(p,q,a) for a in arms}
        for k in ('totals','summary'):
            w={a:r[k] for a,r in raw.items()}
            keys='Ir Dr Dw d1 DLmr DLmw ILmr data all ILdmr DLdmr DLdmw dirty Bcm'.split()
            print(q,k,*keys)
            for a,t in w.items():
                print(a,*[t[b] for b in keys])
            for a,b in (('fr','stock'),('f1','fr'),('fj1','fr'),('fj1','f1')):
                print(a,'/',b,*[f'{v}={w[a][v]/w[b][v]-1:+.5%}' for v in ('Ir','ops','d1','data','all','dirty','Bcm')])
            t,b=w['fj1'],w['fr']
            ok=t['data']<=0.95*b['data'] and t['Ir']<=1.02*b['Ir']
            cal=(w['fr']['data']<w['stock']['data'] and w['fr']['dirty']<w['stock']['dirty'])
            if k=='totals': keep=keep and ok and cal
            print('calibration direction',cal,'J work/LL',ok)
    print('paired direction + total gate', keep)
if __name__=='__main__':score(Path(sys.argv[1]))
