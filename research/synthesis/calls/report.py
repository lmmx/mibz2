import csv
def show(name):
    rows=[{k:int(v) for k,v in x.items()} for x in csv.DictReader(open(name))]
    print('all',len(rows))
    print('field sum min max')
    for k in list(rows[0])[1:]:
        x=[r[k] for r in rows]
        print(k,sum(x),min(x),max(x))
if __name__=='__main__':show('actual.csv')
