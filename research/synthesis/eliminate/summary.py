import csv,sys
d=[{k:(v if k=='order' else int(v)) for k,v in x.items()} for x in csv.DictReader(open(sys.argv[1]))]
assert len(d)==431*12
print('fix k cuts live join tie both work short copy words one store peak longest maxlive')
for m in [0,1]:
 for k in 'LRHSDB':
    r=[x for x in d if x['order']==k and x['fixed']==m]
    assert len(r)==431
    s=lambda i:sum(x[i] for x in r)
    assert s('n')==209706557
    print(m,k,*map(s,'cuts live join tie both work short copy words one store'.split()),*[max(x[i]for x in r)for i in ('frontier','maxlen','live')])
