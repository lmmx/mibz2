"""Assemble a research-only, single-fingerprint OSF rank contraction."""
from build import HERE, SOURCE, change, sp, Path, tarfile, io
import sys
def make(d,cfg):
    d=d.resolve()
    d.mkdir(parents=True,exist_ok=True)
    raw=sp.check_output(['git','-C',sp.check_output(['git','rev-parse','--show-toplevel']).strip(),'archive',SOURCE+':src'])
    with tarfile.open(fileobj=io.BytesIO(raw)) as t:t.extractall(d/'src',filter='data')
    lib=d/'src/lib.rs'
    s=change(lib.read_text(),'pub mod rle;', 'pub mod rle;\npub use open::contract as frontier_lite;')
    x='        let done = s.inverse.invert_runs(&s.runs, n, orig_ptr, &mut out, k);'
    s=change(s,x,'''        frontier_lite::start(crc,n,orig_ptr);
'''+x+'''
        frontier_lite::finish();''')
    lib.write_text(s)
    o=d/'src/open.rs'
    s=change(o.read_text(),'''        } else if QUEUE {
            wire_fwd_edges''','''        } else if QUEUE && !wide && contract::wire::<CHUNK,STRIDE>(
                self, m as usize, mark, out, heads, &cursors, bits,
        ) {
            // Already wired.
        } else if QUEUE {
            wire_fwd_edges''')
    s=change(s,'''        if self.tour.try_walk(''','''        let ok = self.tour.try_walk(''')
    s=change(s,'''        ) {
            return;
        }
        let use_lanes =''','''        );
        if std::mem::take(&mut self.tour.omitted)!=0 {
            if !ok {
                emit(&self.edges[..m], &[], &self.spelling, &self.inline16,
                    &self.lens, n, mark, bits, out);
            }
            contract::tour(ok);
            self.inline16.truncate(self.lens.len()-contract::SLOTS);
            self.lens.truncate(self.lens.len()-contract::SLOTS);
            return;
        }
        if ok { return; }
        let use_lanes =''')
    o.write_text(s+'\npub mod contract;\n')
    t=d/'src/open/out_tail_tour.rs'
    s=change(t.read_text(),'pub(super) struct Arena {','pub(super) struct Arena {\n    pub(super) omitted: usize,')
    t.write_text(change(s,'if taken != m {','if taken + self.omitted != m {'))
    q=d/'src/open/outq.rs'
    x="    /// The next `dst.len()` ranks, each with `pack` OR'd into the high bits, into `dst`."
    q.write_text(change(q.read_text(),x,'''    pub(super) fn fragments(&mut self, mut n:usize, mut f:impl FnMut(&'a [u8],u32)){
        while n!=0 {
            if self.st.cur.is_empty(){
                let s=self.st;
                self.st=cursor_refill::<C,STRIDE>(self.out,self.spill,self.in_out,
                    self.a,s.id,s.at_end,s.read_end,s.epoch,s.cut);
            }
            let k=n.min(self.st.cur.len()/2);
            let (read,rest)=self.st.cur.split_at(2*k);
            self.st.cur=rest;
            f(read,self.st.epoch<<16);
            n-=k;
        }
    }

'''+x))
    (d/'src/open/contract.rs').write_bytes((HERE/'contract.rs').read_bytes())
    flags=['--edition','2021','-C','opt-level=3','-C','codegen-units=1','--cfg','feature="out-scratch-flat"']
    for tag in cfg:flags+=['--cfg',tag]
    def run(args):sp.run(['rustc',*flags,*args],cwd=d,check=True)
    run(['--crate-name','mibz2','--crate-type','rlib','src/lib.rs'])
    run([HERE/'main.rs','--extern','mibz2=libmibz2.rlib','-o','test'])
if __name__=='__main__':make(Path(sys.argv[1]),sys.argv[2:])
