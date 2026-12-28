import sys,re
for f in sys.argv[1:]:
    l3=55; name=None; got={}
    def out():
        if got: print(f"{name:20} l3={l3} "+" ".join(f"{k}:{got[k]/1000:,.1f}" for k in (2,11,8,9,10,3,4) if k in got)+f" | {sum(got.values())/1000:,.1f}")
    for l in open(f):
        m=re.match(r"== (\w+) (\w+) (\d+)",l)
        if m: name="-".join(m.groups())
        m=re.match(r"-- l3=(\d+)",l)
        if m: out(); got={}; l3=int(m[1])
        m=re.match(r"\s+(\d+)\s+(\d+)\s",l)
        if m and int(m[1])<100 and int(m[1]) not in (1,6): got[int(m[1])]=int(m[2])
    out()
