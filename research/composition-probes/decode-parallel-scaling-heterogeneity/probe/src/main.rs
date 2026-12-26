//! Deterministic telemetry & parity probe for direct-pool-admission-and-lifecycle (Q1).
//! Prints exact pool stats, minor faults delta, VmHWM, output length, and FNV-1a-64 hash.
//! Never reports cloud wall time as evidence.

use mibz2::placed::contiguous::decode_direct_probe;
use std::env;
use std::fs;

fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

fn minor_faults() -> u64 {
    let stat = fs::read_to_string("/proc/self/stat").unwrap_or_default();
    let after_comm = stat.rfind(')').map(|i| &stat[i + 2..]).unwrap_or("");
    let fields: Vec<&str> = after_comm.split_whitespace().collect();
    // field 7 (0-indexed after comm+state+...): minflt is overall field 10 -> index 7 after ')'
    fields.get(7).and_then(|s| s.parse().ok()).unwrap_or(0)
}

fn vm_hwm_kib() -> u64 {
    let status = fs::read_to_string("/proc/self/status").unwrap_or_default();
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("VmHWM:") {
            return rest.split_whitespace().next().and_then(|s| s.parse().ok()).unwrap_or(0);
        }
    }
    0
}

fn arm_params(arm: &str) -> (bool, bool, usize, usize) {
    match arm {
        "base" => (false, false, usize::MAX, 40),
        "m1a" => (true, false, usize::MAX, 40),
        "m1b_o16" => (false, true, 16, 128),
        "m1ab_o16" => (true, true, 16, 128),
        "m1ab_o12" => (true, true, 12, 128),
        other => panic!("unknown arm: {other}"),
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 4 {
        eprintln!("usage: dp-scaling-probe <arm> <workers> <file.bz2> [--no-hash]");
        std::process::exit(2);
    }
    let arm = &args[1];
    let workers: usize = args[2].parse().expect("workers");
    let data = fs::read(&args[3]).expect("read input");
    let no_hash = args.get(4).map(|s| s == "--no-hash").unwrap_or(false);
    let (single_scope, runt_exempt, max_open, max_lookahead) = arm_params(arm);

    let mf0 = minor_faults();
    let res = decode_direct_probe(&data, workers, single_scope, runt_exempt, max_open, max_lookahead);
    let mf1 = minor_faults();
    let hwm = vm_hwm_kib();

    let Some((out, sw, st)) = res else {
        println!("{arm}\tw={workers}\tREFUSED\tminflt={}", mf1.saturating_sub(mf0));
        return;
    };
    let hash = if no_hash { 0 } else { fnv1a64(&out) };
    println!(
        "{arm}\tw={workers}\tsw={sw}\tlen={}\thash={hash:016x}\tminflt={}\thwm_kib={hwm}\t\
         pPend={}\tpOpen={}\tpOIF={}\tpFreeO={}\tpFreeS={}\tliveO={}\tp2f={}/{}\twait={}\twake={}\tskip={}\tspawns={}",
        out.len(),
        mf1.saturating_sub(mf0),
        st[0],
        st[1],
        st[2],
        st[3],
        st[4],
        st[5],
        st[7],
        st[6],
        st[8],
        st[9],
        st[10],
        st[11],
    );
}
