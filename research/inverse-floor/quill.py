"""BG. All construction rows begin with maximal L runs and the primary."""
from skips import sums
import csv
from paidclock import read,report

fields="n stops pool commands bytes patch setup_ns down_ns wire_ns class_ns order_ns select_ns locate_ns issue_ns"
data=sums("quill","arm h rate gate mode",fields)
assert len(data)==6
with open("lexical-all.txt") as f:
    ref={(r["h"],r["end"],r["rate"],r["gate"],r["mode"]):r for r in csv.DictReader(f,delimiter=" ")}
print("arm h rate gate mode",*fields.split()[:6],"setup down wire names order choose locate issue total_ms")
for k,d in sorted(data.items()):
    a,h,r,g,m=k
    z=ref[tuple(map(str,[h,1,r,g,m]))]
    assert int(z["ops"])==d["commands"] and int(z["bytes"])==d["bytes"] and int(z["patch"])==d["patch"]
    assert int(z["literal"])+431*32==d["pool"] and d["stops"]==12029
    t=[d[x]/1e6 for x in fields.split()[6:]]
    print(*k,*(d[x] for x in fields.split()[:6]),*(round(x,3) for x in t),round(sum(t),3))
names=["Dkeep","C8","P8","C6","P6","C16","P16"]
if __name__ == "__main__":
    report(read("quillpay",7),names,[(i,0) for i in range(1,7)]+[(2,1),(4,3),(6,5),(3,1),(5,1)])
