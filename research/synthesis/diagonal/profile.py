"""Make temporary timing probes in an archived native build."""
import pathlib,sys,subprocess
d=pathlib.Path(__file__).resolve().parent
w=pathlib.Path(sys.argv[1])
s=(d/'native.rs').read_text()
for k,token in enumerate(['let mut di =','compose(&di.d, &di.d','let mut g = Pieces','let b = boundary','list.trace(live','let (edges, entry)','let m = edges.len()','out.clear();']):
    assert s.count(token)==1, token
    s=s.replace(token, f'probe({k});\n    '+token)
s=s.replace('(i == b.root &&','probe(8);\n    (i == b.root &&')
s+='''
thread_local!{static CLOCK:std::cell::RefCell<[u64;9]>=const{std::cell::RefCell::new([0;9])};}
pub fn note(_:usize){}
fn probe(k:usize){
 static START:std::sync::OnceLock<std::time::Instant>=std::sync::OnceLock::new();
 let t=START.get_or_init(std::time::Instant::now).elapsed().as_nanos() as u64;
 CLOCK.with(|c|{
  let mut a=c.borrow_mut();a[k]=t;
  if k==8 {eprintln!("{},{},{},{},{},{},{},{}",a[1]-a[0],a[2]-a[1],a[3]-a[2],a[4]-a[3],a[5]-a[4],a[6]-a[5],a[7]-a[6],a[8]-a[7]);}
 });
}
'''
assert 'probe(8)' in s
(w/'src/diagonal.rs').write_text(s)
cc=['rustc','--edition=2021','-C','opt-level=3','-C','codegen-units=1']
subprocess.run(cc+['--cfg','feature="pooled-division"','--crate-name','mibz2','--crate-type','rlib','src/lib.rs','-o','libmibz2.rlib'],cwd=w,check=True)
subprocess.run(cc+[d/'bench.rs','--extern','mibz2=libmibz2.rlib','-o','profile'],cwd=w,check=True)
