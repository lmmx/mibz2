import sys, subprocess as sp, shutil
from pathlib import Path

HERE=Path(__file__).resolve().parent
def insert(path,old,new):
    s=path.read_text()
    assert s.count(old)==1,old
    path.write_text(s.replace(old,new))

def overlay(src):
    r=src/'runs.rs'
    s=r.read_text()
    body=s[s.index('#[cfg(target_arch = "x86_64")]',s.index('/// - Pass 1 loads `p0',s.index('fn front_compact('))):]
    body=body[:body.index('    let n: u64 = cnt.iter()')]
    body=body.replace('fn front_avx2_u8','fn split_avx2')
    body=body[:body.index('    let mut slack')] + (HERE/'emit.rs').read_text() +body[body.index('    let last = end / 64;'):]
    body=body.replace('long!(*s2u.as_ptr() as u64, open_len);','emit!(*s2u.as_ptr() as u64, open_len, q);')
    body+='''
    if pos as usize > b.max_len {return None;}
    t.runs=f.lit.iter().map(|x|x.count_ones() as usize).sum::<usize>()+usize::from(open_len!=0);
    t.records+=t.runs;
    Some(pos as usize)
}
'''
    if 'flat' in sys.argv:
        body=body.replace((HERE/'emit.rs').read_text(),(HERE/'flat.rs').read_text())
        body=body[:body.index('    t.runs=f.lit')]+(HERE/'settle.rs').read_text()+body[body.index('    Some(pos as usize)'):]
    if 'dual' in sys.argv:
        body=body.replace((HERE/'flat.rs').read_text(), (HERE/'dual.rs').read_text())
        body=body.replace('    let p=b.orig_ptr;', (HERE/'dual_end.rs').read_text()+'    let p=b.orig_ptr;')
        body=body.replace('            t.records-=1;\n            t.runs-=1;', '')
        body=body.replace('        let l=p-x;', '''        let mut at=0;
        let mut left=t.mark;
        while left!=0 {
            left-=u32::from(t.thin[at] as u8);
            at+=1;
        }
        t.thin.insert(at,((c<<8)|1) as u16);
        let l=p-x;''')
    r.write_text(s+(HERE/'split.rs').read_text()+body)
    insert(r,'pub struct Runs {','pub struct Runs {\n    pub(crate) split: Split,')
    insert(r,'            runs: Vec::new(),','            split: Split::default(),\n            runs: Vec::new(),')
    b=src/'bwt.rs'
    insert(b,'pub trait InverseBwt: Default + Send {','''pub trait InverseBwt: Default + Send {
    fn uses_split(&self)->bool{false}
    fn apply_split(&mut self,_:&crate::runs::Runs,_:usize,_:u32,_:&mut Vec<u8>){unreachable!()}''')
    o=src/'open.rs'
    o.write_text(o.read_text()+(HERE/'queue.rs').read_text())
    key='impl<const FORCED: bool> InverseBwt for OpenCellsOf<FORCED> {'
    insert(o,key,key+'''
    fn uses_split(&self)->bool{!FORCED}
    fn apply_split(&mut self,r:&Runs,n:usize,p:u32,out:&mut Vec<u8>){
        self.open.split_decode(&r.split,n,p,out);
    }''')
    lib=src/'lib.rs'
    insert(lib,'    let runs_n: Option<usize> = {','''    let mut split=false;
    let runs_n: Option<usize> = {''')
    insert(lib,'            Some(runs::front_compact(b, &mut s.runs, k)?)','''            if let Some(n)=s.inverse.uses_split().then(||runs::split_front(b,&mut s.runs,k)).flatten(){
                split=true;
                Some(n)
            }else{Some(runs::front_compact(b,&mut s.runs,k)?)}''')
    insert(lib,'        let done = s.inverse.invert_runs(&s.runs, n, orig_ptr, &mut out, k);','''        let done = if split {
            s.inverse.apply_split(&s.runs,n,orig_ptr,&mut out);
            true
        }else{s.inverse.invert_runs(&s.runs,n,orig_ptr,&mut out,k)};''')

def packing(src):
    q=src/'open/outq.rs'
    q.write_text(q.read_text()+(HERE/'packed.rs').read_text())
    o=src/'open.rs'
    o.write_text(o.read_text().replace('outq::write_iota16(', 'outq::packed('))

if __name__=='__main__':
    d=Path(sys.argv[1]).resolve()
    shutil.copytree(d.parent/'owned/src',d/'src',dirs_exist_ok=True)
    if 'plain' not in sys.argv: overlay(d/'src')
    if 'pack' in sys.argv: packing(d/'src')
    sp.run(['rustc','--edition','2021','-C','target-cpu=native','-C','opt-level=3','-C','codegen-units=1','--cfg','feature="out-scratch-flat"','--crate-name','mibz2','--crate-type','rlib','src/lib.rs'],cwd=d,check=True)
