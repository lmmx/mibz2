import sys,collections
def rd(f):
    d=collections.OrderedDict()
    for l in open(f):
        if l.startswith('#'): continue
        c=l.rstrip().split('\t'); 
        if int(c[1])>=100: continue
        d.setdefault(c[0],{})[int(c[1])]=[int(x) for x in c[2:12]]
    return d
def go(k):
    a,b=rd(f'o-S-{k}.txt'),rd(f'o-FIN-{k}.txt')
    base=None
    for n in a:
        t=lambda d,i:sum(v[i] for v in d[n].values())/2e3
        fe=lambda d,i:(d[n][1][i]+d[n].get(2,[0]*10)[i])/2e3
        s=t(a,0)-t(b,0)
        base=base if base is not None else s
        rest=s-(fe(a,0)-fe(b,0))
        print(f"{n:9} S {t(a,0):8.1f} N {t(b,0):8.1f} saved {s:7.1f} ({s-base:+6.1f}) front end {fe(a,0):7.1f} {fe(b,0):7.1f} saved {fe(a,0)-fe(b,0):7.1f} rest {rest:6.1f} | fe misp {fe(a,3):.1f} {fe(b,3):.1f} alias {fe(a,6):.1f} {fe(b,6):.1f} order {fe(a,7):.2f} {fe(b,7):.2f} pgL {fe(a,8):.2f} {fe(b,8):.2f} pgS {fe(a,9):.2f} {fe(b,9):.2f}")
for k in sys.argv[1:]: print(k); go(k)
