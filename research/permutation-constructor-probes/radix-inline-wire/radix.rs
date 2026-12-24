//! In the exported decoder, time matched construction immediately after original wiring.
//! Every experimental table is private to this module. Never passed to a production consumer.
#![forbid(unsafe_code)]
use super::{interval_rle::RleMeta, outq, wire_fwd_edges_aa, Band};
use std::hint::black_box;
use std::time::Instant;

const ABC: &[u8; 16] = b"0123456789-:,.\"/";
const RESCUE: bool = option_env!("RADIX_PAIR").is_some();
const BASE: u32 = if RESCUE { 9408 } else { 16 + 256 + 4096 };
const PROTECTED: u32 = u32::MAX - 1;

fn anchors(m: usize, mark: u32) -> impl Iterator<Item = usize> {
    (0..96).map(move |i| (mark as usize + i * m / 96) % m)
}

#[allow(clippy::too_many_arguments)]
#[inline(never)]
fn wire<const C: usize, const S: usize, const PAIRS: bool>(
    out: &[u8],
    spill: &outq::Spill,
    heads: &outq::Heads,
    bands: &[Band],
    cursors: &[usize; 256],
    bits: u32,
    mark: u32,
    edges: &mut [u32],
    meta: &mut RleMeta,
) -> usize {
    let mask = (1u32 << bits) - 1;
    edges.fill(u32::MAX);
    for i in anchors(edges.len(), mark) {
        edges[i] = PROTECTED;
    }
    let mut k = 0;
    let mut removed = 0;
    for a in 0..256 {
        meta.aa_band_starts[a] = meta.aa_bands.len() as u32;
        let end = cursors.get(a + 1).copied().unwrap_or(bands.len());
        let bs = &bands[cursors[a]..end];
        if bs.is_empty() {
            continue;
        }
        let d = ABC.iter().position(|&b| b as usize == a);
        let mut q = outq::ReaderOf::<C, S>::new(out, spill, heads, a);
        let lo = meta.ret_start[a];
        let hi = meta.ret_start[a + 1];
        for &b in bs {
            let dst = b.dst() as usize;
            let span = (b.end() - k) as usize;
            let raw = (b.code() + BASE) << bits;
            let mut bounds = None;
            if RESCUE && b.code() == a as u32 && (32..128).contains(&a) {
                let prefix = ((a as u32 - 31) * 96) << bits;
                let single = (a as u32 - 32) << bits;
                let mut pos = dst;
                let mut first = 0;
                let mut last = 0;
                q.fragments(span, |src, epoch| {
                    if pos == dst {
                        first = epoch | u16::from_le_bytes([src[0], src[1]]) as u32;
                    }
                    let n = src.len();
                    last = epoch | u16::from_le_bytes([src[n - 2], src[n - 1]]) as u32;
                    for bytes in src.chunks_exact(2) {
                        let v = epoch | u16::from_le_bytes([bytes[0], bytes[1]]) as u32;
                        let g = edges[v as usize];
                        let hold = edges[pos] == PROTECTED;
                        let take = (g < (96 << bits)) & !hold;
                        let literal = if hold { raw } else { single } | v;
                        edges[pos] = if take {
                            g.wrapping_add(prefix)
                        } else {
                            literal
                        };
                        removed += take as usize;
                        pos += 1;
                    }
                });
                bounds = Some((first, last));
            } else if let Some(d) = d.filter(|_| !RESCUE && b.code() == a as u32) {
                // The slow path pays the ordinary queue crossing and has no shortcut.
                q.wire_with(edges, dst, span, raw, |e, cur, pack| {
                    let src = &cur[..2 * span];
                    let epoch = pack & mask;
                    let rank =
                        |i: usize| epoch | u16::from_le_bytes([src[2 * i], src[2 * i + 1]]) as u32;
                    bounds = Some((rank(0), rank(span - 1)));
                    for i in 0..span {
                        let v = rank(i);
                        let g = e[v as usize];
                        let c = g >> bits;
                        let take = c < if PAIRS { 16 } else { 272 };
                        let dest = if take { g & mask } else { v };
                        let code = if take {
                            16 + d as u32 + 16 * c
                        } else {
                            d as u32
                        };
                        let protected = e[dst + i] == PROTECTED;
                        e[dst + i] = if protected {
                            raw | v
                        } else {
                            (code << bits) | dest
                        };
                        removed += (take && !protected) as usize;
                    }
                });
            } else {
                q.wire(&mut edges[dst..dst + span], raw);
            }
            if lo < hi {
                let (first, last) =
                    bounds.unwrap_or_else(|| (edges[dst] & mask, edges[dst + span - 1] & mask));
                if last >= lo && first < hi {
                    meta.aa_bands.push(super::interval_rle::AaBand {
                        dst: dst as u32,
                        span: span as u32,
                        y_first: first,
                        y_last: last,
                    });
                }
            }
            k = b.end();
        }
    }
    meta.aa_band_starts[256] = meta.aa_bands.len() as u32;
    removed
}

fn check(old: &[u32], new: &[u32], bits: u32, mark: u32, removed: usize) -> [usize; 4] {
    let mask = (1 << bits) - 1;
    let mut seen = vec![false; old.len()];
    let mut merged = 0;
    for (i, &entry) in new.iter().enumerate() {
        let mut p = i;
        let mut c = entry >> bits;
        if c >= BASE {
            assert_eq!(entry - (BASE << bits), old[i]);
            continue;
        }
        if RESCUE {
            let first = if c < 96 { c } else { c / 96 - 1 };
            assert_eq!(old[i] >> bits, 32 + first);
            p = (old[i] & mask) as usize;
            if c >= 96 {
                assert!(c < 9312);
                assert_eq!(old[p] >> bits, 32 + c % 96);
                p = (old[p] & mask) as usize;
                merged += 1;
            }
            assert_eq!(entry & mask, p as u32);
            continue;
        }
        if c >= 16 {
            merged += 1;
        }
        for _ in 0..3 {
            let f = old[p];
            assert_eq!(f >> bits, ABC[(c % 16) as usize] as u32);
            p = (f & mask) as usize;
            if c < 16 {
                break;
            }
            c = (c - 16) / 16;
        }
        assert!(c < 16);
        assert_eq!(entry & mask, p as u32);
    }
    assert_eq!(merged, removed);
    let mut tally = [0; 4];
    let mut u = mark as usize;
    for _ in 0..old.len() - removed {
        assert!(!seen[u]);
        seen[u] = true;
        let c = new[u] >> bits;
        let t = if RESCUE {
            match c {
                0..=95 => 1,
                96..=9311 => 2,
                _ => 0,
            }
        } else {
            match c {
                0..=15 => 1,
                16..=271 => 2,
                272..=4367 => 3,
                _ => 0,
            }
        };
        tally[t] += 1;
        u = (new[u] & mask) as usize;
    }
    assert_eq!(u, mark as usize);
    assert_eq!(tally[2] + 2 * tally[3], removed);
    for a in anchors(old.len(), mark) {
        assert!(seen[a]);
    }
    tally
}

#[allow(clippy::too_many_arguments)]
pub(super) fn observe<const C: usize, const S: usize>(
    out: &[u8],
    spill: &outq::Spill,
    heads: &outq::Heads,
    bands: &[Band],
    cursors: &[usize; 256],
    bits: u32,
    mark: u32,
    old: &[u32],
    original: &RleMeta,
    dict: usize,
) {
    assert!(BASE as usize + dict < (u32::MAX >> bits).min(u16::MAX as u32) as usize);
    let mut scratch = vec![0; old.len()];
    let mut meta = RleMeta::default();
    meta.ret_start = original.ret_start;
    let mut timings = [[0u128; 3]; 12];
    let mut histogram = [[0; 4]; 3];
    for r in 0..13 {
        let order: &[usize] = if RESCUE {
            &[[0, 1], [1, 0]][r % 2]
        } else {
            &[
                [0, 1, 2],
                [2, 1, 0],
                [1, 2, 0],
                [0, 2, 1],
                [2, 0, 1],
                [1, 0, 2],
            ][r % 6]
        };
        for &arm in order {
            meta.aa_bands.clear();
            let start = Instant::now();
            let removed = match arm {
                0 => {
                    wire_fwd_edges_aa::<C, S>(
                        out,
                        spill,
                        heads,
                        bands,
                        cursors,
                        bits,
                        &mut scratch,
                        &mut meta,
                    );
                    0
                }
                1 => wire::<C, S, false>(
                    out,
                    spill,
                    heads,
                    bands,
                    cursors,
                    bits,
                    mark,
                    &mut scratch,
                    &mut meta,
                ),
                _ => wire::<C, S, true>(
                    out,
                    spill,
                    heads,
                    bands,
                    cursors,
                    bits,
                    mark,
                    &mut scratch,
                    &mut meta,
                ),
            };
            black_box((&scratch, &meta, removed));
            let ns = start.elapsed().as_nanos();
            if r == 0 {
                assert_eq!(meta.aa_band_starts, original.aa_band_starts);
                assert_eq!(meta.aa_bands.len(), original.aa_bands.len());
                for (x, y) in meta.aa_bands.iter().zip(&original.aa_bands) {
                    assert_eq!(
                        (x.dst, x.span, x.y_first, x.y_last),
                        (y.dst, y.span, y.y_first, y.y_last)
                    );
                }
                if arm == 0 {
                    assert_eq!(scratch, old)
                } else {
                    histogram[arm] = check(old, &scratch, bits, mark, removed)
                }
            } else {
                timings[r - 1][arm] = ns
            }
        }
    }
    let mut row = vec![old.len(), bands.len(), dict, bits as usize, mark as usize];
    let arms = if RESCUE { 2 } else { 3 };
    row.extend(histogram[1..arms].iter().flatten().copied());
    row.extend(timings.iter().flat_map(|r| &r[..arms]).map(|&v| v as usize));
    println!(
        "{}",
        row.iter()
            .map(usize::to_string)
            .collect::<Vec<_>>()
            .join("\t")
    );
}
