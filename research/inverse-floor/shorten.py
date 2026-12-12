from tolls import read
from collections import Counter
from service_model import jobs
def check(name):
    a=read(name);b=read("room");s=Counter()
    assert len(a)==431
    for x,y in zip(a,b):
        assert x["initial"]==y["k"] and x["i"]==y["i"] and x["k"]==x["initial"]+x["added"]
        assert x["work"]==x["k"]*4+8*x["m1"]+24*x["m2"]
        for k in ["m1","m2"]:assert y[k]<=x[k]<=y[k]+x["added"]
        s.update(x)
    print("field x1 peak")
    for k in s:print(k,s[k],max(r[k] for r in a))
    print("service x4 ms",s["work"]*4/49050000,"margin",4114314000-s["work"]*4)
    return a
if __name__=="__main__":check("shorten")
