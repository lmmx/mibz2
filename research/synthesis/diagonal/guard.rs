pub(crate) fn transport(r: &Runs, n: usize, p: u32, out: &mut Vec<u8>) -> Option<()> {
    if n < 65536 {
        return None;
    }
    let raw = r.records();
    let cap = OpenCellsOf::<false>::cap(raw.len(), n, p)?;
    thread_local! {static K:std::cell::RefCell<Kernel>=std::cell::RefCell::new(Kernel::default());}
    K.with(|cell| {
        let mut k = cell.borrow_mut();
        let k = &mut *k;
        let (stats, mark, bits) = k.construct_capped::<true, true>(
            raw,
            records_injective(raw),
            n as u32,
            p,
            LIMIT,
            cap,
            out,
        )?;
        let (expected, r) = compile_seams(k, stats, mark, bits, n)?;
        if !lanes::projected(
            &mut k.edges[..stats.retained],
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
            "seams {} {} {} {} {} {} {} {} {} {} {}",
            p,
            n,
            stats.bands,
            stats.retained,
            r.scanned,
            r.probes,
            r.reads,
            r.checked,
            r.interior,
            r.tails,
            expected
        );
        let _ = r;
        Some(())
    })
}
