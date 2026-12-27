"""The waiting plans that a newly planned full block finds, in the forecast's own simulation (../tests/orders.py): the measure of waits.py. No arguments."""
import pathlib
TOP = pathlib.Path(__file__).resolve().parents[5]
src=open(TOP / 'research/explorations/compressed-front-end/join/tests/orders.py').read().rsplit('main()',1)[0]
src=src.replace("    age=[fin_at","    global ARR; ARR=pend\n    age=[fin_at"); exec(src)
rows=[list(map(int,l.split()[:7])) for l in open(TOP / 'target/cfe/wikidata.blocks') if l.split() and l.split()[0].isdigit()]
sz=[r[2] for r in rows]; spans=[b-a for a,b in zip(sz,sz[1:])]+[2_000_000]
for copies in (1,4):
  bl=[(s,r[3]) for s,r in zip(spans,rows)]*copies
  for p,c in (('shipped',(707,801)),('pairs',(320,444)),('apart',(320,444))):
    for jit in (0.0,0.1,0.4):
      A=[];T=[]
      for seed in range(5):
        r=sim(bl,10,p,c,jit=jit,seed=seed); T.append(r[3][1]); n=0;s=k=0
        for t,d in sorted(ARR,key=lambda x:(x[0],-x[1])):
            if d>0: s+=n;k+=1
            n+=d
        A.append(s/k)
      print(copies,p,jit,'others at planning %.2f  over time %.2f'%(sum(A)/5,sum(T)/5))
