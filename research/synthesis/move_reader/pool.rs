#![forbid(unsafe_code)]
use super::*;
use crate::huff::words::Banks;
#[inline(never)]
pub(super) fn early(
    data: &[u8],
    bit: u64,
    level: u32,
    s: &mut Scratch<bwt::OpenCells>,
    k: Kernels,
    scan: &mut ScanScratch,
    banks: &mut Banks,
    out: &mut Option<Vec<u8>>,
    worker: usize,
) -> Option<Done> {
    if !crate::runs::front_fast(k) {
        return None;
    }
    let mut br = Bits::at(data, bit);
    let item = block::read_plan(&mut br, level, Vec::new(), scan, banks, &mut s.runs.words).ok()?;
    if br.overran() {
        return None;
    }
    let Item::Block(b) = item else {
        return None;
    };
    let end = br.bit_pos();
    #[cfg(confirm)]
    {
        let mut old = Bits::at(data, bit);
        let Item::Block(v) =
            block::read_item_with_scratch(&mut old, level, Vec::new(), scan).unwrap()
        else {
            panic!("not a block")
        };
        assert_eq!(
            (old.bit_pos(), v.crc, v.orig_ptr, v.eob),
            (end, b.crc, b.orig_ptr, b.eob)
        );
        let mut d = Vec::new();
        let mut r = 128u32;
        for &x in &v.syms {
            if x == v.eob {
                break;
            }
            if x < 2 {
                r += (x as u32 + 1) << (31 - r.leading_zeros());
            } else {
                d.push(r);
                r = 127 + x as u32;
            }
        }
        d.push(r);
        d[0] -= 128;
        assert_eq!(
            &d[usize::from(d[0] == 0)..],
            &s.runs.words.w[s.runs.words.begin..s.runs.words.end]
        );
    }
    s.runs.words.active = true;
    let n = crate::runs::front(&b, &mut s.runs, k).ok()?;
    if n > b.max_len || n == 0 || n > 900000 || b.orig_ptr as usize >= n {
        return None;
    }
    let mut dest = out.take().unwrap_or_default();
    let ok = s.inverse.from_tape(&s.runs.words, n, b.orig_ptr, &mut dest);
    if !ok
        || crate::rle::unrle_in_place(&mut dest, &mut s.rle_runs, &mut s.ll, k).ok() != Some(b.crc)
    {
        *out = Some(dest);
        return None;
    }
    #[cfg(audit)]
    eprintln!(
        "move {} {} {} {} {}",
        bit,
        n,
        s.runs.words.end - s.runs.words.begin,
        s.runs.words.w.capacity(),
        dest.len()
    );
    Some(Done {
        end,
        level,
        bytes: dest,
        crc: b.crc,
        worker,
    })
}
