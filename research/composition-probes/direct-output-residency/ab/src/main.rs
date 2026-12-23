//! `check FILE`: arm R's metadata and bytes against the shipped construction's, one worker.
//! `mutants N`: damaged inputs, every arm against the shipped route.
//! Arms: units digit the retirement arm, tens digit arm R, hundreds digit arm O's depth.
//! `dump`, `loop ARM WORKERS CALLS`: the reference bytes; bare calls for `perf stat` and peak RSS.
//! `ab FILE WORKERS ROUNDS ARMS`: paired calls of the staged direct route, each into a fresh
//! destination, the arms rotated and reversed by round. One JSON line a call: wall inside the call,
//! user and system CPU, minor faults. Every output is compared with the first arm's.
use std::sync::atomic::Ordering::Relaxed;
use std::time::Instant;

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Ru {
    ut: [i64; 2],
    st: [i64; 2],
    rest: [i64; 14],
}
extern "C" {
    fn getrusage(who: i32, r: *mut Ru) -> i32;
}
fn ru() -> (f64, f64, i64) {
    let mut r = Ru::default();
    // SAFETY: `Ru` has Linux x86-64's `struct rusage` layout (two timevals and fourteen longs).
    unsafe { getrusage(0, &mut r) };
    let s = |t: [i64; 2]| t[0] as f64 * 1e3 + t[1] as f64 / 1e3;
    (s(r.ut), s(r.st), r.rest[4])
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&a[1]).unwrap();
    if a[2] == "check" {
        let mut seen = Vec::new();
        for rank in [0, 1] {
            mibz2::retire::RANK.store(rank, Relaxed);
            *mibz2::retire::META.lock().unwrap() = Some(Vec::new());
            let out = mibz2::decode_direct(&data, 1).expect("direct route");
            seen.push((out, mibz2::retire::META.lock().unwrap().take().unwrap()));
        }
        assert!(
            seen[0].0 == seen[1].0 && seen[0].0 == mibz2::decode(&data).unwrap(),
            "bytes differ"
        );
        assert_eq!(seen[0].1.len(), seen[1].1.len());
        let same = seen[0]
            .1
            .iter()
            .zip(&seen[1].1)
            .filter(|(a, b)| a == b)
            .count();
        for work in 0..4 {
            for w in [1, 3] {
                mibz2::retire::WORK.store(work, Relaxed);
                assert!(
                    mibz2::decode_direct(&data, w).expect("direct route") == seen[0].0,
                    "arm O {work}"
                );
            }
            let used: Vec<u32> = mibz2::retire::USED
                .iter()
                .map(|u| u.swap(0, Relaxed))
                .collect();
            println!("arm O depth {work}: exact, run blocks by depth used {used:?}");
        }
        println!("captured blocks {}, metadata equal {same}", seen[0].1.len());
        assert_eq!(same, seen[0].1.len());
        return;
    }
    let set = |arm: u32| {
        mibz2::retire::ARM.store(arm % 10, Relaxed);
        mibz2::retire::RANK.store(arm / 10 % 10, Relaxed);
        mibz2::retire::WORK.store(arm / 100, Relaxed);
    };
    if a[2] == "dump" {
        // the reference every timed call is compared with, for the caller to check against libbzip2
        use std::io::Write;
        std::io::stdout()
            .write_all(&mibz2::decode_parallel(&data, 4).unwrap())
            .unwrap();
        return;
    }
    if a[2] == "loop" {
        // `loop ARM WORKERS CALLS`: calls only, for `perf stat` and peak memory around the process
        set(a[3].parse().unwrap());
        for _ in 0..a[5].parse::<u32>().unwrap() {
            std::hint::black_box(mibz2::decode_direct(&data, a[4].parse().unwrap()).unwrap());
        }
        let hwm = std::fs::read_to_string("/proc/self/status").unwrap();
        let hwm = hwm.lines().find(|l| l.starts_with("VmHWM")).unwrap();
        eprintln!(
            "{{\"arm\":{},\"hwm_kb\":{}}}",
            a[3],
            hwm.split_whitespace().nth(1).unwrap()
        );
        return;
    }
    if a[2] == "mutants" {
        // One damaged byte or a cut end a case. Every arm must accept or refuse exactly as the
        // shipped direct route does (a refusal goes to production's decoder and its exact error).
        let (mut x, mut taken) = (0x2545_f491_4f6c_dd1du64, 0);
        let cases: u32 = a[3].parse().unwrap();
        for case in 0..cases {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            let mut bad = data.clone();
            let at = 4 + x as usize % (bad.len() - 4);
            if case % 8 == 7 {
                bad.truncate(at);
            } else {
                bad[at] ^= 1 << (case % 8);
            }
            let mut want = None;
            for arm in [0, 10, 110, 210, 310] {
                mibz2::retire::RANK.store(arm / 10 % 10, Relaxed);
                mibz2::retire::WORK.store(arm / 100, Relaxed);
                let got = mibz2::decode_direct(&bad, 2);
                match &want {
                    None => want = Some(got),
                    Some(w) => assert!(*w == got, "case {case}, arm {arm}"),
                }
            }
            taken += u32::from(want.unwrap().is_some());
        }
        println!("mutants {cases}: every arm agrees with the shipped route ({taken} accepted)");
        return;
    }
    let workers: usize = a[2].parse().unwrap();
    let rounds: usize = a[3].parse().unwrap();
    let arms: Vec<u32> = a[4].split(',').map(|x| x.parse().unwrap()).collect();
    let want = mibz2::decode_parallel(&data, 4).unwrap();
    let name = std::path::Path::new(&a[1])
        .file_stem()
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    for r in 0..=rounds {
        let mut order = arms.clone();
        order.rotate_left(r % arms.len());
        if r / arms.len() % 2 == 1 {
            order.reverse();
        }
        for &arm in &order {
            set(arm);
            std::thread::sleep(std::time::Duration::from_millis(20));
            let (u0, s0, f0) = ru();
            let t = Instant::now();
            let out = mibz2::decode_direct(&data, workers).expect("direct route");
            let ms = t.elapsed().as_secs_f64() * 1e3;
            let (u1, s1, f1) = ru();
            assert!(out == want, "arm {arm}: output differs");
            if r > 0 {
                println!("{{\"corpus\":\"{name}\",\"workers\":{workers},\"round\":{r},\"arm\":{arm},\"ms\":{ms:.3},\"user\":{:.1},\"sys\":{:.1},\"faults\":{}}}", u1 - u0, s1 - s0, f1 - f0);
            }
        }
    }
}
