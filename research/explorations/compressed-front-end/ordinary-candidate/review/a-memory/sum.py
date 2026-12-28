import re,sys
for f in sys.argv[1:]:
    L=[l for l in open(f)]
    r=[]
    for l in L:
        m=re.search(r'^(\S+) .*at most (-?\d+) bytes \(([-+.\d]+)%\); highest (\d+) (\d+) \(([-+.\d]+)%\).*ends (\d+)',l)
        r.append((int(m[2]),float(m[3]),float(m[6]),int(m[4]),int(m[5]),m[1],int(m[7])))
    print(f,len(r),"files; most bytes over in one order",max(r)[:7],"; largest ratio one order",max(r,key=lambda x:x[1]),"; highest vs highest",max(r,key=lambda x:x[2]),"; different ends",sum(x[6] for x in r))
