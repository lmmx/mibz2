// Appended to placed::contiguous in the counting build only. One production worker and its
// buffer, every block in file order: `plan`, then `finish`, against the reference bytes.
pub fn strip_visit(data: &[u8], plain: &[u8]) {
    let k = Kernels::detect();
    let (mut decoder, mut buf) = (Decoder::default(), Buffer::default());
    let mut output = Vec::new();
    let (mut at, mut blocks, mut programs) = (0, 0, 0);
    for span in crate::scan(data) {
        let s = span.unwrap();
        let p = decoder.plan(data, s.start_bit, s.level, &mut buf, k).expect("plan");
        assert_eq!((p.end, p.level, p.crc), (s.end_bit, s.level, s.crc));
        programs += usize::from(buf.program.as_ref().is_some_and(|x| x.len != 0));
        output.resize(p.len, 0);
        assert_eq!(buf.finish(&mut output, k), Some(s.crc), "CRC at block {blocks}");
        assert!(output == plain[at..at + p.len], "bytes at block {blocks}");
        at += p.len;
        blocks += 1;
    }
    assert_eq!(at, plain.len());
    println!("{blocks} blocks {programs} programs {at} bytes");
}
