import re, sys
path=sys.argv[1]; targets=sys.argv[2:]
names={}; events=None; cur=None; callee=None; pend=False; out={}
def nm(t):
    m=re.match(r'\((\d+)\)(?:\s+(.*))?',t)
    if not m: return t
    if m.group(2): names[m.group(1)]=m.group(2)
    return names[m.group(1)]
for line in open(path):
    line=line.rstrip('\n')
    if line.startswith('events:'): events=line.split()[1:]; continue
    if line.startswith('fn='): cur=nm(line[3:]); pend=False; continue
    if line.startswith('cfn='): callee=nm(line[4:]); continue
    if line.startswith('calls='): pend=True; continue
    if not line or not (line[0].isdigit() or line[0] in '+-*'): continue
    if pend:
        pend=False
        if any(t in callee for t in targets):
            c=[int(x) for x in line.split()[1:]]
            a=out.setdefault((callee[:30],cur[:90]),[0]*len(events))
            for i,v in enumerate(c): a[i]+=v
ix={e:i for i,e in enumerate(events)}
d=lambda c:64*sum(c[ix[e]] for e in ('ILmr','DLmr','DLmw','ILdmr','DLdmr','DLdmw'))/1e6
for k,c in sorted(out.items(),key=lambda kv:-d(kv[1]))[:14]:
    print(f"{d(c):7.1f}MB Ir {c[ix['Ir']]/1e6:8.1f}M  {k[0]} <- {k[1]}")
