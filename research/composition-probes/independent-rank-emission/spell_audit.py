"""Freeze identification of the actual packet, including the head and next-four access."""
from audit import HEAD,S
import re

for layout in "DJ":
    raw=(S/("E5-"+layout)/"dis").read_text().splitlines()
    lines=[]
    for line in raw:
        if m:=HEAD.match(line):
            if lines: break
            watch="::word_and_literals" in m[2]
        elif 'watch' in globals() and watch and len((parts:=line.split("\t")))>=3:
            lines.append((parts[0],parts[-1].split(" <")[0]))
    z=[i for i,(_,op) in enumerate(lines) if op.startswith("tzcnt")]
    assert z, layout
    head=[i for i,(_,op) in enumerate(lines) if re.match(r"movzx\s+\w+,WORD PTR \[rdi\]", op)]
    packet=[i for i,(_,op) in enumerate(lines) if re.match(r"mov\s+\w+,QWORD PTR \[rdi\+0x2\]",op)]
    assert head and packet,(layout,head,packet)
    print(layout, "packet input")
    for a,op in lines[head[0]-3:packet[0]+5]:
        print(a,op)
    print(layout,"instruction window around trailing zeros")
    for a,op in lines[max(0,z[0]-22):z[0]+25]:
        print(a,op)
    print("whole packet function", len(lines), "tzcnt", len(z), "vpshufb",
          sum("vpshufb" in op for _,op in lines))
    if any("word_and_literals" in line for line in raw):
        watch=False
