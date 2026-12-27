import glob,os
names="ns ng used M lit rows elit hdr walked out".split()
D={}
for f in sorted(glob.glob("census/*.tsv")):
    n=os.path.basename(f)[:-4]; R=[]
    if n=="wikidata-x4": continue
    for l in open(f):
        if l.strip():
            p=l.split("\t"); r=dict(zip(["bit","lvl"]+names,map(int,p)))
            if r["rows"]>=256<<10: R.append(r)
    D[n]=R
def pred(r,hi,lo=1/64): 
    x=50*r["ns"]/(r["lvl"]*1e5); return not(lo<=x<hi)
allr=[r for R in D.values() for r in R]
for hi in (.21,.22,.23,.235,.24,.245,.25,.27,.30):
    fn=sum(r["walked"] and not pred(r,hi) for r in allr); fp=sum((not r["walked"]) and pred(r,hi) for r in allr)
    print(hi,"of",len(allr),"walk missed",fn,"open called walk",fp)
print("per file at .24: big walked miss false | first 4 big headers | prefix of first header")
for n,R in D.items():
    if not R: continue
    print(f"{n:15} {len(R):5} {sum(r['walked'] for r in R):5} {sum(r['walked'] and not pred(r,.24) for r in R):4} {sum((not r['walked']) and pred(r,.24) for r in R):4}  ", [round(50*r['ns']/(r['lvl']*1e5),4) for r in R[:4]])
