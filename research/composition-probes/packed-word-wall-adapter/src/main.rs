//! #2396 adapter for the existing composition transfer driver's CLI and raw TSV.
#![forbid(unsafe_code)]

use fused_scan_mtf::corpora::sha256_hex;
use packed_word_direct_slab_open as pw;
use std::collections::{BTreeMap, BTreeSet};
use std::hint::black_box;
use std::io::{Cursor, Read};
use std::sync::Arc;
use std::time::Instant;

const CONTROL: &str = "pw:par:C2_co12_s16_s8";
const CANDIDATE: &str = "pw:par:P1_full_k8_s32_w8";
const KEYS: [&str; 9] = [
    "--corpus",
    "--file",
    "--sha256",
    "--raw-bytes",
    "--threads",
    "--rounds",
    "--offset",
    "--arms",
    "--settle-ms",
];

fn decode(spec: &str, threads: usize, input: &Arc<[u8]>, out: &mut Vec<u8>) -> Result<(), String> {
    out.clear();
    if spec == "ship" {
        let cur = Cursor::new(Arc::clone(input));
        let result = if threads == 1 {
            mibz2::BzReader::new(cur).read_to_end(out)
        } else {
            mibz2::BzReader::parallel(cur, threads).read_to_end(out)
        };
        result.map_err(|e| format!("ship decode: {e}"))?;
    } else {
        let cfg = pw::find_arm(spec.strip_prefix("pw:par:").ok_or("bad arm")?)
            .ok_or("unknown packed-word arm")?;
        let engine = pw::pipeline::BlockEngine::FusedStream(cfg);
        let result = if threads == 1 {
            pw::pipeline::decode_seq_sink(input, engine, |chunk| out.extend_from_slice(chunk))
        } else {
            pw::pipeline::decode_parallel_sink(
                input,
                threads,
                engine,
                pw::pipeline::MagicFinder::SafeF4,
                |chunk| out.extend_from_slice(chunk),
            )
        };
        result.map_err(|e| format!("{spec} decode: {e:?}"))?;
    }
    black_box(out.as_slice());
    Ok(())
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if !args.len().is_multiple_of(2) {
        return Err("arguments must be --name value pairs".into());
    }
    let mut opts = BTreeMap::new();
    for pair in args.as_chunks::<2>().0 {
        if !KEYS.contains(&pair[0].as_str())
            || opts.insert(pair[0].as_str(), pair[1].as_str()).is_some()
        {
            return Err(format!("unknown or duplicate argument {}", pair[0]));
        }
    }
    let get = |key| {
        opts.get(key)
            .copied()
            .ok_or_else(|| format!("missing {key}"))
    };
    let number = |key| {
        get(key)?
            .parse::<usize>()
            .map_err(|_| format!("invalid {key}"))
    };
    let corpus = get("--corpus")?;
    if corpus.is_empty() || corpus.contains(['\t', '\r', '\n']) {
        return Err("corpus must be a nonempty TSV field".into());
    }
    let digest = get("--sha256")?;
    if digest.len() != 64
        || !digest
            .bytes()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
    {
        return Err("sha256 must contain 64 lowercase hexadecimal digits".into());
    }
    let raw_bytes = number("--raw-bytes")?;
    let capacity = raw_bytes
        .checked_add(1 << 20)
        .ok_or("output capacity overflow")?;
    let threads = number("--threads")?;
    if !(1..=20).contains(&threads) {
        return Err("threads must be in 1..=20".into());
    }
    let rounds = number("--rounds")?;
    if rounds > 100 {
        return Err("rounds exceeds bounded adapter limit 100".into());
    }
    let offset = number("--offset")?;
    let settle = opts
        .get("--settle-ms")
        .unwrap_or(&"0")
        .parse::<u64>()
        .map_err(|_| "invalid --settle-ms")?;
    if settle > 10_000 {
        return Err("settle-ms exceeds 10000".into());
    }
    let specs: Vec<&str> = get("--arms")?.split(',').collect();
    let unique: BTreeSet<_> = specs.iter().copied().collect();
    if unique.len() != specs.len()
        || specs
            .iter()
            .any(|s| !["ship", CONTROL, CANDIDATE].contains(s))
    {
        return Err("arms must be distinct registered ship/P1/C2 specifications".into());
    }
    let input: Arc<[u8]> = Arc::from(std::fs::read(get("--file")?).map_err(|e| e.to_string())?);
    let mut out = Vec::new();
    out.try_reserve(capacity)
        .map_err(|e| format!("output allocation: {e}"))?;
    for spec in &specs {
        decode(spec, threads, &input, &mut out)?;
        let actual = sha256_hex(&out);
        let status = if out.len() == raw_bytes && actual == digest {
            "OK"
        } else {
            "FAIL"
        };
        println!(
            "PARITY\t{corpus}\t{spec}\t{threads}\t{status}\t{}\t{actual}",
            out.len()
        );
        if status == "FAIL" {
            return Err(format!("full-output parity failed for {spec}"));
        }
    }
    let n = specs.len();
    for round in 0..rounds {
        for step in 0..n {
            let arm = specs[(round + step + offset % n) % n];
            if settle > 0 {
                std::thread::sleep(std::time::Duration::from_millis(settle));
            }
            let start = Instant::now();
            decode(arm, threads, &input, &mut out)?;
            let wall = start.elapsed().as_nanos();
            if out.len() != raw_bytes {
                return Err(format!("timed output length changed for {arm}"));
            }
            println!(
                "RUN\t{corpus}\t{arm}\t{threads}\t{round}\t{step}\t{wall}\t{}",
                out.len()
            );
        }
    }
    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("VOID: {error}");
        std::process::exit(2);
    }
}
