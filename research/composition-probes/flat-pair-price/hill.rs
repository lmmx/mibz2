//! Only the safe parts of the pinned hill-climb harness enter hill.in.
//! The DAG flattener also pays for initializing the writable spelling span.
use super::{Meta, FLAT_ESC, INLINE, LONG};

pub(super) const DAG_BIT: u32 = 1 << 18;
pub(super) const DAG_MASK: u32 = DAG_BIT - 1;

include!("../hill.in");

#[inline(always)]
pub(super) fn defer(meta: &mut Meta, v: &[u8], x: u32, y: u32) -> u32 {
    push_dag(&mut meta.dag, v, x, y)
}

#[inline(always)]
pub(super) fn seal_flat(
    base: &[u8],
    byte: u8,
    table: &mut [u32],
    words: &mut Vec<[u8; INLINE]>,
    lens: &mut Vec<u8>,
    spelling: &mut Vec<u8>,
) -> u32 {
    seal_long_flat(base, byte, table, words, lens, spelling)
}

#[inline(never)]
pub(super) fn seal_dag(
    word: u32,
    byte: u8,
    v: &[u8],
    meta: &mut Meta,
    table: &mut [u32],
    words: &mut Vec<[u8; INLINE]>,
    lens: &mut Vec<u8>,
    spelling: &mut Vec<u8>,
) -> u32 {
    let Meta { dag, stack, .. } = meta;
    let n = dag[(word & DAG_MASK) as usize].2 as usize;
    let start = spelling.len();
    spelling.resize(start + n + 1 + 64, 0);
    let mut pos = start;
    stack.clear();
    stack.push(word);
    while let Some(h) = stack.pop() {
        if h & DAG_BIT == 0 {
            let len = (h >> 19) as usize;
            let p = (h & DAG_MASK) as usize;
            // The largest inline join in N1 has length 64. N2 has 32.
            debug_assert!(len <= 64);
            spelling[pos..pos + 32].copy_from_slice(&v[p..p + 32]);
            if len > 32 {
                spelling[pos + 32..pos + 64].copy_from_slice(&v[p + 32..p + 64]);
            }
            pos += len;
        } else {
            let (left, right, _) = dag[(h & DAG_MASK) as usize];
            stack.push(right);
            stack.push(left);
        }
    }
    assert_eq!(pos, start + n);
    spelling[pos] = byte;
    spelling.truncate(pos + 1);
    let full = &spelling[start..];
    let index = long_hash(full) as usize & (table.len() - 1);
    let old = table[index] as usize;
    if old != 0 && lens[old] == LONG && long_word(&words[old], spelling) == full {
        spelling.truncate(start);
        return old as u32;
    }
    let code = lens.len() as u32;
    words.push(long_slot(start as u32, spelling.len() as u32));
    lens.push(LONG);
    table[index] = code;
    code
}
