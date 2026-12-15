//! Shift each displaced literal span once. A run's saved byte suffices
//! even if a neighbouring range overwrites the original five-byte token.
#![forbid(unsafe_code)]
use super::*;

/// The run records are in source order. Their complement consists of
/// disjoint literal intervals, and their final images are in the same
/// order. Copy left movers in order. A destination cannot overwrite
/// a later source or an earlier right mover (the latter's destination
/// ends before this one starts). Then copy right movers backwards.
/// Materialize tokens on this backwards pass after all later sources
/// are done. Earlier right movers have sources to the left of their
/// final images, hence to the left of the fill. A zero shift costs no
/// copy. Work space beyond the recorded tokens is constant.
fn settle(dst: &mut [u8], raw: usize, len: usize, runs: &[Run]) {
    if runs.is_empty() {
        return;
    }
    let (mut i, mut j) = (0usize, 0usize);
    for &(at, _, x) in runs {
        let at = at as usize;
        if j < i && at != i {
            dst.copy_within(i..at, j);
        }
        j += at - i + 4 + x as usize;
        i = at + 5;
    }
    if j < i && i != raw {
        dst.copy_within(i..raw, j);
    }
    debug_assert_eq!(j + raw - i, len);
    let (mut end, mut target) = (raw, len);
    for &(at, b, x) in runs.iter().rev() {
        let at = at as usize;
        let after = at + 5;
        target -= end - after;
        if target > after && after != end {
            dst.copy_within(after..end, target);
        }
        let start = target - (4 + x as usize);
        dst[start..target].fill(b);
        target = start;
        end = at;
    }
    debug_assert_eq!(end, target);
}

pub(super) fn finish(
    dst: &mut [u8],
    n: usize,
    runs: &mut Vec<Run>,
    k: Kernels,
) -> Option<(usize, u32)> {
    let len = rle::plan(dst.get(..n)?, runs, k).ok()?;
    if len == 0 || len > dst.len() {
        return None;
    }
    settle(dst, n, len, runs);
    Some((len, !crc::update_with(!0, &dst[..len], k)))
}
