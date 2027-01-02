import re,sys
T={};cur=None
for f in sys.argv[2:]:
    for l in open(f):
        m=re.match(r'(t\S+)\s',l)
        if m: cur=m[1]
        m=re.search(r'swept (\d+) of which absent (\d+)',l)
        if m: fl=int(m[2])
        n=re.search(r'scratch: DRAM (\d+) L3 (\d+).*written back (\d+)',l)
        if n: d=T[cur]=dict(tot=int(n[1]),reads=int(n[1])-fl,fill=fl,L3=int(n[2]),wb=int(n[3]))
        n=re.search(r'DRAM by unit(.*)',l) or re.search(r'v2 units DRAM(.*)',l)
        if n: d.update({'u'+a:int(b) for a,b in re.findall(r'(\d):(\d+)',n[1])})
        n=re.match(r'    (own scratch|links|tape|dictionary|ll|page list)\s+plan L3\s+(\d+) DRAM\s+(\d+).*finish L3\s+(\d+) DRAM\s+(\d+)',l)
        if n: d[n[1].split()[0]]=int(n[3])+int(n[5]); d[n[1].split()[0]+'L3']=int(n[2])+int(n[4])
for k,d in T.items():
    if re.search(sys.argv[1],k):
        ow=d.get('own',0); rest=ow-sum(d.get('u'+x,0) for x in '1238')
        print(f"{k:24s} reads {d['reads']:6d} L3 {d['L3']} wb {d['wb']} syms {d.get('u1',-1)} queues {d.get('u2',-1)} strips {d.get('u3',-1)} words {d.get('u8',0)} links {d['links']} tape {d['tape']-d['fill']} dict {d['dictionary']} ll {d['ll']} pl {d['page']} ownrest {rest} fill {d['fill']}")
