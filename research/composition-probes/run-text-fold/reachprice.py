from collections import Counter,defaultdict
import csv

def summary(groups):
    total=defaultdict(Counter)
    depth=0
    for group in groups:
        for r in csv.DictReader(open('reach-'+group+'.csv')):
            a={k:int(v) for k,v in r.items()}
            depth=max(depth,a['depth'])
            total[a['passes']].update(a)
    print(groups,'max depth',depth)
    for k,c in total.items():
        print(k,c['alive'],c['ranges'],c['kept'],c['used'],round(536.21*c['kept']/c['records'],2))
if __name__=='__main__':
    for groups in [['train'],['test'],['c00'],['c07'],['train','test']]:
        summary(groups)
