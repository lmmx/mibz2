import subprocess,os,json
from grid import files,exe,plan
print("file,round,arm,bytes,allocations,frees,calloc_ns,free_ns")
for f,path in files.items():
    n=int(open("census.txt").read().split("census "+f+" 0 ")[0].rsplit("shape ",1)[1].split()[0])
    w=min(10,n)
    size=(696*w+335*min(n,5*w)+1)*2048
    for i in range(25 if f in ("onebyte","records") else 1):
        arms=["frames","demand"]
        for a in arms[::1 if i%2==0 else -1]:
            p=subprocess.run([exe(a,"default"),path,"10"],capture_output=True,text=True,check=True,
                env=dict(os.environ,SLAB_BYTES=str(size),LD_PRELOAD=os.path.abspath("../cost.so")))
            r=json.loads(p.stdout.splitlines()[0])
            assert (r["output_bytes"],r["hash"])==plan.FILES[f][:2] and p.stdout.splitlines()[1].startswith("false ")
            print(f,i,a,p.stderr.strip(),sep=",",flush=True)
            b,h,d,_,_=map(int,p.stderr.strip().split(","))
            assert b==size and d==h and h in (0,1) and (a!="frames" or h==1)
