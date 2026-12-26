// F26. The same decision marks the CRC jump. Keep the exact
// width for the cursor and only use the rounded span to copy.
#[inline(always)]
fn read_head<'a>(p: &'a Program, code: usize, place: &mut [u8]) -> Option<&'a Front> {
    let head = p.sq_heads.get(code - SLOTS)?;
    place.copy_from_slice(&head.bytes);
    count("head_read", 1);
    Some(head)
}

#[inline(always)]
fn continue_word(p: &Program, code: usize, head: &Front, dst: &mut [u8]) -> Option<()> {
    let n = usize::from(head.n);
    debug_assert!((HEAD + 1..=16_384).contains(&n));
    // SQ_LOAD
    debug_assert_eq!(end, (n + 63) & !63);
    let tail = dst.get_mut(HEAD..end)?;
    let src = p.long.get(at + HEAD..at + end)?;
    if COUNTED {
        // Both arrays have exactly the same positive line count.
        // Check the single shared bound explicitly. Keep each line
        // local so the scalar observer sees the same padded bytes.
        let (write, dw) = tail.as_chunks_mut::<64>();
        let (read, dr) = src.as_chunks::<64>();
        debug_assert!(dw.is_empty() && dr.is_empty());
        debug_assert_eq!(write.len(), read.len());
        let mut line = 0;
        while line < write.len() {
            let to = &mut write[line];
            let from = &read[line];
            to[32..].copy_from_slice(&from[32..]);
            to[..32].copy_from_slice(&from[..32]);
            line += 1;
        }
        count("indexed_lines", line);
    } else {
        for (to, from) in tail.chunks_exact_mut(64).zip(src.chunks_exact(64)) {
            to[32..].copy_from_slice(&from[32..]);
            to[..32].copy_from_slice(&from[..32]);
        }
    }
    count("stores_long", end - HEAD);
    count("continuation64", (end - HEAD) / 64);
    Some(())
}
