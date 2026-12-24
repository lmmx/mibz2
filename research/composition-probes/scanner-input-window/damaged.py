import random,subprocess,hashlib,concurrent.futures as cf
random.seed(20261224)
src={'wikidata':open('c/wikidata.bz2','rb').read(),'records':open('gen/records.bz2','rb').read(),'text':open('gen/text.bz2','rb').read()*4}
C=4<<20
def run(exe,p):
    r=subprocess.run([exe,p,'3'],capture_output=True); return hashlib.sha256(r.stdout).hexdigest(),r.stderr,r.returncode
def case(i):
    n=list(src)[i%3]; d=bytearray(src[n]); k=i%4
    near=C*random.randint(1,len(d)//C)+random.randint(-300000,300000); near=max(5,min(len(d)-1,near))
    if k==0: d=d[:near]
    elif k==1: d[near]^=1<<random.randrange(8)
    elif k==2: d+=b'NOTBZ2'; 
    else: d[random.randrange(4,len(d))]^=1<<random.randrange(8)
    return i,n,k,bytes(d)
bad=errs=0;N=150
def go(c):
    i,n,k,d=c; p=f'/tmp/w/d{i}.bz2'; open(p,'wb').write(d)
    a=run('t_shabt/release/shaw',p);b=run('t_shat/release/shaw',p)
    import os;os.unlink(p); return (n,k,a==b,bool(a[1]),a[1],b[1])
with cf.ThreadPoolExecutor(2) as ex:
    for r in ex.map(go,(case(i) for i in range(N))):
        errs+=r[3]; 
        if not r[2]: bad+=1;print(r)
print('cases',N,'errors',errs,'differences',bad)
