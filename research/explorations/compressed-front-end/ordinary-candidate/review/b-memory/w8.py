import json, model, made
from t1 import layout
best=[]
for w in (4,8):
  for st in ("7 r 8 r r","r 7 r r r 8 r r r","7 r 8","r r r"):
    for L in (8,12,16):
      for OFF in (1.5,3.0):
        for GAP in (.5,1.0,1.5):
          try: v=layout(w,L,655_370,st.split(),OFF=OFF,GAP=GAP)
          except (AssertionError,IndexError): continue
          r=model.ratio(v,w,(None,1,2),.02); best.append((w,round(min(x[0] for x in r),3),round(r[0][0],3),st,L,OFF,GAP))
for w in (4,8):
    b=sorted((b for b in best if b[0]==w),key=lambda b:-b[1])[:4]; print(b)
    for i,x in enumerate(b[:2]):
        v=layout(w,x[4],655_370,x[3].split(),OFF=x[5],GAP=x[6]); d,left=made.file(v); open(f"lay/c{w}-{i}.bz2","wb").write(d); print(len(d),left)
