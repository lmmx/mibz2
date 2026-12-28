import sys,collections
# instructions that touch more than one field of the state (the two batches' taken as one)
d=collections.defaultdict(dict)
for l in open(sys.argv[1]):
    a=l.split(); n=a[2]
    if n in('recs','syms','pos','stack'): continue
    d[a[0]].setdefault((n,a[1]),(int(a[3]),int(a[4]),' '.join(a[8:])))
for pc,x in d.items():
    if len({k[0] for k in x})>1: print(pc,x)
