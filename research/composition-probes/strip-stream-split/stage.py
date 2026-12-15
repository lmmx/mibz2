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
    if 'events' in sys.argv:
        body=body.replace((HERE/'emit.rs').read_text(),(HERE/'events.rs').read_text())
        body=body[:body.index('    t.runs=f.lit')]+body[body.index('    Some(pos as usize)'):]
    if 'slots' in sys.argv:
        body=body.replace('    let mut pos=0u64;', '''    let spare=t.events.spare_capacity_mut();
    let mut used=0;
    let mut pos=0u64;''').replace('if $span>22','if total>900_000').replace('t.events.push(((total<<8)|c) as u32);','''spare[used].write(((total<<8)|c) as u32);
            used+=1;''').replace('    Some(pos as usize)','''    // SAFETY: starts at zero, each increment follows a checked write in spare.
    t.events.set_len(used);
    Some(pos as usize)''')
    if 'window' in sys.argv:
        start=body.index('    let last = end / 64;')
        step=body[body.index('            let s = *spw.add(tz)'):body.index('            if w != 0 {',body.index('            let s = *spw.add(tz)'))]
        body=body[:start]+(HERE/'window.rs').read_text().replace('MTF_STEP',step)+body[body.index('    if pos as usize > b.max_len'):]
    if 'carry' in sys.argv:
        step=body[body.index('            let s = *spw.add(tz)'):body.index('            if w != 0 {',body.index('            let s = *spw.add(tz)'))]
        body=body[:body.index('    let sp = syms.as_ptr();')]+body[body.index('    let s2u = &b.seq_to_unseq;'):]
        body=body.replace('    let litp=f.lit.as_ptr();\n    let onep=f.one.as_ptr();','')
        body=body[:body.index('    let last = end / 64;')]+(HERE/'carry.rs').read_text().replace('MTF_STEP',step)+body[body.index('    if pos as usize > b.max_len'):]
    r.write_text(s+(HERE/'split.rs').read_text()+body)
    insert(r,'pub struct Runs {','pub struct Runs {\n    pub(crate) split: Split,')
    insert(r,'            runs: Vec::new(),','            split: Split::default(),\n            runs: Vec::new(),')
    if 'events' in sys.argv:
        insert(r,'pub(crate) struct Split {','pub(crate) struct Split {\n    pub events:Vec<u32>,')
        begin=r.read_text().index('        let cap=crate::open::OpenCells::cap')
        end=r.read_text().index('    }\n    None',begin)
        # exact cheap gate first: at most n/127 extra records, at least one per event
        r.write_text(r.read_text()[:begin]+'''
        if b.orig_ptr as usize>=n || n==0 {return None;}
        if t.events.len()*64>=n && (t.events.len()+n/127)*10<n {return Some(n);}
        if t.events.len()*100>=21*n{return None;}
        let (mut extra,mut ns,mut m)=(0usize,0usize,0u32);
        for &r in &t.events{
            let w=r>>8;
            extra+=((w-1)/127) as usize;
            ns+=usize::from(w>16);
            m+=if w>16{0}else{w};
        }
        let cap=crate::open::OpenCells::cap(t.events.len()+extra,n,b.orig_ptr)?;
        if m+1<=cap.m && ns+1<=cap.strips {return Some(n);}
'''+r.read_text()[end:])
    b=src/'bwt.rs'
    insert(b,'pub trait InverseBwt: Default + Send {','''pub trait InverseBwt: Default + Send {
    fn uses_split(&self)->bool{false}
    fn apply_split(&mut self,_:&crate::runs::Runs,_:usize,_:u32,_:&mut Vec<u8>){unreachable!()}''')
    o=src/'open.rs'
    o.write_text(o.read_text()+(HERE/('events_queue.rs' if 'events' in sys.argv else 'queue.rs')).read_text())
    if 'gap' in sys.argv:
        qtext=o.read_text()
        u=qtext.index('        let (mut m,mut pos)=(0,0);')
        v=qtext.index('        let ns=st.ns;',u)
        qtext=qtext[:u]+'''        let (mut m,mut pos)=(0,0);
        let mut prev=0;
        for batch in t.events.chunks(256){
            let local=(m&65535)+16*(batch.len() as u32)<65536;
            let at=pos;
            (m,pos)=if local {events::<true>(batch,p,out,&mut slots,&mut meta,&mut st,m,pos)}
                else {events::<false>(batch,p,out,&mut slots,&mut meta,&mut st,m,pos)};
            if at<=p && p<pos {
                let mut x=at;
                for &r in batch {
                    let width=r>>8;
                    if x+width>p {
                        st.mark_byte=r as u8;
                        if width<=LIMIT {st.mark=prev+(p-x);}
                        break;
                    }
                    if width<=LIMIT {prev+=width;}
                    x+=width;
                }
            }
            prev=m;
        }
'''+qtext[v:]
        u=qtext.index('        if p.wrapping_sub(pos)<w{',qtext.index('fn events<const'))
        v=qtext.index('            let s=slots[a];',u)
        qtext=qtext[:u]+'''        if w<=LIMIT {
'''+qtext[v:]
        qtext=qtext.replace('            st.push_strip(a as u8,pos,w,meta.thin_of(slots,a));','''            if p.wrapping_sub(pos)<w{
                if p>pos {st.push_strip(a as u8,pos,p-pos,meta.thin_of(slots,a));}
                st.mark=m;
                meta.push_slow(out,slots,a,m,1);
                m+=1;
                if p+1<pos+w {st.push_strip(a as u8,p+1,pos+w-p-1,meta.thin_of(slots,a));}
            }else{st.push_strip(a as u8,pos,w,meta.thin_of(slots,a));}''')
        qtext=qtext.replace('mut pos:u32)->(u32,u32){','''mut pos:u32)->(u32,u32){
    pos-=m;''').replace('            if p.wrapping_sub(pos)<w{','''            pos+=m;
            if p.wrapping_sub(pos)<w{''').replace('        }\n        pos+=w;\n    }\n    (m,pos)','''            pos+=w;
            pos-=m;
        }
    }
    (m,pos+m)''')
        o.write_text(qtext)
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
