"""Use the reader's otherwise idle CPU for at most one existing pool job per loan."""
from build import change
def lend(p, policy):
    s=p.read_text()
    i=s.index('    fn worker(&self,')
    j=s.index('        loop {',i)
    s=s[:s.index('        let mut scratch',i)]+'''        let mut local = Local::default();
'''+s[j:]
    i=s.index('            let (bit, level) = (self.cands[i]')
    j=s.index('            self.moved.notify_all();',i)+len('            self.moved.notify_all();')
    body=s[i:j].replace('&mut syms','syms').replace('&mut scan','scan').replace('&mut scratch','scratch').replace('syms = b.syms;', '*syms = b.syms;').replace('syms = s;', '*syms = s;').replace('syms = std::mem::take','*syms = std::mem::take').replace('scratch = Scratch::','*scratch = Scratch::').replace('scan = ScanScratch::','*scan = ScanScratch::')
    s=s[:i]+'''            self.execute(k,worker,i,out,&mut local);
        }
    }

    fn execute(&self,k:Kernels,worker:usize,i:usize,mut out:Option<Vec<u8>>,local:&mut Local) {
        let Local {scratch,scan,syms}=local;
'''+body+s[j+len('\n        }'):]
    s=change(s,'            let mut out = {\n                let mut st = self.state','            let out = {\n                let mut st = self.state')
    s=change(s,'struct State {','''#[derive(Default)]
struct Local {
    scratch: Scratch<bwt::OpenCells>,
    scan: ScanScratch,
    syms: block::SymBuf,
}

struct State {''')
    s=change(s,'    walk: Walk,','''    walk: Walk,
    lend: Option<Box<Local>>,
    k: Kernels,''')
    s=change(s,'            walk: Walk::default(),','''            walk: Walk::default(),
            lend: None, k,''')
    s=change(s,'        self.pool.halt();','        self.pool.halt();\n        self.lend=None;')
    condition={
     'head':'if matches!(st.results.get(st.base+usize::from(self.delivered!=0)),Some(Some(_))){return;}',
     'full':'',
     'half':'if i>=st.base+pool.window/2{return;}',
     'room':'if i>=st.base+pool.window*3/4{return;}',
    }[policy]
    s=change(s,'        match self.walk.next(&self.pool) {','''        self.help();
        match self.walk.next(&self.pool) {''')
    s=change(s,'    fn stop(&mut self) {','''
    // The caller never waits for space. It races for a single unclaimed
    // candidate, publishes via the identical worker path, then resumes
    // ordered delivery. It cannot expand the worker window.
    fn help(&mut self) {
        let pool=&self.pool;
        let i=pool.next.load(Ordering::Relaxed);
        if i>=pool.cands.len(){return;}
        let worker=self.workers.len();
        let out={
            let mut st=pool.state.lock().unwrap();
            if i<st.base || i>=st.base+pool.window || pool.stop.load(Ordering::Acquire){return;}
            '''+condition+'''
            if pool.next.compare_exchange(i,i+1,Ordering::Relaxed,Ordering::Relaxed).is_err(){
                return;
            }
            Pool::<D>::take_buffer(&mut st,pool.affinity,worker)
        };
        pool.execute(self.k,worker,i,out,self.lend.get_or_insert_with(Box::default));
    }

    fn stop(&mut self) {''')
    p.write_text(s)
