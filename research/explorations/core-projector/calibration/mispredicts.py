import subprocess,sys,collections
binary,prof,stages,summary,outb=sys.argv[1:6]; outb=float(outb)
syms={}
for l in subprocess.run(['nm','-C','-S',binary],capture_output=True,text=True).stdout.splitlines():
    p=l.split(None,3)
    if len(p)==4 and p[2] in 'tT':
        syms.setdefault(p[3],(int(p[0],16),int(p[1],16)))
br=[]
for l in open(prof):
    if l.startswith('#'): continue
    w=l.split()
    if len(w)>=4: br.append((int(w[0],16),float(w[2])*float(w[3])))
m=collections.defaultdict(float)
for l in open(stages):
    if l.startswith('#') or not l.strip(): continue
    st,s=l.rstrip('\n').split('\t')
    if s not in syms: continue
    a,n=syms[s]; m[st]+=sum(x for ad,x in br if a<=ad<a+n)
i9={}
hdr=None
for l in open(summary):
    w=l.rstrip('\n').split('\t')
    if hdr is None: hdr=w; continue
    d=dict(zip(hdr,w))
    if d['build']=='default' and d['mode']=='1t' : i9[d['stage']]=float(d['br_misses_per_byte_med'])
print('stage\ti9_brmiss/KB\tcallgrind_brmiss/KB\tratio')
for st in m: print(f"{st}\t{i9.get(st,float('nan'))*1000:.2f}\t{m[st]/outb*1000:.2f}\t{m[st]/outb/i9[st] if st in i9 and i9[st] else float('nan'):.2f}")
