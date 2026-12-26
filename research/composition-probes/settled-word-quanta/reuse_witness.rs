// Verification only, after the last edit and before rollback or redirect.
// Reconstruct the full ordinary (one per row) semantics from old edges.
#[allow(clippy::too_many_arguments)]
fn verify_changes(
    o: &Kernel,
    n: usize,
    bits: u32,
    end: usize,
    stop: usize,
    saved: usize,
    original_tape: usize,
    decline: usize,
    snapshot: &[u32],
) {
    use crate::sq::inc;
    let mask = (1 << bits) - 1;
    let hits = &o.rle_meta.hits;
    let mut index = 0usize;
    let mut codes = saved;
    let mut tape = original_tape;
    let mut logical = n;
    let mut previous = None;
    let mut touched = vec![false; snapshot.len()];
    let mut expected = Vec::new();
    let count = |k: &'static str, v: usize| {
        if decline == 0 {
            inc(k, v);
        }
    };
    for &(row, old) in &o.rle_meta.revert {
        assert_eq!(old, snapshot[row]);
        assert!(!std::mem::replace(&mut touched[row], true));
        let edge = o.edges[row];
        let source = old >> bits;
        let dest = (edge >> bits) as usize;
        assert!((source as usize) < saved && dest >= saved && dest <= codes && dest < stop);
        assert_eq!(old & mask, edge & mask);
        let original = word_slice(source, &o.lens, &o.inline16, &o.spelling);
        let start = index;
        expected.clear();
        let mut at = 0;
        while index < hits.len() && hits[index].row as usize == row {
            let hit = hits[index];
            let p = hit.j as usize;
            assert!(at <= p && p < original.len() && original[p] != hit.letter);
            expected.extend_from_slice(&original[at..p]);
            expected.extend(std::iter::repeat_n(hit.letter, original[p] as usize));
            assert!(expected.len() <= 2 * n);
            at = p + 1;
            index += 1;
        }
        assert!(start < index);
        expected.extend_from_slice(&original[at..]);
        logical = logical + expected.len() - original.len();
        assert!(logical <= 2 * n);
        let actual = word_slice(dest as u32, &o.lens, &o.inline16, &o.spelling);
        assert_eq!(actual, expected);
        count("reuse_rows", 1);
        count("reuse_hits", index - start);
        let width = expected.len();
        if dest == codes {
            codes += 1;
            count("reuse_new", 1);
            if width > INLINE {
                assert_eq!(
                    &o.inline16[dest][..8],
                    &long_slot(tape as u32, (tape + width) as u32)[..8]
                );
                assert_eq!(o.lens[dest], LONG);
                tape += width;
                count("reuse_tape", width);
            } else {
                assert_eq!(o.lens[dest] as usize, width);
                assert!(o.inline16[dest][width..].iter().all(|&b| b == 0));
            }
        } else {
            // All three arms retain one representative, the last physical ID.
            let (old_code, old_at, old_row, old_dest) = previous.unwrap();
            assert_eq!(old_code, source);
            assert!(old_row < row);
            assert_eq!(dest, old_dest);
            assert_eq!(dest + 1, codes);
            assert_eq!(index - start, start - old_at);
            let single = index - start == 1;
            for (a, b) in hits[old_at..start].iter().zip(&hits[start..index]) {
                assert_eq!(a.j, b.j);
                if a.letter != b.letter {
                    assert!(single && original[a.j as usize] == 0);
                    count("reuse_ignored", 1);
                }
            }
            assert!(single || SQ_MULTI);
            count("reuse_saved", 1);
            count("reuse_single", usize::from(single));
            count("reuse_multiple", usize::from(!single));
            count("reuse_empty", usize::from(width == 0));
            count("reuse_short", usize::from(width <= INLINE));
            count("reuse_payload", width);
            count("reuse_extra", (index - start) - 1);
            if width > INLINE {
                count("reuse_cut_tape", width);
            }
            if width > 128 {
                count("reuse_wide", 1);
                count("reuse_large_bytes", width);
            }
        }
        previous = Some((source, start, row, dest));
    }
    for (i, old) in snapshot.iter().enumerate() {
        if !touched[i] {
            assert_eq!(o.edges[i], *old);
        }
    }
    assert_eq!(o.lens.len(), codes);
    assert_eq!(o.inline16.len(), codes);
    assert_eq!(o.spelling.len(), tape);
    let limit = saved + o.rle_meta.revert.len();
    assert!(limit <= stop || o.rle_meta.revert.is_empty());
    if decline == 4 {
        assert!(index < hits.len() && limit >= stop && o.rle_meta.layout.exhausted);
    } else if decline == 0 {
        assert_eq!(end, logical);
        assert_eq!(index, hits.len());
    } else {
        assert_eq!(decline, 6);
        assert!(index < hits.len());
    }
}
