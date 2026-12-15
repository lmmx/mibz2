"""Build the isolated return-map search. Inputs frozen to the retained OSF release."""
from build import HERE, SOURCE, change, sp, Path, tarfile, io
import sys
def make(d,cfg,anchor=SOURCE):
    d=d.resolve()
    d.mkdir(parents=True,exist_ok=True)
    raw=sp.check_output(['git','-C',sp.check_output(['git','rev-parse','--show-toplevel']).strip(),'archive',anchor+':src'])
    with tarfile.open(fileobj=io.BytesIO(raw)) as t:t.extractall(d/'src',filter='data')
    lib=d/'src/lib.rs'
    s=change(lib.read_text(),'pub mod rle;', 'pub mod rle;\npub use open::sparse as frontier_lite;')
    x='        let done = s.inverse.invert_runs(&s.runs, n, orig_ptr, &mut out, k);'
    s=change(s,x,'''        frontier_lite::start(crc,n,orig_ptr,k);
'''+x+'''
        let skip=frontier_lite::finish();''')
    x='        let computed = rle::unrle_in_place(&mut out, &mut s.rle_runs, &mut s.ll, k);'
    s=change(s,x,'''        let computed = if skip{Ok(crate::crc::crc32(&out,k))}else{
            rle::unrle_in_place(&mut out, &mut s.rle_runs, &mut s.ll, k)
        };''')
    lib.write_text(s)
    r=d/'src/rle.rs'
    r.write_text(change(r.read_text(),'\nfn find_runs(', '\npub(crate) fn find_runs('))
    o=d/'src/open.rs'
    x='        if self.tour.try_walk('
    s=change(o.read_text(),x,'''        if sparse::apply(self,n,m,mark,bits,out){return}
'''+x)
    o.write_text(s+'\npub mod sparse;\n')
    (d/'src/open/sparse.rs').write_bytes((HERE/'sparse.rs').read_bytes())
    flags=['--edition','2021','-C','opt-level=3','-C','codegen-units=1','--cfg','feature="out-scratch-flat"']
    for tag in cfg:flags+=['--cfg',tag]
    def run(args):sp.run(['rustc',*flags,*args],cwd=d,check=True)
    run(['--crate-name','mibz2','--crate-type','rlib','src/lib.rs'])
    run([HERE/'main.rs','--extern','mibz2=libmibz2.rlib','-o','test'])
if __name__=='__main__':make(Path(sys.argv[1]),sys.argv[2:])
