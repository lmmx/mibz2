use mibz2::placed::contiguous::decode_direct_within;
use std::time::Instant;

fn get_rusage() -> (f64, f64, i64, i64) {
    let mut ru: libc::rusage = unsafe { std::mem::zeroed() };
    unsafe { libc::getrusage(libc::RUSAGE_SELF, &mut ru) };
    let user_ms = ru.ru_utime.tv_sec as f64 * 1e3 + ru.ru_utime.tv_usec as f64 * 1e-3;
    let sys_ms = ru.ru_stime.tv_sec as f64 * 1e3 + ru.ru_stime.tv_usec as f64 * 1e-3;
    (user_ms, sys_ms, ru.ru_minflt, ru.ru_maxrss)
}

fn fnv1a_words(out: &[u8]) -> u64 {
    out.chunks(8).fold(0xcbf2_9ce4_8422_2325, |h, c| {
        let mut b = [0; 8];
        b[..c.len()].copy_from_slice(c);
        (h ^ u64::from_le_bytes(b)).wrapping_mul(0x100_0000_01b3)
    }) ^ out.len() as u64
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("usage: v0541-probe FILE WORKERS [--no-hash]");
        std::process::exit(2);
    }
    let path = &args[1];
    let workers: usize = args[2].parse().unwrap();
    let do_hash = !args.iter().any(|a| a == "--no-hash");
    let data = std::fs::read(path).expect("read input");
    let (u0, s0, f0, _) = get_rusage();
    let t0 = Instant::now();
    let (out, fell_back) =
        decode_direct_within(&data, workers, usize::MAX, usize::MAX).expect("decode failed");
    let api_ms = t0.elapsed().as_secs_f64() * 1e3;
    let (u1, s1, f1, rss_kb) = get_rusage();
    let hash = if do_hash { fnv1a_words(&out) } else { 0 };
    println!(
        "{{\"file\":\"{}\",\"workers\":{},\"fell_back\":{},\"out_bytes\":{},\"api_ms\":{:.3},\"user_ms\":{:.3},\"sys_ms\":{:.3},\"minflt\":{},\"rss_kb\":{},\"hash\":\"{:016x}\"}}",
        path,
        workers,
        fell_back,
        out.len(),
        api_ms,
        u1 - u0,
        s1 - s0,
        f1 - f0,
        rss_kb,
        hash
    );
}
