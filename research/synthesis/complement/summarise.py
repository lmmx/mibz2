import csv
def show(name):
    rows=[{k:int(v) for k,v in x.items()} for x in csv.DictReader(open(name))]
    for s in (0,1):
        print('merged',s)
        data={k:[r for r in rows if r['k']==k and r['merged']==s] for k in (1,2,4,8,16)}
        print('k',*[str(k) for k in data])
        for field in list(rows[0])[3:]:
            print(field,*[sum(r[field] for r in v) for v in data.values()])
        for field in ['names','nonempty','bits']:
            print('max'+field,*[max(r[field] for r in v) for v in data.values()])
if __name__=='__main__':show('read.csv')
