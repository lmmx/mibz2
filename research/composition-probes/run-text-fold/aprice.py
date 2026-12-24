import csv
from collections import Counter
from lprice import summary

def read(g):
    c=Counter()
    for r in csv.DictReader(open(f'anchors-{g}.csv')):
        c.update({k:int(v) for k,v in r.items()})
    return c

def report(groups):
    c=sum(map(read,groups),Counter())
    d=sum(map(summary,groups),Counter())
    limit=d['r']-d['u']+d['bands']
    print('budget',limit)
    print('policy total literal copy full partial copy_letters record_changes room')
    for direc in ('lf','psi'):
        for mode in ('first','last','near','whole','cold'):
            key=direc+'_'+mode
            f,copies,full,b,checks,mins=[c[key+'_'+k] for k in ('f','copies','full','bytes','checks','mins')]
            assert b+f-copies==d['H']
            print(key,f,f-copies,copies,full,copies-full,b,mins,limit-f)
if __name__=='__main__':
    for groups in (['train'],['test'],['train','test'],['c00'],['c07']):
        report(groups)
