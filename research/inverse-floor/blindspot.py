import csv,statistics
r=[{k:int(v) for k,v in d.items()} for d in csv.DictReader(open('blindspot.tsv'),delimiter='\t')]
g=[d for d in r if d['pairs']]
assert len(r)==431 and len(g)==233
for k in ['n','bytes','local','common','safe','adjacent','sibling','pairs','sibheld','slots','maxspan','short','shortmass','empty','left','right','both','fraction']:
    a=[min(d['left'],d['right']) if k=='both' else d['start']/d['bits'] if k=='fraction' else d[k] for d in g]
    print(k,sum(a),min(a),statistics.median(a),max(a),sum(v!=0 for v in a))
print('left AND right >= at least',[(k,sum(min(d['left'],d['right'])>=k for d in g)) for k in [16,17,18,19,20,21]])
