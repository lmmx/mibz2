/// Research audit only. Compare in bounded space even on the long prefix.
/// Each call deliberately recycles the same Decoder and Buffer.
pub fn audit_blocks(input: &[u8], mut expected: impl std::io::Read) {
    use crate::open::links_audit;
    let bits = candidates(input, 1).expect("candidate scan");
    let decode = Decode::new(input, &bits, 1).expect("metadata");
    let mut decoder = Decoder::default();
    let mut buf = Buffer::default();
    let mut plans = Vec::new();
    let mut dst = Vec::new();
    let mut truth = Vec::new();
    let _ = links_audit::take();
    println!("block bit end level crc len route ranks links bands baseline_keys aa chunk_cross epoch_cross recovered keys probes");
    for (i, (&bit, &level)) in bits.iter().zip(&decode.levels).enumerate() {
        let p = decoder
            .plan(input, bit, level, &mut buf, decode.k)
            .unwrap_or_else(|| panic!("refused block {i} at {bit}"));
        dst.resize(p.len, 0);
        dst.fill(0xa5);
        let sum = buf.finish(&mut dst, decode.k).expect("finish");
        assert_eq!(sum, p.crc, "block CRC {i}");
        truth.resize(p.len, 0);
        expected
            .read_exact(&mut truth)
            .expect("reference truncated");
        if let Some(j) = dst.iter().zip(&truth).position(|(a, b)| a != b) {
            panic!("different byte {j} in block {i} at bit {bit}");
        }
        let c = links_audit::take();
        let route = if buf.program.as_ref().is_some_and(|pr| pr.len != 0) {
            "program"
        } else if buf.settled_crc.is_some() {
            "settled"
        } else if buf.runs.is_empty() {
            "literal"
        } else {
            "runs"
        };
        println!(
            "{i} {bit} {} {} {:08x} {} {route} {} {} {} {} {} {} {} {} {} {}",
            p.end,
            p.level,
            p.crc,
            p.len,
            c.ranks,
            c.links,
            c.bands,
            c.baseline_keys,
            c.aa,
            c.chunk_cross,
            c.epoch_cross,
            c.recovered,
            c.keys,
            c.probes
        );
        plans.push(Some(p));
    }
    assert_eq!(expected.read(&mut [0]).unwrap(), 0, "trailing reference");
    assert!(valid(input, &bits, &plans));
}
