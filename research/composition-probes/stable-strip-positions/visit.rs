// Added inside placed::contiguous only in a diagnostic export.
// One reusable production worker and buffer, in file order. Every plan
// must agree with the independent scan and consume its entire reference.
pub fn strip_visit(data: &[u8], plain: &[u8], range: std::ops::Range<usize>) {
    let k = Kernels::detect();
    assert!(k.avx2);
    let mut decoder = Decoder::default();
    let mut buf = Buffer::default();
    let mut output = Vec::new();
    let (mut at, mut seen, mut programs) = (0, 0, 0);
    for span in crate::scan(data) {
        let s = span.unwrap();
        let i = s.index as usize;
        if i >= range.end {
            break;
        }
        let p = decoder
            .plan(data, s.start_bit, s.level, &mut buf, k)
            .unwrap_or_else(|| panic!("plan refused at block {i}"));
        assert_eq!((p.end, p.level, p.crc), (s.end_bit, s.level, s.crc));
        let accepted = buf.program.as_ref().is_some_and(|x| x.len != 0);
        // WITNESS
        output.resize(p.len, 0);
        assert_eq!(buf.finish(&mut output, k), Some(s.crc), "CRC at block {i}");
        assert!(output == plain[at..at + p.len], "bytes at block {i}");
        at += p.len;
        if range.contains(&i) {
            seen += 1;
            programs += usize::from(accepted);
        }
    }
    if range.end == usize::MAX {
        assert_eq!(at, plain.len());
    }
    eprintln!("{seen} blocks, {programs} Programs, {at} prefix bytes checked");
}
