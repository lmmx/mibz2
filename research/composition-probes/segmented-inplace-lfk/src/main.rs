#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use mibz2::bwt::{InverseBwt, Segmented};
use mibz2::runs::Runs;
use mibz2::{crc, rle, Kernels};

use segmented_inplace_lfk::v4::{
    dissect_ctrl_stage_cpu, dissect_runs_stage_cpu, V4aCtrlSafe, V4bInPlaceBranchless,
    V4cTwoArrBranchless, V4dCascade1280,
};
use segmented_inplace_lfk::{
    verify_theorem1_bijections, BlockStats, CtrlSafeSeg32, V1TwoArrAsym, V2InPlaceLf2,
    V3InPlaceCascade,
};

#[derive(Clone)]
enum CapturedInput {
    Column {
        ll: Vec<u8>,
        counts: Box<[u32; 256]>,
        orig_ptr: u32,
    },
    RunRecords {
        records: Vec<u16>,
        n: usize,
        orig_ptr: u32,
    },
}

#[derive(Clone)]
struct CapturedBlock {
    input: CapturedInput,
    expected_crc: u32,
    expected_out_len: usize,
    bwt_len: usize,
}

#[derive(Default)]
struct CaptureBwt {
    inner: Segmented,
    blocks: Vec<CapturedBlock>,
    rle_tmp: Vec<u8>,
    k: Option<Kernels>,
}

impl InverseBwt for CaptureBwt {
    fn invert(&mut self, ll: &[u8], counts: &[u32; 256], orig_ptr: u32, out: &mut Vec<u8>) {
        self.inner.invert(ll, counts, orig_ptr, out);
        let k = self.k.unwrap_or_else(Kernels::detect);
        self.rle_tmp.clear();
        rle::unrle(out, &mut self.rle_tmp, k).expect("captured block unrle");
        let c = crc::crc32(&self.rle_tmp, k);
        self.blocks.push(CapturedBlock {
            input: CapturedInput::Column {
                ll: ll.to_vec(),
                counts: Box::new(*counts),
                orig_ptr,
            },
            expected_crc: c,
            expected_out_len: self.rle_tmp.len(),
            bwt_len: ll.len(),
        });
    }

    fn reads_runs(&self) -> bool {
        true
    }

    fn invert_runs(
        &mut self,
        r: &Runs,
        n: usize,
        orig_ptr: u32,
        out: &mut Vec<u8>,
        k: Kernels,
    ) -> bool {
        if !self.inner.invert_runs(r, n, orig_ptr, out, k) {
            return false;
        }
        self.rle_tmp.clear();
        rle::unrle(out, &mut self.rle_tmp, k).expect("captured runs block unrle");
        let c = crc::crc32(&self.rle_tmp, k);
        self.blocks.push(CapturedBlock {
            input: CapturedInput::RunRecords {
                records: r.records().to_vec(),
                n,
                orig_ptr,
            },
            expected_crc: c,
            expected_out_len: self.rle_tmp.len(),
            bwt_len: n,
        });
        true
    }
}

/// Captures only blocks that `OpenCells` refuses (non-Open blocks on `wikidata.bz2`).
fn capture_blocks(bz2_path: &Path, only_non_open: bool, k: Kernels) -> Vec<CapturedBlock> {
    let data = fs::read(bz2_path).unwrap_or_else(|e| panic!("read {}: {e}", bz2_path.display()));
    // Note: decode_with::<CaptureBwt> captures every block's exact production route (`invert` or `invert_runs`)
    // We can't pass CaptureBwt with custom state directly to decode_with, so we use a thread-local collector!
    CAPTURE_BUF.with(|cell| cell.borrow_mut().clear());
    let _decoded = mibz2::decode_with::<TlCaptureBwt>(&data, k)
        .unwrap_or_else(|e| panic!("capture decode {}: {e:?}", bz2_path.display()));
    let mut blocks = CAPTURE_BUF.with(|cell| std::mem::take(&mut *cell.borrow_mut()));
    if only_non_open {
        // Match OpenCells admission: r/n >= 0.21 (or Column path). Compute r/n on each block.
        blocks.retain(|b| {
            let (runs, n) = match &b.input {
                CapturedInput::Column { ll, .. } => {
                    let mut r = 0usize;
                    let mut prev: Option<u8> = None;
                    for &c in ll {
                        if prev != Some(c) {
                            r += 1;
                            prev = Some(c);
                        }
                    }
                    (r, ll.len())
                }
                CapturedInput::RunRecords { records, n, .. } => {
                    let mut r = 0usize;
                    let mut prev: Option<u8> = None;
                    for &rec in records {
                        let c = (rec >> 8) as u8;
                        if prev != Some(c) {
                            r += 1;
                            prev = Some(c);
                        }
                    }
                    (r, *n)
                }
            };
            // OpenCells admits r/n < 0.21 (and runs route); retain non-Open blocks (r/n >= 0.21 or Column).
            matches!(b.input, CapturedInput::Column { .. }) || (runs * 100 >= n * 21)
        });
    }
    blocks
}

std::thread_local! {
    static CAPTURE_BUF: std::cell::RefCell<Vec<CapturedBlock>> = const { std::cell::RefCell::new(Vec::new()) };
}

#[derive(Default)]
struct TlCaptureBwt(CaptureBwt);

impl InverseBwt for TlCaptureBwt {
    fn invert(&mut self, ll: &[u8], counts: &[u32; 256], orig_ptr: u32, out: &mut Vec<u8>) {
        self.0.invert(ll, counts, orig_ptr, out);
        if let Some(b) = self.0.blocks.pop() {
            CAPTURE_BUF.with(|c| c.borrow_mut().push(b));
        }
    }
    fn reads_runs(&self) -> bool {
        true
    }
    fn invert_runs(
        &mut self,
        r: &Runs,
        n: usize,
        orig_ptr: u32,
        out: &mut Vec<u8>,
        k: Kernels,
    ) -> bool {
        let ok = self.0.invert_runs(r, n, orig_ptr, out, k);
        if ok {
            if let Some(b) = self.0.blocks.pop() {
                CAPTURE_BUF.with(|c| c.borrow_mut().push(b));
            }
        }
        ok
    }
}

fn read_thread_cpu_ns() -> u64 {
    let s = fs::read_to_string("/proc/thread-self/schedstat").unwrap_or_default();
    s.split_whitespace()
        .next()
        .and_then(|t| t.parse::<u64>().ok())
        .unwrap_or(0)
}

fn read_vm_hwm_kib() -> usize {
    let s = fs::read_to_string("/proc/self/status").unwrap_or_default();
    for line in s.lines() {
        if let Some(rest) = line.strip_prefix("VmHWM:") {
            if let Some(num) = rest.split_whitespace().next() {
                if let Ok(v) = num.parse::<usize>() {
                    return v;
                }
            }
        }
    }
    0
}

fn evict_l3(buf: &mut [u8]) -> u64 {
    let mut acc = 0u64;
    let mut i = 0usize;
    while i < buf.len() {
        buf[i] = buf[i].wrapping_add(1);
        acc = acc.wrapping_add(u64::from(buf[i]));
        i += 64;
    }
    std::hint::black_box(acc)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Arm {
    ProdSeg,
    CtrlSafe,
    V1_16x112,
    V1_24x74,
    V1_28x64,
    V1_32x56,
    V1_42x42,
    V2_16x112,
    V2_24x74,
    V2_28x64,
    V2_32x56,
    V3_16x64W4Raw,
    V3_16x64W7Raw,
    V3_16x64W7Seen,
    V3_24x48W7Seen,
    V4aCtrlSafe,
    V4b16x112,
    V4b24x74,
    V4b28x64,
    V4b32x56,
    V4c8x224,
    V4c16x112,
    V4c24x74,
    V4c28x64,
    V4c32x56,
    V4c42x42,
    V4dCascade1280,
}

impl Arm {
    fn all() -> &'static [Arm] {
        &[
            Arm::ProdSeg,
            Arm::CtrlSafe,
            Arm::V1_16x112,
            Arm::V1_24x74,
            Arm::V1_28x64,
            Arm::V1_32x56,
            Arm::V1_42x42,
            Arm::V2_16x112,
            Arm::V2_24x74,
            Arm::V2_28x64,
            Arm::V2_32x56,
            Arm::V3_16x64W4Raw,
            Arm::V3_16x64W7Raw,
            Arm::V3_16x64W7Seen,
            Arm::V3_24x48W7Seen,
            Arm::V4aCtrlSafe,
            Arm::V4b16x112,
            Arm::V4b24x74,
            Arm::V4b28x64,
            Arm::V4b32x56,
            Arm::V4c8x224,
            Arm::V4c16x112,
            Arm::V4c24x74,
            Arm::V4c28x64,
            Arm::V4c32x56,
            Arm::V4c42x42,
            Arm::V4dCascade1280,
        ]
    }

    fn name(self) -> &'static str {
        match self {
            Arm::ProdSeg => "prod_seg",
            Arm::CtrlSafe => "ctrl_safe",
            Arm::V1_16x112 => "v1_16x112",
            Arm::V1_24x74 => "v1_24x74",
            Arm::V1_28x64 => "v1_28x64",
            Arm::V1_32x56 => "v1_32x56",
            Arm::V1_42x42 => "v1_42x42",
            Arm::V2_16x112 => "v2_16x112",
            Arm::V2_24x74 => "v2_24x74",
            Arm::V2_28x64 => "v2_28x64",
            Arm::V2_32x56 => "v2_32x56",
            Arm::V3_16x64W4Raw => "v3_16x64_w4_raw",
            Arm::V3_16x64W7Raw => "v3_16x64_w7_raw",
            Arm::V3_16x64W7Seen => "v3_16x64_w7_seen",
            Arm::V3_24x48W7Seen => "v3_24x48_w7_seen",
            Arm::V4aCtrlSafe => "v4a_ctrl_safe",
            Arm::V4b16x112 => "v4b_16x112",
            Arm::V4b24x74 => "v4b_24x74",
            Arm::V4b28x64 => "v4b_28x64",
            Arm::V4b32x56 => "v4b_32x56",
            Arm::V4c8x224 => "v4c_8x224",
            Arm::V4c16x112 => "v4c_16x112",
            Arm::V4c24x74 => "v4c_24x74",
            Arm::V4c28x64 => "v4c_28x64",
            Arm::V4c32x56 => "v4c_32x56",
            Arm::V4c42x42 => "v4c_42x42",
            Arm::V4dCascade1280 => "v4d_cascade1280",
        }
    }

    fn parse(s: &str) -> Option<Arm> {
        Self::all().iter().copied().find(|a| a.name() == s)
    }
}

fn decode_stream_arm(arm: Arm, data: &[u8], k: Kernels) -> Result<Vec<u8>, mibz2::Error> {
    match arm {
        Arm::ProdSeg => mibz2::decode_with::<Segmented>(data, k),
        Arm::CtrlSafe => mibz2::decode_with::<CtrlSafeSeg32>(data, k),
        Arm::V1_16x112 => mibz2::decode_with::<V1TwoArrAsym<16, 112>>(data, k),
        Arm::V1_24x74 => mibz2::decode_with::<V1TwoArrAsym<24, 74>>(data, k),
        Arm::V1_28x64 => mibz2::decode_with::<V1TwoArrAsym<28, 64>>(data, k),
        Arm::V1_32x56 => mibz2::decode_with::<V1TwoArrAsym<32, 56>>(data, k),
        Arm::V1_42x42 => mibz2::decode_with::<V1TwoArrAsym<42, 42>>(data, k),
        Arm::V2_16x112 => mibz2::decode_with::<V2InPlaceLf2<16, 112>>(data, k),
        Arm::V2_24x74 => mibz2::decode_with::<V2InPlaceLf2<24, 74>>(data, k),
        Arm::V2_28x64 => mibz2::decode_with::<V2InPlaceLf2<28, 64>>(data, k),
        Arm::V2_32x56 => mibz2::decode_with::<V2InPlaceLf2<32, 56>>(data, k),
        Arm::V3_16x64W4Raw => mibz2::decode_with::<V3InPlaceCascade<16, 64, 4, false>>(data, k),
        Arm::V3_16x64W7Raw => mibz2::decode_with::<V3InPlaceCascade<16, 64, 7, false>>(data, k),
        Arm::V3_16x64W7Seen => mibz2::decode_with::<V3InPlaceCascade<16, 64, 7, true>>(data, k),
        Arm::V3_24x48W7Seen => mibz2::decode_with::<V3InPlaceCascade<24, 48, 7, true>>(data, k),
        Arm::V4aCtrlSafe => mibz2::decode_with::<V4aCtrlSafe>(data, k),
        Arm::V4b16x112 => mibz2::decode_with::<V4bInPlaceBranchless<16, 112>>(data, k),
        Arm::V4b24x74 => mibz2::decode_with::<V4bInPlaceBranchless<24, 74>>(data, k),
        Arm::V4b28x64 => mibz2::decode_with::<V4bInPlaceBranchless<28, 64>>(data, k),
        Arm::V4b32x56 => mibz2::decode_with::<V4bInPlaceBranchless<32, 56>>(data, k),
        Arm::V4c8x224 => mibz2::decode_with::<V4cTwoArrBranchless<8, 224>>(data, k),
        Arm::V4c16x112 => mibz2::decode_with::<V4cTwoArrBranchless<16, 112>>(data, k),
        Arm::V4c24x74 => mibz2::decode_with::<V4cTwoArrBranchless<24, 74>>(data, k),
        Arm::V4c28x64 => mibz2::decode_with::<V4cTwoArrBranchless<28, 64>>(data, k),
        Arm::V4c32x56 => mibz2::decode_with::<V4cTwoArrBranchless<32, 56>>(data, k),
        Arm::V4c42x42 => mibz2::decode_with::<V4cTwoArrBranchless<42, 42>>(data, k),
        Arm::V4dCascade1280 => mibz2::decode_with::<V4dCascade1280>(data, k),
    }
}

/// Run a captured block list through an arm, charging BWT + real RLE1 + CRC32, checking exactness.
fn run_blocks_arm(
    arm: Arm,
    blocks: &[CapturedBlock],
    k: Kernels,
    reps: usize,
) -> (BlockStats, u64) {
    let mut bwt_out = Vec::with_capacity(900_000);
    let mut rle_out = Vec::with_capacity(1_000_000);
    let mut total_bytes = 0u64;

    macro_rules! run_custom {
        ($kern:expr) => {{
            let mut kern = $kern;
            for _ in 0..reps {
                for b in blocks {
                    match &b.input {
                        CapturedInput::Column {
                            ll,
                            counts,
                            orig_ptr,
                        } => {
                            kern.invert_instrumented(ll, counts, *orig_ptr, &mut bwt_out);
                        }
                        CapturedInput::RunRecords {
                            records,
                            n,
                            orig_ptr,
                        } => {
                            assert!(kern.invert_runs_instrumented(
                                records,
                                *n,
                                *orig_ptr,
                                &mut bwt_out
                            ));
                        }
                    }
                    rle_out.clear();
                    rle::unrle(&bwt_out, &mut rle_out, k).expect("unrle");
                    let got_crc = crc::crc32(&rle_out, k);
                    assert_eq!(got_crc, b.expected_crc, "CRC mismatch on {}", arm.name());
                    assert_eq!(
                        rle_out.len(),
                        b.expected_out_len,
                        "len mismatch on {}",
                        arm.name()
                    );
                    total_bytes += b.bwt_len as u64;
                }
            }
            (kern.stats, total_bytes)
        }};
    }

    match arm {
        Arm::ProdSeg => {
            // ProdSeg via real mibz2::bwt::Segmented: note invert_runs requires &Runs, so for
            // CapturedInput::RunRecords we reconstruct ll once outside or measure via build_lf/Segmented::invert.
            // Wait: to keep ProdSeg 100% faithful to shipped invert_runs on runs-route blocks,
            // we also have full-stream `bench-stream` which calls real `invert_runs` directly!
            // Here on block-level we expand runs once into ll only during capture if needed,
            // OR call Segmented::invert on ll. Let's make sure ProdSeg uses `Segmented::invert`
            // on exact `ll` (which calls `build_lf` + `walk_back_room`, identical to `invert_runs`
            // except `build_lf` vs `runs::fill`). We expand runs into `ll_cache` before timing!
            let mut seg = Segmented::default();
            let mut stats = BlockStats::default();
            // Pre-expand run records to ll for Segmented::invert if any block used RunRecords.
            let expanded: Vec<(Vec<u8>, [u32; 256], u32)> = blocks
                .iter()
                .map(|b| match &b.input {
                    CapturedInput::Column {
                        ll,
                        counts,
                        orig_ptr,
                    } => (ll.clone(), **counts, *orig_ptr),
                    CapturedInput::RunRecords {
                        records,
                        n,
                        orig_ptr,
                    } => {
                        let mut ll = Vec::with_capacity(*n);
                        let mut counts = [0u32; 256];
                        for &rec in records {
                            let c = (rec >> 8) as u8;
                            let len = (rec & 0xFF) as usize;
                            counts[c as usize] += len as u32;
                            ll.resize(ll.len() + len, c);
                        }
                        (ll, counts, *orig_ptr)
                    }
                })
                .collect();
            let t0 = Instant::now();
            for _ in 0..reps {
                for (b, (ll, counts, orig_ptr)) in blocks.iter().zip(expanded.iter()) {
                    seg.invert(ll, counts, *orig_ptr, &mut bwt_out);
                    rle_out.clear();
                    rle::unrle(&bwt_out, &mut rle_out, k).expect("unrle");
                    let got_crc = crc::crc32(&rle_out, k);
                    assert_eq!(got_crc, b.expected_crc);
                    assert_eq!(rle_out.len(), b.expected_out_len);
                    stats.blocks += 1;
                    stats.total_rows += b.bwt_len as u64;
                    stats.walk_steps += b.bwt_len as u64;
                    total_bytes += b.bwt_len as u64;
                }
            }
            stats.walk_ns = t0.elapsed().as_nanos() as u64;
            (stats, total_bytes)
        }
        Arm::CtrlSafe => run_custom!(CtrlSafeSeg32::default()),
        Arm::V1_16x112 => run_custom!(V1TwoArrAsym::<16, 112>::default()),
        Arm::V1_24x74 => run_custom!(V1TwoArrAsym::<24, 74>::default()),
        Arm::V1_28x64 => run_custom!(V1TwoArrAsym::<28, 64>::default()),
        Arm::V1_32x56 => run_custom!(V1TwoArrAsym::<32, 56>::default()),
        Arm::V1_42x42 => run_custom!(V1TwoArrAsym::<42, 42>::default()),
        Arm::V2_16x112 => run_custom!(V2InPlaceLf2::<16, 112>::default()),
        Arm::V2_24x74 => run_custom!(V2InPlaceLf2::<24, 74>::default()),
        Arm::V2_28x64 => run_custom!(V2InPlaceLf2::<28, 64>::default()),
        Arm::V2_32x56 => run_custom!(V2InPlaceLf2::<32, 56>::default()),
        Arm::V3_16x64W4Raw => run_custom!(V3InPlaceCascade::<16, 64, 4, false>::default()),
        Arm::V3_16x64W7Raw => run_custom!(V3InPlaceCascade::<16, 64, 7, false>::default()),
        Arm::V3_16x64W7Seen => run_custom!(V3InPlaceCascade::<16, 64, 7, true>::default()),
        Arm::V3_24x48W7Seen => run_custom!(V3InPlaceCascade::<24, 48, 7, true>::default()),
        Arm::V4aCtrlSafe => run_custom!(V4aCtrlSafe::default()),
        Arm::V4b16x112 => run_custom!(V4bInPlaceBranchless::<16, 112>::default()),
        Arm::V4b24x74 => run_custom!(V4bInPlaceBranchless::<24, 74>::default()),
        Arm::V4b28x64 => run_custom!(V4bInPlaceBranchless::<28, 64>::default()),
        Arm::V4b32x56 => run_custom!(V4bInPlaceBranchless::<32, 56>::default()),
        Arm::V4c8x224 => run_custom!(V4cTwoArrBranchless::<8, 224>::default()),
        Arm::V4c16x112 => run_custom!(V4cTwoArrBranchless::<16, 112>::default()),
        Arm::V4c24x74 => run_custom!(V4cTwoArrBranchless::<24, 74>::default()),
        Arm::V4c28x64 => run_custom!(V4cTwoArrBranchless::<28, 64>::default()),
        Arm::V4c32x56 => run_custom!(V4cTwoArrBranchless::<32, 56>::default()),
        Arm::V4c42x42 => run_custom!(V4cTwoArrBranchless::<42, 42>::default()),
        Arm::V4dCascade1280 => run_custom!(V4dCascade1280::default()),
    }
}

fn fnv1a_64(data: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in data {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

fn cmd_exact(corpora_dir: &Path, arms: &[Arm]) {
    let k = Kernels::detect();
    let (ex, sd) = verify_theorem1_bijections();
    println!("stage0_theorem1\texhaustive={ex}\tseeded={sd}\tstatus=PASS");

    let corpora = [
        ("docs_md", corpora_dir.join("docs_md-base.bz2")),
        ("src_rs", corpora_dir.join("src_rs-base.bz2")),
        ("repo_json", corpora_dir.join("repo_json-base.bz2")),
        ("wikidata", corpora_dir.join("wikidata.bz2")),
        ("text", corpora_dir.join("ab1/text.bz2")),
        ("records", corpora_dir.join("ab1/records.bz2")),
        ("random", corpora_dir.join("ab1/random.bz2")),
        ("runs", corpora_dir.join("ab1/runs.bz2")),
        ("pattern", corpora_dir.join("ab1/pattern.bz2")),
        ("onebyte", corpora_dir.join("ab1/onebyte.bz2")),
    ];

    let mut total_checks = 0usize;
    for (name, path) in &corpora {
        let data = fs::read(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
        let truth = mibz2::decode(&data).expect("mibz2::decode truth");
        let truth_hash = fnv1a_64(&truth);
        let truth_len = truth.len();
        for &arm in arms {
            let got = decode_stream_arm(arm, &data, k).unwrap_or_else(|e| {
                panic!("decode failed corpus={name} arm={}: {e:?}", arm.name())
            });
            assert_eq!(
                got.len(),
                truth_len,
                "len mismatch corpus={name} arm={}",
                arm.name()
            );
            assert_eq!(
                fnv1a_64(&got),
                truth_hash,
                "hash mismatch corpus={name} arm={}",
                arm.name()
            );
            assert_eq!(got, truth, "byte mismatch corpus={name} arm={}", arm.name());
            total_checks += 1;
        }
        println!(
            "corpus_exact\t{name}\tbytes={truth_len}\tfnv64={truth_hash:016x}\tarms={}\tstatus=PASS",
            arms.len()
        );
    }

    // Malformed / adversarial stream parity via mibz2::decode_with
    let sample = fs::read(corpora_dir.join("ab1/text.bz2")).expect("read text.bz2");
    let mut bad_crc = sample.clone();
    let last = bad_crc.len() - 5;
    bad_crc[last] ^= 0xFF;
    let mut bad_block_magic = sample.clone();
    bad_block_magic[4] ^= 0xFF;
    let mut bad_level = sample.clone();
    bad_level[3] = b'0';
    let mut bad_randomised = sample.clone();
    bad_randomised[14] |= 0x80;
    let mut concat = sample.clone();
    concat.extend_from_slice(&sample);

    let malformed: Vec<(&str, Vec<u8>)> = vec![
        ("empty", vec![]),
        ("bad_magic", b"BZh".to_vec()),
        ("bad_header_magic", b"XXh9".to_vec()),
        ("bad_level", bad_level),
        ("truncated_header", sample[..6].to_vec()),
        ("truncated_mid", sample[..sample.len() / 2].to_vec()),
        ("bad_block_magic", bad_block_magic),
        ("bad_crc", bad_crc),
        ("bad_randomised_or_corrupt", bad_randomised),
        ("concat_two_streams", concat),
    ];

    let mut malformed_checks = 0usize;
    for (cname, bytes) in &malformed {
        let ref_res = mibz2::decode(bytes);
        for &arm in arms {
            let got_res = decode_stream_arm(arm, bytes, k);
            match (&ref_res, &got_res) {
                (Ok(a), Ok(b)) => assert_eq!(a, b, "concat mismatch {cname} {}", arm.name()),
                (Err(ea), Err(eb)) => assert_eq!(
                    ea.kind,
                    eb.kind,
                    "error kind mismatch {cname} {}: ref={ea:?} got={eb:?}",
                    arm.name()
                ),
                _ => panic!(
                    "ok/err mismatch {cname} {}: ref={:?} got={:?}",
                    arm.name(),
                    ref_res.as_ref().err(),
                    got_res.as_ref().err()
                ),
            }
            malformed_checks += 1;
        }
    }
    println!(
        "exact_summary\tcorpus_checks={total_checks}\tmalformed_checks={malformed_checks}\tstatus=PASS"
    );
}

fn cmd_census(corpora_dir: &Path) {
    let k = Kernels::detect();
    let sets = [
        ("docs_md", corpora_dir.join("docs_md-base.bz2"), false),
        ("src_rs", corpora_dir.join("src_rs-base.bz2"), false),
        ("repo_json", corpora_dir.join("repo_json-base.bz2"), false),
        ("wikidata_nonopen", corpora_dir.join("wikidata.bz2"), true),
        ("text", corpora_dir.join("ab1/text.bz2"), false),
        ("records", corpora_dir.join("ab1/records.bz2"), false),
        ("random", corpora_dir.join("ab1/random.bz2"), false),
    ];

    println!("corpus\tarm\tblocks\trows\tbailed\tcontract_pct\tcascade_pct\tsteps\tbytes_per_step\tpass1_ns_B\tpass2_ns_B\twalk_ns_B\tasm_ns_B\ttot_ns_B\tpeak_KiB");
    for (cname, path, non_open) in &sets {
        let blocks = capture_blocks(path, *non_open, k);
        for &arm in Arm::all() {
            if arm == Arm::ProdSeg {
                continue;
            }
            let (st, _) = run_blocks_arm(arm, &blocks, k, 1);
            let rows = st.total_rows.max(1) as f64;
            let contract_pct = 100.0 * (st.contracted_rows as f64) / rows;
            let cascade_pct = 100.0 * (st.cascade_rows as f64) / rows;
            let bps = rows / (st.walk_steps.max(1) as f64);
            let p1 = (st.pass1_ns as f64) / rows;
            let p2 = (st.pass2_ns as f64) / rows;
            let wk = (st.walk_ns as f64) / rows;
            let asm = (st.asm_ns as f64) / rows;
            let tot =
                ((st.rank_ns + st.pass1_ns + st.mark_ns + st.pass2_ns + st.walk_ns + st.asm_ns)
                    as f64)
                    / rows;
            println!(
                "{cname}\t{}\t{}\t{}\t{}\t{:.2}\t{:.2}\t{}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.1}",
                arm.name(),
                st.blocks,
                st.total_rows,
                st.bailed_blocks,
                contract_pct,
                cascade_pct,
                st.walk_steps,
                bps,
                p1,
                p2,
                wk,
                asm,
                tot,
                (st.peak_scratch_bytes as f64) / 1024.0
            );
        }
    }
}

fn cmd_bench_blocks(corpora_dir: &Path, rounds: usize, evict: bool, arms: &[Arm]) {
    let k = Kernels::detect();
    let sets: Vec<(&str, PathBuf, bool, usize)> = vec![
        ("docs_md", corpora_dir.join("docs_md-base.bz2"), false, 2),
        ("src_rs", corpora_dir.join("src_rs-base.bz2"), false, 3),
        (
            "repo_json",
            corpora_dir.join("repo_json-base.bz2"),
            false,
            3,
        ),
        ("text", corpora_dir.join("ab1/text.bz2"), false, 3),
        ("records", corpora_dir.join("ab1/records.bz2"), false, 6),
        ("random", corpora_dir.join("ab1/random.bz2"), false, 6),
        (
            "wikidata_nonopen",
            corpora_dir.join("wikidata.bz2"),
            true,
            1,
        ),
    ];

    let mut evict_buf = if evict {
        vec![0u8; 64 * 1024 * 1024]
    } else {
        Vec::new()
    };

    println!("corpus\tcache\tround\tarm\treps\tbwt_bytes\tcpu_ms\twall_ms\tpass1_ms\tpass2_ms\twalk_ms\tasm_ms\tsteps\tpeak_KiB");
    for (cname, path, non_open, reps) in &sets {
        let blocks = capture_blocks(path, *non_open, k);
        // Warm-up 1 pass per arm
        for &arm in arms {
            let _ = run_blocks_arm(arm, &blocks, k, 1);
        }
        let cache_tag = if evict { "EVICT64" } else { "WARM" };
        for r in 0..rounds {
            // Rotate arm order each round to cancel drift
            let rot = r % arms.len();
            for idx in 0..arms.len() {
                let arm = arms[(idx + rot) % arms.len()];
                if evict {
                    evict_l3(&mut evict_buf);
                }
                let c0 = read_thread_cpu_ns();
                let w0 = Instant::now();
                let (st, bytes) = run_blocks_arm(arm, &blocks, k, *reps);
                let wall_ns = w0.elapsed().as_nanos() as u64;
                let cpu_ns = read_thread_cpu_ns().saturating_sub(c0);
                println!(
                    "{cname}\t{cache_tag}\t{r}\t{}\t{reps}\t{bytes}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{}\t{:.1}",
                    arm.name(),
                    cpu_ns as f64 / 1e6,
                    wall_ns as f64 / 1e6,
                    st.pass1_ns as f64 / 1e6,
                    st.pass2_ns as f64 / 1e6,
                    st.walk_ns as f64 / 1e6,
                    st.asm_ns as f64 / 1e6,
                    st.walk_steps,
                    st.peak_scratch_bytes as f64 / 1024.0
                );
            }
        }
    }
    eprintln!("vm_hwm_kib={}", read_vm_hwm_kib());
}

fn cmd_bench_stream(corpora_dir: &Path, rounds: usize, evict: bool, arms: &[Arm]) {
    let k = Kernels::detect();
    let sets: Vec<(&str, PathBuf, usize)> = vec![
        ("docs_md", corpora_dir.join("docs_md-base.bz2"), 2),
        ("src_rs", corpora_dir.join("src_rs-base.bz2"), 2),
        ("repo_json", corpora_dir.join("repo_json-base.bz2"), 2),
        ("text", corpora_dir.join("ab1/text.bz2"), 2),
        ("records", corpora_dir.join("ab1/records.bz2"), 4),
        ("random", corpora_dir.join("ab1/random.bz2"), 4),
    ];

    let mut evict_buf = if evict {
        vec![0u8; 64 * 1024 * 1024]
    } else {
        Vec::new()
    };
    let mut truths: BTreeMap<&str, (usize, u64)> = BTreeMap::new();
    let mut loaded: Vec<(&str, Vec<u8>, usize)> = Vec::new();
    for (cname, path, reps) in &sets {
        let data = fs::read(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
        let t = mibz2::decode(&data).expect("truth");
        truths.insert(cname, (t.len(), fnv1a_64(&t)));
        loaded.push((cname, data, *reps));
    }

    println!("corpus\tcache\tround\tarm\treps\tdecoded_bytes\tcpu_ms\twall_ms");
    let cache_tag = if evict { "EVICT64" } else { "WARM" };
    for (cname, data, reps) in &loaded {
        let (want_len, want_hash) = truths[cname];
        for &arm in arms {
            let out = decode_stream_arm(arm, data, k).expect("warmup");
            assert_eq!(out.len(), want_len);
            assert_eq!(fnv1a_64(&out), want_hash);
        }
        for r in 0..rounds {
            let rot = r % arms.len();
            for idx in 0..arms.len() {
                let arm = arms[(idx + rot) % arms.len()];
                if evict {
                    evict_l3(&mut evict_buf);
                }
                let c0 = read_thread_cpu_ns();
                let w0 = Instant::now();
                let mut total_out = 0u64;
                for _ in 0..*reps {
                    let out = decode_stream_arm(arm, data, k).expect("decode");
                    assert_eq!(out.len(), want_len);
                    total_out += out.len() as u64;
                    std::hint::black_box(out);
                }
                let wall_ns = w0.elapsed().as_nanos() as u64;
                let cpu_ns = read_thread_cpu_ns().saturating_sub(c0);
                println!(
                    "{cname}\t{cache_tag}\t{r}\t{}\t{reps}\t{total_out}\t{:.3}\t{:.3}",
                    arm.name(),
                    cpu_ns as f64 / 1e6,
                    wall_ns as f64 / 1e6
                );
            }
        }
    }
    eprintln!("vm_hwm_kib={}", read_vm_hwm_kib());
}

fn cmd_dissect(corpora_dir: &Path, reps: usize) {
    let k = Kernels::detect();
    let sets = [
        ("docs_md", corpora_dir.join("docs_md-base.bz2")),
        ("src_rs", corpora_dir.join("src_rs-base.bz2")),
        ("repo_json", corpora_dir.join("repo_json-base.bz2")),
        ("text", corpora_dir.join("ab1/text.bz2")),
    ];
    println!("corpus\tmode\tpass1_ns_B\tpass2_ns_B\twalk_asm_ns_B\ttotal_ns_B\tcontract_pct\tbytes_per_step");
    for (cname, path) in &sets {
        let captured = capture_blocks(path, false, k);
        let run_blocks: Vec<(Vec<u16>, usize, u32)> = captured
            .into_iter()
            .filter_map(|b| match b.input {
                CapturedInput::RunRecords {
                    records,
                    n,
                    orig_ptr,
                } if n >= 4096 => Some((records, n, orig_ptr)),
                _ => None,
            })
            .collect();
        let entries: Vec<(&str, segmented_inplace_lfk::v4::StageBreakdown)> = vec![
            ("v4a_ctrl_safe", dissect_ctrl_stage_cpu(&run_blocks, reps)),
            (
                "v4c_twoarr_8x224",
                dissect_runs_stage_cpu::<8, 224>(&run_blocks, reps, false),
            ),
            (
                "v4c_twoarr_16x112",
                dissect_runs_stage_cpu::<16, 112>(&run_blocks, reps, false),
            ),
            (
                "v4c_twoarr_24x74",
                dissect_runs_stage_cpu::<24, 74>(&run_blocks, reps, false),
            ),
            (
                "v4c_twoarr_28x64",
                dissect_runs_stage_cpu::<28, 64>(&run_blocks, reps, false),
            ),
            (
                "v4c_twoarr_32x56",
                dissect_runs_stage_cpu::<32, 56>(&run_blocks, reps, false),
            ),
            (
                "v4c_twoarr_42x42",
                dissect_runs_stage_cpu::<42, 42>(&run_blocks, reps, false),
            ),
            (
                "v4b_inplace_16x112",
                dissect_runs_stage_cpu::<16, 112>(&run_blocks, reps, true),
            ),
            (
                "v4b_inplace_28x64",
                dissect_runs_stage_cpu::<28, 64>(&run_blocks, reps, true),
            ),
            (
                "v4b_inplace_32x56",
                dissect_runs_stage_cpu::<32, 56>(&run_blocks, reps, true),
            ),
        ];
        for (name, bd) in entries {
            let tot = bd.pass1_ns_b + bd.pass2_ns_b + bd.walk_ns_b;
            println!(
                "{cname}\t{name}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.2}\t{:.3}",
                bd.pass1_ns_b, bd.pass2_ns_b, bd.walk_ns_b, tot, bd.contract_pct, bd.bytes_per_step
            );
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!(
            "usage: {} <exact|census|dissect|bench-blocks|bench-stream> <corpora_dir> [--rounds N] [--evict] [--arms a,b,...]",
            args[0]
        );
        std::process::exit(2);
    }
    let cmd = args[1].as_str();
    let corpora_dir = PathBuf::from(&args[2]);
    let mut rounds = 7usize;
    let mut evict = false;
    let mut arms: Vec<Arm> = Arm::all().to_vec();

    let mut i = 3;
    while i < args.len() {
        match args[i].as_str() {
            "--rounds" => {
                i += 1;
                rounds = args[i].parse().expect("--rounds");
            }
            "--evict" => {
                evict = true;
            }
            "--arms" => {
                i += 1;
                arms = args[i]
                    .split(',')
                    .map(|s| Arm::parse(s).unwrap_or_else(|| panic!("unknown arm: {s}")))
                    .collect();
            }
            other => panic!("unknown arg: {other}"),
        }
        i += 1;
    }

    match cmd {
        "exact" => cmd_exact(&corpora_dir, &arms),
        "census" => cmd_census(&corpora_dir),
        "dissect" => cmd_dissect(&corpora_dir, rounds),
        "bench-blocks" => cmd_bench_blocks(&corpora_dir, rounds, evict, &arms),
        "bench-stream" => cmd_bench_stream(&corpora_dir, rounds, evict, &arms),
        other => panic!("unknown command: {other}"),
    }
}
