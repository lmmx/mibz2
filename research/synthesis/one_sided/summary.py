import collections, csv
a=collections.defaultdict(collections.Counter)
for x in csv.DictReader(open('oracle.csv')):
    y=a[int(x['k'])]
    for k,u in x.items():
        if k.startswith('max') or k=='longest': y[k]=max(y[k],int(u))
        elif k not in ('k','block'): y[k]+=int(u)
    y['blocks']+=1
print(a[0])
for k,y in a.items():
    print(k, *(y[w] for w in 'mixed stops groups switches minority longest max_group'.split()))
for file in ('direct.csv','cover.csv'):
    a=collections.Counter()
    for x in csv.DictReader(open(file)):
        if int(x['n'])>=500000:
            a.update({k:int(v) for k,v in x.items() if k not in ('block','maxdepth')})
    print(file, a)
for mode in (0,1):
    a=collections.Counter()
    for x in csv.DictReader(open('names.csv')):
        if int(x['n'])>=500000 and int(x['mode'])==mode:
            a.update({k:int(v) for k,v in x.items() if k not in ('block','mode')})
    print('names',mode,a)
res=collections.defaultdict(collections.Counter)
c={int(x['block']):x for x in csv.DictReader(open('cover.csv'))}
for x in csv.DictReader(open('descend.csv')):
    v=c[int(x['block'])]
    if int(x['n'])>=500000:
        arm=int(x['shift']),int(x['tie'])
        if arm==(-1,0):
            assert (x['u'],x['v'])==(v['big_u'],v['big_v'])
        if arm==(-1,1):
            assert (x['u'],x['v'])==(v['big2_u'],v['big2_v'])
        if arm==(5,0):
            assert x['u']==v['u']
        assert int(x['selected'])>=int(v['opt'])
        res[arm].update({k:int(t) for k,t in x.items() if k not in ('block','shift','tie','m','n','wires','bands','maxlen','peak')})
        res[arm]['peak']=max(res[arm]['peak'],int(x['peak']))
for k,v in res.items():print(k,v)
v=collections.Counter()
for x in csv.DictReader(open('meet.csv')):
    row=c[int(x['block'])]
    assert int(x['total'])>=int(row['opt'])
    if int(x['n'])>=500000:
        v.update({k:int(t) for k,t in x.items() if k not in ('block','crc','peak','max_live')})
        for k in ('peak','max_live'):v[k]=max(v[k],int(x[k]))
print('meet',v)
for mode in (0,1):
    v=collections.Counter()
    for x in csv.DictReader(open('ends.csv')):
        if int(x['n'])<500000 or int(x['tie'])!=mode:
            continue
        row=c[int(x['block'])]
        assert (x['u'],x['v'])==((row['big2_u'],row['big2_v']) if mode else (row['big_u'],row['big_v']))
        v.update({k:int(t) for k,t in x.items() if k not in ('block','crc','peak','tie','n','m','bands','wires','out')})
        v['peak']=max(v['peak'],int(x['peak']))
    print('ends',mode,v)
