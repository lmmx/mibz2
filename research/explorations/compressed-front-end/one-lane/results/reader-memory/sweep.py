import subprocess, sys, glob, os
D="/home/user/mibz2/target/cfe-one/readers/memory/bin/"; T="/home/user/mibz2/target/"
w=sys.argv[1]; r=sys.argv[2]; fs=[]
for d in ("cfe-ordinary","cfe-rc3-readers","cfe-mem"): fs+=glob.glob(T+d+"/**/*.bz2",recursive=True)
fs+=glob.glob(T+"cfe-one/jb/in/*.bz2")+glob.glob(T+"cfe-one/made/*.bz2")+glob.glob("/home/user/mibz2/corpora/other/*.bz2")+glob.glob(T+"cfe-one/readers/memory/pc/*.bz2")
if len(sys.argv)>3: fs=[f for f in fs if os.path.basename(f) in sys.argv[3].split(",")]
res=[]; seen=set()
for f in sorted(set(map(os.path.realpath,fs))):
    k=(os.path.basename(f),os.path.getsize(f))
    if k in seen or k[1]>float(os.environ.get("MAX","40e6")): continue
    seen.add(k); v=[]
    for p in ("stock","one"):
        o=subprocess.run([D+p,f,w,r],capture_output=True,text=True).stdout.split(None,3); v.append((int(o[0]),o[3]) if len(o)>3 else (1,"?"))
    res.append((v[1][0]/v[0][0]-1,f,v[0][0],v[1][0],v[0][1].strip()[:30],"" if v[0][1]==v[1][1] else "DIFFERS"))
res.sort(reverse=True)
print(w,"workers:",len(res),"files; above 5%:",sum(x[0]>.05 for x in res),"; differing results:",sum(bool(x[5]) for x in res))
for x in res[:int(os.environ.get("TOP","14"))]: print(f"{100*x[0]:+.2f}% {x[2]} {x[3]} {x[1].replace(T,'')} [{x[4]}] {x[5]}")
