"""What the rule at the end (no pairs once two blocks a worker are left) is worth by file length, by ../tests/orders.py. No arguments."""
import pathlib
TOP = pathlib.Path(__file__).resolve().parents[5]
src=open(TOP / 'research/explorations/compressed-front-end/join/tests/orders.py').read().rsplit('main()',1)[0]
exec(src)
rows=[list(map(int,l.split()[:7])) for l in open(TOP / 'target/cfe/wikidata.blocks') if l.split() and l.split()[0].isdigit()]
sz=[r[2] for r in rows]; spans=[b-a for a,b in zip(sz,sz[1:])]+[2_000_000]
al=[(s,r[3]) for s,r in zip(spans,rows)]
fulls=[i for i,b in enumerate(al) if b[0]>=FULL]
for W in (10,4,2):
    for nf in (2,4,6,8,10,12,14,16,20,24,30,40,80):
        bl=al[:fulls[nf-1]+1]
        out=[]
        for tail in (None,1,0.5,0):
            out.append(sum(sim(bl,W,'apart',(320,444),jit=0.1,seed=s,tail=tail)[0] for s in range(8))/8)
        print(W,nf,' '.join(f"{x:9,.0f}" for x in out),'  k cycles of the call; tail 2,1,0.5,0; worst of 0 against 2: %+.1f%%'%(100*(out[3]/out[0]-1)))
