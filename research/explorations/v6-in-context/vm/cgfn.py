import sys,re,collections
def load(p):
    d=collections.Counter(); fn=None; fl=None
    for line in open(p):
        if line.startswith('fl='): fl=line[3:].strip()
        elif line.startswith('fn='): fn=line[3:].strip()
        elif line[:1].isdigit():
            parts=line.split()
            if len(parts)>=2: d[fn]+=int(parts[1])
    return d
a=load(sys.argv[1]); b=load(sys.argv[2])
keys=set(a)|set(b)
rows=sorted(keys,key=lambda k:-(abs(b[k]-a[k])))
print('total',sum(a.values()),sum(b.values()),sum(b.values())-sum(a.values()))
for k in rows[:25]: print(f"{a[k]:>13,} {b[k]:>13,} {b[k]-a[k]:>+13,}  {k[:110]}")
