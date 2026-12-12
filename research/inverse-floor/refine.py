from tolls import read
from collections import Counter
a=read("refine")
v=read("variable_all")
assert len(a)==sum(x["cycles"] for x in v[::2])
assert sum(x["raw_weak"] for x in a)==sum(x["stuck"] for x in v[::2])
print("mode weak exact rescued gain_over_raw loss_vs_raw still_deficient unsettled_vertices first_under_65")
for m in ("raw","exit","entry","both"):
    weak=[x for x in a if x[m+"_weak"]]
    z=[x for x in weak if x[m+"_left"]]
    assert all(x[m+"_left"]<=x[m+"_weak"] for x in a)
    print(m,len(weak),len(z),len(weak)-len(z),
          len([x for x in a if x["raw_left"] and not x[m+"_left"]]),
          len([x for x in a if not x["raw_left"] and x[m+"_left"]]),
          len([x for x in a if x["raw_left"] and x[m+"_left"]]),
          sum(x[m+"_left"] for x in a),sorted(Counter(x["p"] for x in z if x["p"]<=64).items()))
    print("rescues",[(x["i"],x["p"]) for x in weak if not x[m+"_left"]][:8])
print("profiles across exact",sorted(Counter(tuple(int(x[m+"_left"]>0) for m in ("raw","exit","entry","both")) for x in a).items()))
