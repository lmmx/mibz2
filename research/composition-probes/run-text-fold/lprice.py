from collections import Counter
from pathlib import Path
import csv
from price import price,screen

def summary(g):
    c=Counter()
    ref={x['id']:x for x in csv.DictReader(open(f'rays-{g}.csv'))}
    for a in csv.DictReader(open(f'lpf-{g}.csv')):
        r=ref.pop(a['id'])
        assert a['H']==r['H'] and a['bands']==r['bands']
        c.update({k:int(v) for k,v in a.items()})
        c.update({k:int(r[k]) for k in ('u','r','area','long')})
    print(g,'missing',len(ref),'seam bound',c['pairs']+c['nonempty'],'events', c['lf'],c['psi'],'allow self',c['lf_self'],c['psi_self'],'budget',c['r']-c['u']+c['bands'])
    return c

def costs(c):
    init=c['u']*.86/1e6
    emit=(1.33*c['u']+price('word_copy_le16')*(c['u']-c['long'])+9.43*c['long']+.017*c['area'])/1e6
    print('init',init,'emit',emit)
    for k in ('lf','psi','lf_self','psi_self'):
        factors=c[k]/1e6
        w=(c['r']-c['u'])/1e6
        print(k,'ns/factor excluding setup and visits and one index access per wide run',(156.375-init-emit-1.33*w)/factors)
        for step in (1.33,4.45,7.4):
            screen(c,f'{k} {step:.2f}',init+1.33*w+factors*step,emit)
    screen(c,'one hop per insertion',c['H']*1.33/1e6+init,emit)
if __name__=='__main__':
    c=summary('train')+summary('test')
    summary('c00')
    summary('c07')
    print('primary',dict(c))
    costs(c)
