//! Safe public API reproduction: array references have byte alignment.
#![forbid(unsafe_code)]
use direct_mtf_fwd_dense_anchor_pool::direct_mtf::{DirectMtfScratch, RepairedDirectOpenLfSink};
use direct_mtf_fwd_dense_anchor_pool::open_core::OpenLfDiagKernel;
use fused_scan_mtf::fused_huff::{ChunkSink, CHUNK_LEN};
use fused_scan_mtf::fused_mtf::V2MaximalSink;

#[repr(C, align(64))]
struct OffsetChunk {
    prefix: u8,
    bytes: [u8; CHUNK_LEN],
}

fn main() {
    let chunk = OffsetChunk {
        prefix: 0,
        bytes: [2; CHUNK_LEN],
    };
    assert_eq!(chunk.bytes.as_ptr() as usize % 32, 1);
    let mut scratch = DirectMtfScratch::default();
    assert!(
        scratch.use_avx2(),
        "run on AVX2/BMI1/BMI2/LZCNT/POPCNT host"
    );
    let mut v2 = V2MaximalSink::new(fused_scan_mtf::fused_mtf::RouteMode::ForceColumn);
    let mut lf = OpenLfDiagKernel::default();
    let mut sink = RepairedDirectOpenLfSink::new(&mut scratch, &mut v2, &mut lf, 0, false);
    let seq: [u8; 256] = std::array::from_fn(|i| i as u8);
    sink.begin_block(&seq, 256, 900_000, 1);
    sink.flush_chunk(&chunk.bytes, 2, &[], true).unwrap();
}
