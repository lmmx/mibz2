pub mod cells_mirror;
pub mod lever_a;
pub mod runs_mirror;

use mibz2::block::Symbols;

pub fn lf_walk_oracle(ll: &[u8], orig_ptr: u32) -> Vec<u8> {
    let n = ll.len();
    let mut c = [0usize; 256];
    for &b in ll {
        c[b as usize] += 1;
    }
    let mut sum = 0usize;
    for slot in &mut c {
        let count = *slot;
        *slot = sum;
        sum += count;
    }
    let mut t = vec![0usize; n];
    for (i, &b) in ll.iter().enumerate() {
        let dst = c[b as usize];
        c[b as usize] = dst + 1;
        t[dst] = i;
    }
    let mut out = Vec::with_capacity(n);
    let mut idx = t[orig_ptr as usize];
    for _ in 0..n {
        out.push(ll[idx]);
        idx = t[idx];
    }
    out
}

pub fn column_to_recs(ll: &[u8]) -> Vec<u16> {
    let mut recs = Vec::new();
    let mut i = 0;
    while i < ll.len() {
        let c = ll[i];
        let mut j = i;
        while j < ll.len() && ll[j] == c {
            j += 1;
        }
        let mut left = j - i;
        while left > 0 {
            let len = left.min(127);
            recs.push(((c as u16) << 8) | len as u16);
            left -= len;
        }
        i = j;
    }
    recs
}

/// Encode an arbitrary byte column `ll` into valid bzip2 MTF/RLE2 `Symbols` with `orig_ptr = p`.
pub fn column_to_symbols(ll: &[u8], p: u32) -> Symbols {
    let mut present = [false; 256];
    for &b in ll {
        present[b as usize] = true;
    }
    let mut seq_to_unseq = [0u8; 256];
    let mut n_in_use = 0usize;
    for (b, &used) in present.iter().enumerate() {
        if used {
            seq_to_unseq[n_in_use] = b as u8;
            n_in_use += 1;
        }
    }
    let mut mtf: Vec<u8> = (0..n_in_use as u8).collect();
    let mut unseq_to_seq = [0u8; 256];
    for (i, &b) in seq_to_unseq[..n_in_use].iter().enumerate() {
        unseq_to_seq[b as usize] = i as u8;
    }
    let mut syms: Vec<u16> = Vec::with_capacity(ll.len() + 1);
    let mut zeros = 0u32;
    let flush_zeros = |zeros: &mut u32, syms: &mut Vec<u16>| {
        let mut z = *zeros;
        while z > 0 {
            if (z & 1) != 0 {
                syms.push(0); // RUNA
                z = (z - 1) >> 1;
            } else {
                syms.push(1); // RUNB
                z = (z - 2) >> 1;
            }
        }
        *zeros = 0;
    };
    for &b in ll {
        let s = unseq_to_seq[b as usize];
        let pos = mtf.iter().position(|&x| x == s).unwrap();
        if pos == 0 {
            zeros += 1;
        } else {
            flush_zeros(&mut zeros, &mut syms);
            syms.push((pos + 1) as u16);
            mtf.copy_within(0..pos, 1);
            mtf[0] = s;
        }
    }
    flush_zeros(&mut zeros, &mut syms);
    let eob = (n_in_use + 1) as u16;
    syms.push(eob);
    Symbols {
        crc: 0,
        orig_ptr: p,
        seq_to_unseq,
        syms,
        eob,
        max_len: ll.len().max(900_000),
    }
}
