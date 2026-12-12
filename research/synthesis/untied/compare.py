import csv,sys,collections
read=lambda p:[{k:int(v) for k,v in x.items()} for x in csv.DictReader(open(p))]
a=read(sys.argv[1])
b=[x for x in read('../junctions/peel.csv') if x['order']==0]
assert len(a)==len(b)==431
for x,y in zip(a,b):
 assert x['i']==y['block'] and x['n']==y['n']
for s,t in [('arcs','links'),('mass','mass'),('vertices','junctions')]:
 diff=collections.Counter(x[s]-y[t]for x,y in zip(a,b))
 print(s,diff.most_common(6),len(diff))
for p in [[(x,y)for x,y in zip(a,b)if x['n']>100000],list(zip(a,b))]:
 print('blocks',len(p),'joins',sum(x['joins']for x,y in p),'vs individual',sum(y['moves']for x,y in p),'visits',sum(x['work']for x,y in p),'vs individual offers',sum(y['offers']for x,y in p))
for x,y in zip(a,b):
 for s,t in [('arcs','links'),('mass','mass'),('vertices','junctions')]:
    assert x[s]==y[t]+(y['links']>1)
