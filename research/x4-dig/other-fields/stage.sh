#!/usr/bin/env bash
# stage.sh REF DIR [PATCH...]: git archive REF into DIR, add the research hook and the driver,
# then apply each python patch script (python3 PATCH DIR).
set -euo pipefail
ref=$1; dir=$2; shift 2
here=$(cd "$(dirname "$0")" && pwd)
rm -rf "$dir"; mkdir -p "$dir"
git -C "$(git -C "$here" rev-parse --show-toplevel)" archive "$ref" | tar -x -C "$dir"
cat >> "$dir/src/lib.rs" <<'RS'

/// Research hook (staged arms only, never on master): the direct whole-output attempt.
#[doc(hidden)]
pub fn research_attempt(data: &[u8], workers: usize) -> Option<Vec<u8>> {
    placed::contiguous::budget::attempt_budget(data, workers, placed::contiguous::MAX_OUTPUT)
        .map(|(v, _)| v)
}
#[doc(hidden)]
pub mod research_probe {
    pub static NS: [std::sync::atomic::AtomicU64; 8] = [const { std::sync::atomic::AtomicU64::new(0) }; 8];
    #[inline(always)]
    pub fn thread_ns() -> u64 {
        #[repr(C)] struct Ts { s: i64, ns: i64 }
        extern "C" { fn clock_gettime(c: i32, t: *mut Ts) -> i32; }
        let mut t = Ts { s: 0, ns: 0 };
        unsafe { clock_gettime(3, &mut t) };
        (t.s as u64) * 1_000_000_000 + t.ns as u64
    }
    pub fn add(i: usize, d: u64) { NS[i].fetch_add(d, std::sync::atomic::Ordering::Relaxed); }
}
#[doc(hidden)]
pub fn research_hook_reset() { for a in &research_probe::NS { a.store(0, std::sync::atomic::Ordering::Relaxed); } }
#[doc(hidden)]
pub fn research_hook_report() -> String {
    research_probe::NS.iter().enumerate().filter(|(_, a)| a.load(std::sync::atomic::Ordering::Relaxed) > 0)
        .map(|(i, a)| format!("t{i}_ms {:.1}", a.load(std::sync::atomic::Ordering::Relaxed) as f64 / 1e6)).collect::<Vec<_>>().join(" ")
}
RS
mkdir -p "$dir/examples"; cp "$here/driver.rs" "$dir/examples/x4.rs"
for p in "$@"; do python3 "$p" "$dir"; done
