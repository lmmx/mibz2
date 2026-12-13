#![forbid(unsafe_code)]
//! M2: Progressive Intra-Block Early-Packet Publication (`EarlyPacketPipe`)
//! vs Whole-Block 2-Thread Pipelining vs Serial Control.
//!
//! Instead of buffering an entire block in `Vec<u16>` and waiting until EOB before waking
//! a worker, the scanner streams compact `u8 + pos256` `SymPacket`s of `pkt_size` symbols
//! onto a bounded channel while scanning continues. A worker immediately executes
//! `equiv_mtf_packet_u8` on interior packets `0..K-2` concurrently with scanning; upon EOB,
//! only the final `<= pkt_size` tail plus ~1 us `reconcile_packets` remains.

use std::sync::mpsc;
use std::time::Instant;

use crate::equiv_mtf::{
    equiv_mtf_packet_u8, reconcile_packets, EquivPacket, ReconciledPlan, SymPacket,
};
use crate::huff_pkt::{decode_payload_streaming, parse_block_header, BlockHeader, HeaderItem};
use crate::sched::SchedStat;
use mibz2::ErrorKind;

#[derive(Clone, Debug, Default)]
pub struct PipeStats {
    pub blocks: usize,
    pub packets: usize,
    pub total_syms: usize,
    pub total_rows: usize,
    pub handover_bytes: usize,
    pub peak_inflight_bytes: usize,
    pub wall_ns: u64,
    pub scanner_cpu_ns: u64,
    pub worker_cpu_ns: u64,
    pub reconcile_ns: u64,
    /// Sum over blocks of `time(MTF+reconcile finished) - time(scanner reached EOB)`.
    pub post_eob_wait_ns: u64,
}

enum Msg {
    StartBlock {
        seq_to_unseq: [u8; 256],
        max_len: usize,
    },
    Packet {
        pkt: SymPacket,
    },
    EndBlock {
        eob_time: Instant,
    },
}

pub struct BlockOut {
    pub plan: ReconciledPlan,
    pub packets: Vec<EquivPacket>,
}

/// Run M2 (`EarlyPacketPipe`) across a slice of `(block_bit, level)` entries on 2 threads
/// (1 scanner thread + 1 equivariant MTF worker thread), returning exact reconciled blocks
/// and full timing/traffic accounting.
pub fn run_early_packet_pipe(
    data: &[u8],
    blocks: &[(u64, u32)],
    pkt_size: usize,
    channel_bound: usize,
) -> Result<(Vec<BlockOut>, PipeStats), ErrorKind> {
    let mut stats = PipeStats {
        blocks: blocks.len(),
        ..Default::default()
    };

    let t_start = Instant::now();
    let (tx, rx) = mpsc::sync_channel::<Msg>(channel_bound.max(2));

    let mut scanner_cpu = 0u64;
    let mut worker_cpu = 0u64;
    let mut handover_bytes = 0usize;
    let mut total_packets = 0usize;
    let mut total_syms = 0usize;
    let mut post_eob_wait_ns = 0u64;
    let mut reconcile_ns = 0u64;
    let mut outputs: Vec<BlockOut> = Vec::with_capacity(blocks.len());
    let mut worker_err: Option<ErrorKind> = None;
    let mut scanner_err: Option<ErrorKind> = None;

    std::thread::scope(|s| {
        let h_worker = s.spawn(|| {
            let ws0 = SchedStat::thread_now();
            let mut local_out: Vec<BlockOut> = Vec::with_capacity(blocks.len());
            let mut cur_s2u = [0u8; 256];
            let mut cur_max = 0usize;
            let mut cur_pkts: Vec<EquivPacket> = Vec::new();
            let mut cur_err: Option<ErrorKind> = None;
            let mut local_post_eob = 0u64;
            let mut local_reconcile = 0u64;

            for msg in rx {
                match msg {
                    Msg::StartBlock {
                        seq_to_unseq,
                        max_len,
                    } => {
                        cur_s2u = seq_to_unseq;
                        cur_max = max_len;
                        cur_pkts.clear();
                        cur_err = None;
                    }
                    Msg::Packet { pkt } => {
                        if cur_err.is_some() {
                            continue;
                        }
                        let mut eq = EquivPacket::default();
                        match equiv_mtf_packet_u8(&pkt, cur_max, &mut eq) {
                            Ok(()) => cur_pkts.push(eq),
                            Err(e) => cur_err = Some(e),
                        }
                    }
                    Msg::EndBlock { eob_time } => {
                        if let Some(e) = cur_err.take() {
                            worker_err = Some(e);
                            break;
                        }
                        let tr0 = Instant::now();
                        match reconcile_packets(&cur_s2u, cur_max, &cur_pkts) {
                            Ok(plan) => {
                                local_reconcile += tr0.elapsed().as_nanos() as u64;
                                local_post_eob += eob_time.elapsed().as_nanos() as u64;
                                local_out.push(BlockOut {
                                    plan,
                                    packets: std::mem::take(&mut cur_pkts),
                                });
                            }
                            Err(e) => {
                                worker_err = Some(e);
                                break;
                            }
                        }
                    }
                }
            }
            let ws1 = SchedStat::thread_now().delta(ws0);
            (local_out, ws1.run_ns, local_post_eob, local_reconcile)
        });

        let ss0 = SchedStat::thread_now();
        for &(bit, level) in blocks {
            let hdr: BlockHeader = match parse_block_header(data, bit, level) {
                Ok(HeaderItem::Block(h)) => h,
                Ok(HeaderItem::End { .. }) => {
                    scanner_err = Some(ErrorKind::BadBlockMagic);
                    break;
                }
                Err(e) => {
                    scanner_err = Some(e);
                    break;
                }
            };
            if tx
                .send(Msg::StartBlock {
                    seq_to_unseq: hdr.seq_to_unseq,
                    max_len: hdr.max_len,
                })
                .is_err()
            {
                break;
            }
            let res = decode_payload_streaming(&hdr, data, pkt_size, |pkt| {
                handover_bytes += pkt.byte_footprint();
                total_syms += pkt.bytes.len();
                total_packets += 1;
                let _ = tx.send(Msg::Packet { pkt });
            });
            if let Err(e) = res {
                scanner_err = Some(e);
                break;
            }
            if tx
                .send(Msg::EndBlock {
                    eob_time: Instant::now(),
                })
                .is_err()
            {
                break;
            }
        }
        drop(tx);
        scanner_cpu = SchedStat::thread_now().delta(ss0).run_ns;

        let (w_out, w_cpu, w_post, w_rec) = h_worker.join().unwrap();
        outputs = w_out;
        worker_cpu = w_cpu;
        post_eob_wait_ns = w_post;
        reconcile_ns = w_rec;
    });

    if let Some(e) = scanner_err {
        return Err(e);
    }
    if let Some(e) = worker_err {
        return Err(e);
    }

    stats.wall_ns = t_start.elapsed().as_nanos() as u64;
    stats.scanner_cpu_ns = scanner_cpu;
    stats.worker_cpu_ns = worker_cpu;
    stats.packets = total_packets;
    stats.total_syms = total_syms;
    stats.handover_bytes = handover_bytes;
    stats.peak_inflight_bytes = channel_bound * pkt_size;
    stats.post_eob_wait_ns = post_eob_wait_ns;
    stats.reconcile_ns = reconcile_ns;
    stats.total_rows = outputs.iter().map(|b| b.plan.total_rows).sum();
    Ok((outputs, stats))
}

/// Matched 2-thread whole-block control using unmodified `mibz2::block::read_item_with_scratch`
/// + `mibz2::runs::front` / `mibz2::mtf::mtf` (`Kernels::detect()` AVX2 or `Kernels::scalar()`).
pub fn run_whole_block_pipe_control(
    data: &[u8],
    blocks: &[(u64, u32)],
    kernels: mibz2::Kernels,
    channel_bound: usize,
) -> Result<(Vec<usize>, PipeStats), ErrorKind> {
    use mibz2::bits::Bits;
    use mibz2::block::{read_item_with_scratch, Item, ScanScratch, Symbols};
    use mibz2::mtf;
    use mibz2::runs::{self, Runs};

    let mut stats = PipeStats {
        blocks: blocks.len(),
        ..Default::default()
    };
    let t_start = Instant::now();
    let (tx, rx) = mpsc::sync_channel::<(Symbols, Instant)>(channel_bound.max(2));
    let (ret_tx, ret_rx) = mpsc::sync_channel::<Vec<u16>>(channel_bound.max(2) + 2);

    let mut scanner_cpu = 0u64;
    let mut worker_cpu = 0u64;
    let mut handover_bytes = 0usize;
    let mut total_syms = 0usize;
    let mut post_eob_wait_ns = 0u64;
    let mut peak_syms_cap = 0usize;
    let mut results = Vec::with_capacity(blocks.len());
    let mut err_out: Option<ErrorKind> = None;

    std::thread::scope(|s| {
        let h_worker = s.spawn(|| {
            let ws0 = SchedStat::thread_now();
            let mut local_res = Vec::with_capacity(blocks.len());
            let mut r_scratch = Runs::default();
            let mut ll = Vec::new();
            let mut counts = [0u32; 256];
            let mut local_post = 0u64;
            let mut w_err: Option<ErrorKind> = None;

            for (mut syms, eob_time) in rx {
                let res = if runs::takes_runs(&syms) {
                    runs::front(&syms, &mut r_scratch, kernels)
                } else {
                    mtf::mtf(&syms, &mut ll, &mut counts, kernels)
                };
                match res {
                    Ok(n) => {
                        local_post += eob_time.elapsed().as_nanos() as u64;
                        local_res.push(n);
                    }
                    Err(e) => {
                        w_err = Some(e);
                        break;
                    }
                }
                let buf = std::mem::take(&mut syms.syms);
                let _ = ret_tx.try_send(buf);
            }
            let ws1 = SchedStat::thread_now().delta(ws0);
            (local_res, ws1.run_ns, local_post, w_err)
        });

        let ss0 = SchedStat::thread_now();
        let mut scan = ScanScratch::default();
        for &(bit, level) in blocks {
            let syms_buf = ret_rx.try_recv().unwrap_or_default();
            let mut br = Bits::at(data, bit);
            match read_item_with_scratch(&mut br, level, syms_buf, &mut scan) {
                Ok(Item::Block(b)) => {
                    total_syms += b.syms.len();
                    handover_bytes += b.syms.len() * 2;
                    peak_syms_cap = peak_syms_cap.max(b.syms.capacity() * 2);
                    if tx.send((b, Instant::now())).is_err() {
                        break;
                    }
                }
                Ok(Item::End(_)) => {
                    err_out = Some(ErrorKind::BadBlockMagic);
                    break;
                }
                Err((e, _)) => {
                    err_out = Some(e);
                    break;
                }
            }
        }
        drop(tx);
        scanner_cpu = SchedStat::thread_now().delta(ss0).run_ns;
        let (w_res, w_cpu, w_post, w_err) = h_worker.join().unwrap();
        results = w_res;
        worker_cpu = w_cpu;
        post_eob_wait_ns = w_post;
        if err_out.is_none() {
            err_out = w_err;
        }
    });

    if let Some(e) = err_out {
        return Err(e);
    }

    stats.wall_ns = t_start.elapsed().as_nanos() as u64;
    stats.scanner_cpu_ns = scanner_cpu;
    stats.worker_cpu_ns = worker_cpu;
    stats.blocks = blocks.len();
    stats.packets = blocks.len();
    stats.total_syms = total_syms;
    stats.handover_bytes = handover_bytes;
    stats.peak_inflight_bytes = channel_bound * peak_syms_cap;
    stats.post_eob_wait_ns = post_eob_wait_ns;
    stats.total_rows = results.iter().copied().sum();
    Ok((results, stats))
}
