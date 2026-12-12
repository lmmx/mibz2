import csv,sys
a=[{k:int(v)for k,v in x.items()} for x in csv.DictReader(open(sys.argv[1]))]
assert len(a)==8620
print('method bits at-most nonfit extra worstblock')
for form in range(4):
    for b in range(5):
        d=[x for x in a if x['form']==form and x['b']==b]
        assert len(d)==431 and sum(z['slots']for z in d)==35995092
        h=max(d,key=lambda x:x['worst'])
        print('TRXA'[form],b,h['worst'],sum(z['worst']>16384 for z in d),sum(z['count']-z['words'] for z in d),h['i'])
