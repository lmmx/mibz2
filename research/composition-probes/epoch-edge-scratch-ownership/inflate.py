import json,subprocess,sys,math,statistics as st
exe,out,f=sys.argv[1:4]; rows=[]
for w,R in((4,12),(1,4)):
    for r in range(R):
        for a in (("fresh","kept") if r%2 else ("kept","fresh")):
            d=json.loads(subprocess.check_output([exe,a,str(w),f],text=True)); d["round"]=r; rows.append(d)
    q={(d["round"],d["arm"]):d for d in rows if d["w"]==w}
    for k in("wall","plan","emit"):
        x=[math.log(q[r,"fresh"][k]/q[r,"kept"][k]) for r in range(R)]; h={12:2.201,4:3.182}[R]*st.stdev(x)/R**.5; m=st.mean(x)
        print(w,k,*[round(st.median(q[r,a][k] for r in range(R)),1) for a in("fresh","kept")],f"fresh/kept {math.exp(m):.4f} [{math.exp(m-h):.4f}, {math.exp(m+h):.4f}]")
open(out,"w").writelines(json.dumps(d)+"\n" for d in rows)
