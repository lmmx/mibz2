import csv,sys
d=[{k:int(v) for k,v in x.items()}for x in csv.DictReader(open(sys.argv[1]))]
assert len(d)==862
for rev in (0,1):
    r=[x for x in d if x['rev']==rev]
    assert [x['block']for x in r]==list(range(431))
    assert all(x['period']==x['n'] for x in r)
    print('against LF' if rev else 'with LF')
    print('totals',*(f'{k}={sum(x[k] for x in r)}' for k in 'n r arc cuts live words split add copy cap self repeat rings'.split()))
    print('maxima',*(f'{k}={max(x[k] for x in r)}' for k in 'r arc depth cuts live words maxlen peak chain'.split()))
    print('all packed?',sum((x['live']-1).bit_length()+(x['words']-1).bit_length()<=32 for x in r))
    print('store',sum(x['add']+x['copy']+4*x['words']+4*x['live']for x in r))
