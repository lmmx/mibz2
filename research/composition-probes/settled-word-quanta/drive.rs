// Included only in the isolated test build. Call the actual plan and
// finish at production candidate bits. Verify the real pool separately.
pub fn sq_census() {
    use crate::sq;
    use std::collections::BTreeSet;
    use std::io::Write;
    let args: Vec<_> = std::env::args_os().collect();
    let src = std::fs::read(&args[1]).unwrap();
    let want = std::fs::read(&args[2]).unwrap();
    let dir = std::path::Path::new(&args[3]);
    let bits = candidates(&src, 10).unwrap();
    let mut d = Decode::new(&src, &bits, 1).unwrap();
    let k = Kernels::detect();
    assert!(
        k.avx2() && k.clmul(),
        "control requires the target kernel family"
    );
    let mut plans = Vec::new();
    let mut buf = Buffer::default();
    let mut at = 0;
    let mut rows = Vec::new();
    let mut open = 0;
    for (i, &bit) in bits.iter().enumerate() {
        sq::begin();
        let p = d.decoders[0]
            .plan(&src, bit, d.levels[i], &mut buf, k)
            .unwrap();
        plans.push(Some(p));
        let mut dst = vec![0; p.len];
        let crc = buf.finish(&mut dst, k).unwrap();
        let mut row = sq::end();
        assert_eq!(crc, p.crc, "planned CRC at {i}");
        assert_eq!(
            crc,
            !crate::crc::update_bytewise(!0, &dst),
            "byte CRC at {i}"
        );
        assert!(
            want[at..at + p.len] == dst[..],
            "block {i} differs from libbzip2"
        );
        row.extend([
            ("i", i),
            ("start", at),
            ("bit", bit as usize),
            ("end_bit", p.end as usize),
            ("bytes", p.len),
            ("crc", crc as usize),
        ]);
        if let Some(prog) = buf.program.as_ref().filter(|p| p.len != 0) {
            open += 1;
            row.insert("open", open);
            prog.trace(&buf.pre, &dst, &mut row, dir.join(format!("{open:04}.bin")));
        }
        rows.push(row);
        at += p.len;
    }
    assert_eq!(at, want.len());
    assert!(valid(&src, &bits, &plans));
    let (direct, workers) = budget::attempt_budget(&src, 10, MAX_OUTPUT).unwrap();
    assert!(direct == want);
    drop(direct);
    let keys: BTreeSet<_> = rows.iter().flat_map(|r| r.keys().copied()).collect();
    let mut w = std::io::BufWriter::new(std::fs::File::create(dir.join("rows.tsv")).unwrap());
    writeln!(w, "{}", keys.iter().copied().collect::<Vec<_>>().join("\t")).unwrap();
    for r in &rows {
        let fields: Vec<_> = keys
            .iter()
            .map(|k| r.get(k).unwrap_or(&0).to_string())
            .collect();
        writeln!(w, "{}", fields.join("\t")).unwrap();
    }
    w.flush().unwrap();
    println!(
        "exact {} blocks {open} Programs {at} bytes {workers} budget workers",
        rows.len()
    );
}
