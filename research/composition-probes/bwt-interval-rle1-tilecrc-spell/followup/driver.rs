// Compiled at the crate root of the temporary follow-up build only.
#[forbid(unsafe_code)]
mod placement_probe {
    use crate::{decode_parallel, parallel, placed, Kernels};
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
    pub(crate) static FAST_PRE_P1: AtomicUsize = AtomicUsize::new(0);
    pub(crate) static FAST_POST_P1: AtomicUsize = AtomicUsize::new(0);
    pub(crate) static PENDING_QUEUED: AtomicUsize = AtomicUsize::new(0);
    pub(crate) static DICT_SWAPS: AtomicUsize = AtomicUsize::new(0);
    pub(crate) static SURVIVED_WALK: AtomicUsize = AtomicUsize::new(0);
    pub(crate) static SURVIVED_CAP: AtomicUsize = AtomicUsize::new(0);
    pub(crate) static OPEN_CONSTRUCTS: AtomicUsize = AtomicUsize::new(0);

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
            &FAST_PRE_P1,
            &FAST_POST_P1,
            &PENDING_QUEUED,
            &DICT_SWAPS,
            &SURVIVED_WALK,
            &SURVIVED_CAP,
            &OPEN_CONSTRUCTS,
        ] {
            x.store(0, Relaxed);
        }
    }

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

    #[allow(clippy::too_many_arguments)]
    fn print_ok(
        bytes: &[u8],
        checksum: u64,
        cap: usize,
        api: u128,
        wall: u128,
        before: [u64; 4],
        after: [u64; 4],
        action: &str,
        workers_override: Option<usize>,
    ) {
        if action == "bytes" {
            std::io::stdout().lock().write_all(bytes).unwrap();
        }
        let w = workers_override.unwrap_or_else(|| WORKERS.load(Relaxed));
        eprintln!(
            "ok {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {}",
            bytes.len(),
            checksum,
            w,
            BUDGET.load(Relaxed),
            cap,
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
            DECLINES.load(Relaxed),
            FAST_PRE_P1.load(Relaxed),
            FAST_POST_P1.load(Relaxed),
            PENDING_QUEUED.load(Relaxed),
            DICT_SWAPS.load(Relaxed),
            SURVIVED_WALK.load(Relaxed),
            SURVIVED_CAP.load(Relaxed),
            OPEN_CONSTRUCTS.load(Relaxed),
        );
    }

    fn drive(input: &[u8], mode: &str, action: &str, prefault_len: usize) {
        clear();
        let timed = action == "paid";
        match mode {
            "service" | "native" => {
                let before = if timed { sample() } else { [0; 4] };
                let start = timed.then(Instant::now);
                let output = decode_parallel(input, 10);
                let api = start.map_or(0, |t| t.elapsed().as_nanos());
                let after = if timed { sample() } else { [0; 4] };
                match output {
                    Ok(bytes) => {
                        let cap = bytes.capacity();
                        let checksum = fold(&bytes);
                        let wall = start.map_or(0, |t| t.elapsed().as_nanos());
                        print_ok(&bytes, checksum, cap, api, wall, before, after, action, None);
                    }
                    Err(err) => eprintln!("error {err:?}"),
                }
            }
            "fresh4" => {
                let before = if timed { sample() } else { [0; 4] };
                let start = timed.then(Instant::now);
                let out = placed::contiguous::budget::attempt_budget(
                    input,
                    4,
                    placed::contiguous::MAX_OUTPUT,
                );
                let api = start.map_or(0, |t| t.elapsed().as_nanos());
                let after = if timed { sample() } else { [0; 4] };
                match out {
                    Some((bytes, w)) => {
                        let cap = bytes.capacity();
                        let checksum = fold(&bytes);
                        let wall = start.map_or(0, |t| t.elapsed().as_nanos());
                        print_ok(&bytes, checksum, cap, api, wall, before, after, action, Some(w));
                    }
                    None => eprintln!("error fresh4_refused"),
                }
            }
            "prefault10" | "prefault1" => {
                let workers = if mode == "prefault10" { 10 } else { 1 };
                // Allocate and fault every 4 KiB page BEFORE starting timers.
                let mut dst = vec![0x55u8; prefault_len];
                std::hint::black_box(&dst);
                let before = if timed { sample() } else { [0; 4] };
                let start = timed.then(Instant::now);
                let n = placed::contiguous::try_decode_into(input, &mut dst, workers);
                let api = start.map_or(0, |t| t.elapsed().as_nanos());
                let after = if timed { sample() } else { [0; 4] };
                match n {
                    Some(len) => {
                        let cap = dst.capacity();
                        let checksum = fold(&dst[..len]);
                        let wall = start.map_or(0, |t| t.elapsed().as_nanos());
                        print_ok(
                            &dst[..len],
                            checksum,
                            cap,
                            api,
                            wall,
                            before,
                            after,
                            action,
                            Some(workers),
                        );
                    }
                    None => eprintln!("error prefault_refused"),
                }
            }
            other => panic!("unknown mode {other}"),
        }
    }

    pub(super) fn run() {
        #[cfg(arm_fused_3491)]
        crate::configure_direct_spell_arm("fused");

        let args: Vec<_> = std::env::args().collect();
        let mode = args[1].as_str();
        let action = args[2].as_str();
        let prefault_len: usize = std::env::var("PREFAULT_LEN")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(838_800_784);
        let mut files = args[3..].iter();
        let mut body = || {
            for file in files.by_ref() {
                let input = std::fs::read(file).unwrap();
                drive(&input, mode, action, prefault_len);
            }
        };
        if mode == "service" {
            parallel::with_machine(parallel::Machine::service_target(), || {
                assert_eq!(parallel::pool_workers_here(10, Kernels::detect()), Some(9));
                body();
            });
        } else {
            body();
        }
    }
}

fn main() {
    placement_probe::run();
}
