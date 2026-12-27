import sys,re,collections
def load(p):
    names={};cur=None;t=collections.Counter();skip=False;inh=False
    for l in open(p):
        l=l.rstrip("\n")
        m=re.match(r"fn=\((\d+)\)(?: (.*))?",l)
        if m:
            if m[2]: names[m[1]]=m[2]
            cur=m[1];continue
        m=re.match(r"cfn=\((\d+)\)(?: (.*))?",l)
        if m:
            if m[2]: names[m[1]]=m[2]
            continue
        if l.startswith("calls="): skip=True;continue
        if re.match(r"^[+\-*\d]",l):
            if skip: skip=False;continue
            if cur is None: continue
            f=l.split(); t[cur]+=int(f[1]) if len(f)>1 else 0
    o=collections.Counter()
    for k,v in t.items():
        n=re.sub(r"::h[0-9a-f]{16}|'\d+","",names[k]); o[n]+=v
    return o
a,b=load(sys.argv[1]),load(sys.argv[2]); print(sum(a.values()),sum(b.values()))
r=sorted(((b[k]-a[k],a[k],b[k],k) for k in set(a)|set(b)),key=lambda x:-abs(x[0]))
for x in r[:16]: print(*x[:3],x[3][:150])
if len(sys.argv)>3:
    print("TOP");[print(v,k[:140]) for k,v in b.most_common(14)]
