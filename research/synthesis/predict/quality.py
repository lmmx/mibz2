import csv
def load(file):
    return [{k:int(v)for k,v in r.items()}for r in csv.DictReader(open(file))if int(r['n'])>=500000]
def index(r):
    return r['block'],r['cost'],r['toll']
x=load('local.csv')
a={index(r):r['objective']for r in load('cut.csv')}
fields=[k for k in x[0]if k not in ('cost','block','n','r','toll','policy')]
print('price toll policy',*fields,'loss','improvement')
for c,t in sorted({(r['cost'],r['toll'])for r in x}):
    for i in range(5):
        h=[r for r in x if r['cost']==c and r['toll']==t and r['policy']==i]
        z=[sum(r[k]for r in h)for k in fields]
        assert all(r['objective']>=a[index(r)]for r in h)
        opt=sum(a[index(r)]for r in h)
        if not i:base=z[-1]
        print(c,t,i,*z,z[-1]-opt,round((base-z[-1])/(base-opt),4))
