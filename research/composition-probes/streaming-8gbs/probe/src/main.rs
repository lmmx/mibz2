use std::fs::File;
use std::io::Read;
use std::time::Instant;

/// Same 4-lane hash as examples/ab.rs
struct Hash {
    h: [u64; 4],
    tail: [u8; 32],
    nt: usize,
    n: u64,
}
impl Hash {
    fn new() -> Self {
        Self { h: [1, 2, 3, 4], tail: [0; 32], nt: 0, n: 0 }
    }
    #[inline]
    fn block(&mut self, b: &[u8]) {
        for (i, w) in b.chunks_exact(8).enumerate() {
            let w = u64::from_le_bytes(w.try_into().unwrap());
            self.h[i] = (self.h[i] ^ w)
                .wrapping_mul(0x9e37_79b9_7f4a_7c15)
                .rotate_left(31);
        }
    }
    fn update(&mut self, mut b: &[u8]) {
        self.n += b.len() as u64;
        if self.nt > 0 {
            let k = (32 - self.nt).min(b.len());
            self.tail[self.nt..self.nt + k].copy_from_slice(&b[..k]);
            self.nt += k;
            b = &b[k..];
            if self.nt < 32 { return; }
            let t = self.tail;
            self.block(&t);
            self.nt = 0;
        }
        let mut c = b.chunks_exact(32);
        for x in &mut c { self.block(x); }
        let r = c.remainder();
        self.tail[..r.len()].copy_from_slice(r);
        self.nt = r.len();
    }
    fn finish(&self) -> u64 {
        let mut x = self.n;
        for (i, h) in self.h.iter().enumerate() {
            x = (x ^ h.rotate_left(i as u32 * 16)).wrapping_mul(0xff51_afd7_ed55_8ccd);
        }
        for &b in &self.tail[..self.nt] {
            x = (x ^ b as u64).wrapping_mul(0xc4ce_b9fe_1a85_ec53);
        }
        x
    }
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

fn main() {
    let path = std::env::args().nth(1).unwrap_or_else(|| "target/bench-corpora/wikidata.bz2".into());
    let mode = std::env::args().nth(2).unwrap_or_else(|| "all".into());

    if mode == "machine_here" {
        let t0 = Instant::now();
        let m = mibz2::parallel::Machine::here();
        let dt = t0.elapsed().as_secs_f64() * 1000.0;
        println!("machine_here_ms={dt:.4} phys={:?}", m.phys);
        return;
    }

    if mode == "all" || mode == "io" {
        // 1. std::fs::read vs chunked File::read (recycled buffer)
        let mut fs_read_ms = Vec::new();
        for _ in 0..11 {
            let t0 = Instant::now();
            let v = std::fs::read(&path).unwrap();
            let dt = t0.elapsed().as_secs_f64() * 1000.0;
            std::hint::black_box(&v);
            fs_read_ms.push(dt);
        }
        println!("io.fs_read_fresh_ms={:.3}", median(fs_read_ms));

        for chunk_kb in [64usize, 256, 512, 1024, 4096] {
            let mut ms_fresh = Vec::new();
            let mut ms_reuse = Vec::new();
            let mut reuse_buf = vec![0u8; chunk_kb * 1024];
            for _ in 0..11 {
                let t0 = Instant::now();
                let mut f = File::open(&path).unwrap();
                let mut b = vec![0u8; chunk_kb * 1024];
                let mut tot = 0usize;
                loop {
                    let n = f.read(&mut b).unwrap();
                    if n == 0 { break; }
                    tot += n;
                }
                std::hint::black_box(tot);
                ms_fresh.push(t0.elapsed().as_secs_f64() * 1000.0);

                let t0 = Instant::now();
                let mut f = File::open(&path).unwrap();
                let mut tot = 0usize;
                loop {
                    let n = f.read(&mut reuse_buf).unwrap();
                    if n == 0 { break; }
                    tot += n;
                }
                std::hint::black_box(tot);
                ms_reuse.push(t0.elapsed().as_secs_f64() * 1000.0);
            }
            println!(
                "io.chunk_{chunk_kb}k_fresh_ms={:.3} reuse_ms={:.3}",
                median(ms_fresh),
                median(ms_reuse)
            );
        }
    }

    if mode == "all" || mode == "threads" {
        for n in [1usize, 4, 6, 8, 9, 10] {
            let mut spawn_join = Vec::new();
            for _ in 0..15 {
                let t0 = Instant::now();
                let hs: Vec<_> = (0..n).map(|i| std::thread::spawn(move || std::hint::black_box(i))).collect();
                for h in hs { h.join().unwrap(); }
                spawn_join.push(t0.elapsed().as_secs_f64() * 1000.0);
            }
            println!("threads.spawn_join_{n}_ms={:.3}", median(spawn_join));
        }
    }

    if mode == "all" || mode == "delivery" {
        // Simulate 431 blocks of 486,543 bytes = 209,700,033 bytes
        const NBLOCKS: usize = 431;
        const BLK_LEN: usize = 486_543;
        // Ring sizes: 1 (L2/L3 hot), 8 (~3.8 MiB, L3 hot), 16 (~7.6 MiB), 40 (~19 MiB), 80 (~38 MiB, DRAM)
        for ring in [1usize, 8, 16, 40, 80] {
            let mut bufs: Vec<Vec<u8>> = (0..ring)
                .map(|i| vec![(i as u8).wrapping_mul(37).wrapping_add(1); BLK_LEN])
                .collect();
            for b in &mut bufs {
                for (j, x) in b.iter_mut().enumerate().step_by(4096) {
                    *x = (j >> 12) as u8;
                }
            }
            let mut dst = vec![0u8; 4 << 20];
            // Touch first 512 KiB of dst
            dst[..BLK_LEN].fill(1);

            let mut lent_ms = Vec::new();
            let mut copy_hash_ms = Vec::new();
            let mut copy_only_ms = Vec::new();
            for _ in 0..7 {
                // Lent: hash directly from ring[i % ring]
                let t0 = Instant::now();
                let mut h = Hash::new();
                for i in 0..NBLOCKS {
                    h.update(&bufs[i % ring]);
                }
                std::hint::black_box(h.finish());
                lent_ms.push(t0.elapsed().as_secs_f64() * 1000.0);

                // Read copy + hash into dst[..BLK_LEN]
                let t0 = Instant::now();
                let mut h = Hash::new();
                for i in 0..NBLOCKS {
                    dst[..BLK_LEN].copy_from_slice(&bufs[i % ring]);
                    h.update(&dst[..BLK_LEN]);
                }
                std::hint::black_box(h.finish());
                copy_hash_ms.push(t0.elapsed().as_secs_f64() * 1000.0);

                // Copy only
                let t0 = Instant::now();
                for i in 0..NBLOCKS {
                    dst[..BLK_LEN].copy_from_slice(&bufs[i % ring]);
                    std::hint::black_box(dst[0]);
                }
                copy_only_ms.push(t0.elapsed().as_secs_f64() * 1000.0);
            }
            let lm = median(lent_ms);
            let chm = median(copy_hash_ms);
            let cm = median(copy_only_ms);
            println!(
                "delivery.ring_{ring:02} ({:4.1}MiB): hash_only={:.2}ms copy+hash={:.2}ms copy_only={:.2}ms delta={:.2}ms",
                (ring * BLK_LEN) as f64 / (1024.0 * 1024.0),
                lm,
                chm,
                cm,
                chm - lm,
            );
        }
    }

    if mode == "all" || mode == "magic" {
        let data = std::fs::read(&path).unwrap();
        // Run simple stride-4 magic scan or mibz2::read::scan? Actually measure raw AVX2/scalar magic scan cost via par_fused vs standalone
        // Measure 1T vs 4T scan via BzReader::parallel_in_memory_as(empty) or direct scan_magic
        // Wait: let's measure fresh-process `vec![0u8; 4<<20]` fault cost (first 512 KiB vs all 4 MiB)
        let mut fault_512k = Vec::new();
        let mut fault_4m = Vec::new();
        for _ in 0..11 {
            let t0 = Instant::now();
            let mut v = vec![0u8; 4 << 20];
            for i in (0..(512 << 10)).step_by(4096) { v[i] = 1; }
            std::hint::black_box(&v);
            fault_512k.push(t0.elapsed().as_secs_f64() * 1000.0);

            let t0 = Instant::now();
            let mut v = vec![0u8; 4 << 20];
            for i in (0..(4 << 20)).step_by(4096) { v[i] = 1; }
            std::hint::black_box(&v);
            fault_4m.push(t0.elapsed().as_secs_f64() * 1000.0);
        }
        println!("fault.512k_ms={:.3} fault.4m_ms={:.3}", median(fault_512k), median(fault_4m));
        std::hint::black_box(data.len());
    }
}
