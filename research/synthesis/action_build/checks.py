import csv,sys,collections
d=[{k:int(v)for k,v in l.items()}for l in csv.DictReader(open(sys.argv[1]))]
p={(int(l['block']),int(l['book'])):l for l in csv.DictReader(open(sys.argv[2]))}
assert len(p)==1606
for mode in range(2):
    r=[l for l in d if l['method']==mode]
    assert len(r)==1606
    print('mode',mode,*[(k,sum(l[k] for l in r))for k in 'bits words miss slots tables keys pairs atoms patches'.split()])
    print('banks',sorted(collections.Counter(l['tables']for l in r).items()))
    if not mode:
        wrong=more=0
        for l in r:
            t=p[l['block'],l['book']]
            wrong+=l['h']!=int(t['h'])
            more+=l['tables']>int(t['banks'])
        print('other ceiling',wrong,'excess table count',more)
        assert wrong==0
