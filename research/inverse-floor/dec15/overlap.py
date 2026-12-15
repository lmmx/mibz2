"""Exact variable-step paths, with no active-set construction."""
from build import HERE, SOURCE, change, sp, Path, tarfile, io
import sys
def make(d,cfg):
    d=d.resolve()
    d.mkdir(parents=True,exist_ok=True)
    raw=sp.check_output(['git','-C',sp.check_output(['git','rev-parse','--show-toplevel']).strip(),'archive',SOURCE+':src'])
    with tarfile.open(fileobj=io.BytesIO(raw)) as t:t.extractall(d/'src',filter='data')
    lib=d/'src/lib.rs'
    s=change(lib.read_text(),'pub mod rle;', 'pub mod rle;\npub use open::overlap as frontier_lite;')
    x='        let done = s.inverse.invert_runs(&s.runs, n, orig_ptr, &mut out, k);'
    s=change(s,x,'''        frontier_lite::start(crc,n,orig_ptr);
'''+x+'''
        frontier_lite::finish();''')
    lib.write_text(s)
    o=d/'src/open.rs'
    s=change(o.read_text(),'''        } else if QUEUE {
            wire_fwd_edges''','''        } else if QUEUE && !wide && overlap::given(&mut self.edges[..m as usize]) {
        } else if QUEUE {
            wire_fwd_edges''')
    s=change(s,'        if self.tour.try_walk(','''        if overlap::walk(self,n,m,mark,bits,out){return;}
        if self.tour.try_walk(''')
    o.write_text(s+'\npub mod overlap;\n')
    t=d/'src/open/out_tail_tour.rs'
    s=change(t.read_text(),'        let mut seg_head = [NONE_PAGE; N];','''        super::overlap::prepend(links,&at,&initial,bits,widths.len());
        let mut seg_head = [NONE_PAGE; N];''')
    s=change(s,'if taken != m {','if !super::overlap::accepted(taken, m) {')
    t.write_text(s)
    (d/'src/open/overlap.rs').write_bytes((HERE/'overlap.rs').read_bytes())
    flags=['--edition','2021','-C','opt-level=3','-C','codegen-units=1','--cfg','feature="out-scratch-flat"']
    for tag in cfg:flags+=['--cfg',tag]
    def run(args):sp.run(['rustc',*flags,*args],cwd=d,check=True)
    run(['--crate-name','mibz2','--crate-type','rlib','src/lib.rs'])
    source=(HERE/'main.rs').read_text().replace('in [2, 3]', 'in [2, 3, 4]')
    (d/'main.rs').write_text(source)
    run(['main.rs','--extern','mibz2=libmibz2.rlib','-o','test'])
if __name__=='__main__':make(Path(sys.argv[1]),sys.argv[2:])
