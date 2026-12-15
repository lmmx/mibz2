"""Attribute the displaced cost on the complete one-worker job. Diagnostic build."""
from pathlib import Path
import os, random, shutil, subprocess as sp, sys, statistics as st
from slice import replace

CLOCK=r'''
fn faults() -> u64 {
    let row=std::fs::read_to_string("/proc/thread-self/stat").unwrap();
    row.rsplit_once(')').unwrap().1.split_whitespace().nth(7).unwrap().parse().unwrap()
}
'''
CALL = 'let mut br = Bits::at(item_window(data, bit), bit);'

def mark(d,base):
    src=d/"src"
    shutil.copytree(base/"build/src",src)
    path=src/"placed/contiguous.rs"
    s=path.read_text()+CLOCK
    s=replace(s,CALL,'let begin=std::time::Instant::now();\n        '+CALL,2)
    s=replace(s,'        let s = &mut self.scratch;','        let scan=begin.elapsed().as_nanos();\n        let s = &mut self.scratch;',2)
    s=replace(s,'    pre: Vec<u8>,','    flags: [u64; 5],\n    pre: Vec<u8>,')
    s=replace(s,'            let n = runs::front_compact(&b, &mut s.runs, k).ok()?;', '''            let n = runs::front_compact(&b, &mut s.runs, k).ok()?;
            let front=begin.elapsed().as_nanos()-scan;
            let miss=faults();
            let t=std::time::Instant::now();''',2)
    i=s.index('    fn put(')
    left,right=s[:i],s[i:]
    anchor='''                return None;
            }
        } else {
            let n = mtf::mtf_compact'''
    left=replace(left,anchor,'''                return None;
            }
            let inverse=t.elapsed().as_nanos();
            let m=faults();
            buf.flags=[scan as u64,front as u64,inverse as u64,m-miss,m];
        } else {
            buf.flags=[0;5];
            let n = mtf::mtf_compact''')
    left=replace(left,'let len = rle::plan(&buf.pre, &mut buf.runs, k).ok()?;', '''let t=std::time::Instant::now();
        let len = rle::plan(&buf.pre, &mut buf.runs, k).ok()?;
        buf.planning=t.elapsed().as_nanos() as u64;''')
    left=replace(left,'    flags: [u64; 5],','    flags: [u64; 5],\n    planning:u64,')
    right=replace(right,'                let (len, sum)=repair::finish(dst,n,&mut buf.runs,k)?;', '''                let inverse=t.elapsed().as_nanos();
                let m=faults();
                let t=std::time::Instant::now();
                let (len,sum,planning,moving)=repair::finish(dst,n,&mut buf.runs,k)?;
                let finish=t.elapsed().as_nanos()-planning;
                eprintln!("row {bit} {scan} {front} {inverse} {planning} {finish} {} {} {moving}",m-miss,faults()-m);''')
    path.write_text(left+right)
    repair=src/"placed/contiguous/repair.rs"
    s=repair.read_text()
    s=replace(s,'Option<(usize, u32)>','Option<(usize, u32, u128, u128)>')
    s=replace(s,'    let len = rle::plan','    let t=std::time::Instant::now();\n    let len = rle::plan')
    s=replace(s,'    settle(dst, n, len, runs);','''    let planning=t.elapsed().as_nanos();
    settle(dst, n, len, runs);
    let moving=t.elapsed().as_nanos()-planning;''')
    s=replace(s,'&dst[..len], k)))','&dst[..len], k),planning,moving))')
    repair.write_text(s)
    for name in ["frame","slice"]:
        f=src/f"placed/contiguous/{name}.rs"
        s=f.read_text()
        if name=="frame":
            s=replace(s,'        if buf.finish(out, k)? != p.crc {', '''        let started=std::time::Instant::now();
        if buf.finish(out, k)? != p.crc {''')
            s=replace(s,'        *plan = Some(p);','''        let finish=started.elapsed().as_nanos();
        let [scan,front,inverse,mi,m]=buf.flags;
        if q==0 {eprintln!("row {} {scan} {front} {inverse} {} {finish} {mi} {} 0",bits[i],buf.planning,faults()-m);}
        *plan=Some(p);''')
        s=replace(s,'    let mut tail = dst.as_mut_slice();','''    if std::env::var_os("PRETOUCH").is_some() {
        let t=std::time::Instant::now();
        for b in dst.iter_mut().step_by(4096) { *b=0x42; }
        std::hint::black_box(&dst);
        eprintln!("touch {}",t.elapsed().as_nanos());
    }
    let mut tail = dst.as_mut_slice();''')
        f.write_text(s)
    opt=["rustc","--edition=2021","-Ctarget-cpu=native","-Copt-level=3","-Ccodegen-units=1"]
    sp.run(opt+['--cfg','feature="pooled-division"','--cfg','feature="out-scratch-flat"',
               '--crate-name','mibz2','--crate-type','rlib','src/lib.rs'],cwd=d,check=True)
    sp.run(opt+[base/"drive.rs","--extern","mibz2=libmibz2.rlib","-o","drive"],cwd=d,check=True)

def run(d,src,inp,ref):
    d.mkdir(parents=True)
    mark(d,src)
    ref=ref.read_bytes()
    arms=["frame","slice","frame-warm","slice-warm"]
    rng=random.Random(871321)
    with (d/"stages.log").open('x') as log:
        for i in range(10):
            rng.shuffle(arms)
            for a in arms:
                env=dict(os.environ)
                for key in ("PRETOUCH", "GLIBC_TUNABLES", "MALLOC_ARENA_MAX"):env.pop(key,None)
                if a.endswith("-warm"):env["PRETOUCH"]="1"
                p=sp.run(["taskset","-c","2",d/"drive",a.split("-")[0],inp,"1","write"],env=env,capture_output=True,check=True,timeout=60)
                assert p.stdout==ref
                lines=p.stderr.decode().splitlines()
                assert lines[-1].startswith("width=1 ")
                touch=int(lines.pop(0).split()[1]) if a.endswith("-warm") else 0
                rows=[list(map(int,line.split()[1:])) for line in lines[:-1] if line.startswith("row ")]
                assert len(rows)==len(set(r[0]for r in rows))==233
                assert min(r[1]for r in rows)>0
                print(i,a,touch,*map(sum,zip(*[r[1:] for r in rows])),file=log,flush=True)
    report(d/"stages.log")

def report(path):
    lines=[line.split() for line in path.open()]
    assert len(lines)==40
    print("sum spans ms incl first touch, scan, front, inversion, plan, finish incl moves+CRC, inverse faults, finish faults, move only")
    for arm in ("frame","slice","frame-warm","slice-warm"):
        rs=[list(map(int,r[2:])) for r in lines if r[1]==arm and int(r[0])>0]
        assert len(rs)==9
        out=[round(st.median(x)/(1 if j in (6,7) else 1e6),2) for j,x in enumerate(zip(*rs))]
        print(arm,round(st.median(sum(r[:6])for r in rs)/1e6,2),*out)

if __name__=="__main__":
    if len(sys.argv)==2: report(Path(sys.argv[1]))
    else:run(*(Path(z).resolve()for z in sys.argv[1:]))
