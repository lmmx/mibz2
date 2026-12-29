"""Slow independent page and set model with ordered dictionaries and explicit byte ranges."""
import collections,csv,io,itertools,random,struct,subprocess,sys
from pathlib import Path
w=Path(sys.argv[1])
# Both intervals include partial first / last lines and a contested set.
buffers=[range(0x100800+11,0x100800+11+4040),range(0x200800+17,0x200800+17+10327)]
def kind(tag):
    for name,r in zip(('input','output'),buffers):
        if tag*64<r.stop and r.start<tag*64+64:return name
    return 'other'

def check(trace,name):
    modes='lru lru4 rnd4'.split()
    counts={(pol,kind):[0]*9 for pol in modes for kind in ('input','other','output')}
    mask=(1<<64)-1
    for mode in modes:
        sets=collections.defaultdict(collections.OrderedDict)
        pages=set()
        rng=0xb8371ba053c035d1
        chosen=[]
        rand=mode=='rnd4'
        zero=mode!='lru'
        def visit(line,op):
            nonlocal rng
            s=sets[line%16384]
            if line in s:
                if op>0:s[line]=1
                if not rand:s.move_to_end(line)
                return
            counts[mode,kind(line)][op]+=1
            if len(s)==20:
                if rand:
                    rng^=(rng<<13)&mask
                    rng^=rng>>7
                    rng^=(rng<<17)&mask
                    i=(20*rng)//(mask+1)
                    victim=list(s)[i]
                    if s[victim]:counts[mode,kind(victim)][3]+=1
                    repl=list(s.items())
                    repl[i]=(line,int(op>0))
                    sets[line%16384]=collections.OrderedDict(repl)
                    return
                victim,dirty=s.popitem(last=False)
                if dirty:counts[mode,kind(victim)][3]+=1
            s[line]=int(op>0)
        for line,store in trace:
            if line//64 not in pages:
                p=line//64
                pages.add(p)
                counts[mode,kind(line)][4+store]+=1
                if zero and store and (p*4096>=buffers[0].stop or p*4096+4096<=buffers[0].start):
                    for l in range(p*64,p*64+64):visit(l,2)
            visit(line,store)
        for s in sets.values():
            for tag,dirty in s.items():
                c=counts[mode,kind(tag)]
                c[6]+=1
                c[7]+=dirty
        for k,c in counts.items():c[8]=c[3]+c[7]
    lines=[]
    for line,store in trace:
        if not lines or line!=lines[-1]//2 or (store and not lines[-1]%2):lines.append(line*2+store)
    raw=struct.pack('<'+'Q'*len(lines),*lines)
    cfg=w/'test-lines.ini'
    i,o=buffers
    cfg.write_text(f"begin 0x1 0x2 {hex(i.start)} {len(i)}\nrange {hex(o.start)} {len(o)}\nfinal 0 [0, 0, 0, 0, 0, {len(lines)}] 0\n")
    def simulate(inp):
        return subprocess.run([w/'replay-lines',cfg],input=inp,capture_output=True)
    r=simulate(raw)
    r.check_returncode()
    rows=csv.reader(io.StringIO(r.stdout.decode()))
    next(rows)
    got={(a,b):list(map(int,v)) for a,b,*v in rows}
    assert got==counts,(got,counts)
    assert all(simulate(x).returncode!=0 for x in (raw[:-1],raw+b'x',b'\xff'*8+raw[8:]))
    print(name,len(trace),len(lines),'exact',*(sum(c[3] for (k,o),c in counts.items() if k==m) for m in modes))
check([(0,0),(0,1),(0,1),(0,0),(1,1),(1,0),(2,0)],'line zero')
r=random.Random(928291)
check([(l,op) for l in [x*16384+32 for x in range(68)] for op in [1,0]]+[(r.randrange(68)*16384+32,r.randrange(2)) for _ in range(8000)],'same set')
check([(line+k,1) for line in [0x100000//64,0x200000//64] for k in range(256)]+[(r.randrange(2048)*16384+r.randrange(128),r.randrange(2)) for _ in range(20000)],'cross-page and range')
