import csv,glob,statistics as st
from collections import defaultdict
S='/tmp/claude-0/s/849369310056/scratchpad/'
R=[]
for f in sorted(glob.glob(S+'z_*.tsv')):
    c=f.split('z_')[1][:-4]; b=defaultdict(dict)
    for r in csv.DictReader(open(f),delimiter='\t'): b[r['crc']][r['arm']]=r
    for v in b.values():
        n=int(v['ship']['n'])
        if n<700000: continue
        t={a:float(v[a]['plan_us'])+float(v[a]['finish_us']) for a in v}
        R.append((c,int(v['ship']['m'])/n,int(v['ship']['records'])/n,int(v['ship']['strips']),v['ship']['open'],v['open']['open'],t,n))
def show(name,R):
    print(name);print(' m/n bin      n shipopen capt  open/seg med [min max]  open/ship  r/n')
    for lo,hi in [(0,.1),(.1,.15),(.15,.2),(.2,.25),(.25,.27),(.27,.28),(.28,.3),(.3,.33),(.33,.36),(.36,.4),(.4,.45),(.45,.5),(.5,.6),(.6,1)]:
        g=[r for r in R if lo<=r[1]<hi]
        if not g: continue
        q=[r[6]['open']/r[6]['seg'] for r in g]
        print(' %.2f-%.2f %5d %5d %5d   %.3f [%.2f %.2f]   %.3f  %.3f'%(lo,hi,len(g),sum(r[4]=='1' for r in g),sum(r[5]=='1' for r in g),st.median(q),min(q),max(q),st.median([r[6]['open']/r[6]['ship'] for r in g]),st.median([r[2] for r in g])))
wd=lambda r:r[0][0] in 'cd' and r[0]!='conf'
show('wikidata distinct',[r for r in R if wd(r)]);show('other',[r for r in R if not wd(r)])
g=[r for r in R if wd(r)]
print('wikidata full blocks',len(g),'refused',sum(r[4]=='0' for r in g), 'per corpus',{c:(sum(r[0]==c for r in g),sum(r[0]==c and r[4]=='0' for r in g)) for c in sorted({r[0] for r in g})})
