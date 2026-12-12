"""Apply only to a disposable copy of the reader. Original source remains intact."""
import sys
from pathlib import Path
d=Path(__file__).resolve().parent
tile=Path(sys.argv[1])
def change(s,a,b):
    assert s.count(a)==1,(a,s.count(a))
    return s.replace(a,b)
# Bound every possible input view, including the escape overread, and output slot.
s=(tile/'clock_tiles.hpp').read_text()
s=change(s,'Seen read_tiles(','Seen read_bounded(')
s=change(s,'int n, U *out) {','int n, U *out, const Byte *end, U *limit) {')
s=change(s,'                U bits;', '''                if (end - ptr < 16 || out >= limit) return {0,0,nullptr};
                U bits;''')
s=change(s,'    throw logic_error("no end");','    return {0,0,nullptr};')
Path('clock_tiles.hpp').write_text(s)
Path('letter.hpp').write_text((d.parent/'first_hit'/'letter.hpp').read_text())
p=Path('src/block.rs')
s=p.read_text()
a=s.index('    let build_pairs = n_sel')
b=s.index('    Ok(Item::Block(Symbols {',a)
s=s[:a]+'''
    let mut all_lens = [[0u8;258];6];
    for g in 0..n_groups {
        if let Err(k) = read_lengths(&mut r, data, &mut all_lens[g][..alpha]) {
            br.set(r);fail!(k);
        }
    }
    let mut st=[0u32;MAX_SELECTORS];
    for (v,&(g,k)) in st.iter_mut().zip(&scratch.runs[..n_runs]) {
        *v=(g as u32) | ((k as u32)<<8);
    }
    unsafe extern "C" {
        fn post(data:*const u8,size:usize,p:u32,lens:*const u8,alpha:u32,used:u32,
                st:*const u32,n:i32,syms:*mut u16,capacity:usize)->u64;
    }
    let eob=(alpha-1) as u16;
    syms.clear();
    if syms.capacity()<MAX_SYMS { syms.reserve(MAX_SYMS); }
    let v=unsafe{post(data.as_ptr(),data.len(),r.bit_pos() as u32,
        all_lens.as_ptr().cast(),alpha as u32,used_groups as u32,
        st.as_ptr(),n_runs as i32,syms.as_mut_ptr(),syms.capacity())};
    if v!=0 {
        let next=v>>32;
        let mut r=Reg{pos:(next/8)as usize,buf:0,live:0};
        r.refill(data);r.skip_short((next%8)as u32);
        br.set(r);
        unsafe {syms.set_len(v as u32 as usize);}
    } else {
        for g in 0..n_groups {
            if used_groups >> g & 1 != 0 {
                scratch.tables[g].build_into(&all_lens[g][..alpha], n_sel>=PAIR_GATE_SEL, n_sel>=TRIPLE_GATE_SEL);
            }
        }
        let (res,r)=decode_runs(&scratch.tables,&scratch.runs[..n_runs],r,data,&mut scratch.chunk,&mut scratch.patches,&mut syms);
        br.set(r);
        if let Err(err)=res{fail!(err);}
    }
'''+s[b:]
s+='''
pub(crate) fn receive(syms:&mut Vec<u16>){
    if syms.first()!=Some(&0xffff){return;}
    unsafe extern "C"{fn deliver(buf:*mut u16,size:u32,capacity:usize)->u32;}
    let n=unsafe { deliver(syms.as_mut_ptr(),syms.len() as u32,syms.capacity()) };
    #[cfg(tell)] eprintln!("job {} {}",syms.len()*2,n);
    unsafe { syms.set_len(n as usize); }
}
'''
p.write_text(s)
p=Path('src/parallel.rs')
a='            super::decode_owned(&mut symbols, k, &mut scratch, |n, syms| {'
p.write_text(change(p.read_text(),a,'            crate::block::receive(&mut symbols.syms);\n'+a))
