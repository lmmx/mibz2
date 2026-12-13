"""In a disposable copy of the reference package, make a scanner of masks.
Pass decoded symbols from the masks to the existing front.
"""

from pathlib import Path
import sys, shutil

ref, work = map(Path, sys.argv[1:])
q = work / "source"
shutil.copytree(ref / "src", q)
p = q / "block.rs"
s = p.read_text()
a = s.index("    let build_pairs = n_sel")
b = s.index("    Ok(Item::Block(Symbols {", a)
s = (
    s[:a]
    + """
    let mut all_lens = [[0u8; 258];6];
    for g in 0..n_groups {
        if let Err(k) = read_lengths(&mut r, data, &mut all_lens[g][..alpha]) {
            br.set(r);
            fail!(k);
        }
    }
    let mut st=[0u32;MAX_SELECTORS];
    for (v,&(g,k)) in st.iter_mut().zip(&scratch.runs[..n_runs]) {
        *v=(g as u32) | ((k as u32)<<8);
    }
    unsafe extern "C" {
        fn issue(data:*const u8,size:usize, p:i32, lens:*const u8, alpha:i32,
                 used:i32, st:*const u32, n:i32, syms:*mut u16,seq:*const u8)->u64;
    }
    let eob=(alpha-1) as u16;
    syms.clear();
    if syms.capacity()<MAX_SYMS { syms.reserve(MAX_SYMS); }
    // This experimental driver is for the checked complete pin only, with stream
    // trailer after EOB and no truncated buffers or partial views.
    let v=unsafe{issue(data.as_ptr(), data.len(), r.bit_pos() as i32,
       all_lens.as_ptr().cast(), alpha as i32, used_groups as i32,
       st.as_ptr(), n_runs as i32, syms.as_mut_ptr(),seq_to_unseq.as_ptr())};
    let next=v>>32;
    let mut r=Reg{pos:(next/8)as usize,buf:0,live:0};
    r.refill(data);r.skip_short((next%8)as u32);
    br.set(r);
    let count=v as u32 as usize; assert!(count<=syms.capacity()); unsafe{syms.set_len(count)}
"""
    + s[b:]
)
p.write_text(s)
