from pathlib import Path
d=Path(__file__).resolve().parent
def patch(a,b,num=1):
    global s
    assert s.count(a)==num,(a,s.count(a))
    s=s.replace(a,b)
p=Path('src/open/back.rs')
s=p.read_text()
key='        let stats = self.backward_induction(&f, ns, n as u32);'
patch(key,'''        self.invert_named(records,n,p,out,&f,ns,None)
    }

    pub(super) fn logged(&mut self,pre:&Opening,records:&[u16],n:usize,p:u32,cap:Cap,out:&mut Vec<u8>)->Option<Option<Counts>>{
        let ns=pre.strips.len()/3;
        if pre.first.m>cap.m || ns>cap.strips {return Some(None)}
        if self.edges.len()<pre.strips.len(){self.edges.resize(pre.strips.len(),0);}
        self.edges[..pre.strips.len()].copy_from_slice(&pre.strips);
        #[cfg(audit)]
        eprintln!("fused {n} {} {}",pre.first.runs,pre.strips.capacity());
        self.invert_named(records,n,p,out,&pre.first,ns,Some(&pre.local))
    }

    #[allow(unused_variables)]
    fn invert_named(&mut self,records:&[u16],n:usize,p:u32,out:&mut Vec<u8>,f:&First,ns:usize,supply:Option<&Tape>)->Option<Option<Counts>> {
        let stats = self.backward_induction(f, ns, n as u32);
        let tape=supply.unwrap_or(&self.local);''')
patch('let mark = self.local.wire','let mark = tape.wire')
patch('self.local.words.','tape.words.',2)
p.write_text(s+(d/'front.rs').read_text())
p=Path('src/open.rs')
s=p.read_text()
patch('mod back;','pub(crate) mod back;')
key='            let ran = self.open.try_run_with::<true, true>('
patch(key,'''            if n>=65536 && r.opening.applies(n,p) {
                if let Some(result)=self.open.logged(&r.opening,recs,n,p,cap,out) {
                    if result.is_some(){
                        #[cfg(test)] {self.opened+=1;}
                        return true;
                    }
                    #[cfg(test)] {self.capped+=1;}
                    return self.fallback.invert_runs(r,n,p,out,k);
                }
            }
'''+key)
p.write_text(s)
p=Path('src/runs.rs')
s=p.read_text()
patch('pub struct Runs {','pub struct Runs {\n    pub(crate) opening: Box<crate::open::back::Opening>,')
patch('            runs: Vec::new(),','            runs: Vec::new(),\n            opening:Box::default(),')
patch('self.trusted = false;','self.trusted = false; self.opening.ready=false;',2)
patch('r.trusted = false;', 'r.trusted = false; r.opening.ready=false;')
start=s.index('unsafe fn front_avx2(')
head=s[:start]
s=s[start:]
patch('f.trusted = false;', 'f.trusted = false; f.opening.start(b.orig_ptr);')
patch('    let mut cnt = [0u32; 256];','    let pre=&mut *f.opening;')
patch('cnt[c as usize] += total as u32;', 'if !pre.record(c as u8,total as u32){return None}',2)
patch('    let n: u64 = cnt.iter()', '    let cnt=pre.counts();\n    let n: u64 = cnt.iter()')
patch('    f.counts = cnt;', '    f.counts = cnt; pre.ready=true;')
p.write_text(head+s)
