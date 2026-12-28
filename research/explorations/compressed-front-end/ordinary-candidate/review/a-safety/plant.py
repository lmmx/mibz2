import subprocess,os,sys,signal
R='/home/user/mibz2/target/cfe-text/a-safety'; os.chdir(R)
W,B,L,C='runs/windows.rs','runs/by_rows.rs','rle/listed.rs','open/count.rs'
F=[
 ('none',W,'','', 'block',0),
 ('a chunk taken from the symbols where 128 bytes are left behind it',W,'if left >= CHUNK + OVER {','if left >= CHUNK + 128 {','block',0),
 ('room for a window of records less',W,'+ 2 + 2 * W + 32','+ 2','block',0),
 ('the ninth bit for places and ranks below 192',W,'static SIXTY_FOUR: Lanes = Lanes([0x4040_4040; 8]);','static SIXTY_FOUR: Lanes = Lanes([0xC0C0_C0C0; 8]);','block',0),
 ('stamps up to 256',W,'self.stamp + LANES as u32 > 255','self.stamp + LANES as u32 > 256','block',0),
 ('the tile without the step more',B,'ROWS + TURN * CAP + STEP;','ROWS + TURN * CAP;','fill',3576*4),
 ('the list without the three more',L,'PART * WINDOW + FEW;','PART * WINDOW;','find',15872),
 ('a window whose fifth byte may be past the end',L,'while i + WINDOW + 4 <= n {','while i + WINDOW + 3 <= n {','find',15884),
 ('the count from the record before the first',C,'let mut i = 1;','let mut i = 0;','count',0),
 ('a symbol 256 where the list says so',W,'if *s.add(p) != 255 ||','if false ||','block',0),
 ('the next batch\'s literals without those handed over',W,'(*to).n = n;','(*to).n = n + 2100;','block',0),
]
env=dict(os.environ,CARGO_TARGET_DIR=R+'/build')
only=set(map(int,sys.argv[1:])) or range(len(F))
for i,(name,f,old,new,what,stack) in enumerate(F):
    if i not in only: continue
    p=f'tree/src/{f}'; s=open(p).read()
    if old: assert s.count(old)==1,(name,s.count(old))
    t=s.replace(old,new) if old else s
    # (a constant's use elsewhere of the same text is not touched)
    if 'WINDOW + 3 <=' in new: t=t.replace('((n - 4 - i) / WINDOW)','((n - 3 - i) / WINDOW)')
    open(p,'w').write(t)
    try:
        b=subprocess.run('cd drv && nice cargo build --offline --release -j 2',shell=True,env=env,capture_output=True,text=True)
        if b.returncode: print(i,name,'DOES NOT BUILD',b.stderr[-600:]); continue
        out=[]
        for m in ('0 1','1 255'):
            r=subprocess.run(f'nice timeout 100 build/release/kern {m} 21 {3000 if i!=4 else 500} {what if i!=4 else "front"}',shell=True,capture_output=True,text=True)
            e=r.stderr.strip().splitlines()
            out.append(f'{m}: exit {r.returncode} {(e[1] if len(e)>1 else e[0] if e else "")[:90]}')
        n=30 if what!='block' else 40
        tr=''
        if what in('fill','find') or i in (0,3,10):
            subprocess.run(f'rm -f tr/{what}-0-31.*; timeout 60 nice valgrind --tool=none -q build/release/tr 0 31 {n} {what} > tr/{what}-0-31.out; cp tr/{what}-0-31.out tr/{what}-0-31.native; timeout 100 ./trace2.sh 0 31 {n} {what} {stack}',shell=True,capture_output=True)
            pat={'block':'windows','fill':'by_rows','find':'listed'}[what]
            r=subprocess.run(f'python3 note.py x {pat} {what}-0-31',shell=True,capture_output=True,text=True).stdout.splitlines()
            import collections as co
            f=co.defaultdict(set)
            for l in r:
                a=l.split()
                if a[2] not in('recs','syms','pos','stack'): f[a[0]].add(a[2])
            bad=[' '.join([k]+sorted(v)) for k,v in f.items() if len(v)>1]
            for l in r:
                a=l.split(); lo,hi=int(a[3]),int(a[4])
                if '<<<<' in l or (a[2]=='stack' and lo>=0 and lo<stack and hi>stack) or (a[2]=='stack' and 'mov' in l and lo>=0 and stack<hi<stack+64 and lo<stack-4096): bad.append(' '.join(a))
            tr=f'; trace: {len(r)} instructions, {len(bad)} past their array {bad[:2]}'
        print(i,name,'|',' | '.join(out),tr,flush=True)
    finally: open(p,'w').write(s)
subprocess.run('cd drv && nice cargo build --offline --release -j 2',shell=True,env=env,capture_output=True)
