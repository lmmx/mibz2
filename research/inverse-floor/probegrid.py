"""Validate the frozen extraction and the overlap with pilot rows."""
import csv
import gzip
from statistics import median
from collections import Counter,defaultdict

def load(stem='probegrid',blocks=233):
    choices=defaultdict(list)
    with gzip.open(stem+'.tsv.gz','rt')as f:
        for row in csv.DictReader(f,delimiter='\t'):
            v=row.pop('indices')
            d={k:int(t)for k,t in row.items()}
            d['indices']=()if v=='-'else tuple(int(t)for t in v.split(','))
            g=choices[d['block']]
            if g:assert d['first']>=g[-1]['last']+32
            assert d['first']<=d['last']and len(d['indices'])==d['twists']
            assert d['group']==len(g)+1 and list(d['indices'])==sorted(set(d['indices']))
            assert d['orders0']*d['orders1']>=1<<34
            assert min(d['orders0'],d['orders1'])>=65536
            assert d['tested0']==min(130000,d['orders0'])
            assert d['tested1']<=min(260000,d['orders1'])
            if not d['twists']:assert d['tested1']==min(260000,d['orders1'])
            assert d['moves']==2*(d['tested0']*d['inside']+d['tested1']*d['outside'])
            g.append(d)
    assert blocks is None or len(choices)==blocks
    return choices

def stats(x):
    x=sorted(x)
    return min(x),x[len(x)//10],median(x),x[9*len(x)//10],max(x),sum(x)

def pilot():
    with open('spatial.tsv')as f:
        return [{k:int(v)for k,v in row.items()}for row in csv.DictReader(f,delimiter='\t')]

if __name__=='__main__':
    q=load()
    for x in pilot():
        row=q[x['block']][x['group']-1]
        for k in row:
            if k!='indices':assert row[k]==x[k]
    attempts=[x for g in q.values()for x in g]
    results=[x for x in attempts if x['indices']]
    print('min p10 median p90 max sum')
    for k,fn in [('groups',len),('hits',lambda g:sum(bool(x['indices'])for x in g)),
                 ('null',lambda g:sum(not x['indices']for x in g))]:
        print(k,*stats(fn(g)for g in q.values()))
    print('all group span',*stats(x['last']+1-x['first']for x in attempts))
    for k in ('inside','outside','tested0','tested1','moves'):
        print(k,*stats(x[k]for x in attempts))
    print('twists in hits',*stats(x['twists']for x in results))
    summaries=[]
    for line in open('probegrid.log'):
        if line[0].isdigit():summaries.append(list(map(int,line.split())))
    assert len(summaries)==len(q)and {x[0]for x in summaries}==set(q)
    for i,j,h,_,_,_ in summaries:
        assert len(q[i])==j and sum(bool(y['twists'])for y in q[i])==h
    print('rejected horizons of at least 40 choices',sum(x[3]for x in summaries))
    print('tree trials',sum(x[4]for x in summaries))
