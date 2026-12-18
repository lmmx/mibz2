// Compiled at the crate root of the temporary build only.
#[forbid(unsafe_code)]
mod placement_probe {
    use crate::{decode_parallel, parallel, Kernels};
    use std::io::Write;
    use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
    use std::time::Instant;

    pub(crate) static WORKERS: AtomicUsize = AtomicUsize::new(0);
    pub(crate) static BUDGET: AtomicUsize = AtomicUsize::new(0);
    pub(crate) static PROGRAMS: AtomicUsize = AtomicUsize::new(0);
    pub(crate) static RAW: AtomicUsize = AtomicUsize::new(0);
    pub(crate) static FINAL: AtomicUsize = AtomicUsize::new(0);
    pub(crate) static PEAK_JOB: AtomicUsize = AtomicUsize::new(0);
    pub(crate) static PEAK_BUFFERS: AtomicUsize = AtomicUsize::new(0);
    pub(crate) static TAPE: AtomicUsize = AtomicUsize::new(0);
    pub(crate) static DECLINES: AtomicUsize = AtomicUsize::new(0);

    pub(crate) fn clear() {
        for x in [
            &WORKERS,
            &BUDGET,
            &PROGRAMS,
            &RAW,
            &FINAL,
            &PEAK_JOB,
            &PEAK_BUFFERS,
            &TAPE,
            &DECLINES,
        ] {
            x.store(0, Relaxed);
        }
    }

    // utime and stime here are clock ticks for the whole process.
    fn sample() -> [u64; 4] {
        let text = std::fs::read_to_string("/proc/self/stat").unwrap();
        let fields: Vec<_> = text
            .rsplit_once(") ")
            .unwrap()
            .1
            .split_whitespace()
            .collect();
        [14, 15, 10, 12].map(|i| fields[i - 3].parse().unwrap())
    }

    fn fold(bytes: &[u8]) -> u64 {
        let mut chunks = bytes.chunks_exact(8);
        let sum = chunks.by_ref().fold(0u64, |s, v| {
            s.wrapping_add(u64::from_le_bytes(v.try_into().unwrap()))
        });
        let mut last = [0; 8];
        last[..chunks.remainder().len()].copy_from_slice(chunks.remainder());
        sum.wrapping_add(u64::from_le_bytes(last))
    }

    fn drive(input: &[u8], action: &str) {
        clear();
        let timed = action == "paid";
        let before = if timed { sample() } else { [0; 4] };
        let start = timed.then(Instant::now);
        let output = decode_parallel(input, 10);
        let api = start.map_or(0, |t| t.elapsed().as_nanos());
        let after = if timed { sample() } else { [0; 4] };
        match output {
            Ok(bytes) => {
                if action == "bytes" {
                    std::io::stdout().lock().write_all(&bytes).unwrap();
                }
                let checksum = fold(&bytes);
                let wall = start.map_or(0, |t| t.elapsed().as_nanos());
                eprintln!(
                    "ok {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {}",
                    bytes.len(),
                    checksum,
                    WORKERS.load(Relaxed),
                    BUDGET.load(Relaxed),
                    bytes.capacity(),
                    api,
                    wall,
                    after[0] - before[0],
                    after[1] - before[1],
                    after[2] - before[2],
                    after[3] - before[3],
                    PROGRAMS.load(Relaxed),
                    RAW.load(Relaxed),
                    FINAL.load(Relaxed),
                    TAPE.load(Relaxed),
                    PEAK_JOB.load(Relaxed),
                    PEAK_BUFFERS.load(Relaxed),
                    DECLINES.load(Relaxed)
                );
            }
            Err(err) => eprintln!("error {err:?}"),
        }
    }

    pub(super) fn run() {
        let args: Vec<_> = std::env::args().collect();
        let mut files = args[3..].iter();
        let mut body = || {
            for file in files.by_ref() {
                let input = std::fs::read(file).unwrap();
                drive(&input, &args[2]);
            }
        };
        if args[1] == "service" {
            parallel::with_machine(parallel::Machine::service_target(), || {
                assert_eq!(parallel::pool_workers_here(10, Kernels::detect()), Some(9));
                body();
            });
        } else {
            assert_eq!(args[1], "native");
            body();
        }
    }
}

fn main() {
    placement_probe::run();
}
