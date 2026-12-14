use std::time::Instant;
fn main() {
    let n: usize = 210 << 20;
    let src = vec![7u8; 1 << 20];
    for threads in [1usize, 2, 3, 4] {
        for mode in ["touch", "copy"] {
            let mut best = f64::MAX;
            for _ in 0..5 {
                let mut v: Vec<u8> = Vec::with_capacity(n);
                let spare = v.spare_capacity_mut();
                let t0 = Instant::now();
                let per = n.div_ceil(threads);
                std::thread::scope(|s| {
                    for part in spare.chunks_mut(per) {
                        let src = &src;
                        s.spawn(move || {
                            if mode == "touch" {
                                for b in part.iter_mut().step_by(4096) { *b = std::mem::MaybeUninit::new(1); }
                            } else {
                                for c in part.chunks_mut(1 << 20) {
                                    for (d, s) in c.iter_mut().zip(src.iter()) { *d = std::mem::MaybeUninit::new(*s); }
                                }
                            }
                        });
                    }
                });
                let dt = t0.elapsed().as_secs_f64();
                best = best.min(dt);
                drop(v);
            }
            println!("{mode:5} threads {threads}: {:.1} ms, {:.2} GB/s", best * 1e3, n as f64 / best / 1e9);
        }
    }
}
