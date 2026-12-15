"""Wall spans summed over individual workers. Overlap is intentional."""
from build import change
def instrument(src):
    f=src/'lib.rs'
    a=f.read_text()+'''
use std::sync::atomic::{AtomicU64 as MeterU64,Ordering as MeterOrder};
static METER:[MeterU64;9]=[const{MeterU64::new(0)};9];
fn tally(i:usize,ns:u128){METER[i].fetch_add(ns as u64,MeterOrder::Relaxed);}
pub fn totals()->[u64;9]{std::array::from_fn(|i|METER[i].swap(0,MeterOrder::Relaxed))}
'''
    a=change(a,'            Some(runs::front_compact(b, &mut s.runs, k)?)','''            let t=std::time::Instant::now();
            let n=runs::front_compact(b, &mut s.runs,k)?;
            tally(1,t.elapsed().as_nanos());Some(n)''')
    def around(x,y,idx):
        return change(x,y,'let wall=std::time::Instant::now();\n        '+y+'\n        crate::tally('+str(idx)+',wall.elapsed().as_nanos());')
    a=around(a,'let done = s.inverse.invert_runs(&s.runs, n, orig_ptr, &mut out, k);',2)
    a=around(a,'        let computed = rle::unrle_in_place(&mut out, &mut s.rle_runs, &mut s.ll, k);',3)
    a=change(a,'|spent| dec.read_block(spent).transpose()', '''|spent|{let t=std::time::Instant::now();let v=dec.read_block(spent).transpose();tally(6,t.elapsed().as_nanos());v}''')
    f.write_text(a)
    f=src/'whole.rs'
    a=around(f.read_text(),'write_into(dst, &b[at..at + dst.len()]);',4)
    a=around(a,'out.reserve(want);',7)
    a=around(a,'out.shrink_to_fit();',8)
    f.write_text(a)
    f=src/'parallel.rs'
    a=change(f.read_text(),'        mark!(DecodeStart, place);\n        // (research only,','        let start=std::time::Instant::now();\n        mark!(DecodeStart, place);\n        // (research only,')
    a=change(a,'        crate::phase::whole_end();\n        mark!(', '        crate::phase::whole_end();\n        crate::tally(5,start.elapsed().as_nanos());\n        mark!(')
    f.write_text(a)
    f=src/'stream.rs'
    a=f.read_text()
    i=a.index('                    let item = block::read_item_compact_with_scratch')
    j=a.index('                    let used = br.bit_pos()',i)
    f.write_text(around(a,a[i:j].rstrip(),0))
    if 'deep' not in str(src): return
    f=src/'lib.rs'
    f.write_text(f.read_text().replace(';9]', ';14]'))
    f=src/'open.rs'
    a=f.read_text()
    a=change(a,'        let (f, ns, heads, over) = if QUEUE', '''        let first_timer=std::time::Instant::now();
        let (f, ns, heads, over) = if QUEUE''')
    a=change(a,'        if over || f.m > cap.m || ns > cap.strips {','''        crate::tally(9,first_timer.elapsed().as_nanos());
        if over || f.m > cap.m || ns > cap.strips {''')
    a=change(a,'        let mut cursors = if INDUCE {','''        let build_timer=std::time::Instant::now();
        let mut cursors = if INDUCE {''')
    a=change(a,'        stats.bands = self.bands.len();','''        crate::tally(10,build_timer.elapsed().as_nanos());
        stats.bands = self.bands.len();''')
    a=change(a,'            wire_fwd_edges::<CHUNK, STRIDE>(','''            let start=std::time::Instant::now();
            wire_fwd_edges::<CHUNK, STRIDE>(''')
    a=change(a,'                &mut self.extra,\n            );\n        } else {','''                &mut self.extra,
            );
            crate::tally(11,start.elapsed().as_nanos());
        } else {''')
    f.write_text(a)
    f=src/'open/out_tail_tour.rs'
    a=f.read_text()
    for j,prefix in enumerate(['let phase1 = self.run_out','let ok = self.spell_out']):
        i=a.index(prefix); b=a.index(');',i)+2
        a=around(a,a[i:b],12+j)
    f.write_text(a)
