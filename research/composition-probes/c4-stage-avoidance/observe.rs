//! Read only. Serialize the release front before the program edits any command.
//! The stable LF and the alternative's geometry are checked outside the decoder.
#![forbid(unsafe_code)]
use super::{long_word, outq::Chunks, Kernel, LONG};
use crate::runs::ranks::Ranks;
use std::io::Write;

thread_local! {
    pub(crate) static PLACE: std::cell::Cell<usize> = const {std::cell::Cell::new(usize::MAX)};
}

pub(super) fn capture<Q: Chunks + ?Sized>(r: &Ranks, q: &Q, k: &Kernel, bits: u32) {
    let Some(dir) = std::env::var_os("C4_COLUMNS") else {
        return;
    };
    let place = PLACE.get();
    if place == usize::MAX {
        return;
    }
    let file = std::path::PathBuf::from(dir).join(format!("{place:05}.ranks"));
    let mut out = std::io::BufWriter::new(std::fs::File::create(&file).unwrap());
    let m = r.m as usize;
    let mut letters = vec![0; m];
    let mut named = vec![false; m];
    for (c, &n) in r.thin.0.iter().enumerate() {
        if n > 0 {
            for i in r.queues.ranks(q, c, n as usize) {
                assert!(!named[i as usize]);
                letters[i as usize] = c as u8;
                named[i as usize] = true;
            }
        }
    }
    assert!(named.iter().all(|&x| x));
    let mut n = 0;
    let mut literal = 0;
    let mut long_count = 0;
    let mut long_bytes = 0;
    for &x in &k.edges[..m] {
        let c = (x >> bits) as usize;
        let len = if k.lens[c] == LONG {
            let l = long_word(&k.inline16[c], &k.spelling).len();
            long_count += 1;
            long_bytes += l;
            l
        } else {
            usize::from(k.lens[c])
        };
        literal += usize::from(c < 256);
        n += len;
    }
    // A damaged column can contain a cycle entirely in the removed strips.
    // The sum over the retained graph need not equal the original row count.
    // Leave that decision to the unmodified decoder and keep a witness.
    if n != r.n {
        std::fs::write(file.with_extension("mass"), format!("{place} {n} {}", r.n)).unwrap();
    }
    for a in [
        place,
        r.n,
        m,
        r.mark as usize,
        r.strips.len() / 3,
        k.bands.len(),
        literal,
        long_count,
        long_bytes,
    ] {
        out.write_all(&u32::try_from(a).unwrap().to_le_bytes())
            .unwrap();
    }
    for &a in &r.rows.0 {
        out.write_all(&a.to_le_bytes()).unwrap()
    }
    for &a in &r.strips {
        out.write_all(&a.to_le_bytes()).unwrap()
    }
    out.write_all(&letters).unwrap();
    out.flush().unwrap();
}
