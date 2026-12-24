"""Build two disposable libraries, touching no in-tree decoder files."""
import os
from pathlib import Path
import subprocess,sys,shutil

HOME=Path(__file__).resolve().parent
ROOT=HOME.parents[2]
BASE='1ac3b8100e6567a20608ca68c8df80f3dc0d3c1b'
CANDIDATE='''

#[allow(dead_code)]
mod tier;

static J_ATTEMPTS:std::sync::atomic::AtomicUsize=std::sync::atomic::AtomicUsize::new(0);
static J_BUILT:std::sync::atomic::AtomicUsize=std::sync::atomic::AtomicUsize::new(0);
static J_OK:std::sync::atomic::AtomicUsize=std::sync::atomic::AtomicUsize::new(0);
pub fn research_hits()->[usize;3] {
    [&J_ATTEMPTS,&J_BUILT,&J_OK].map(|v|v.swap(0,std::sync::atomic::Ordering::Relaxed))
}
'''
BOTH='''

pub fn research_direct(data:&[u8],workers:usize)->Option<(Vec<u8>,usize)> {
    placed::contiguous::budget::attempt_budget(data,workers,placed::contiguous::MAX_OUTPUT)
}
'''
GUARD='''                if !FORCED && n>=65536 && (cap.m==u32::MAX || within_cap(recs,p,LIMIT,cap)) {
                    crate::J_ATTEMPTS.fetch_add(1,std::sync::atomic::Ordering::Relaxed);
                    let trial=self.research.get_or_insert_with(Box::default);
                    if trial.build(recs,n as u32,p) {
                        crate::J_BUILT.fetch_add(1,std::sync::atomic::Ordering::Relaxed);
                        if trial.data.spell(out) {
                            crate::J_OK.fetch_add(1,std::sync::atomic::Ordering::Relaxed);
                            #[cfg(any(test,feature="trace"))]
                            {self.took=true;}
                            #[cfg(test)]
                            {self.opened+=1;}
                            return crate::bwt::RunsInvertResult::Inverted
                        }
                    }
                }
'''

def replace_once(text,old,new):
    assert text.count(old)==1,old
    return text.replace(old,new)
def prepare(name,base,trial=None):
    target=base/name
    target.mkdir(exist_ok=True,parents=True)
    assert target.resolve().parent==base
    p=subprocess.Popen(['git','archive',BASE,'Cargo.toml','Cargo.lock','.cargo','README.md','src','examples','benches','tests'],cwd=ROOT,stdout=subprocess.PIPE)
    subprocess.run(['tar','-xf','-'],cwd=target,stdin=p.stdout,check=True)
    assert p.wait()==0
    src=target/'src'
    lib=src/'lib.rs'
    candidate = trial.CANDIDATE if trial else CANDIDATE
    lib.write_text(lib.read_text()+BOTH+(candidate if name=='candidate' else ''))
    if name=='candidate' and not trial:
        for f in ['reader.rs','mover.rs']:
            shutil.copyfile(HOME/f,src/f)
        # This library includes the two paid constructors' common types.
        # It does not contain the offline census.
        s=(HOME/'tier.rs').read_text().split('#[cfg(mov)]')[0]
        s+='\n#[path="mover.rs"] pub mod mover;\n#[path="reader.rs"] mod reader;\n'
        (src/'tier.rs').write_text(s)
    if name=='candidate':
        if trial: trial.install(src)
        method=trial.TYPE if trial else 'crate::tier::mover::Machine<128,8>'
        guard=trial.GUARD if trial else GUARD
        mod=src/'open.rs'
        code=mod.read_text()
        key='pub struct OpenCellsOf<const FORCED: bool> {'
        code=replace_once(code,key,key+'\n    research:Option<Box<'+method+'>>,')
        key='                let inj = r.is_injective() || records_injective(recs);\n                if let Some((_stats, settled))'
        code=replace_once(code,key,guard+key)
        # Direct planner: let the ordinary raw-inversion interface call the trial
        # on the same admission. Finite caps remain in force.
        key='        // The page tape goes to `scratch`; construction uses `work`.'
        code=replace_once(code,key,'        if n>=65536 && (cap.m==u32::MAX || within_cap(recs,p,LIMIT,cap)) {return None;}\n'+key)
        mod.write_text(code)
    return target
def build(name,base,trial=None):
    target=prepare(name,base,trial)
    tag=trial.TAG if trial else 'j3'
    env=dict(os.environ,CARGO_TARGET_DIR=str(target/'target'),RUSTFLAGS='--cfg trial_'+name)
    subprocess.run(['cargo','rustc','--locked','--release','--lib','--crate-type','rlib','--','-Cmetadata='+tag+'_'+name],cwd=target,env=env,check=True)

if __name__=='__main__':
    base=Path(sys.argv[1]).resolve()
    assert not base.is_relative_to(ROOT) and base.name.startswith('whole-')
    for name in sys.argv[2:] or ['control','candidate']:
        assert name in ('control','candidate')
        build(name,base)
