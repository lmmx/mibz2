import csv,sys
a=list(csv.DictReader(open(sys.argv[1])))
r=list(csv.DictReader(open('checks.csv')))
print(*list(a[0])[1:])
for b in ('0','32'):
 v=[x for x in a if x['b']==b]
 z=[x for x in r if x['k']=='O'and x['b']==b]
 assert [int(x['i'])for x in v]==list(range(431))
 for x,y in zip(v,z):
    for k,f in [('top','top'),('levels','levels'),('calls','q'),('two','two')]:
        assert x[k]==y[f],(x['i'],b,x[k],y[f])
    assert int(x['actual'])>=int(y['lo'])
 print(b,*[(max if k=='top'else sum)(int(x[k])for x in v)for k in list(v[0])[2:]])
