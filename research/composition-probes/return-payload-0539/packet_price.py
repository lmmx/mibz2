import sys,csv,collections,gzip,statistics as st
r=collections.defaultdict(collections.Counter)
z=collections.Counter()
for x in csv.DictReader(gzip.open(sys.argv[1],'rt')):
    x={k:int(v) for k,v in x.items()}
    t=x.pop('round')
    z[t]+=1
    r[t].update(x)
assert len(z)==11 and set(z.values())=={117},z
a=r[0]
print('blocks',z[0],dict(a))
print('arena saved',a['pages']*128,'packet bytes',a['quanta']*48,'stock',a['m']*2,
      'cut',1-a['quanta']*48/(a['m']*2),'exposed stores',a['literal']-a['runs'])
for i,t in r.items():
    t['headroom']=t['full']-t['free']
    t['increment']=t['pack']-t['stock']
    t['safe_increment']=t['pack']-t['safe']
    t['net']=t['headroom']-t['increment']
    t['matched_net']=t['headroom']-t['safe_increment']
    print(i,*(f"{t[k]/1e6:.3f}" for k in t if k not in list(t)[:8]))
for k in list(a)[8:]:
    ns=st.median(r[i][k] for i in range(1,11))
    print(k,f'{ns/1e6:.3f} ms',f"{ns/a['m']:.4f} ns/m")
print('historical literal ceiling ms',a['literal']*0.553/1e6)
allrows=list(csv.DictReader(gzip.open(sys.argv[1],'rt')))
f={k:(lambda r,k=k:int(r[k])) for k in ('stock','safe','pack','full','free')}
f.update(headroom=lambda r:int(r['full'])-int(r['free']),
    increment=lambda r:int(r['pack'])-int(r['stock']),
    net=lambda r:int(r['full'])-int(r['free'])-int(r['pack'])+int(r['stock']))
for k,g in f.items():
    print(k,'sum median within block',sum(st.median(map(g,allrows[i+1:i+11])) for i in range(0,len(allrows),11))/1e6)
