// Added only to the verification binary. No timers.
pub fn sq_verify() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "edges" => crate::open::sq_edges(),
        "stream" => sq_stream(&args),
        "cases" => sq_cases(&args),
        _ => panic!("unknown mode"),
    }
}

fn sq_stream(args: &[String]) {
    use std::collections::BTreeSet;
    use std::io::Write;
    let src = std::fs::read(&args[2]).unwrap();
    let raw = std::fs::read(&args[3]).unwrap();
    let repeat = args[5].parse::<usize>().unwrap();
    let bits = candidates(&src, 10).unwrap();
    let mut d = Decode::new(&src, &bits, 1).unwrap();
    let k = Kernels::detect();
    assert!(k.avx2() && k.clmul());
    let mut plans = Vec::new();
    let mut buf = Buffer::default();
    let mut rows = Vec::new();
    let mut at = 0;
    let mut open = 0;
    for (i, &bit) in bits.iter().enumerate() {
        crate::sq::begin();
        let p = d.decoders[0]
            .plan(&src, bit, d.levels[i], &mut buf, k)
            .unwrap();
        plans.push(Some(p));
        let off = 1 + i % 64;
        let mut all = vec![0xa5; off + p.len + 128];
        let out = &mut all[off..off + p.len];
        let crc = buf.finish(out, k).unwrap();
        let mut row = crate::sq::end();
        let lo = at % raw.len();
        let want = &raw[lo..lo + p.len];
        assert_eq!(crc, p.crc, "planned block {i}");
        assert_eq!(
            crc,
            !crate::crc::update_bytewise(!0, out),
            "bytewise block {i}"
        );
        assert!(out == want, "libbzip2 block {i}");
        assert!(all[..off].iter().all(|&x| x == 0xa5));
        assert!(all[off + p.len..].iter().all(|&x| x == 0xa5));
        if let Some(prog) = buf.program.as_ref().filter(|pr| pr.len != 0) {
            open += 1;
            row.insert("open", open);
            if p.len > 0 {
                assert!(prog.finish(&buf.pre, &mut all[..p.len - 1], k).is_none());
            }
            let scalar = &mut all[off..off + p.len];
            scalar.fill(0x5a);
            assert_eq!(prog.finish(&buf.pre, scalar, Kernels::scalar()), Some(crc));
            assert!(scalar == want, "scalar fallback at {i}");
        }
        row.extend([
            ("i", i),
            ("bit", bit as usize),
            ("start", at),
            ("bytes", p.len),
            ("end_bit", p.end as usize),
            ("crc", crc as usize),
        ]);
        rows.push(row);
        at += p.len;
    }
    assert_eq!(at, repeat * raw.len());
    assert!(valid(&src, &bits, &plans));
    let check = |out: &[u8]| {
        assert_eq!(out.len(), at);
        for chunk in out.chunks_exact(raw.len()) {
            assert!(chunk == raw);
        }
    };
    let (out, workers) =
        budget::attempt_budget(&src, 10, MAX_OUTPUT).expect("direct budget refused");
    check(&out);
    drop(out);
    let public = crate::decode_parallel(&src, 10).unwrap();
    check(&public);
    drop(public);
    let keys: BTreeSet<_> = rows.iter().flat_map(|r| r.keys().copied()).collect();
    let mut w = std::io::BufWriter::new(std::fs::File::create(&args[4]).unwrap());
    writeln!(w, "{}", keys.iter().copied().collect::<Vec<_>>().join("\t")).unwrap();
    for row in &rows {
        let fields = keys
            .iter()
            .map(|k| row.get(k).unwrap_or(&0).to_string())
            .collect::<Vec<_>>();
        writeln!(w, "{}", fields.join("\t")).unwrap();
    }
    w.flush().unwrap();
    println!(
        "exact blocks={} programs={open} bytes={at} direct_workers={workers} public=ok",
        bits.len()
    );
}

fn sq_cases(args: &[String]) {
    use std::io::Write;
    let root = std::path::Path::new(&args[2]);
    let list = std::fs::read_to_string(root.join("cases.txt")).unwrap();
    let mut w = std::io::BufWriter::new(std::fs::File::create(&args[3]).unwrap());
    let mut counts = [0; 4];
    for (i, id) in list.lines().enumerate() {
        let src = std::fs::read(root.join(id)).unwrap();
        // Force the direct route even for the tiny malformed fixtures.
        // A refusal is recorded separately from the production diagnosis.
        let direct = budget::attempt_within(&src, 10, usize::MAX, usize::MAX);
        let public = crate::decode_parallel(&src, 10);
        let ordinary = crate::decode(&src);
        let ten = if let Some((out, _)) = &direct {
            assert!(
                public.as_ref().is_ok_and(|b| b == out),
                "public/direct {id}"
            );
            "accept"
        } else {
            "refuse"
        };
        let outcome = match &public {
            Ok(out) => {
                counts[0] += 1;
                assert!(ordinary.as_ref().is_ok_and(|b| out == b), "ordinary {id}");
                format!(
                    "ok {} {:08x}",
                    out.len(),
                    !crate::crc::update_bytewise(!0, out)
                )
            }
            Err(e) => {
                counts[1] += 1;
                assert!(ordinary.is_err(), "ordinary accepted {id}");
                format!("error {e:?}")
            }
        };
        let reference = match &ordinary {
            Ok(_) => "ok".to_string(),
            Err(e) => format!("error {e:?}"),
        };
        // Exercise both a refusal on entry and growth after a partial
        // reservation. Require the exact structured error, including bit.
        if i % 7 == 0 || id.starts_with("budget-") {
            for (r, l) in [(0, 0), (1, 1), (1, usize::MAX)] {
                let test = budget::decode_direct_within(&src, 10, r, l).map(|v| v.0);
                assert!(test == public, "budget mismatch {id} {r}/{l}");
                counts[3] += 1;
            }
        }
        counts[2] += usize::from(direct.is_none());
        writeln!(w, "{id}\t{ten}\t{outcome}\t{reference}").unwrap();
    }
    w.flush().unwrap();
    println!(
        "cases valid={} errors={} refusals={} budget_queries={}",
        counts[0], counts[1], counts[2], counts[3]
    );
}
