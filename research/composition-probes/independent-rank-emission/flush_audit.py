"""Do packed instructions belong to the complete-quantum path? Reject scalarized fixed output."""
from pathlib import Path
import os
import re
import sys
from audit import HEAD

P=Path(__file__).resolve().parent
S=Path(os.environ["S"])
passed=True
for layout in "DJ":
    body={}
    name=""
    for line in (S/("E4-"+layout)/"dis").read_text().splitlines():
        if fm:=HEAD.match(line):
            name=fm[2]
            if "::raw_lanes" in name:
                body[name]=[]
        elif name in body and len(fields:=line.split("\t")) >= 3:
            body[name].append((fields[0].strip()[:-1],fields[-1].strip().split(" <")[0]))
    assert len(body)==2
    for name,lines in sorted(body.items()):
        print(layout,name)
        # The fixed 32 outputs must not be a block of 32 scalar halfword stores.
        stores=[(i,a,b) for i,(a,b) in enumerate(lines) if re.match(r"mov\s+WORD PTR \[",b)]
        packed=[i for i,(_,b) in enumerate(lines) if "packssdw" in b or "packusdw" in b]
        print("scalar halfword stores",len(stores),"packed sites",len(packed))
        for i in packed:
            print("packed conversion and trip condition")
            for addr,op in lines[i-11:i+10]:
                print(addr,op)
        group=[]
        for i,addr,op in stores:
            if group and i-group[-1][0]>6:
                group=[]
            group.append((i,addr,op))
            if len(group)==32:
                print("complete 32 stores are scalar",group[0][1],group[-1][1])
                for a,b in lines[group[0][0]-6:group[0][0]+4]+lines[i-4:i+4]:
                    print(a,b)
                passed=False
                break
print("full quantum vector gate",passed)
if not passed:
    sys.exit(1)
