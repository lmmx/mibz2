//! Appended inside placed::contiguous in a disposable, pinned export only.
pub fn strand_route(data: &[u8]) {
    let mut decoder = Decoder::default();
    let mut buf = Buffer::default();
    let mut out = Vec::new();
    let k = Kernels::detect();
    for (id, s) in crate::scan(data).enumerate() {
        let s = s.expect("whole stream");
        crate::open::STRAND_COUNT.set(None);
        let p = decoder
            .plan(data, s.start_bit, s.level, &mut buf, k)
            .expect("direct plan");
        assert_eq!((p.end, p.crc), (s.end_bit, s.crc));
        out.resize(p.len, 0);
        assert_eq!(buf.finish(&mut out, k), Some(p.crc));
        let (m, bands, mark) = crate::open::STRAND_COUNT.get().unwrap_or_default();
        assert_eq!(m != 0, buf.program.as_ref().is_some_and(|x| x.len != 0));
        println!(
            "{id} {} {} {} {} {m} {bands} {mark}",
            s.start_bit, s.end_bit, p.crc, p.len
        );
    }
}
