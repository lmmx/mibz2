import re,sys
T={};cur=None
for f in sys.argv[1:]:
    for l in open(f):
        m=re.match(r'(t\S+)\s',l)
        if m: cur=m[1]
        n=re.search(r'DRAM (\d+) L3 (\d+) \| output: L2 (\d+) L3 (\d+) DRAM (\d+) \| other core (\d+) \| written back (\d+).*idle ([\d.]+)%',l)
        if n: T[cur.split('/',1)[1]]=list(map(float,n.groups()))
g={}
for k,v in T.items(): c,a=k.rsplit('/',1); g.setdefault(c,{})[a]=v
arms=[a for a in dict.fromkeys(k.rsplit('/',1)[1] for k in T)]; print(f"{'':16}"+''.join(f'{a:>9}' for a in arms)+'   | saved; ms at 17..32 a line, 5..7 a hit, 3000..10000 locks')
for c,d in g.items():
    s=d.get('ship'); o=f'{c:16}'+''.join(f"{d[a][0]:9.0f}" if a in d else ' '*9 for a in arms)+'   |'
    if s:
        for a in arms:
            if a=='ship' or a not in d: continue
            x=s[0]-d[a][0]; w=s[6]-d[a][6]; k=dict(q=.33,ql=.67).get(a,1); o+=f' {a} {x:5.0f} ({(x*12-0-10000*k)/52500*1:.1f}..{(x*25-3000*k)/52500:.1f}) wb {w:.0f}'
    print(o)
