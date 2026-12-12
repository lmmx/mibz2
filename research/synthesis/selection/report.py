from collections import defaultdict
import csv
def report(name):
    a=defaultdict(list)
    for v in csv.DictReader(open(name)):
        row={k:int(t) for k,t in v.items()}
        a[(row['join'],row['gap'])].append(row)
    print('rates',*a)
    for f in ['price','threshold','visits','joins','labels','visible','frags','selected','flat','packed','arrivals','departures','bytes']:
        print(f,*[sum(r[f] for r in v) for v in a.values()])
    print('better',*[sum(r['threshold']>r['price'] for r in v) for v in a.values()])
if __name__=='__main__':report('actual.csv')
