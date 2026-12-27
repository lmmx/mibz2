"""Scratch lines read a full block less the ones the fill takes, by cell and arm: tab.py OUT..."""
import re,sys
D={}
for p in sys.argv[1:]:
    cur=None
    for l in open(p):
        m=re.match(r'(t\S*)/(\S+?)/(\S+?)/(\S+)\s+(.*)',l)
        if m: cur=(m[2],m[3],m[4]); D[cur]=l
        elif cur: D[cur]+=l
arms=sorted({k[2] for k in D}); cells=[(a,b) for a in ('lru','qlru','random') for b in ('file','s1','s2')]
print('cell',*arms); tot={}
for c in cells:
    r=[]
    for a in arms:
        t=D.get(c+(a,)); 
        if not t: r.append('-'); continue
        q=re.search(r'scratch: DRAM (\d+)',t); w=re.search(r'of which absent (\d+)',t); b=re.search(r'written back (\d+)',t)
        dc=re.search(r'dictionary\s+plan L3\s+\d+ DRAM\s+(\d+).*?finish L3\s+\d+ DRAM\s+(\d+)',t)
        v=int(q[1])-(int(w[1]) if w else 0); tot.setdefault(a,[]).append(v); r.append(f'{v} (dict {int(dc[1])+int(dc[2])}, wb {b[1]})')
    print('/'.join(c),*r,sep='  ')
print('mean',{a:round(sum(v)/len(v)) for a,v in tot.items()})
