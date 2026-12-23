//! Materialize the already wired stock tours, split on the real anchors.
//! Only a representation ceiling. This is never linked into a timed binary.
#![forbid(unsafe_code)]
use super::{long_word, Kernel, LONG};

pub(super) fn check(k: &Kernel, m: usize, mark: u32, bits: u32) -> Option<Vec<u8>> {
    if m < 96 || k.predecessor.is_some() || !k.extra.is_empty() || k.lens.len() > 4096 {
        eprintln!("skip\t{m}");
        return None;
    }
    let mut anchors = vec![false; m];
    for a in 0..96 {
        anchors[(mark as usize + a * m / 96) % m] = true;
    }
    let mut edges = Vec::new();
    let mut row = mark as usize;
    let mut words = 0;
    let mut copies = 0;
    let mut pages = 0;
    let mut answer = Vec::new();
    let mut visits = 0;
    for _ in 0..96 {
        edges.clear();
        loop {
            let edge = k.edges[row];
            edges.push((edge >> bits) as u16);
            row = (edge & ((1 << bits) - 1)) as usize;
            visits += 1;
            assert!(visits <= m);
            if anchors[row] {
                break;
            }
        }
        pages += edges.len().div_ceil(256);
        for cell in edges.chunks(16) {
            let mut low = [0u8; 16];
            let mut h = 0u64;
            for (j, &c) in cell.iter().enumerate() {
                assert!(c < 4096);
                low[j] = c as u8;
                h |= u64::from(c >> 8) << (4 * j);
            }
            let mut start = 0;
            while h != 0 {
                let i = (h.trailing_zeros() / 4) as usize;
                if i != start {
                    copies += 1;
                    answer.extend_from_slice(&low[start..i]);
                    for j in start..i {
                        assert_eq!(cell[j], u16::from(low[j]));
                    }
                }
                let code = (h >> (4 * i) & 15) as usize * 256 + usize::from(low[i]);
                h &= !(15 << (4 * i));
                assert_eq!(cell[i] as usize, code);
                let slot = &k.inline16[code];
                let len = k.lens[code];
                if len == LONG {
                    answer.extend_from_slice(long_word(slot, &k.spelling));
                } else {
                    answer.extend_from_slice(&slot[..usize::from(len)]);
                }
                words += 1;
                copies += 1;
                start = i + 1;
            }
            if start != cell.len() {
                copies += 1;
                answer.extend_from_slice(&low[start..cell.len()]);
                for j in start..cell.len() {
                    assert_eq!(cell[j], u16::from(low[j]));
                }
            }
        }
    }
    assert_eq!(visits, m);
    assert_eq!(row, mark as usize);
    eprintln!("tour\t{m}\t{pages}\t{words}\t{copies}\t{}\t{}", k.lens.len(), answer.len());
    Some(answer)
}
