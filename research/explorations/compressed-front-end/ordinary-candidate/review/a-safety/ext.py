import collections,sys
d=collections.OrderedDict()
for l in open(sys.argv[1]):
    a=l.split(); n=a[2]; lo,hi=int(a[3]),int(a[4]); k=a[1]
    e=d.setdefault((n,k),[lo,hi,a[6]]); e[0]=min(e[0],lo); e[1]=max(e[1],hi)
for (n,k),e in sorted(d.items()): print(n,k,e)
