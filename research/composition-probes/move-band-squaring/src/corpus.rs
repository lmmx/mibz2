//! Corpus builder and block loader for real Wikidata (pinned `bench/wikidata.json` SHA-256),
//! dense non-Open corpora (`docs_md`, `src_rs`, `repo_json`), and synthetic guards.

use mibz2::bits::Bits;
use mibz2::block::{read_item, Item, BLOCK_MAGIC};
use mibz2::bwt::{build, walk, TVector};
use mibz2::runs::{self, Runs};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{decode_block, mtf, Kernels, Scratch};
use std::path::Path;
use std::process::Command;

/// Minimal bit-writer matching `examples/windows.rs` to build pinned `corpora/wikidata.bz2`.
#[derive(Default)]
struct BitWriter {
    bytes: Vec<u8>,
    buf: u64,
    bits: u32,
}

impl BitWriter {
    fn put(&mut self, val: u64, n: u32) {
        self.buf = (self.buf << n) | (val & ((1u64 << n) - 1));
        self.bits += n;
        while self.bits >= 8 {
            self.bits -= 8;
            self.bytes.push((self.buf >> self.bits) as u8);
        }
    }

    fn finish(mut self) -> Vec<u8> {
        if self.bits > 0 {
            self.bytes.push((self.buf << (8 - self.bits)) as u8);
        }
        self.bytes
    }
}

/// Build `corpora/wikidata.bz2` directly from `windows/wikidata-20261019/w00.bin..w11.bin`,
/// verifying exact CRC on every block via `mibz2::decode_block`.
pub fn build_wikidata_bz2(windows_dir: &Path, out_path: &Path) -> Result<usize, String> {
    if let Some(parent) = out_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let mut all_streams = Vec::new();
    let mut total_blocks = 0usize;
    let kernels = Kernels::detect();

    for idx in 0..12 {
        let path = windows_dir.join(format!("w{idx:02}.bin"));
        let data = std::fs::read(&path)
            .map_err(|e| format!("failed to read {}: {e}", path.display()))?;
        let first = (0..data.len() as u64 * 8 - 48).find(|&b| {
            let mut br = Bits::at(&data, b);
            (br.bits(24) as u64) << 24 | br.bits(24) as u64 == BLOCK_MAGIC
        });
        let Some(mut bit) = first else {
            continue;
        };
        let mut level = 9u32;
        let mut blocks: Vec<(u64, u64, u32)> = Vec::new();
        let mut want = Vec::new();
        let mut scratch: Scratch = Scratch::default();
        let mut syms = Vec::new();
        loop {
            let mut br = Bits::at(&data, bit);
            let item = read_item(&mut br, level, syms);
            if br.overran() {
                break;
            }
            let end = br.bit_pos();
            match item {
                Ok(Item::Block(b)) => {
                    let crc = decode_block(&b, kernels, &mut scratch, &mut want)
                        .map_err(|k| format!("w{idx:02} block at bit {bit}: {k}"))?;
                    blocks.push((bit, end, crc));
                    syms = b.syms;
                    bit = end;
                }
                Ok(Item::End(_)) => {
                    let at = end.div_ceil(8) as usize;
                    match data.get(at..at + 4) {
                        Some([b'B', b'Z', b'h', l @ b'1'..=b'9']) => {
                            level = (l - b'0') as u32;
                            bit = (at as u64 + 4) * 8;
                            syms = Vec::new();
                        }
                        _ => break,
                    }
                }
                Err((k, _)) => return Err(format!("w{idx:02} at bit {bit}: {k}")),
            }
        }
        total_blocks += blocks.len();

        let mut w = BitWriter::default();
        for &c in b"BZh9" {
            w.put(c as u64, 8);
        }
        for &(s, e, _) in &blocks {
            let mut br = Bits::at(&data, s);
            let mut left = e - s;
            while left > 0 {
                let n = left.min(32) as u32;
                w.put(br.bits(n) as u64, n);
                left -= n as u64;
            }
        }
        w.put(0x1772_4538_5090, 48);
        w.put(mibz2::combine(blocks.iter().map(|b| b.2)) as u64, 32);
        all_streams.extend_from_slice(&w.finish());
    }

    std::fs::write(out_path, &all_streams).map_err(|e| e.to_string())?;
    Ok(total_blocks)
}

/// Build deterministic dense corpora (`docs_md.bz2`, `src_rs.bz2`, `repo_json.bz2`)
/// from repository files using `bzip2 -9`.
pub fn build_repo_corpus(
    repo_root: &Path,
    subdir: &str,
    ext: &str,
    max_bytes: usize,
    out_path: &Path,
) -> Result<usize, String> {
    let mut files = Vec::new();
    collect_files(&repo_root.join(subdir), ext, &mut files)?;
    files.sort();
    let mut raw = Vec::new();
    for f in files {
        if raw.len() >= max_bytes {
            break;
        }
        if let Ok(bytes) = std::fs::read(&f) {
            let take = bytes.len().min(max_bytes - raw.len());
            raw.extend_from_slice(&bytes[..take]);
        }
    }
    if raw.is_empty() {
        return Err(format!("no .{ext} files found under {subdir}"));
    }
    compress_bzip2(&raw, out_path)?;
    Ok(raw.len())
}

fn collect_files(dir: &Path, ext: &str, out: &mut Vec<std::path::PathBuf>) -> Result<(), String> {
    if !dir.exists() {
        return Ok(());
    }
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if name == "target" || name == ".git" || name == "corpora" {
                continue;
            }
            collect_files(&p, ext, out)?;
        } else if p.extension().and_then(|e| e.to_str()) == Some(ext) {
            out.push(p);
        }
    }
    Ok(())
}

pub fn compress_bzip2(raw: &[u8], out_path: &Path) -> Result<(), String> {
    if let Some(parent) = out_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp_path = out_path.with_extension("raw.tmp");
    std::fs::write(&tmp_path, raw).map_err(|e| e.to_string())?;
    let output = Command::new("bzip2")
        .args(["-9", "-c"])
        .arg(&tmp_path)
        .output()
        .map_err(|e| format!("failed to run bzip2: {e}"))?;
    let _ = std::fs::remove_file(&tmp_path);
    if !output.status.success() {
        return Err(format!("bzip2 exited with {}", output.status));
    }
    std::fs::write(out_path, &output.stdout).map_err(|e| e.to_string())
}

/// Pre-decoded real bzip2 block ready for matched BWT-stage benchmarking.
pub struct LoadedBlock {
    pub n: usize,
    pub orig_ptr: u32,
    pub runs: Runs,
    pub takes_runs: bool,
    pub r_runs: usize,
    pub ll: Vec<u8>,
    pub counts: [u32; 256],
    pub expected_bwt_out: Vec<u8>,
    pub expected_crc: u32,
}

/// Load a `.bz2` corpus into pre-decoded `LoadedBlock`s with exact reference BWT outputs.
/// If `open_only == true`, keeps only full blocks where `takes_runs` is true and `r/n < 0.21`
/// (matching the 233 Open Wikidata blocks).
pub fn load_corpus(path: &Path, open_only: bool) -> Result<Vec<LoadedBlock>, String> {
    load_corpus_limited(path, open_only, usize::MAX, true)
}

/// Load up to `max_blocks` from a `.bz2` corpus, optionally skipping reference `walk` / `decode_block`
/// (used by `--stage callgrind` so Valgrind startup finishes in seconds).
pub fn load_corpus_limited(
    path: &Path,
    open_only: bool,
    max_blocks: usize,
    compute_expected: bool,
) -> Result<Vec<LoadedBlock>, String> {
    let data = std::fs::read(path)
        .map_err(|e| format!("read {}: {e}", path.display()))?;
    let kernels = Kernels::detect();
    let mut scanner = Scanner::new(SliceSource(&data));
    let mut blocks = Vec::new();
    let mut tt = TVector::new();
    let mut scratch: Scratch = Scratch::default();
    let mut decoded_full = Vec::new();

    let mut syms = Vec::new();
    loop {
        if blocks.len() >= max_blocks {
            break;
        }
        match scanner.next(syms).map_err(|e| format!("scan error: {e}"))? {
            Event::Done => break,
            Event::Block { symbols: b, .. } => {
                let expected_crc = if compute_expected {
                    decode_block(&b, kernels, &mut scratch, &mut decoded_full)
                        .map_err(|e| format!("decode_block error: {e}"))?
                } else {
                    0
                };

                let mut ll = Vec::new();
                let mut counts = [0u32; 256];
                let n = mtf::mtf(&b, &mut ll, &mut counts, kernels)
                    .map_err(|e| format!("mtf error: {e}"))?;
                ll.truncate(n);
                if n == 0 {
                    syms = b.syms;
                    continue;
                }
                let tr = runs::takes_runs(&b);
                let mut r_obj = Runs::default();
                if tr {
                    let rn = runs::front(&b, &mut r_obj, kernels)
                        .map_err(|e| format!("runs::front error: {e}"))?;
                    if rn != n {
                        return Err(format!("runs::front len mismatch {rn} != {n}"));
                    }
                } else {
                    let _ = runs::front(&b, &mut r_obj, kernels);
                }
                let orig_ptr = b.orig_ptr;
                syms = b.syms;

                let mut r_runs = 1usize;
                for i in 1..n {
                    if ll[i] != ll[i - 1] {
                        r_runs += 1;
                    }
                }

                if open_only {
                    let r_ratio = (r_runs as f64) / (n as f64);
                    if !tr || r_ratio >= 0.21 || n < 100_000 {
                        continue;
                    }
                }

                let mut expected_bwt_out = Vec::new();
                if compute_expected {
                    build(&ll, &counts, &mut tt);
                    expected_bwt_out.reserve(n);
                    walk(&tt, orig_ptr, &mut expected_bwt_out);
                }

                blocks.push(LoadedBlock {
                    n,
                    orig_ptr,
                    runs: r_obj,
                    takes_runs: tr,
                    r_runs,
                    ll,
                    counts,
                    expected_bwt_out,
                    expected_crc,
                });
            }
        }
    }
    Ok(blocks)
}

/// Build synthetic guard blocks (`guard_runs`, `guard_random`, `guard_periodic`).
pub fn build_synthetic_guards(corpora_dir: &Path) -> Result<(), String> {
    // guard_runs: 1.6 MB highly run-heavy text.
    let mut runs_raw = Vec::with_capacity(1_600_000);
    let pat = b"AAAAAAAAAAAAAAAABBBBBBBBBBBBBBBB00000000000000001111111111111111";
    while runs_raw.len() < 1_600_000 {
        runs_raw.extend_from_slice(pat);
    }
    compress_bzip2(&runs_raw, &corpora_dir.join("guard_runs.bz2"))?;

    // guard_random: 0.8 MB incompressible xorshift64 bytes.
    let mut rand_raw = Vec::with_capacity(800_000);
    let mut s = 0x1234_5678_9ABC_DEF0u64;
    for _ in 0..800_000 {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        rand_raw.push((s & 0xFF) as u8);
    }
    compress_bzip2(&rand_raw, &corpora_dir.join("guard_random.bz2"))?;

    // guard_periodic: 0.8 MB short-period repeated phrase.
    let mut per_raw = Vec::with_capacity(800_000);
    let phrase = b"the quick brown fox jumps over the lazy dog 0123456789\n";
    while per_raw.len() < 800_000 {
        per_raw.extend_from_slice(phrase);
    }
    compress_bzip2(&per_raw, &corpora_dir.join("guard_periodic.bz2"))?;
    Ok(())
}
