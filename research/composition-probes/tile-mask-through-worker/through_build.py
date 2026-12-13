"""In a disposable copy of the reference package, replace the block's Huffman stage by
scanner M plus the independent receiver (through_ffi.cpp). Every other stage is unchanged,
so `decode` returns the full output with every block and stream CRC checked.
Lab fixture for the checked full pin only; never a production or malformed-input path.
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
    let mut all_lens = [[0u8; 258]; 6];
    for g in 0..n_groups {
        if let Err(k) = read_lengths(&mut r, data, &mut all_lens[g][..alpha]) {
            br.set(r);
            fail!(k);
        }
    }
    let mut st = [0u32; MAX_SELECTORS];
    for (v, &(g, k)) in st.iter_mut().zip(&scratch.runs[..n_runs]) {
        *v = (g as u32) | ((k as u32) << 8);
    }
    unsafe extern "C" {
        fn issue_syms(data: *const u8, size: usize, p: i32, lens: *const u8, alpha: i32,
                      used: i32, st: *const u32, n: i32, syms: *mut u16, cap: i64,
                      next: *mut u64) -> i64;
    }
    let eob = (alpha - 1) as u16;
    syms.clear();
    if syms.capacity() < MAX_SYMS + 16 {
        syms.reserve(MAX_SYMS + 16);
    }
    let mut next = 0u64;
    // Checked complete pin only: stream trailer after EOB, whole buffer, single caller.
    let w = unsafe {
        issue_syms(data.as_ptr(), data.len(), r.bit_pos() as i32, all_lens.as_ptr().cast(),
                   alpha as i32, used_groups as i32, st.as_ptr(), n_runs as i32,
                   syms.as_mut_ptr(), syms.capacity() as i64, &mut next)
    };
    assert!(w > 0 && (w as usize) <= syms.capacity());
    // SAFETY: issue_syms initialised exactly `w` symbols within capacity.
    unsafe { syms.set_len(w as usize) };
    let mut r = Reg { pos: (next / 8) as usize, buf: 0, live: 0 };
    r.refill(data);
    r.skip_short((next % 8) as u32);
    br.set(r);
"""
    + s[b:]
)
p.write_text(s)
