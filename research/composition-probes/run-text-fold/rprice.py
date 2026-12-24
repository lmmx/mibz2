from collections import Counter
import csv
from price import screen,price

def summary(g):
    c=Counter()
    rows=list(csv.DictReader(open('rays-'+g+'.csv')))
    for a in rows:
        c.update({k:int(v) for k,v in a.items()})
    print(g,len(rows),dict(c))
    return c

def costs(c):
    init=c['u']*.86/1e6
    emit=(1.33*c['u']+price('word_copy_le16')*(c['u']-c['long'])+9.43*c['long']+.017*c['area'])/1e6
    print('init',init,'emit',emit)
    for key in ['H','fwd','rev','best','middle']:
        steps=c[key]+c['bands']
        print(key,'ns/search to save 20 ms, locate only',(156.375-init-emit)*1e6/steps)
        for price_step in [1.33,4.45]:
            screen(c,f'{key} {price_step:.2f}',init+steps*price_step/1e6,emit)
    print('rescue event cap',c['r']-c['u']+c['bands'])
if __name__=='__main__':
    c=summary('train')+summary('test')
    summary('c00')
    summary('c07')
    print('primary',dict(c))
    costs(c)
