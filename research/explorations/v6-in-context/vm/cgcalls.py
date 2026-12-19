import sys,re,collections
def parse(p,target):
    names={}; fn=None; cfn=None; res=collections.Counter(); cnt=collections.Counter(); pending=None
    def nm(s):
        m=re.match(r'\((\d+)\)(?: (.*))?',s.strip())
        if not m: return s.strip()
        if m.group(2): names[m.group(1)]=m.group(2)
        return names.get(m.group(1),m.group(1))
    for line in open(p):
        if line.startswith('fn='): fn=nm(line[3:])
        elif line.startswith('cfn='): cfn=nm(line[4:])
        elif line.startswith('calls='):
            pending=int(line.split('=')[1].split()[0])
        elif pending is not None and line[:1].isdigit():
            if target in (cfn or ''):
                cnt[fn]+=pending; res[fn]+=int(line.split()[1])
            pending=None
    return res,cnt
r,c=parse(sys.argv[1],sys.argv[2])
for k,v in r.most_common(8): print(f"{v:>13,} Ir {c[k]:>11,} calls  {k[:100]}")
