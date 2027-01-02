//! Peak RSS of `BzReader::parallel` when its caller pauses between reads:
//! `slow_consumer FILE COPIES THREADS PAUSE_MS`, on a machine posed as the i9 (10 cores, 20 MiB L3).
//! Prints bytes read, seconds and VmHWM in MiB.
use std::io::Read;

struct Copies(std::fs::File, String, usize);
impl Read for Copies {
    fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
        loop {
            let n = self.0.read(b)?;
            if n > 0 || self.2 <= 1 {
                return Ok(n);
            }
            self.2 -= 1;
            self.0 = std::fs::File::open(&self.1)?;
        }
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (copies, threads, ms): (usize, usize, u64) = (a[2].parse().unwrap(), a[3].parse().unwrap(), a[4].parse().unwrap());
    let m = mibz2::parallel::Machine::of(10, 2, 20 << 20);
    let (mut out, mut total, t) = (vec![0u8; 1 << 20], 0u64, std::time::Instant::now());
    let file = std::fs::File::open(&a[1]).unwrap();
    mibz2::parallel::with_machine(m, || {
        let mut r = mibz2::BzReader::parallel(Copies(file, a[1].clone(), copies), threads);
        loop {
            let n = r.read(&mut out).unwrap();
            if n == 0 {
                break;
            }
            total += n as u64;
            std::thread::sleep(std::time::Duration::from_millis(ms));
        }
    });
    let s = std::fs::read_to_string("/proc/self/status").unwrap();
    let k: f64 = s.lines().find(|l| l.starts_with("VmHWM")).unwrap().split_whitespace().nth(1).unwrap().parse().unwrap();
    println!("{total} {:.2} {:.1}", t.elapsed().as_secs_f64(), k / 1024.0);
}
