from collections import Counter
from tolls import read
def verify():
    a=read("pair");p=read("pathsense")
    for h in (1,2):
        b=read("walkpair"+str(h))
        assert len(b)==431
        s=Counter()
        for r,t,y in zip(a,b,p[h::3]):
            for k in ["i","n","k","decoded","active","odd","groups"]:assert r[k]==t[k]
            assert t["edges"]==y["arcs"] and t["unknown"]==y["stuck"] and t["space"]==y["size"]
            # Different zero signature. pathsense starts with the one-step
            # permutation and walkpair starts with the F-rank position.
            assert bool(t["rounds"])==bool(t["unknown"]) and y["solutions"]==1
            assert not (t["flips"] or t["trials"] or t["retries"])
            s.update(t)
        print(h,sorted(s.items()),"direct orbit",[(t["i"],t["rounds"]) for t in b if t["rounds"]])
if __name__=="__main__":verify()
