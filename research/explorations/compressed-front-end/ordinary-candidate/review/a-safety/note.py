import sys,subprocess,re,collections
which=sys.argv[1]; pat=sys.argv[2]
B='build/release/tr'; base=0x108000
dis={}; fn=None
for l in subprocess.run(['objdump','-d','-M','intel','--no-show-raw-insn',B],capture_output=True,text=True).stdout.splitlines():
    m=re.match(r'^([0-9a-f]+) <(.*)>:',l)
    if m: fn=m[2]; continue
    m=re.match(r'^\s*([0-9a-f]+):\s+(.*)',l)
    if m: dis[int(m[1],16)]=(fn,m[2])
size={}
for l in open(f'tr/{sys.argv[3]}.native'):
    if l.startswith('field'): _,n,a,s=l.split(); size[n]=int(s)
t=collections.OrderedDict()
for f in sys.argv[3:]:
    for l in open(f'tr/{f}.seen'):
        a=l.split(); pc=int(a[0],16)-base; k=a[1]; n=' '.join(a[2:-3]); lo,hi,c=map(int,a[-3:])
        if n.startswith('b0.') or n.startswith('b1.'): n='batch.'+n[3:]
        e=t.setdefault((pc,n),[k,lo,hi,0]); e[1]=min(e[1],lo); e[2]=max(e[2],hi); e[3]+=c
for (pc,n),(k,lo,hi,c) in sorted(t.items()):
    f,i=dis.get(pc,('?','?'))
    if not re.search(pat,f): continue
    s=size.get(n); flag='' if s is None or (lo>=0 and hi<=s) else '  <<<<'
    print(f'{pc:x} {k} {n.replace(" ","_"):16} {lo:6} {hi:6} of {s} x{c:<7} {i}{flag}')
