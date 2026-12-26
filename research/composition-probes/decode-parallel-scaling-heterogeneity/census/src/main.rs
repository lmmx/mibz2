//! Exact census of Wikidata blocks for Q1 (heterogeneity/admission) and Q2 (OutQ16 cold buckets).
//! Read-only over pinned corpora; uses only public mibz2 APIs; never modifies src/.

use mibz2::bits::Bits;
use mibz2::block::{read_item, Item};
use mibz2::bwt::OpenCells;
use mibz2::decode_block;
use mibz2::mtf;
use mibz2::rle;
use mibz2::runs;
use mibz2::{Kernels, Scratch};
use std::env;
use std::fs;
use std::io::Write;

const LIMIT: u32 = 16;
const CHUNK: usize = 1008;
const STRIDE_BYTES: usize = 2048;

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        eprintln!("usage: dp-scaling-census <file.bz2> [blocks.tsv]");
        std::process::exit(2);
    }
    let data = fs::read(&args[1]).expect("read input");
    let k = Kernels::detect();
    let mut scratch = Scratch::<OpenCells>::default();
    let mut l_buf = Vec::new();
    let mut counts_256 = [0u32; 256];
    let mut pre = Vec::new();

    let mut tsv = args.get(2).map(|p| {
        let mut f = fs::File::create(p).expect("create tsv");
        writeln!(
            f,
            "idx\tbit\tspan_bytes\tlevel\tis_open\tsyms_bytes\tn_rows\tm_ranks\tns_strips\tout_bytes\tactive_buckets\tchunks_1008\talloc_bytes\tpayload_bytes"
        )
        .unwrap();
        f
    });

    let mut bit = 0u64;
    let mut idx = 0usize;
    let mut open_blocks = 0usize;
    let mut small_blocks = 0usize;
    let mut total_payload = 0u64;
    let mut total_alloc = 0u64;
    let mut total_chunks = 0u64;
    let mut total_active = 0u64;
    let mut total_out = 0u64;

    const B_LABELS: [&str; 8] = [
        "1..=16",
        "17..=32",
        "33..=64",
        "65..=128",
        "129..=256",
        "257..=512",
        "513..=1008",
        ">1008",
    ];
    let mut b_count = [0u64; 8];
    let mut b_ranks = [0u64; 8];
    let mut b_alloc = [0u64; 8];
    let mut b_waste = [0u64; 8];
    let tiers = [16usize, 32, 64, 128, 256, 512, 1008];
    let mut tier_alloc = [0u64; 7];
    let mut tier_extra_chunks = [0u64; 7];
    let mut syms = Vec::new();
    let mut level = 9u32;

    while (bit / 8) < data.len() as u64 {
        if let Some(hdr) = data.get((bit / 8) as usize..(bit / 8) as usize + 4) {
            if hdr[..3] == *b"BZh" && (b'1'..=b'9').contains(&hdr[3]) {
                level = (hdr[3] - b'0') as u32;
                bit += 32;
                continue;
            }
        }
        let mut br = Bits::at(&data, bit);
        let item = read_item(&mut br, level, std::mem::take(&mut syms)).expect("read_item");
        let end = br.bit_pos();
        match item {
            Item::End(_) => {
                bit = end.div_ceil(8) * 8;
                syms = Vec::new();
            }
            Item::Block(b) => {
                let span_bytes = end.div_ceil(8) - (bit / 8);
                let syms_bytes = b.syms.len();
                let is_open = b.max_len >= 65_536 && runs::takes_runs(&b);
                let mut m_ranks = 0u64;
                let mut ns_strips = 0u64;
                let mut n_rows = 0usize;
                let mut active = 0u64;
                let mut blk_chunks = 0u64;
                let mut blk_alloc = 0u64;
                let mut blk_payload = 0u64;

                if is_open {
                    l_buf.clear();
                    n_rows = mtf::mtf(&b, &mut l_buf, &mut counts_256, k).expect("mtf");
                }
                let really_open = is_open && n_rows >= 65_536;
                if really_open {
                    let mut counts = [0u32; 256];
                    let p = b.orig_ptr;
                    let mut i = 0usize;
                    while i < n_rows {
                        let a = l_buf[i];
                        let start = i;
                        while i < n_rows && l_buf[i] == a {
                            i += 1;
                        }
                        let w = (i - start) as u32;
                        if w <= LIMIT {
                            counts[a as usize] += w;
                        } else {
                            ns_strips += 1;
                            if (p as usize) >= start && (p as usize) < i {
                                counts[a as usize] += 1;
                            }
                        }
                    }
                    open_blocks += 1;
                    for &cnt in &counts {
                        if cnt == 0 {
                            continue;
                        }
                        let c = cnt as usize;
                        active += 1;
                        m_ranks += c as u64;
                        let ch = c.div_ceil(CHUNK);
                        let alloc = (ch * STRIDE_BYTES) as u64;
                        let pay = (c * 2) as u64;
                        blk_chunks += ch as u64;
                        blk_alloc += alloc;
                        blk_payload += pay;

                        let bi = if c <= 16 {
                            0
                        } else if c <= 32 {
                            1
                        } else if c <= 64 {
                            2
                        } else if c <= 128 {
                            3
                        } else if c <= 256 {
                            4
                        } else if c <= 512 {
                            5
                        } else if c <= 1008 {
                            6
                        } else {
                            7
                        };
                        b_count[bi] += 1;
                        b_ranks[bi] += c as u64;
                        b_alloc[bi] += alloc;
                        b_waste[bi] += alloc - pay;

                        for (ti, &t0) in tiers.iter().enumerate() {
                            let stride0 = (t0 + 16).next_power_of_two() * 2;
                            if c <= t0 {
                                tier_alloc[ti] += stride0 as u64;
                            } else {
                                let rem = c - t0;
                                let extra_ch = rem.div_ceil(CHUNK);
                                tier_alloc[ti] += (stride0 + extra_ch * STRIDE_BYTES) as u64;
                                if t0 < 1008 {
                                    let new_ch = 1 + extra_ch;
                                    tier_extra_chunks[ti] += new_ch.saturating_sub(ch) as u64;
                                }
                            }
                        }
                    }
                    total_active += active;
                    total_chunks += blk_chunks;
                    total_alloc += blk_alloc;
                    total_payload += blk_payload;
                } else {
                    small_blocks += 1;
                }

                pre.clear();
                decode_block(&b, k, &mut scratch, &mut pre).expect("decode_block");
                let out_len = pre.len();
                if !really_open {
                    n_rows = out_len;
                }
                total_out += out_len as u64;
                if let Some(f) = tsv.as_mut() {
                    writeln!(
                        f,
                        "{idx}\t{bit}\t{span_bytes}\t{level}\t{}\t{syms_bytes}\t{n_rows}\t{m_ranks}\t{ns_strips}\t{out_len}\t{active}\t{blk_chunks}\t{blk_alloc}\t{blk_payload}",
                        u8::from(really_open),
                    )
                    .unwrap();
                }
                syms = b.syms;
                bit = end;
                idx += 1;
            }
        }
    }

    println!("blocks: {idx} (open={open_blocks}, small={small_blocks}), out_bytes={total_out}");
    if open_blocks > 0 {
        let ob = open_blocks as f64;
        println!(
            "OutQ16 (1008/1024, 2048 B/chunk) per Open block: active={:.1}, chunks={:.1}, alloc={:.2} KiB, payload={:.2} KiB, waste={:.2} KiB ({:.1}%)",
            total_active as f64 / ob,
            total_chunks as f64 / ob,
            total_alloc as f64 / ob / 1024.0,
            total_payload as f64 / ob / 1024.0,
            (total_alloc - total_payload) as f64 / ob / 1024.0,
            100.0 * (total_alloc - total_payload) as f64 / total_alloc as f64,
        );
        println!("\n=== Waste breakdown by byte-bucket total retained ranks (per Open block) ===");
        println!(
            "{:>10} {:>9} {:>10} {:>11} {:>11} {:>8}",
            "bucket", "n/blk", "ranks/blk", "alloc KiB", "waste KiB", "share%"
        );
        let tw = (total_alloc - total_payload) as f64;
        for i in 0..8 {
            println!(
                "{:>10} {:9.2} {:10.1} {:11.2} {:11.2} {:7.1}%",
                B_LABELS[i],
                b_count[i] as f64 / ob,
                b_ranks[i] as f64 / ob,
                b_alloc[i] as f64 / ob / 1024.0,
                b_waste[i] as f64 / ob / 1024.0,
                100.0 * b_waste[i] as f64 / tw,
            );
        }
        println!("\n=== First-chunk tier simulation (stride0 = next_pow2(t0+16)*2 B, overflow = 1008/1024) ===");
        println!(
            "{:>6} {:>10} {:>11} {:>11} {:>12} {:>12}",
            "t0", "stride0 B", "alloc KiB", "saved KiB", "saved %", "extra_ch/blk"
        );
        for (ti, &t0) in tiers.iter().enumerate() {
            let stride0 = (t0 + 16).next_power_of_two() * 2;
            let saved = total_alloc as i64 - tier_alloc[ti] as i64;
            println!(
                "{:6} {:10} {:11.2} {:11.2} {:11.1}% {:12.2}",
                t0,
                stride0,
                tier_alloc[ti] as f64 / ob / 1024.0,
                saved as f64 / ob / 1024.0,
                100.0 * saved as f64 / total_alloc as f64,
                tier_extra_chunks[ti] as f64 / ob,
            );
        }
    }
}
