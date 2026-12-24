import csv
from collections import Counter
from price import price, screen

def load(group):
    counts=Counter()
    for row in csv.DictReader(open('quotient-'+group+'.csv')):
        if row['open']=='1':
            a={k:int(v) for k,v in row.items()}
            assert a['covered']==a['n'] and a['cycle_runs']==0
            assert 2*a['q']-a['groups']==a['intersections']
            counts.update(a)
    return counts

if __name__=='__main__':
    c=Counter()
    for f in ['train','test','c00','c07']:
        a=load(f)
        print(f,dict(a))
        if f in ['train','test']:
            c+=a
    print(dict(c))
    def cost(k,name):return c[k]*price(name)/1e6
    pull=cost('r','rand_hop_mlp_open_l2')
    screen(c,'area expansion',0,cost('area','rand_hop_mlp_open_l2'))
    screen(c,'direct chain pull',pull)
    screen(c,'residual scalar w/put',pull+cost('intersections','elim_step_l2_v6')+cost('intersections','put_inline_le16'))
    screen(c,'pull + 2-strip setup',pull+cost('q','elim_construct_strip')+cost('intersections','elim_step_l2_v6'))
