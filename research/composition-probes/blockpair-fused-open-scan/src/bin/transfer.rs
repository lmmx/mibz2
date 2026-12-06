//! Paid whole-output wall adapter; no precomputed stream boundaries or output oracle.
#![forbid(unsafe_code)]
use blockpair_fused_open_scan::pipeline::{self, Arm, MagicFinder};
use std::io::Write;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;
use wide_overlaid_pipelined_open::pipeline::{self as base, BlockEngine};

fn decode(
    data: &[u8],
    candidate: bool,
    threads: usize,
) -> Result<(Vec<u8>, usize), mibz2::ErrorKind> {
    let mut out = Vec::new();
    let workers;
    if candidate {
        let stats = pipeline::decode_parallel_sink(
            data,
            threads,
            Arm::A1StreamFix,
            8,
            MagicFinder::SafeF4,
            |b| out.extend_from_slice(b),
        )?;
        workers = if threads == 1 || data.len() < 8192 || stats.real_blocks < 2 {
            1
        } else {
            threads.min(stats.real_blocks.div_ceil(2))
        };
    } else {
        let cfg = wide_overlaid_pipelined_open::find_arm("V2b_L16_S8_E2a_W4").unwrap();
        if threads == 1 {
            base::decode_seq_sink(data, BlockEngine::FusedStream(cfg), |b| {
                out.extend_from_slice(b)
            })?;
            workers = 1;
        } else {
            let stats = base::decode_parallel_sink(
                data,
                threads,
                BlockEngine::FusedStream(cfg),
                base::MagicFinder::SafeF4,
                |b| out.extend_from_slice(b),
            )?;
            workers = threads.min(stats.real_blocks.max(1));
        }
    }
    Ok((out, workers))
}

// Same validated-candidate pattern as examples/stream_split_oracle.rs. Any false head
// makes a piece incomplete; retry the unchanged whole-input decoder on error. This
// keeps malformed-input error precedence and charges discovery, fallback and stitching.
fn heads(data: &[u8]) -> Vec<usize> {
    data.windows(10)
        .enumerate()
        .filter_map(|(i, w)| {
            (w[..3] == *b"BZh"
                && (b'1'..=b'9').contains(&w[3])
                && (w[4..] == [0x31, 0x41, 0x59, 0x26, 0x53, 0x59]
                    || w[4..] == [0x17, 0x72, 0x45, 0x38, 0x50, 0x90]))
            .then_some(i)
        })
        .collect()
}

fn paid(
    data: &[u8],
    candidate: bool,
    threads: usize,
) -> Result<(Vec<u8>, usize, usize, bool), mibz2::ErrorKind> {
    let starts = heads(data);
    if threads == 1 || starts.len() < 2 || starts[0] != 0 {
        return decode(data, candidate, threads).map(|(v, w)| (v, starts.len(), w, false));
    }
    let workers = threads.min(starts.len());
    let next = AtomicUsize::new(0);
    let (tx, rx) = std::sync::mpsc::channel();
    let result = std::thread::scope(|scope| {
        for _ in 0..workers {
            let tx = tx.clone();
            let starts = &starts;
            let next = &next;
            scope.spawn(move || loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                if i >= starts.len() {
                    break;
                }
                let end = starts.get(i + 1).copied().unwrap_or(data.len());
                if tx
                    .send((i, decode(&data[starts[i]..end], candidate, 1)))
                    .is_err()
                {
                    break;
                }
            });
        }
        drop(tx);
        let mut pending = std::collections::BTreeMap::new();
        let mut out = Vec::new();
        let mut want = 0;
        for (i, result) in rx {
            pending.insert(i, result?.0);
            while let Some(piece) = pending.remove(&want) {
                out.extend_from_slice(&piece);
                want += 1;
            }
        }
        Ok(out)
    });
    match result {
        Ok(out) => Ok((out, starts.len(), workers, false)),
        Err::<Vec<u8>, mibz2::ErrorKind>(_) => {
            decode(data, candidate, threads).map(|(v, w)| (v, starts.len(), w, true))
        }
    }
}

// Hash after wall/RSS capture with the system implementation: the research helper
// copies its entire argument and uses scalar SHA-256, which would dominate the
// bounded screen's verification cost for every 839 MB Wikidata x4 output.
fn output_sha256(bytes: &[u8]) -> String {
    let mut child = Command::new("sha256sum")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("sha256sum");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(bytes)
        .expect("hash output");
    let result = child.wait_with_output().expect("wait sha256sum");
    assert!(result.status.success());
    let text = String::from_utf8(result.stdout).unwrap();
    let hash = text.split_whitespace().next().unwrap();
    assert!(hash.len() == 64 && hash.bytes().all(|c| c.is_ascii_hexdigit()));
    hash.to_string()
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    assert_eq!(
        args.len(),
        4,
        "transfer <base|candidate|shipped> <threads> <file>"
    );
    let threads: usize = args[2].parse().unwrap();
    assert!((1..=20).contains(&threads));
    let data = std::fs::read(&args[3]).unwrap();
    let start = Instant::now();
    let (out, streams, workers, fallback) = match args[1].as_str() {
        "base" => paid(&data, false, threads).unwrap(),
        "candidate" => paid(&data, true, threads).unwrap(),
        "shipped" => (
            mibz2::decode_parallel(&data, threads).unwrap(),
            0,
            threads,
            false,
        ),
        _ => panic!("invalid arm"),
    };
    let wall_ns = start.elapsed().as_nanos();
    let rss = std::fs::read_to_string("/proc/self/status")
        .unwrap()
        .lines()
        .find_map(|l| {
            l.strip_prefix("VmHWM:")
                .map(|v| v.split_whitespace().next().unwrap().parse::<u64>().unwrap())
        })
        .unwrap();
    println!("{{\"wall_ns\":{wall_ns},\"rss_kib\":{rss},\"bytes\":{},\"sha256\":\"{}\",\"streams\":{streams},\"workers\":{workers},\"fallback\":{fallback}}}", out.len(), output_sha256(&out));
}

#[cfg(test)]
mod tests {
    use super::*;
    use fused_scan_mtf::corpora::{build_malformed_cases, build_multistream_fixture};
    #[test]
    fn post_clock_hash_matches_reference() {
        for input in [
            vec![],
            b"abc".to_vec(),
            (0..1_000_000).map(|i| (i % 251) as u8).collect(),
        ] {
            assert_eq!(
                output_sha256(&input),
                fused_scan_mtf::corpora::sha256_hex(&input)
            );
        }
    }
    #[test]
    fn multistream_and_malformed_at_representative_counts() {
        let (raw, bz) = build_multistream_fixture();
        for t in [1, 4, 8, 12] {
            for candidate in [false, true] {
                let (out, streams, workers, fallback) = paid(&bz, candidate, t).unwrap();
                assert_eq!(out, raw);
                assert_eq!(streams, 4);
                assert_eq!(workers, t.min(4));
                assert!(!fallback);
                for (name, bad) in build_malformed_cases() {
                    let expected = mibz2::decode(&bad).unwrap_err().kind;
                    let actual = paid(&bad, candidate, t).unwrap_err();
                    assert_eq!(
                        std::mem::discriminant(&actual),
                        std::mem::discriminant(&expected),
                        "{name}"
                    );
                }
            }
        }
    }
}
