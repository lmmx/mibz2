"""Stage variants in a disposable copy of the pinned pool."""
import sys,shutil,subprocess as sp
from pathlib import Path

here=Path(__file__).resolve().parent
d=Path(sys.argv[1]).resolve()
src=d/'src'
shutil.copytree(d.parent/'owned/src',src,dirs_exist_ok=True)
def edit(file,before,after):
    f=src/file
    s=f.read_text()
    assert s.count(before)==1,before
    f.write_text(s.replace(before,after))
edit('whole.rs','    write_into(dst, &b[at..at + dst.len()]);','''    let mode=MODE.load(Ordering::Relaxed);
    if mode&1!=0 {populate(dst);}
    copy_range(dst,&b[at..at+dst.len()],mode);''')
with (src/'whole.rs').open('a') as f:f.write((here/'bulk.rs').read_text())
with (src/'lib.rs').open('a') as f:f.write('\npub fn mode(m:usize){whole::select(m)}\n')
if 'tiles' in sys.argv:
    edit('whole.rs','    let piece = shape.piece.max(1);','''    let mode=MODE.load(Ordering::Relaxed);
    if mode&4!=0 && shape.copiers>0 { return tiled(spare,next,a,shape,mode); }
    let piece = shape.piece.max(1);''')
    with (src/'whole.rs').open('a') as f:f.write((here/'tile.rs').read_text())
if 'folios' in sys.argv:
    edit('whole.rs','        out.reserve(want);','''        let mode=MODE.load(Ordering::Relaxed);
        if out.capacity()==0 && mode&8!=0 && want>=4<<20 {
            // Bounded virtual hint, based only on compressed input.
            // Neither the allocation nor the estimate is required for correctness.
            let hint=want.saturating_mul(6).min(2usize<<30);
            if hint<=want || out.try_reserve_exact(hint).is_err(){out.reserve(want);}
        }else{
            out.reserve(want);
        }
        if mode&16!=0 {folios(out.spare_capacity_mut());}''')
driver=d.parent/'driver'
def patch(path,old,new):
    s=path.read_text()
    if new in s: return
    if old in s:
        path.write_text(s.replace(old,new))
    else:
        assert new in s
patch(driver/'owned.rs','    let out=match mode{','''    #[cfg(variant)] mibz2::mode(mode/100);
    let out=match mode%100{''')
patch(driver/'owned.rs','force(data,mode/10,mode%10)','force(data,mode%100/10,mode%10)')
patch(driver/'own.py',"if lib in ('meter','deep') else []","if lib in ('meter','deep') else ['--cfg','variant'] if lib.startswith('v') else []")
sp.run(['rustc','--edition','2021','-C','target-cpu=native','-C','opt-level=3','-C','codegen-units=1','--cfg','feature="out-scratch-flat"','--crate-name','mibz2','--crate-type','rlib','src/lib.rs'],cwd=d,check=True)
