import json, math, numpy as np
ALL=[json.loads(l) for l in open("/home/user/mibz2/research/inversion-discovery/map/census-tour/out/all233.jsonl")]
NI=np.array([r["literal_in_streak_ge"]["32"] for r in ALL]); n=np.array([r["n"] for r in ALL])
print("blocks",len(ALL),"NI sum",NI.sum(),"n sum",n.sum(),"other",n.sum()-NI.sum(),"max NI",NI.max())
for s in (0.5,2,3,4):
  for Mn,M in (("L1",32768),("L2",262144)):
    F=np.ceil(NI*s/64); over=NI*s>M
    lg=np.maximum(1,np.log(F)/np.log(M/64))
    av=np.where(over,F*lg,F).sum()
    # algorithmic upper: in-cache: read table F + write output ceil(NI/64); else merge sort: passes=ceil(lg), each read+write 2F, plus output write
    passes=np.ceil(lg)
    alg=np.where(over, 2*F*passes + F, F) + np.ceil(NI/64)
    print(f"s={s} {Mn}: AV {av:,.0f} ({av*1.33e-6:.2f} ms @1.33) over {over.sum()} | alg-upper {alg.sum():,.0f} ({alg.sum()*1.33e-6:.2f} ms @1.33, {alg.sum()*0.384e-6:.2f} @0.384)")
# whole-block inversion in the I/O model (4B per row, all rows), alg upper at L2
for Mn,M in (("L1",32768),("L2",262144)):
  F=np.ceil(n*4/64); lg=np.maximum(1,np.log(F)/np.log(M/64)); alg=(2*F*np.ceil(lg)+F+np.ceil(n/64)).sum()
  print(f"whole-block sort-based permute, {Mn}: {alg:,.0f} transfers, {alg*1.33e-6:.2f} ms @1.33, {alg*0.384e-6:.2f} @0.384")
# price arithmetic checks
def pr(f1,f2): return (1-f1)*0.67+(f1-f2)*1.33+f2*4.45
for nm,f1,f2,c in (("I2 lsu",0.349,0.033,0.0313),("K3 lsu",0.485,0.096,0.0754),("R4 l12",0.722,0.161,0.0966)):
  cold=pr(f1,f2); warm=pr(f1-c,f2-c)  # warm: compulsory removed
  warm2=(1-f1)*0.67+(f1-f2)*1.33+(f2-c)*1.33+c*0  # alt: compulsory L3 -> L2
  print(nm,round(cold,3),round(cold*NI.sum()/1e6,2),"warm(rm compulsory as L1 hit)",round(pr(f1-c,f2-c),3), "warm alt(f2 compulsory at L2)",round((1-f1)*0.67+(f1-f2+c)*1.33+(f2-c)*4.45,3))
print("Links room",28.92-13.85,"TQB room",37.91-13.85-n.sum()*0.2151e-6,"others@0.45",(n.sum()-NI.sum())*0.45e-6)
print("breakeven Links ns",(28.92-13.85-(n.sum()-NI.sum())*0.45e-6)/NI.sum()*1e6, "TQB",(37.91-13.85-n.sum()*0.2151e-6-(n.sum()-NI.sum())*0.45e-6)/NI.sum()*1e6)
print("P10.2 exits",291251*15e-6,291251*20e-6)
