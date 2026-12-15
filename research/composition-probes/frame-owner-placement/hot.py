"""Diagnostic only. Same job on the exact bitstream with an extra hot CRC."""
import os, shutil, subprocess as sp, sys, statistics as st
from pathlib import Path
import stage

d,src,inp,ref=map(lambda s:Path(s).resolve(),sys.argv[1:5])
if not d.exists():
    d.mkdir(parents=True)
    (d/"build").mkdir()
    shutil.copytree(src/"build/src", d/"build/src")
    sp.run([sys.executable,"-B",stage.HERE/"profile.py", d],check=True)
    opt=["rustc","--edition=2021","-Ctarget-cpu=native","-Copt-level=3","-Ccodegen-units=1"]
    sp.run(opt+['--cfg','feature="pooled-division"','--cfg','feature="out-scratch-flat"',
               '--crate-name','mibz2','--crate-type','rlib','src/lib.rs'],cwd=d/"build",check=True)
    sp.run(opt+[src/"drive.rs","--extern","mibz2=libmibz2.rlib","-o","drive"],cwd=d/"build",check=True)
reference=ref.read_bytes()
for w in [1,4]:
    values=[]
    with (d/f"profile-{w}.log").open("x") as out:
        for i in range(8):
            p=sp.run(["taskset","-c","0-3",d/"build/drive","frame",inp,str(w),"write"],
                     capture_output=True,check=True,timeout=60)
            assert p.stdout==reference
            lines=p.stderr.decode().splitlines()
            assert lines[-1].startswith(f"width={w} ")
            rows=sorted([list(map(int,line.split())) for line in lines[:-1]])
            assert len(rows)==420 and len({r[0] for r in rows})==420
            assert sum(r[2] for r in rows)==len(reference)-196
            if i:
                total=[sum(r[j] for r in rows)/1e6 for j in range(3,7)]
                print(i,*[sum(r[j] for r in rows) for j in range(3,7)],file=out)
                values.append(total)
    a,b,c,e=(st.median(z) for z in zip(*values))
    print(w,"worker spans ms before/plan/finish/extraCRC saved fraction",a,b,c,e,(b+c-e)/(a+c))
