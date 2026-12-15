"""Use the immutable source queues directly during first wiring."""
from build import HERE,SOURCE,Path,sp,tarfile,io,change
import sys

def make(d,cfg,variant='first'):
    d=d.resolve()
    d.mkdir(parents=True,exist_ok=True)
    src=d/'src'
    raw=sp.check_output(['git','-C',sp.check_output(['git','rev-parse','--show-toplevel']).strip(),'archive',SOURCE+':src'])
    with tarfile.open(fileobj=io.BytesIO(raw)) as t:t.extractall(src,filter='data')
    lib=src/'lib.rs'
    s=change(lib.read_text(),'pub mod rle;', 'pub mod rle;\npub use open::first as frontier_lite;')
    lib.write_text(s)
    o=src/'open.rs'
    s=change(o.read_text(),'''        } else if QUEUE {
            wire_fwd_edges''','''        } else if QUEUE && !wide && first::wire::<CHUNK,STRIDE>(
                self, m as usize, mark, out, heads, &cursors, bits,
        ) {
            // No ordinary edges have yet been materialised on entry.
        } else if QUEUE {
            let timing=first::tick();
            wire_fwd_edges''')
    s=change(s,'''                &mut self.extra,
            );
        } else {''','''                &mut self.extra,
            );
            first::base(timing,m as usize);
        } else {''')
    s=change(s,'        if self.tour.try_walk(','        let ok = self.tour.try_walk(')
    s=change(s,'''        ) {
            return;
        }
        let use_lanes =''','''        );
        let z=std::mem::take(&mut self.tour.pair_base);
        if z!=0 {
            if !ok{
                emit(&self.edges[..m], &[], &self.spelling, &self.inline16,
                    &self.lens,n,mark,bits,out);
            }
            first::outcome(ok);
            self.inline16.truncate(z);
            self.lens.truncate(z);
            return;
        }
        if ok{return;}
        let use_lanes =''')
    if variant=='middle':
        s=change(s,'self, m as usize, mark, out, heads, &cursors, bits,','self, m as usize, mark, out, heads, &cursors, bits, records, p, limit,')
    o.write_text(s+'\npub mod first;\n')
    t=src/'open/out_tail_tour.rs'
    s=change(t.read_text(),'pub(super) struct Arena {','pub(super) struct Arena {\n    pub(super) pair_base:usize,')
    s=change(s,'        let mut taken = 0;','''        let mut actual=0usize;
        let mut taken = 0;''')
    s=change(s,'                taken += len;','''                if cfg!(audit)&&self.pair_base!=0 {
                    actual+=batch[lane][..len].iter().filter(|&&w|w as usize>=self.pair_base).count();
                }
                taken += len;''')
    s=change(s,'        if taken != m {','''        if cfg!(audit) {super::first::expanded(taken,actual,m);}
        if (self.pair_base==0 || cfg!(audit)) && taken+actual != m {''')
    s=change(s,'        let phase1 = self.run_out','''        let begin=super::first::tick();
        let phase1 = self.run_out''')
    s=change(s,'        let ok = self.spell_out','''        let split=super::first::tick();
        let ok = self.spell_out''')
    s=change(s,'        if !ok {','''        super::first::phases(begin,split);
        if !ok {''')
    t.write_text(s)
    q=src/'open/outq.rs'
    s=change(q.read_text(),'\nfn fill_fwd_overlap(', '\npub(super) fn fill_fwd_overlap(')
    x='    /// The next `dst.len()` ranks, each with `pack` OR\'d into the high bits, into `dst`.'
    q.write_text(change(s,x,'''    pub(super) fn fragments(&mut self, mut n:usize, mut f:impl FnMut(&'a [u8],u32)){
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
    body=(HERE/'first.rs').read_text()
    if variant!='first':
        body=body[:body.index('fn sample(')]+(HERE/(variant+'.rs')).read_text()
        body=body.replace('pub const LAST: usize = 6;', 'pub const LAST: usize = '+{'middle':'3','tile':'5','partial':'3'}[variant]+';')
        body=body.replace('#![forbid(unsafe_code)]','#![forbid(unsafe_code)]\n#![allow(dead_code)]')
    (src/'open/first.rs').write_text(body)
    flags=['--edition','2021','-C','opt-level=3','-C','codegen-units=1','--cfg','feature="out-scratch-flat"']
    for tag in cfg:flags+=['--cfg',tag]
    def run(args):sp.run(['rustc',*flags,*args],cwd=d,check=True)
    run(['--crate-name','mibz2','--crate-type','rlib','src/lib.rs'])
    s=change((HERE/'main.rs').read_text(),'''        eprintln!("oracle {:?}", fl::freeze());
        for m in [2, 3]''','''        for m in 2..=fl::LAST''')
    (d/'main.rs').write_text(s.replace('cfg(all(audit,', 'cfg(all(any(audit,meter),'))
    run(['main.rs','--extern','mibz2=libmibz2.rlib','-o','test'])
if __name__=='__main__':make(Path(sys.argv[1]),sys.argv[2:])
