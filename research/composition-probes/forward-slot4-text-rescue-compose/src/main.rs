#![forbid(unsafe_code)]

//! CLI driver for `decoder-composition--forward-slot4-text-rescue-compose`.
//!
//! Subcommands:
//! - `gen-open OUT_DIR`: generate deterministic Open-route synthetic corpora matching Wikidata's
//!   `r/n` and word-length distribution (`open_low_rn`, `open_mid_rn`, `open_dense_rn`,
//!   `open_text_mix`, `rle_dense_open`).
//! - `census FILE [FILE ...]`: exact per-block routing & Open word-length census comparing
//!   `OpenCells` (`ShippedFloor` + `within_cap`) vs `#2380` `OpenFwdSotaCells`.
//! - `verify FILE [FILE ...]`: verify every registered arm at 1T and 2T against `C0_ship`.
//! - `time ARM FILE THREADS REPEATS [COLD_MIB]`: measure one fresh-process arm run, emitting JSON
//!   with exact wall seconds, decoded bytes, workers, and `VmHWM` peak RSS KiB.
//! - `callgrind ARM FILE THREADS`: single clean decode for Valgrind/Callgrind attribution.

use forward_slot4_text_rescue_compose::kernel::{route_cap, within_cap, LowDensityGate};
use forward_slot4_text_rescue_compose::{decode_arm, fnv1a64, ALL_ARMS};
use mibz2::bwt::InverseBwt;
use openlf_decoupled_overlaid::endpoint_overlay::{
    arena_words_aos6, induced_aos6_overlay, long_word, Band, EndpointScratch, INLINE, LONG,
};
use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::Instant;

fn read_vm_hwm_kib() -> usize {
    let status = fs::read_to_string("/proc/self/status").expect("read /proc/self/status");
    status
        .lines()
        .find(|l| l.starts_with("VmHWM:"))
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|s| s.parse().ok())
        .unwrap_or(0)
}

fn bzip2_compress(raw: &[u8]) -> Vec<u8> {
    let mut child = Command::new("bzip2")
        .args(["-9", "-c"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn bzip2");
    let mut stdin = child.stdin.take().unwrap();
    let out = std::thread::scope(|s| {
        let writer = s.spawn(move || {
            stdin.write_all(raw).unwrap();
        });
        let out = child.wait_with_output().unwrap();
        writer.join().unwrap();
        out
    });
    assert!(out.status.success(), "bzip2 failed");
    out.stdout
}

#[allow(clippy::write_with_newline)]
fn cmd_gen_open(out_dir: &Path) {
    fs::create_dir_all(out_dir).expect("create out_dir");

    // 1. open_low_rn (~5-7% r/n, Wikidata-like structured JSON entities, ~14 MiB raw -> ~16 blocks)
    let mut low_rn = Vec::with_capacity(14_500_000);
    let preds = [
        "P31", "P279", "P17", "P131", "P625", "P18", "P373", "P856", "P214", "P227", "P646",
        "P1566", "P1082", "P2046", "P571", "P585",
    ];
    let langs = ["en", "de", "fr", "es", "it", "nl", "ru", "pl", "sv", "ja"];
    let mut x = 0x51a7_3319_88f0_1234u64;
    let mut i = 0u32;
    while low_rn.len() < 14_400_000 {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        let qid = 1_000_000 + (i % 12_000);
        let p1 = preds[(x as usize) % preds.len()];
        let p2 = preds[((x >> 8) as usize) % preds.len()];
        let l1 = langs[((x >> 16) as usize) % langs.len()];
        let l2 = langs[((x >> 24) as usize) % langs.len()];
        let val = (x >> 32) % 8192;
        let _ = write!(
            low_rn,
            "{{\"type\":\"item\",\"id\":\"Q{qid}\",\"labels\":{{\"{l1}\":{{\"language\":\"{l1}\",\"value\":\"Item {val}\"}},\"{l2}\":{{\"language\":\"{l2}\",\"value\":\"Objekt {val}\"}}}},\"claims\":{{\"{p1}\":[{{\"mainsnak\":{{\"snaktype\":\"value\",\"property\":\"{p1}\",\"datavalue\":{{\"value\":{{\"entity-type\":\"item\",\"numeric-id\":{}}},\"type\":\"wikibase-entityid\"}}}}}}],\"{p2}\":[{{\"mainsnak\":{{\"snaktype\":\"value\",\"property\":\"{p2}\",\"datavalue\":{{\"value\":\"ref-{}\",\"type\":\"string\"}}}}}}]}}}}\n",
            (val * 7 + 13) % 50000,
            val % 1024
        );
        i += 1;
    }
    fs::write(out_dir.join("open_low_rn.bz2"), bzip2_compress(&low_rn)).unwrap();

    // 2. open_mid_rn (~9-12% r/n, Wikidata-like JSON with higher lexical diversity, ~14.4 MiB raw)
    let mut mid_rn = Vec::with_capacity(14_500_000);
    let words = [
        "municipality",
        "province",
        "district",
        "category",
        "biography",
        "species",
        "astronomy",
        "settlement",
        "river",
        "mountain",
        "university",
        "museum",
        "station",
        "airport",
        "church",
        "building",
        "company",
        "album",
        "film",
        "novel",
        "journal",
        "article",
        "theorem",
        "matrix",
        "protein",
        "enzyme",
        "mineral",
        "island",
        "bridge",
        "railway",
        "highway",
        "stadium",
    ];
    let mut y = 0x9e37_79b9_7f4a_7c15u64;
    let mut j = 0u32;
    while mid_rn.len() < 14_400_000 {
        y ^= y << 13;
        y ^= y >> 7;
        y ^= y << 17;
        let qid = 20_000_000 + j;
        let w1 = words[(y as usize) % words.len()];
        let w2 = words[((y >> 8) as usize) % words.len()];
        let w3 = words[((y >> 16) as usize) % words.len()];
        let p = preds[((y >> 24) as usize) % preds.len()];
        let lat = ((y >> 32) % 18000) as f64 / 100.0 - 90.0;
        let lon = ((y >> 46) % 36000) as f64 / 100.0 - 180.0;
        let _ = write!(
            mid_rn,
            "{{\"id\":\"Q{qid}\",\"type\":\"item\",\"descriptions\":{{\"en\":{{\"language\":\"en\",\"value\":\"{w1} in {w2} near {w3} ({lat:.2}, {lon:.2})\"}}}},\"claims\":{{\"{p}\":[{{\"id\":\"Q{qid}${:08x}\",\"rank\":\"normal\"}}]}}}}\n",
            (y as u32) ^ j
        );
        j += 1;
    }
    fs::write(out_dir.join("open_mid_rn.bz2"), bzip2_compress(&mid_rn)).unwrap();

    // 3. open_dense_rn (~13-17% r/n, dense Open/borderline blocks, ~10.8 MiB raw)
    let mut dense_rn = Vec::with_capacity(11_000_000);
    let mut z = 0xdead_beef_cafe_babeu64;
    let mut k = 0u32;
    while dense_rn.len() < 10_800_000 {
        z ^= z << 13;
        z ^= z >> 7;
        z ^= z << 17;
        let w1 = words[(z as usize) % words.len()];
        let w2 = words[((z >> 7) as usize) % words.len()];
        let tag = (z >> 16) & 0xFFFF;
        let h = (z >> 32) as u32;
        let _ = write!(
            dense_rn,
            "rec={k:07} kind={w1}_{w2} tag={tag:04x} hash={h:08x} val={:.4} msg=\"entry {} in {}\"\n",
            (h % 100000) as f64 / 1000.0,
            tag % 997,
            w1
        );
        k += 1;
    }
    fs::write(out_dir.join("open_dense_rn.bz2"), bzip2_compress(&dense_rn)).unwrap();

    // 4. open_text_mix: alternating ~900 KiB Open blocks and non-Open high-diversity prose blocks
    //    (~10.8 MiB raw -> ~12 blocks alternating Open <-> fallback Segmented)
    let prose_vocab = [
        "however",
        "therefore",
        "although",
        "meanwhile",
        "consequently",
        "furthermore",
        "observation",
        "experiment",
        "measurement",
        "hypothesis",
        "algorithm",
        "throughput",
        "bandwidth",
        "latency",
        "locality",
        "prediction",
        "structure",
        "distribution",
        "regression",
        "validation",
        "benchmark",
        "architecture",
        "compression",
        "transform",
        "permutation",
        "interval",
        "boundary",
        "sequence",
        "register",
        "pipeline",
        "buffer",
        "memory",
        "cache",
        "worker",
        "thread",
        "stream",
        "block",
        "header",
        "footer",
        "checksum",
        "verified",
        "recorded",
        "observed",
        "measured",
        "computed",
        "derived",
        "bounded",
        "exact",
        "different",
        "separate",
        "parallel",
        "serial",
        "compact",
        "sparse",
        "dense",
        "uniform",
        "random",
        "periodic",
        "monotonic",
        "symmetric",
        "canonical",
        "minimal",
        "maximal",
        "optimal",
    ];
    let mut mix = Vec::with_capacity(11_000_000);
    let mut m_rng = 0x4242_1337_abcd_ef01u64;
    let mut m_idx = 0u32;
    for chunk in 0..12 {
        let target = mix.len() + 900_000;
        if chunk % 2 == 0 {
            while mix.len() < target {
                m_rng ^= m_rng << 13;
                m_rng ^= m_rng >> 7;
                m_rng ^= m_rng << 17;
                let qid = 3_000_000 + (m_idx % 8192);
                let p1 = preds[(m_rng as usize) % preds.len()];
                let l1 = langs[((m_rng >> 8) as usize) % langs.len()];
                let val = (m_rng >> 16) % 4096;
                let _ = write!(
                    mix,
                    "{{\"type\":\"item\",\"id\":\"Q{qid}\",\"labels\":{{\"{l1}\":{{\"language\":\"{l1}\",\"value\":\"Mix {val}\"}}}},\"claims\":{{\"{p1}\":[{{\"mainsnak\":{{\"snaktype\":\"value\",\"property\":\"{p1}\",\"datavalue\":{{\"value\":\"v-{}\",\"type\":\"string\"}}}}}}]}}}}\n",
                    val % 512
                );
                m_idx += 1;
            }
        } else {
            while mix.len() < target {
                for w_i in 0..14 {
                    m_rng ^= m_rng << 13;
                    m_rng ^= m_rng >> 7;
                    m_rng ^= m_rng << 17;
                    let w = prose_vocab[(m_rng as usize) % prose_vocab.len()];
                    if w_i > 0 {
                        mix.push(b' ');
                    }
                    mix.extend_from_slice(w.as_bytes());
                    if (m_rng >> 20) & 7 == 0 {
                        let _ = write!(mix, "-{:x}", (m_rng >> 24) & 0xFFFF);
                    }
                }
                mix.extend_from_slice(b".\n");
            }
        }
    }
    fs::write(out_dir.join("open_text_mix.bz2"), bzip2_compress(&mix)).unwrap();

    // 5. rle_dense_open: Open-route structured JSON/log records with frequent RLE1 runs and
    //    longer 16..48-byte repeated tokens to stress V1_chunklong and V2_packed32 (~10.8 MiB raw)
    let long_tokens = [
        "https://www.wikidata.org/entity/Q",
        "http://creativecommons.org/publicdomain/zero/1.0/",
        "application/vnd.wikibase.entity+json;charset=utf-8",
        "\"datavalue\":{\"type\":\"wikibase-entityid\",\"value\":",
        "\"snaktype\":\"value\",\"datatype\":\"external-id\"",
        "\"references\":[{\"hash\":\"0000000000000000\",\"snaks\":",
        "\"qualifiers-order\":[\"P580\",\"P582\",\"P585\"]",
        "\"descriptions\":{\"en\":{\"language\":\"en\",\"value\":",
    ];
    let mut rle_open = Vec::with_capacity(11_000_000);
    let mut r_rng = 0xfeed_face_c0de_1234u64;
    let mut r_i = 0u32;
    while rle_open.len() < 10_800_000 {
        r_rng ^= r_rng << 13;
        r_rng ^= r_rng >> 7;
        r_rng ^= r_rng << 17;
        let t1 = long_tokens[(r_rng as usize) % long_tokens.len()];
        let t2 = long_tokens[((r_rng >> 8) as usize) % long_tokens.len()];
        let pad_len = 4 + ((r_rng >> 16) as usize % 12);
        let pad_ch = b"0 _-="[(r_rng >> 24) as usize % 5];
        let id = 500_000 + (r_i % 6000);
        let _ = write!(rle_open, "{{{t1}{id},\"pad\":\"");
        for _ in 0..pad_len {
            rle_open.push(pad_ch);
        }
        let _ = write!(
            rle_open,
            "\",\"meta\":{{{t2}\"item-{}\"}}}}\n",
            (r_rng >> 32) % 2048
        );
        r_i += 1;
    }
    fs::write(
        out_dir.join("rle_dense_open.bz2"),
        bzip2_compress(&rle_open),
    )
    .unwrap();

    eprintln!(
        "generated open_low_rn.bz2, open_mid_rn.bz2, open_dense_rn.bz2, open_text_mix.bz2, rle_dense_open.bz2 in {}",
        out_dir.display()
    );
}

#[derive(Default)]
struct BlockCensus {
    blocks: usize,
    col_blocks: usize,
    run_blocks: usize,
    ship_open: usize,
    ship_cap_pre_rej: usize,
    ship_cap_pass1_rej: usize,
    ship_floor_rej: usize,
    orig_open: usize,
    orig_pass1_rej: usize,
    total_n: u64,
    total_recs: u64,
    total_m: u64,
    words_le15: u64,
    words_16_31: u64,
    words_ge32: u64,
    emits_le15: u64,
    emits_16_31: u64,
    emits_ge32: u64,
    min_below_floor_recs: usize,
    max_below_floor_recs: usize,
    below_floor_blocks: usize,
}

struct CensusAdapter {
    stats: Arc<std::sync::Mutex<BlockCensus>>,
    fallback: mibz2::bwt::Segmented,
    endpoint: EndpointScratch,
    bands: Vec<Band>,
    spelling: Vec<u8>,
    edges: Vec<u32>,
    inline16: Vec<[u8; INLINE]>,
    lens: Vec<u8>,
}

static CENSUS_STATS: std::sync::Mutex<Option<Arc<std::sync::Mutex<BlockCensus>>>> =
    std::sync::Mutex::new(None);

struct TlCensusAdapter(CensusAdapter);

impl Default for TlCensusAdapter {
    fn default() -> Self {
        let stats = CENSUS_STATS
            .lock()
            .unwrap()
            .clone()
            .expect("census stats set");
        TlCensusAdapter(CensusAdapter {
            stats,
            fallback: mibz2::bwt::Segmented::default(),
            endpoint: EndpointScratch::default(),
            bands: Vec::new(),
            spelling: Vec::new(),
            edges: Vec::new(),
            inline16: Vec::new(),
            lens: Vec::new(),
        })
    }
}

impl InverseBwt for TlCensusAdapter {
    fn invert(&mut self, ll: &[u8], counts: &[u32; 256], orig_ptr: u32, out: &mut Vec<u8>) {
        let mut st = self.0.stats.lock().unwrap();
        st.blocks += 1;
        st.col_blocks += 1;
        st.total_n += ll.len() as u64;
        drop(st);
        self.0.fallback.invert(ll, counts, orig_ptr, out);
    }

    fn invert_in_place(&mut self, ll: &mut Vec<u8>, counts: &[u32; 256], orig_ptr: u32) -> bool {
        let mut st = self.0.stats.lock().unwrap();
        st.blocks += 1;
        st.col_blocks += 1;
        st.total_n += ll.len() as u64;
        drop(st);
        self.0.fallback.invert_in_place(ll, counts, orig_ptr)
    }

    fn wants_checkpoints(&self) -> bool {
        self.0.fallback.wants_checkpoints()
    }

    fn invert_checkpointed(
        &mut self,
        ll: &[u8],
        counts: &[u32; 256],
        checkpoints: &[[u32; 256]],
        orig_ptr: u32,
        out: &mut Vec<u8>,
    ) {
        let mut st = self.0.stats.lock().unwrap();
        st.blocks += 1;
        st.col_blocks += 1;
        st.total_n += ll.len() as u64;
        drop(st);
        self.0
            .fallback
            .invert_checkpointed(ll, counts, checkpoints, orig_ptr, out);
    }

    fn reads_runs(&self) -> bool {
        true
    }

    fn invert_runs(
        &mut self,
        r: &mibz2::runs::Runs,
        n: usize,
        orig_ptr: u32,
        out: &mut Vec<u8>,
        k: mibz2::Kernels,
    ) -> bool {
        let recs = r.records();
        let below_floor = recs.len() * 64 < n;
        let orig_cap = route_cap(recs.len(), n, orig_ptr, LowDensityGate::AdmitAll);
        let ship_cap = route_cap(recs.len(), n, orig_ptr, LowDensityGate::ShippedFloor);

        let orig_passes = orig_cap.is_some_and(|c| within_cap(recs, orig_ptr, 16, c));
        let ship_pre_rej = ship_cap.is_some_and(|c| {
            c.m != u32::MAX
                && !(recs.len() * 20 < n * 3 && !below_floor)
                && !within_cap(recs, orig_ptr, 16, c)
        });
        let ship_passes = ship_cap.is_some_and(|c| within_cap(recs, orig_ptr, 16, c));

        // If ship_passes, also count word-length distribution via a quick endpoint pass
        let mut blk_m = 0u64;
        let mut w15 = 0u64;
        let mut w31 = 0u64;
        let mut w32p = 0u64;
        let mut e15 = 0u64;
        let mut e31 = 0u64;
        let mut e32p = 0u64;
        if ship_passes {
            // Count m and thick strips & word lengths using induced_aos6_overlay
            let mut pos = 0u32;
            let mut i = 0;
            let mut thin = [0u32; 256];
            let mut thick_rows = [0u32; 256];
            let mut thick = [0u32; 256];
            let mut m = 0u32;
            let mut strips: Vec<(u32, u32, u32, u8)> = Vec::new();
            while i < recs.len() {
                let c = (recs[i] >> 8) as u8;
                let mut w = u32::from(recs[i] & 0xFF);
                i += 1;
                while i < recs.len() && (recs[i] >> 8) as u8 == c {
                    w += u32::from(recs[i] & 0xFF);
                    i += 1;
                }
                let a = usize::from(c);
                if w <= 16 {
                    thin[a] += w;
                    m += w;
                } else if orig_ptr.wrapping_sub(pos) >= w {
                    strips.push((pos, thin[a] + thick_rows[a], w, c));
                    thick[a] += 1;
                    thick_rows[a] += w;
                } else {
                    let end = pos + w;
                    if pos < orig_ptr {
                        let pw = orig_ptr - pos;
                        strips.push((pos, thin[a] + thick_rows[a], pw, c));
                        thick[a] += 1;
                        thick_rows[a] += pw;
                    }
                    thin[a] += 1;
                    m += 1;
                    if orig_ptr + 1 < end {
                        let rw = end - orig_ptr - 1;
                        strips.push((orig_ptr + 1, thin[a] + thick_rows[a], rw, c));
                        thick[a] += 1;
                        thick_rows[a] += rw;
                    }
                }
                pos += w;
            }
            blk_m = u64::from(m);
            let ns = strips.len();
            let all: [u32; 256] = std::array::from_fn(|a| thin[a] + thick_rows[a]);
            let mut first = [0u32; 256];
            let mut acc = 0u32;
            for a in 0..256 {
                first[a] = acc;
                acc += all[a];
            }
            let mut write = [0u32; 256];
            let mut acc2 = 0u32;
            for a in 0..256 {
                write[a] = acc2;
                acc2 += thick[a];
            }
            let need = arena_words_aos6(ns, m as usize);
            if self.0.edges.len() < need {
                self.0.edges.resize(need, 0);
            }
            for (idx, &(from, to_rel, w, c)) in strips.iter().enumerate() {
                let a = usize::from(c);
                self.0.edges[3 * idx] = from;
                self.0.edges[3 * idx + 1] = to_rel + first[a];
                self.0.edges[3 * idx + 2] = (w << 8) | u32::from(c);
                self.0.edges[3 * ns + write[a] as usize] = idx as u32;
                write[a] += 1;
            }
            self.0.bands.clear();
            self.0.spelling.clear();
            let _ = induced_aos6_overlay::<false>(
                &mut self.0.endpoint,
                &mut self.0.edges,
                &mut self.0.bands,
                &mut self.0.spelling,
                &mut self.0.inline16,
                &mut self.0.lens,
                ns,
                n as u32,
                m,
                &thin,
            );
            for (code, &len) in self.0.lens.iter().enumerate() {
                if len != LONG {
                    if len <= 15 {
                        w15 += 1;
                    } else {
                        w31 += 1;
                    }
                } else {
                    let wl = long_word(&self.0.inline16[code], &self.0.spelling).len();
                    if wl <= 31 {
                        w31 += 1;
                    } else {
                        w32p += 1;
                    }
                }
            }
            let mut prev_end = 0u32;
            for &b in &self.0.bands {
                let span = u64::from(b.end() - prev_end);
                prev_end = b.end();
                let code = b.code() as usize;
                let len = self.0.lens[code];
                if len != LONG {
                    if len <= 15 {
                        e15 += span;
                    } else {
                        e31 += span;
                    }
                } else {
                    let wl = long_word(&self.0.inline16[code], &self.0.spelling).len();
                    if wl <= 31 {
                        e31 += span;
                    } else {
                        e32p += span;
                    }
                }
            }
        }

        let mut st = self.0.stats.lock().unwrap();
        st.blocks += 1;
        st.run_blocks += 1;
        st.total_n += n as u64;
        st.total_recs += recs.len() as u64;
        if below_floor {
            st.below_floor_blocks += 1;
            if st.min_below_floor_recs == 0 || recs.len() < st.min_below_floor_recs {
                st.min_below_floor_recs = recs.len();
            }
            if recs.len() > st.max_below_floor_recs {
                st.max_below_floor_recs = recs.len();
            }
            st.ship_floor_rej += 1;
        }
        if ship_passes {
            st.ship_open += 1;
        } else if ship_pre_rej {
            st.ship_cap_pre_rej += 1;
        } else if ship_cap.is_some() {
            st.ship_cap_pass1_rej += 1;
        }
        if orig_passes {
            st.orig_open += 1;
        } else if orig_cap.is_some() {
            st.orig_pass1_rej += 1;
        }
        st.total_m += blk_m;
        st.words_le15 += w15;
        st.words_16_31 += w31;
        st.words_ge32 += w32p;
        st.emits_le15 += e15;
        st.emits_16_31 += e31;
        st.emits_ge32 += e32p;
        drop(st);
        self.0.fallback.invert_runs(r, n, orig_ptr, out, k)
    }
}

fn cmd_census(paths: &[String]) {
    println!(
        "corpus\tblocks\tcol_blks\trun_blks\tavg_rn%\tship_open\tship_pre_rej\tship_p1_rej\tfloor_rej\tfloor_recs_min_max\torig_open\torig_p1_rej\temit_le15%\temit_16_31%\temit_ge32%"
    );
    let mut buf = vec![0u8; 1 << 20];
    for p in paths {
        let data: Arc<[u8]> = fs::read(p).expect("read corpus").into();
        let stats = Arc::new(std::sync::Mutex::new(BlockCensus::default()));
        *CENSUS_STATS.lock().unwrap() = Some(Arc::clone(&stats));
        let input = std::io::Cursor::new(Arc::clone(&data));
        let mut reader = mibz2::BzReader::parallel_workers_with::<TlCensusAdapter>(
            input,
            1,
            4,
            mibz2::Kernels::detect(),
        );
        while std::io::Read::read(&mut reader, &mut buf).unwrap() > 0 {}
        let st = stats.lock().unwrap();
        let rn = if st.total_n > 0 {
            100.0 * st.total_recs as f64 / st.total_n as f64
        } else {
            0.0
        };
        let et = (st.emits_le15 + st.emits_16_31 + st.emits_ge32).max(1) as f64;
        let label = Path::new(p)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(p);
        println!(
            "{}\t{}\t{}\t{}\t{:.2}\t{}\t{}\t{}\t{}\t{}..{}\t{}\t{}\t{:.2}\t{:.2}\t{:.2}",
            label,
            st.blocks,
            st.col_blocks,
            st.run_blocks,
            rn,
            st.ship_open,
            st.ship_cap_pre_rej,
            st.ship_cap_pass1_rej,
            st.ship_floor_rej,
            st.min_below_floor_recs,
            st.max_below_floor_recs,
            st.orig_open,
            st.orig_pass1_rej,
            100.0 * st.emits_le15 as f64 / et,
            100.0 * st.emits_16_31 as f64 / et,
            100.0 * st.emits_ge32 as f64 / et,
        );
    }
}

fn cmd_verify(paths: &[String]) {
    let mut buf = vec![0u8; 1 << 20];
    let mut total_checks = 0usize;
    for p in paths {
        let data: Arc<[u8]> = fs::read(p).expect("read corpus").into();
        let mut ref_out = Vec::new();
        let (ref_bytes, _) =
            decode_arm("C0_ship", &data, 1, &mut buf, Some(&mut ref_out)).expect("C0_ship decode");
        let ref_hash = fnv1a64(&ref_out);
        for &arm in ALL_ARMS {
            for threads in [1, 2] {
                let mut got = Vec::new();
                let (bytes, _) =
                    decode_arm(arm, &data, threads, &mut buf, Some(&mut got)).expect("arm decode");
                assert_eq!(bytes, ref_bytes, "length mismatch {p} {arm} t={threads}");
                assert_eq!(
                    fnv1a64(&got),
                    ref_hash,
                    "hash mismatch {p} {arm} t={threads}"
                );
                total_checks += 1;
            }
        }
        eprintln!("verified {p}: {ref_bytes} bytes, fnv1a64={ref_hash:016x} (all arms x 1T,2T)");
    }
    println!("PASS: {total_checks} full-output checks, 0 mismatches");
}

fn thrash_buf(buf: &mut [u8]) {
    let mut acc = 0u8;
    for chunk in buf.chunks_mut(64) {
        chunk[0] = chunk[0].wrapping_add(1);
        acc ^= chunk[0];
    }
    std::hint::black_box(acc);
}

fn cmd_time(args: &[String]) {
    let arm = &args[0];
    let path = &args[1];
    let threads: usize = args[2].parse().expect("threads");
    let repeats: usize = args[3].parse().expect("repeats");
    let cold_mib: usize = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(0);

    let data: Arc<[u8]> = fs::read(path).expect("read corpus").into();
    let mut buf = vec![0u8; 1 << 20];
    let _ = decode_arm(arm, &data, threads, &mut buf, None).expect("warmup");
    let rss_kib = read_vm_hwm_kib();
    let mut llc = if cold_mib > 0 {
        vec![0u8; cold_mib * 1024 * 1024]
    } else {
        Vec::new()
    };
    let mut total_s = 0.0f64;
    let mut bytes = 0usize;
    let mut workers = 0usize;
    for _ in 0..repeats {
        if !llc.is_empty() {
            thrash_buf(&mut llc);
        }
        let start = Instant::now();
        let (b, w) = decode_arm(arm, &data, threads, &mut buf, None).expect("timed decode");
        total_s += start.elapsed().as_secs_f64();
        bytes = b;
        workers = w;
    }
    let wall = total_s / repeats as f64;
    let rss_final = if cold_mib == 0 {
        read_vm_hwm_kib()
    } else {
        rss_kib
    };
    println!(
        "{{\"arm\":\"{arm}\",\"wall\":{wall:.9},\"bytes\":{bytes},\"workers\":{workers},\"rss_kib\":{rss_final}}}"
    );
}

fn cmd_callgrind(args: &[String]) {
    let arm = &args[0];
    let path = &args[1];
    let threads: usize = args[2].parse().expect("threads");
    let data: Arc<[u8]> = fs::read(path).expect("read corpus").into();
    let mut buf = vec![0u8; 1 << 20];
    let (bytes, workers) = decode_arm(arm, &data, threads, &mut buf, None).expect("decode");
    eprintln!("callgrind {arm} t={threads} workers={workers} bytes={bytes}");
}

fn measure_scratch_arm<S: forward_slot4_text_rescue_compose::kernel::ArmSpec>(
    data: &Arc<[u8]>,
) -> usize {
    static GLOBAL_SCRATCH: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    struct GlobalProbe<S: forward_slot4_text_rescue_compose::kernel::ArmSpec>(
        forward_slot4_text_rescue_compose::kernel::RescuedFwdCells<S>,
    );
    impl<S: forward_slot4_text_rescue_compose::kernel::ArmSpec> Default for GlobalProbe<S> {
        fn default() -> Self {
            Self(Default::default())
        }
    }
    impl<S: forward_slot4_text_rescue_compose::kernel::ArmSpec> InverseBwt for GlobalProbe<S> {
        fn invert(&mut self, ll: &[u8], counts: &[u32; 256], orig_ptr: u32, out: &mut Vec<u8>) {
            self.0.invert(ll, counts, orig_ptr, out);
        }
        fn invert_in_place(
            &mut self,
            ll: &mut Vec<u8>,
            counts: &[u32; 256],
            orig_ptr: u32,
        ) -> bool {
            self.0.invert_in_place(ll, counts, orig_ptr)
        }
        fn wants_checkpoints(&self) -> bool {
            self.0.wants_checkpoints()
        }
        fn invert_checkpointed(
            &mut self,
            ll: &[u8],
            counts: &[u32; 256],
            checkpoints: &[[u32; 256]],
            orig_ptr: u32,
            out: &mut Vec<u8>,
        ) {
            self.0
                .invert_checkpointed(ll, counts, checkpoints, orig_ptr, out);
        }
        fn reads_runs(&self) -> bool {
            self.0.reads_runs()
        }
        fn invert_runs(
            &mut self,
            r: &mibz2::runs::Runs,
            n: usize,
            orig_ptr: u32,
            out: &mut Vec<u8>,
            k: mibz2::Kernels,
        ) -> bool {
            let res = self.0.invert_runs(r, n, orig_ptr, out, k);
            GLOBAL_SCRATCH.fetch_max(
                self.0.kernel.scratch_bytes(),
                std::sync::atomic::Ordering::Relaxed,
            );
            res
        }
    }
    GLOBAL_SCRATCH.store(0, std::sync::atomic::Ordering::SeqCst);
    let mut buf = vec![0u8; 1 << 20];
    let mut reader = mibz2::BzReader::parallel_workers_with::<GlobalProbe<S>>(
        std::io::Cursor::new(Arc::clone(data)),
        1,
        4,
        mibz2::Kernels::detect(),
    );
    while std::io::Read::read(&mut reader, &mut buf).unwrap() > 0 {}
    GLOBAL_SCRATCH.load(std::sync::atomic::Ordering::SeqCst)
}

fn cmd_scratch(paths: &[String]) {
    use forward_slot4_text_rescue_compose::kernel::*;
    println!("corpus\tR1_parity\tV1_chunklong\tV2_packed32\tV3_cl_privoutq\tV4_p32_privoutq");
    for p in paths {
        let data: Arc<[u8]> = fs::read(p).expect("read corpus").into();
        let label = Path::new(p)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(p);
        println!(
            "{}\t{}\t{}\t{}\t{}\t{}",
            label,
            measure_scratch_arm::<R1ParitySpec>(&data),
            measure_scratch_arm::<V1ChunkLongSpec>(&data),
            measure_scratch_arm::<V2Packed32Spec>(&data),
            measure_scratch_arm::<V3ClPrivOutqSpec>(&data),
            measure_scratch_arm::<V4P32PrivOutqSpec>(&data),
        );
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("usage: forward-slot4-text-rescue-compose <gen-open|census|verify|time|callgrind|scratch> ...");
        std::process::exit(2);
    }
    match args[1].as_str() {
        "gen-open" => cmd_gen_open(Path::new(&args[2])),
        "census" => cmd_census(&args[2..]),
        "verify" => cmd_verify(&args[2..]),
        "time" => cmd_time(&args[2..]),
        "callgrind" => cmd_callgrind(&args[2..]),
        "scratch" => cmd_scratch(&args[2..]),
        other => {
            eprintln!("unknown subcommand: {other}");
            std::process::exit(2);
        }
    }
}
