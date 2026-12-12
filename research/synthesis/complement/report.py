import csv
def show(name):
    rows=[{k:int(v) for k,v in x.items()} for x in csv.DictReader(open(name))]
    data={k:[r for r in rows if r['k']==k] for k in (1,2,4,8,16)}
    print('k',*[str(k) for k in data])
    for field in list(rows[0])[2:]:
        print(field,*[sum(r[field] for r in v) for v in data.values()])
    for field in ['n','parts','height','peak','span','active']:
        print('max'+field,*[max(r[field] for r in v) for v in data.values()])
    print('fits16',*[sum(r['n']<=65536 for r in v) for v in data.values()])
if __name__=='__main__':show('actual.csv')
