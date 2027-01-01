"""Extract the actual address-dependent x86 inner loop by its back edge and 12 masks."""
from collections import Counter
from pathlib import Path
import re
import os
from audit import HEAD

for layout in "DJ":
    bodies={}
    symbol=""
    for line in (Path(os.environ["S"])/("E3-"+layout)/"dis").read_text().splitlines():
        if match:=HEAD.match(line):
            symbol=match[2]
            if ("::run_out_u16_const_bits" in symbol or "::raw_lanes" in symbol):
                bodies[symbol]=[]
        elif symbol in bodies:
            parts=line.split("\t")
            if len(parts)>=3 and parts[2].strip():
                bodies[symbol].append((int(parts[0].strip()[:-1],16),parts[2].strip()))
    assert len(bodies)==4
    for symbol,lines in sorted(bodies.items()):
        print(layout,symbol)
        addr={a:i for i,(a,_) in enumerate(lines)}
        inner=[]
        for i,(a,ins) in enumerate(lines):
            if m:=re.match(r"j[a-z]+\s+([0-9a-f]+)\s",ins):
                b=int(m[1],16)
                if b>=a or b not in addr:
                    continue
                section=lines[addr[b]:i+1]
                if sum(bool(re.fullmatch(r"and\s+\w+,0x[13]ffff",op)) for _,op in section)>=12:
                    inner.append(section)
        if not inner:
            print("unrolled or alternate encoding, inspect manually")
            continue
        loop=min(inner,key=len)
        print("header",hex(loop[0][0]),"mod64",loop[0][0]%64,"instructions",len(loop))
        print("inside",dict(Counter(op.split()[0] for _,op in loop)))
        print("shifts/packs across whole function",
            dict(Counter(op.split()[0] for _,op in lines if re.match(r"v?p(sr|ack)|shr|pshuf",op))))
        print("back edge and first 12 instructions")
        for a,ins in loop[:12]+loop[-1:]:
            print(hex(a),ins)
