import json,sys,math,collections,statistics as st
T={2:12.706,3:4.303,4:3.182,5:2.776,6:2.571,7:2.447,8:2.365,9:2.306,10:2.262,12:2.201,15:2.145,16:2.131,20:2.093}
D=collections.defaultdict(dict); H=collections.defaultdict(set); R=collections.defaultdict(list)
for f in sys.argv[2:]:
    for l in open(f):
        j=json.loads(l)
        if 'arm' not in j: continue
        k=(j['corpus'],j['arm'].split('@')[0],j['threads'])
        b=j['arm'].split('-')[-1] if '@' in j['arm'] else '?'
        D[k].setdefault(b,{})[(f,j['round'])]=j['wall']; R[k+(b,)].append(j['rss_kb'])
        H[k[0]].add(j['hash'])
ref=sys.argv[1]
print({k:len(v) for k,v in H.items()})
for k in sorted(D):
    base=D[k][ref]; s=f'{k[0]:14}{k[1]:15}{k[2]} {1e3*st.median(base.values()):8.1f}ms {st.median(R[k+(ref,)])/1024:5.0f}M'
    for b,v in D[k].items():
        if b==ref: continue
        x=[math.log(v[i]/base[i]) for i in v if i in base]; m=st.mean(x); h=T.get(len(x),2)*st.stdev(x)/math.sqrt(len(x))
        s+=f' | {b} {math.exp(m):.3f} [{math.exp(m-h):.3f},{math.exp(m+h):.3f}] {st.median(R[k+(b,)])/1024:4.0f}M'
    print(s)
