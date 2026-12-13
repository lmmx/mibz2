#![forbid(unsafe_code)]
//! Steal-free nanosecond CPU & RSS measurement via Linux `/proc` (`#![forbid(unsafe_code)]`).

use std::fs;
use std::time::Instant;

/// Thread-level `/proc/thread-self/schedstat` counters in nanoseconds.
#[derive(Clone, Copy, Debug, Default)]
pub struct SchedStat {
    /// CPU time actually spent running on a CPU (ns).
    pub run_ns: u64,
    /// Time spent waiting on the OS runqueue (ns).
    pub wait_ns: u64,
    /// Number of timeslices run on this CPU.
    pub slices: u64,
}

impl SchedStat {
    pub fn thread_now() -> Self {
        Self::parse_file("/proc/thread-self/schedstat")
    }

    pub fn proc_now() -> Self {
        Self::parse_file("/proc/self/schedstat")
    }

    fn parse_file(path: &str) -> Self {
        let Ok(s) = fs::read_to_string(path) else {
            return Self::default();
        };
        let mut it = s.split_whitespace();
        let run_ns = it.next().and_then(|v| v.parse().ok()).unwrap_or(0);
        let wait_ns = it.next().and_then(|v| v.parse().ok()).unwrap_or(0);
        let slices = it.next().and_then(|v| v.parse().ok()).unwrap_or(0);
        Self {
            run_ns,
            wait_ns,
            slices,
        }
    }

    pub fn delta(self, start: Self) -> Self {
        Self {
            run_ns: self.run_ns.saturating_sub(start.run_ns),
            wait_ns: self.wait_ns.saturating_sub(start.wait_ns),
            slices: self.slices.saturating_sub(start.slices),
        }
    }
}

/// Process CPU user+sys ticks from `/proc/self/stat` in nanoseconds (100 Hz kernel ticks).
pub fn proc_cpu_ns() -> u64 {
    let Ok(s) = fs::read_to_string("/proc/self/stat") else {
        return 0;
    };
    let Some(rparen) = s.rfind(')') else {
        return 0;
    };
    let fields: Vec<&str> = s[rparen + 2..].split_whitespace().collect();
    // fields[11] = utime (field 14), fields[12] = stime (field 15)
    let utime: u64 = fields.get(11).and_then(|v| v.parse().ok()).unwrap_or(0);
    let stime: u64 = fields.get(12).and_then(|v| v.parse().ok()).unwrap_or(0);
    (utime + stime) * 10_000_000 // USER_HZ = 100 on Linux x86_64 -> 10ms/tick
}

/// Process high-water mark RSS (`VmHWM`) in KiB from `/proc/self/status`.
pub fn vm_hwm_kib() -> u64 {
    let Ok(s) = fs::read_to_string("/proc/self/status") else {
        return 0;
    };
    for line in s.lines() {
        if let Some(rest) = line.strip_prefix("VmHWM:") {
            return rest
                .split_whitespace()
                .next()
                .and_then(|v| v.parse().ok())
                .unwrap_or(0);
        }
    }
    0
}

#[derive(Clone, Copy, Debug)]
pub struct Timer {
    wall: Instant,
    proc_sched: SchedStat,
    thread_sched: SchedStat,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Elapsed {
    pub wall_ns: u64,
    pub proc_run_ns: u64,
    pub proc_wait_ns: u64,
    pub thread_run_ns: u64,
    pub thread_wait_ns: u64,
}

impl Timer {
    pub fn start() -> Self {
        Self {
            wall: Instant::now(),
            proc_sched: SchedStat::proc_now(),
            thread_sched: SchedStat::thread_now(),
        }
    }

    pub fn stop(self) -> Elapsed {
        let wall_ns = self.wall.elapsed().as_nanos() as u64;
        let ps = SchedStat::proc_now().delta(self.proc_sched);
        let ts = SchedStat::thread_now().delta(self.thread_sched);
        Elapsed {
            wall_ns,
            proc_run_ns: ps.run_ns,
            proc_wait_ns: ps.wait_ns,
            thread_run_ns: ts.run_ns,
            thread_wait_ns: ts.wait_ns,
        }
    }
}
