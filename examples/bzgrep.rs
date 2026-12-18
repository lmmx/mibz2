//! Research only (`bwt-search`): a bzgrep in the style of `bzgrep`, over the backward-search
//! prototype (src/search.rs). Lines holding the pattern by default; `-c` the number of
//! occurrences (overlapping ones included, not lines); `-l` each block holding one, with its
//! occurrences. `-j N` workers (default: the available parallelism); `--serial-scan` keeps
//! production's scanner on one thread; `--verify-all` decodes every block.
//!
//!     cargo run --release --features bwt-search --example bzgrep -- [-c|-l] [-j N] PATTERN FILE
use std::io::Write;

fn main() {
    let mut args = std::env::args().skip(1);
    let (mut count, mut list) = (false, false);
    let mut opts =
        mibz2::search::Options::new(std::thread::available_parallelism().map_or(1, |n| n.get()));
    let mut rest = Vec::new();
    while let Some(a) = args.next() {
        match a.as_str() {
            "-c" => count = true,
            "-l" => list = true,
            "-j" => opts.threads = args.next().and_then(|n| n.parse().ok()).expect("-j N"),
            "--serial-scan" => opts.parallel_scan = false,
            "--verify-all" => opts.verify_all = true,
            _ => rest.push(a),
        }
    }
    let [pat, file] = &rest[..] else {
        eprintln!("usage: bzgrep [-c|-l] [-j N] [--serial-scan] [--verify-all] PATTERN FILE");
        std::process::exit(2);
    };
    let data = std::fs::read(file).unwrap_or_else(|e| {
        eprintln!("bzgrep: {file}: {e}");
        std::process::exit(2)
    });
    let pat = pat.as_bytes();
    let res = if count {
        mibz2::search::count(&data, pat, opts).map(|(n, st)| {
            println!("{n}");
            note(&st);
            n
        })
    } else if list {
        mibz2::search::blocks(&data, pat, opts).map(|(v, st)| {
            note(&st);
            for b in &v {
                println!("block {}\t{}", b.block, b.count);
            }
            v.len() as u64
        })
    } else {
        let out = std::io::stdout();
        let mut out = std::io::BufWriter::with_capacity(1 << 16, out.lock());
        let r = mibz2::search::lines(&data, pat, opts, |p| out.write_all(p).unwrap());
        out.flush().unwrap();
        r.map(|(n, st)| {
            note(&st);
            n
        })
    };
    match res {
        Ok(0) => std::process::exit(1),
        Ok(_) => {}
        Err(e) => {
            eprintln!("bzgrep: {file}: {e:?}");
            std::process::exit(2);
        }
    }
}

/// The answer's one caveat, on stderr: blocks skipped without their CRC checked
fn note(st: &mibz2::search::Stats) {
    if st.crc_unchecked > 0 && std::env::var_os("BZGREP_QUIET").is_none() {
        eprintln!(
            "bzgrep: {} of {} blocks answered without decoding: their CRCs were not checked (--verify-all checks them)",
            st.crc_unchecked, st.blocks
        );
    }
}
