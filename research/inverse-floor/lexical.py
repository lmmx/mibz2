from skips import sums
from sys import argv

keep="n occ classes str comp compB selected separate covered single refs patch literal extra spans ops bytes"
key="h end rate gate mode"
data=sums("lexical",key,keep)
assert len(data)==560
passed=lambda d: d["bytes"]<=75291579 and d["ops"]<=9022856
def result(k):
    v=data[k]
    return " ".join(map(str,[*k,*(v[x] for x in keep.split()[6:]),int(passed(v))]))
print("screen",sum(map(passed,data.values())),"of",len(data))
print(key,*keep.split()[6:],"pass")
for h in sorted(set(k[0] for k in data)):
    candidates=[k for k in data if k[0]==h]
    print(result(min(candidates,key=lambda k:(not passed(data[k]),data[k]["bytes"],data[k]["ops"],k))))
for t in (0,1):
    print("terminal",t)
    for mode in range(4):
        candidates=[k for k in data if k[1]==t and k[-1]==mode]
        print("frontier",result(min(candidates,key=lambda k:(not passed(data[k]),data[k]["bytes"],data[k]["ops"],k))))
for x in ("bytes","ops"):
    for m in ("all","causal","equal","h16"):
        vals=[k for k in data if passed(data[k]) and (m=="all" or (m=="causal" and not data[k]["patch"]) or (m=="equal" and k[-1]==1) or (m=="h16" and k[0]==16))]
        if vals:
            print("best",m,x,result(min(vals,key=lambda k:(data[k][x],sum(data[k][y] for y in ("bytes","ops")),k))))
if len(argv)>1:
    with open(argv[1],"w") as f:
        print(key,keep,file=f)
        for k in sorted(data):
            print(*k,*(data[k][x] for x in keep.split()),file=f)
