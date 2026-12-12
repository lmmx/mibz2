// Appended to the archived open.rs. A separate kernel is retained only in
// threads that test the new path. Failed attempts return to the paid decoder.
pub(crate) fn transport(r: &Runs, n: usize, p: u32, out: &mut Vec<u8>) -> Option<()> {
    if n < 65536 {
        return None;
    }
    let raw = r.records();
    let cap = OpenCellsOf::<false>::cap(raw.len(), n, p)?;
    thread_local! {static K:std::cell::RefCell<Kernel>=std::cell::RefCell::new(Kernel::default());}
    K.with(|cell| {
        let mut k = cell.borrow_mut();
        k.probing = true;
        k.edits = None;
        let (stats, mark, bits) = k.construct_capped::<true, true>(
            raw,
            records_injective(raw),
            n as u32,
            p,
            LIMIT,
            cap,
            out,
        )?;
        let mut e = k.edits.take()?;
        if k.predecessor.is_some() || !k.extra.is_empty() {
            return None;
        }
        e.sort_unstable_by_key(|z| (z.row, z.offset));
        let mut expected = n;
        let mut touched = 0;
        let mut tmp = Vec::new();
        let mut edits = &e[..];
        while let Some(&head) = edits.first() {
            let row = head.row as usize;
            let slot = k.edges[row];
            let id = (slot >> bits) as usize;
            let original = if k.lens[id] == LONG {
                long_word(&k.inline16[id], &k.spelling)
            } else {
                &k.inline16[id][..k.lens[id] as usize]
            };
            tmp.clear();
            let mut start = 0;
            while let Some(x) = edits.first().filter(|x| x.row == head.row) {
                let off = x.offset as usize;
                if off < start || original.get(off) != Some(&x.copies) {
                    return None;
                }
                tmp.extend_from_slice(&original[start..off]);
                tmp.resize(tmp.len() + x.copies as usize, x.a);
                expected = expected - 1 + x.copies as usize;
                start = off + 1;
                edits = &edits[1..];
            }
            tmp.extend_from_slice(&original[start..]);
            touched += 1;
            let code = k.lens.len() as u32;
            if tmp.len() > INLINE {
                let at = k.spelling.len() as u32;
                k.spelling.extend_from_slice(&tmp);
                k.inline16.push(long_slot(at, at + tmp.len() as u32));
                k.lens.push(LONG);
            } else {
                let mut b = [0; INLINE];
                b[..tmp.len()].copy_from_slice(&tmp);
                k.inline16.push(b);
                k.lens.push(tmp.len() as u8);
            }
            k.edges[row] = (slot & ((1 << bits) - 1)) | (code << bits);
        }
        let m = stats.retained;
        if !lanes::fits(false, k.lens.len(), m as u32, bits) || expected > 1280000 {
            return None;
        }
        let k = &mut *k;
        if !lanes::projected(
            &mut k.edges[..m],
            &k.spelling,
            &k.inline16,
            &k.lens,
            expected,
            mark,
            bits,
            &mut k.lanes,
            out,
        ) {
            return None;
        }
        #[cfg(audit)]
        eprintln!(
            "lift {} {} {} {} {} {}",
            n,
            e.len(),
            touched,
            e.iter().map(|z| z.offset).sum::<u32>(),
            e.iter().map(|z| z.offset).max().unwrap_or(0),
            expected
        );
        let _ = touched;
        Some(())
    })
}
