import bz2, glob, os, subprocess, sys
O="/home/user/mibz2/target/cfe-one/jb/bin/onec"; D="/home/user/mibz2/target/cfe-one/readers/memory/pc/"
src=[]
for f in sorted(glob.glob("/home/user/mibz2/corpora/other/*.bz2"))+sorted(glob.glob("/home/user/mibz2/target/cfe-one/jb/in/{}")): src.append((os.path.basename(f)[:-4],bz2.decompress(open(f,"rb").read())))
for n in ("binary-1","dna-1","text-1","text-4","text-7","wiki-9"):
    src.append((n,bz2.decompress(open(f"/home/user/mibz2/target/cfe-one/jb/in/{n}.bz2","rb").read())))
for n,d in src:
    for l in (9,3):
        k=l*100_000-1000
        for i in range(0,min(len(d),4*k),k):
            p=d[i:i+k]
            if len(p)<k: continue
            c=bz2.compress(p,l); fn=f"{D}{n}-{l}-{i//k}.bz2"; open(fn,"wb").write(c)
            r=subprocess.run([O,"once","1",fn],capture_output=True,text=True)
            w=" | ".join(x.split(None,2)[1]+" "+x.split(None,2)[2] for x in r.stderr.splitlines() if x.split()[1]!="0")
            print(f"{n}-{l}-{i//k}",len(c),r.stdout.split(";")[1].strip(),"::",w)
