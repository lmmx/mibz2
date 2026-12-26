//! One fresh decode by one arm of the idle-SMT question, timed.
//!
//! Usage: smt_finish INPUT.bz2 ARM [--cores N] [--verify] [--pretend-pairs]
//!        smt_finish --prespin MS
//!        smt_finish --topology
//!
//! | arm | planning threads | other threads | placement |
//! |---|---|---|---|
//! | ship | N, by `decode_parallel` at 2N threads | | the kernel's |
//! | free0, free6, free10 | N | 0, 6 or N finishers | the kernel's |
//! | pin0 | N | none | one planner to a core |
//! | shadow | N | N shadows | planners as pin0, a shadow on each one's sibling CPU |
//! | sib10 | N | N finishers | planners as pin0, a finisher on each one's sibling CPU |
//! | cores10 | N | N finishers | planners as pin0, a finisher on the same CPU as each |
//!
//! N is 10 in the registered run. `--pretend-pairs` takes neighbouring CPUs for siblings, to test the arms on a
//! machine without any; the record says so and the scorer refuses it. The threads that scan for blocks come first and are never pinned.
#[path = "bracket/mod.rs"]
mod bracket;

use mibz2::placed::contiguous::split::{decode_split, Role, Shadow};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

/// The allowed CPUs of each core, by the kernel's own list, in the order of each core's first CPU
fn cores() -> Vec<Vec<usize>> {
    let allowed = bracket::allowed();
    let mut cores: Vec<Vec<usize>> = Vec::new();
    for &c in &allowed {
        let p = format!("/sys/devices/system/cpu/cpu{c}/topology/thread_siblings_list");
        let list = std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{p}: {e}"));
        let mut cpus = Vec::new();
        for part in list.trim().split(',') {
            let (a, b) = part.split_once('-').unwrap_or((part, part));
            cpus.extend(a.parse::<usize>().unwrap()..=b.parse().unwrap());
        }
        cpus.retain(|x| allowed.contains(x));
        if !cores.contains(&cpus) {
            cores.push(cpus);
        }
    }
    cores
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    match a[0].as_str() {
        "--prespin" => return bracket::prespin(a[1].parse().unwrap()),
        "--topology" => return println!("{:?}", cores()),
        _ => {}
    }
    let data = std::fs::read(&a[0]).expect("read input");
    let arm = a[1].as_str();
    let verify = a.iter().any(|x| x == "--verify");
    let n = a
        .iter()
        .position(|x| x == "--cores")
        .map_or(10, |i| a[i + 1].parse::<usize>().unwrap());

    if arm == "ship" {
        let (s, ()) = bracket::measure(verify, || {
            (mibz2::decode_parallel(&data, 2 * n).expect("decode"), ())
        });
        println!("{{{s},\"asked\":{n}}}");
        return;
    }
    let (finish, shadows, pinned, sibling) = match arm {
        "free0" => (0, 0, false, false),
        "free6" => (6.min(n), 0, false, false),
        "free10" => (n, 0, false, false),
        "pin0" => (0, 0, true, false),
        "shadow" => (0, n, true, true),
        "sib10" => (n, 0, true, true),
        "cores10" => (n, 0, true, false),
        _ => panic!("no arm {arm}"),
    };
    let pretend = a.iter().any(|x| x == "--pretend-pairs");
    let cores = if pretend {
        let cpus = bracket::allowed();
        (0..n)
            .map(|i| vec![cpus[2 * i % cpus.len()], cpus[(2 * i + 1) % cpus.len()]])
            .collect()
    } else {
        cores()
    };
    if pinned {
        assert!(
            cores.len() >= n && cores[..n].iter().all(|c| c.len() >= 2),
            "{n} cores of two CPUs are needed: {cores:?}"
        );
    }
    let mut shadow =
        (shadows != 0).then(|| Shadow::prepare(&data, n).expect("plan the shadows' blocks"));
    let placed = AtomicUsize::new(0);
    let start = |role: Role, id: usize| {
        if pinned {
            let cpu = cores[id][usize::from(role != Role::Plan && sibling)];
            placed.fetch_add(usize::from(bracket::pin(cpu)), Relaxed);
        }
    };
    let (s, r) = bracket::measure(verify, || {
        decode_split(
            &data,
            n,
            finish,
            shadow.as_mut().map(|s| (s, shadows)),
            &start,
        )
        .expect("the split pool refused this input")
    });
    println!(
        "{{{s},\"asked\":{n},\"pretend\":{pretend},\"planners\":{},\"finishers\":{finish},\"shadows\":{shadows},\"pinned\":{},\"blocks\":{},\"finished_by_finishers\":{},\"plan_ns\":{},\"finish_ns\":{},\"shadow_ns\":{},\"shadow_blocks\":{},\"shadow_bytes\":{}}}",
        r.planners,
        placed.into_inner(),
        r.blocks,
        r.finished_by_finishers,
        r.plan_ns,
        r.finish_ns,
        r.shadow_ns,
        r.shadow_blocks,
        r.shadow_bytes,
    );
}
