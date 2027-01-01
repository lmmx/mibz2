"""Count actual scratch extension and tail reservations in R. Separate from all paid runs."""
import subprocess as sp,sys,shutil,os
from pathlib import Path
work=Path(sys.argv[1]).resolve()
dest=work/'countR'
shutil.copytree(work/'RD',dest,ignore=shutil.ignore_patterns('target'))
p=dest/'src/open.rs'
s=p.read_text()
assert s.count('out.resize(n + INLINE, 0);')==4
p.write_text(s.replace('out.resize(n + INLINE, 0);','''{
    let extra=(n+INLINE).saturating_sub(out.len());
    let start=std::time::Instant::now();
    out.resize(n+INLINE, 0);
    crate::expense(0, extra, start);
}'''))
p=dest/'src/lib.rs'
s=p.read_text()
s=s.replace('if MODE == 1 && out.len() <=','let start = std::time::Instant::now();\n        if MODE == 1 && out.len() <=')
s=s.replace('            return finish(x, stored, k, out);','            expense(1,bound,start);\n            return finish(x, stored, k, out);')
s=s.replace('        let n = rle::plan(x, runs, k)?;', '        let n = rle::plan(x, runs, k)?;\n        expense(2,x.len(),start);')
assert s.count('expense(')==2
p.write_text(s+'''
thread_local! { static COUNT: std::cell::Cell<[(usize,usize,u128);3]> = const {std::cell::Cell::new([(0,0,0);3])}; }
fn expense(id:usize,n:usize,t:std::time::Instant) {
    let ns=t.elapsed().as_nanos();
    let mut c=COUNT.get();
    c[id].0+=1; c[id].1+=n; c[id].2+=ns;
    COUNT.set(c);
}
pub fn expenses()->[(usize,usize,u128);3]{COUNT.take()}
''')
p=dest/'examples/count.rs'
p.write_text('''
#![forbid(unsafe_code)]
fn main() {
    for name in std::env::args().skip(1) {
        let x=std::fs::read(&name).unwrap();
        let mut out=Vec::new();
        for i in 0..4 {
            out=mibz2::decode_recycling(&x,0,out,false).unwrap();
            println!("{} {} {} {} {:?}",name,i,out.len(),out.capacity(),mibz2::expenses());
        }
    }
}
''')
p=dest/'Cargo.toml'
p.write_text(p.read_text().replace('["cdylib", "rlib"]','["rlib"]'))
sp.run(['cargo','build','--locked','--release','--example','count'],cwd=dest,check=True,env=dict(os.environ,RUSTFLAGS=''))
sp.run(['taskset','-c','2',dest/'target/release/examples/count',*[s+'.bz2' for s in ['wiki','text','random','r4','r20','r255','giant','c06','c07']]],cwd=work/'data',check=True)
