import glob,struct,collections,sys
d=[]
for p in sorted(glob.glob(sys.argv[1]+'/*.bands')):
    x=open(p,'rb').read()
    _,_,m,_,nb,nc=struct.unpack_from('<6I',x)
    cnt=collections.Counter(x[-m:])
    g=[];k=0
    for a,n in sorted(cnt.items()):
        if k+n>65536:g.append(k);k=0
        k+=n
    g.append(k)
    d.append((m,len(g),max(g),max(cnt.values()),max(cnt,key=cnt.get)))
print(len(d),max(d),max(v[3]for v in d))
print('pages ordered',collections.Counter(v[1]for v in d))
print('largest letter',collections.Counter(v[4]for v in d).most_common(8))
print('excess',[(m,i,k,l)for m,i,_,k,l in d if k>65536 or i>4])
