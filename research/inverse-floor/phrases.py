from skips import sums
from sys import argv

keep="n emitted words pool literal spans ops bytes"
key="h end rate gate"
data=sums("phrases",key,keep)
assert len(data)==720
passed=lambda d: d["bytes"]<=75291579 and d["ops"]<=9022856
def result(k):
    v=data[k]
    return " ".join(map(str,[*k,*(v[x] for x in keep.split()[1:]),int(passed(v))]))
print("screen",sum(map(passed,data.values())),"of",len(data))
print(key,*keep.split()[1:],"pass")
for h in sorted(set(k[0] for k in data)):
    candidates=[k for k in data if k[0]==h]
    print(result(min(candidates,key=lambda k:(not passed(data[k]),data[k]["bytes"],data[k]["ops"],k))))
for t in (0,1):
    print("terminal",t)
    for rate in (0,1):
        selected=[k for k in data if k[1:3]==(t,rate)]
        print("best storage",result(min(selected,key=lambda k:(data[k]["bytes"],data[k]["ops"]))))
for x in ("bytes","ops"):
    vals=[k for k in data if passed(data[k])]
    if vals:
        print("best passing",x,result(min(vals,key=lambda k:(data[k][x],sum(data[k][y] for y in ("bytes","ops")),k))))
if len(argv)>1:
    with open(argv[1],"w") as f:
        print(key,keep,file=f)
        for k in sorted(data):
            print(*k,*(data[k][x] for x in keep.split()),file=f)
