from tolls import read
from collections import Counter
a=read("pathsense");b=read("signature")
assert len(a)==3*len(b)==3*431
for h in range(3):
    z=a[h::3]
    for x,y in zip(z,b):
        assert x["mode"]==h and x["i"]==y["i"] and x["groups"]==y["groups"]
        if not h:
            for p,q in zip("arcs stuck ties size solutions first".split(),"arcs unknown ties size solutions saved".split()):
                assert x[p]==y[q]
    print("mode",h)
    for k in "arcs pairs self paths steps depth terms stuck cycle scc largest ties size rounds".split():
        print(k,sum(x[k] for x in z),max(x[k] for x in z))
    print("cyclic blocks",[(x['i'],x['stuck'],x['scc'],x['rounds'],x['size'],x['solutions']) for x in z if x["stuck"]])
    print("solutions",sorted(Counter(x['solutions'] for x in z).items()),"orbit miss",[x['i'] for x in z if not x['hit']])
