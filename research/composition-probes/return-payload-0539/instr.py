"""Instruction-address audit of I's induction. Independent of debug line mapping."""
import collections,gzip,re,sys
from pathlib import Path
stem=sys.argv[1]
dis={int(a,16):s.split(' <')[0] for a,s in re.findall(r'^\s*([0-9a-f]+):\s+(.*)$',Path(stem+'-asm.txt').read_text(),re.M)}
txt=gzip.open(stem+'-instr.cg.gz','rt').read()
keys=re.search('^events: (.*)$',txt,re.M).group(1).split()
rows=collections.defaultdict(collections.Counter)
cs=collections.Counter()
fn=re.search(r'^fn=\(\d+\).*::indexed::meet$',txt,re.M).group()
beg=txt.index(fn)+len(fn)
pos=0
take=False
for x in txt[beg:].split('\n'):
    if x.startswith('fn='):break
    if x.startswith('calls='):take=True
    if not re.match(r'^[0-9*+-]',x):continue
    a,_,*v=x.split()
    if a!='*':
        if a[0] in '+-':pos+=int(a,0)
        else:pos=int(a,0)
    assert pos in dis,(hex(pos),x)
    vals=collections.Counter(dict(zip(keys,map(int,v))))
    if take:
        cs.update(vals)
        take=False
    else:rows[pos].update(vals)
def info(label,c):
    print(label,*(f'{k}={c[k]}' for k in ['Ir','Dr','Dw','Bc','Bcm']),f"refs={c['Dr']+c['Dw']}")
def subtotal(label,test):
    c=collections.Counter()
    for i,r in rows.items():
        if test(i):c.update(r)
    info(label,c)
    return c
all_=subtotal('self',lambda _: True)
info('callee',cs)
info('inclusive',all_+cs)
subtotal('self-stack',lambda i: '[rsp' in dis[i] or dis[i].startswith(('push','pop')))
if Path(stem).name=='fi1':
    # Ranges fixed to this binary, preserve raw disassembly alongside.
    assert dis[0xcf1b0].strip().startswith('pshufd')
    assert dis[0xcf2f9].strip().startswith('and')
    assert (all_+cs)['Ir']==133489467
    for label,start,end in [('seal',0xcf0a0,0xcf0f4),('compose',0xcf1b0,0xcf2f9),('publish-reload',0xcf2f9,0xcf421)]:
        subtotal(label,lambda i:start<=i<end)
    for i in (0xcf1b0,0xcf1d4,0xcf1dc,0xcf239,0xcf2c8):
        print(hex(i),dis[i],rows[i]['Ir'])
