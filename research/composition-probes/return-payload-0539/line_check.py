"""Independent byte expansion, line folding and counter checks on small streams."""
import re,struct,subprocess,random,sys
from pathlib import Path
w=Path(sys.argv[1])
def check(s):
    counts=[0]*6
    lines=[]
    a,b=map(lambda x:int(x,16),re.search(rb'^begin (0x\w+) (0x\w+)',s,re.M).groups())
    live=False
    hit=0
    for raw in s.splitlines():
        if raw.startswith(b'I '):
            counts[0]+=live
        if raw[:2] not in (b' S',b' L',b' M'):
            continue
        op=raw[1:2]
        start,n=raw[2:].split(b',')
        start,n=int(start,16),int(n)
        if start in (a,b) and op!=b'L':
            live=start==a
            hit+=1
            continue
        if not live:continue
        counts[b' LSM'.index(op)]+=1
        for line in sorted({i//64 for i in range(start,start+n)}):
            counts[4]+=1
            for action in {b'S':[1],b'L':[0],b'M':[0,1]}[op]:
                if lines and lines[-1]//2==line and (lines[-1]%2 or not action):continue
                lines.append(2*line+action)
    assert hit==2 and not live
    counts[-1]=len(lines)
    p=subprocess.run([w/'lines'],input=s,capture_output=True,check=True)
    assert str(counts).encode() in p.stderr.split(b'final ')[-1]
    assert p.stdout==struct.pack('<'+'Q'*len(lines),*lines)
    print('exact',counts)
r=random.Random(671253)
prologue=b'begin 0x100 0x200 0x1000 1\n M 100,8\n'
epilogue=b' S 200,8\n L 1000,1\nrange 0x2000 1\nok 0 1 1 1 01\n'
for core in (b' L 13f,2\n M 17f,2\n S 180,1\n M 182,2\n M 18f,1\n M 1000,1\n',b''.join(f' {r.choice("LLLSM")} {r.randrange(4096,65536):08x},{r.choice([1,2,8,16,32,64,128])}\n'.encode() for _ in range(200000))):
    check(prologue+core+epilogue)
if (w/'abc.lackey').exists():check((w/'abc.lackey').read_bytes())
for bad in (b' L 10,2\n',prologue,prologue+b' L z,1\n'+epilogue,prologue+b' S 200,1\n'+epilogue,prologue+b' M 1,0\n'+epilogue):
    assert subprocess.run([w/'lines'],input=bad,capture_output=True).returncode!=0
print('five broken streams refused')
