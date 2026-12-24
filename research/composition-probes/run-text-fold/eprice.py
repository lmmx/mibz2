from collections import Counter
import csv
from price import screen,price

def summary(group):
    c=Counter()
    rounds=Counter()
    for row in csv.DictReader(open(f'external-{group}.csv')):
        if row['open']=='1':
            a={k:int(v) for k,v in row.items()}
            rounds[a['rounds']]+=1
            if a['ok']:
                assert a['mass']+a['u']==a['n']
            c.update(a)
    print(group,dict(c),dict(rounds))
    return c

def costs(c):
    init=c['u']*.86/1e6
    common=(price('rand_hop_mlp_open_l2')*c['arcs']+4.5*c['groups']+price('put_byte')*c['material'])/1e6
    emit=(price('word_copy_le16')*(c['u']-c['long'])+9.43*c['long']+.017*c['area'])/1e6
    for name,route,visit in [('low',.52,1.33),('group',4.5,1.33),('large',.52,4.45),('both',4.5,4.45)]:
        screen(c,name,init+common+route*c['overlay']/1e6,emit+visit*c['u']/1e6)
    print('singleton',init,'common',common,'emit excl. visit',emit)

if __name__=='__main__':
    c=summary('train')+summary('test')
    summary('c00')
    summary('c07')
    print('primary',dict(c))
    if c['open']==c['ok']:
        costs(c)
