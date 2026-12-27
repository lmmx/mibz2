"""random files out of a library of blocks: levels mixed, selectors claimed, headers padded, bits turned over, false candidates, empty streams; the ratio of
the attempt's peaks at one worker"""
from ex8 import *
import subprocess,time,os,pickle
seed=int(sys.argv[1]); secs=float(sys.argv[2]); R=random.Random(seed); T0=time.time()
wiki=bz2.decompress(open('/home/user/mibz2/target/cfe-fused/mem/tiny/wiki-150000.bz2','rb').read()) if os.path.exists('/home/user/mibz2/target/cfe-fused/mem/tiny/wiki-150000.bz2') else b''
def data(R,n):
    t=R.randrange(9)
    if t==0: return rnd(R,min(n,300000),R.choice([2,20,200,256]))
    if t==1: return (rnd(R,R.choice([50,300,2000]),200)*(n//50+1))[:n]
    if t==2: k=R.randrange(len(wiki)); return (wiki[k:]+wiki)[:n]
    if t==3: return pool(R,n,R.choice([3,30,300]),R.choice([10,50,300]),200,min(n//2,R.choice([0,4000,30000])),200)
    if t==4: return bytes(range(256))+(b'ab'*n)[:n-256] if n>300 else bytes(range(256))
    if t==5: return b''.join(bytes([c])*R.randrange(1,40) for c in rnd(R,n//20,R.choice([5,60])))[:n]
    if t==6: return b''.join(bytes([c])*R.choice([1,1,1,2,3]) for c in rnd(R,n//2,R.choice([5,30])))[:n]
    if t==7: return b'a'*n
    return (b' '.join(R.choice([b'the',b'of',b'and',b'x%d'%R.randrange(99),b'memory',b'worker']) for _ in range(n//4)))[:n]
P=f'/dev/shm/lib.pkl'
if os.path.exists(P): lib=pickle.load(open(P,'rb'))
else:
    lib=[]; Q=random.Random(77)
    for i in range(140):
        l=Q.choice([1,1,2,3,3,4,6,9,9,9]); n=Q.choice([1,60,3000,20000,100000*l*3//4,100000*l-100,100000*l-100,100000*l-100])
        z=bz2.compress(data(Q,n),l); bs,_,_=blocks(z); lib+= [(l,b) for b in bs[:1] if b]
    # what the first search found
    z=open('../worst-w1-valid.bz2','rb').read(); lib+=[(9,b) for b in blocks(z[:z.find(EMPTY())])[0]]*6
    pickle.dump(lib,open(P,'wb'))
best=0; n=0; ref=0; odd=0
def run(fs):
    o={}
    for m in ('stock','final'): o[m]=[x.split()[1].split('/') for x in subprocess.run(['../w/bin/split-'+m,'1','1',*fs],capture_output=True,text=True).stdout.split('\n')[:-1]]
    return o
import collections
by=collections.defaultdict(list)
for x in lib: by[x[0]].append(x)
LIB=lib
while time.time()-T0<secs:
    fs=[]; what=[]
    for j in range(12):
        lib=by[R.choice([1,3,9,9,9])]
        f=b''; w=[]
        for s in range(R.choice([1,2,2,3,4,6])):
            i=R.randrange(len(lib)); l,b=lib[i]; bb=[b]
            if R.random()<.3: bb+=[x for k,x in (lib[R.randrange(len(lib))] for _ in range(3)) if k==l]
            c=[]
            for b in bb:
                t=''
                if R.random()<.5:
                    d=parse(b); lo=d['sels']; s2=R.choice([18002,18002,1900,1000,300,l*2000,32767]); 
                    if s2>lo: b=claim(b,s2); t+=f'c{s2}'
                if R.random()<.2:
                    try: k=R.choice([100,16500,300000]); b=pad(b,k); t+=f'p{k}'
                    except AssertionError: pass
                if R.random()<.06:
                    k=R.randrange(48,len(b)); b=b[:k]+('0' if b[k]=='1' else '1')+b[k+1:]; t+=f'x{k}'
                c.append(b); w.append(f'{i}/{l}{t}')
            f+=stream(c,l)
            if R.random()<.5: k=R.choice([1,600,8300,15000]); f+=EMPTY()*k; w.append(f'e{k}')
            if R.random()<.04: f+=b'1AY&SY'+os.urandom(R.choice([0,100,30000])); w.append('false')
        p=f'/dev/shm/z{seed}-{j}.bz2'; open(p,'wb').write(f); fs.append(p); what.append(w)
    o=run(fs)
    for p,w,a,b in zip(fs,what,o['stock'],o['final']):
        n+=1; r=int(b[0])/int(a[0]); ref+=a[1]!='-'
        if (a[1]=='-')!=(b[1]=='-') or a[1]!=b[1]: odd+=1; print('ODD',w,a,b,flush=True); os.system(f'cp {p} ../odd-{seed}-{n}.bz2')
        if r>best or r>1.05:
            if r>best+.0005: print(round(100*r-100,2),a,b,w,flush=True)
            if r>best: best=r; os.system(f'cp {p} ../fuzz-best-{seed}.bz2')
print('files',n,'refused',ref,'odd',odd,'best',best)
