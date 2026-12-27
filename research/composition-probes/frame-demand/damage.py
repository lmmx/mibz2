"""Compare raw errors and all successful bytes with the frozen base on damaged guards."""
import os, subprocess, hashlib
from pathlib import Path
from grid import files,exe
for f,path in files.items():
    z=Path(path).read_bytes()
    for label,i in [("header",0),("crc",10),("middle",len(z)//2),("truncated",-1)]:
        p=Path("../damaged.bz2")
        p.write_bytes(z[:-5] if i<0 else z[:i]+bytes([z[i]^4])+z[i+1:])
        results=[]
        for arm in ["base","demand"]:
            for layout in ["default","jcc32"]:
                out=Path("../damage.out")
                out.unlink(missing_ok=True)
                s=subprocess.check_output([exe(arm,layout),p,"10"],env=dict(os.environ,DUMP=str(out)),text=True)
                results.append(s.strip() if s.startswith("ERR ") else hashlib.sha256(out.read_bytes()).hexdigest())
        print(f,label,results[0],flush=True)
        assert len(set(results))==1,results
