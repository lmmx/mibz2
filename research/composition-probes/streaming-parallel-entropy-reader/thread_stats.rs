#![forbid(unsafe_code)]
//! Per-thread nanosecond `/proc/thread-self/schedstat` collector and architecture diagnostics.

use std::sync::atomic::{AtomicU64, Ordering};

/// Snapshot of `/proc/thread-self/schedstat` for the current Linux thread.
#[derive(Clone, Copy, Debug, Default)]
pub struct SchedSnap {
    pub run_ns: u64,
    pub wait_ns: u64,
    pub slices: u64,
}

impl SchedSnap {
    pub fn now() -> Self {
        let Ok(s) = std::fs::read_to_string("/proc/thread-self/schedstat") else {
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

/// Aggregated per-role nanosecond CPU, runqueue wait, and pipeline starvation telemetry.
#[derive(Default)]
pub struct RunTelemetry {
    pub main_run_ns: AtomicU64,
    pub main_wait_ns: AtomicU64,
    pub feeder_run_ns: AtomicU64,
    pub feeder_wait_ns: AtomicU64,
    pub scanner_run_ns: AtomicU64,
    pub scanner_wait_ns: AtomicU64,
    pub worker_run_ns: AtomicU64,
    pub worker_wait_ns: AtomicU64,

    pub finder_ns: AtomicU64,
    pub read_ns: AtomicU64,
    pub reconcile_ns: AtomicU64,
    pub worker_empty_wait_ns: AtomicU64,
    pub worker_cap_wait_ns: AtomicU64,
    pub scan_slot_wait_ns: AtomicU64,
    pub invert_gate_wait_ns: AtomicU64,

    pub chunks_emitted: AtomicU64,
    pub cands_dispatched: AtomicU64,
    pub cold_hits: AtomicU64,
    pub tail_carry_bytes: AtomicU64,
    pub fp_prefiltered: AtomicU64,
    pub fp_discarded: AtomicU64,
    pub fallback_blocks: AtomicU64,
    pub blocks_decoded: AtomicU64,
    pub workers_spawned: AtomicU64,
    pub scanners_spawned: AtomicU64,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct TelemetrySnapshot {
    pub main_run_ns: u64,
    pub main_wait_ns: u64,
    pub feeder_run_ns: u64,
    pub feeder_wait_ns: u64,
    pub scanner_run_ns: u64,
    pub scanner_wait_ns: u64,
    pub worker_run_ns: u64,
    pub worker_wait_ns: u64,

    pub finder_ns: u64,
    pub read_ns: u64,
    pub reconcile_ns: u64,
    pub worker_empty_wait_ns: u64,
    pub worker_cap_wait_ns: u64,
    pub scan_slot_wait_ns: u64,
    pub invert_gate_wait_ns: u64,

    pub chunks_emitted: u64,
    pub cands_dispatched: u64,
    pub cold_hits: u64,
    pub tail_carry_bytes: u64,
    pub fp_prefiltered: u64,
    pub fp_discarded: u64,
    pub fallback_blocks: u64,
    pub blocks_decoded: u64,
    pub workers_spawned: u64,
    pub scanners_spawned: u64,
}

impl RunTelemetry {
    pub fn add_feeder(&self, d: SchedSnap) {
        self.feeder_run_ns.fetch_add(d.run_ns, Ordering::Relaxed);
        self.feeder_wait_ns.fetch_add(d.wait_ns, Ordering::Relaxed);
    }

    pub fn add_scanner(&self, d: SchedSnap) {
        self.scanner_run_ns.fetch_add(d.run_ns, Ordering::Relaxed);
        self.scanner_wait_ns.fetch_add(d.wait_ns, Ordering::Relaxed);
    }

    pub fn add_worker(&self, d: SchedSnap) {
        self.worker_run_ns.fetch_add(d.run_ns, Ordering::Relaxed);
        self.worker_wait_ns.fetch_add(d.wait_ns, Ordering::Relaxed);
    }

    pub fn set_main(&self, d: SchedSnap) {
        self.main_run_ns.store(d.run_ns, Ordering::Relaxed);
        self.main_wait_ns.store(d.wait_ns, Ordering::Relaxed);
    }

    pub fn snapshot(&self) -> TelemetrySnapshot {
        TelemetrySnapshot {
            main_run_ns: self.main_run_ns.load(Ordering::Relaxed),
            main_wait_ns: self.main_wait_ns.load(Ordering::Relaxed),
            feeder_run_ns: self.feeder_run_ns.load(Ordering::Relaxed),
            feeder_wait_ns: self.feeder_wait_ns.load(Ordering::Relaxed),
            scanner_run_ns: self.scanner_run_ns.load(Ordering::Relaxed),
            scanner_wait_ns: self.scanner_wait_ns.load(Ordering::Relaxed),
            worker_run_ns: self.worker_run_ns.load(Ordering::Relaxed),
            worker_wait_ns: self.worker_wait_ns.load(Ordering::Relaxed),
            finder_ns: self.finder_ns.load(Ordering::Relaxed),
            read_ns: self.read_ns.load(Ordering::Relaxed),
            reconcile_ns: self.reconcile_ns.load(Ordering::Relaxed),
            worker_empty_wait_ns: self.worker_empty_wait_ns.load(Ordering::Relaxed),
            worker_cap_wait_ns: self.worker_cap_wait_ns.load(Ordering::Relaxed),
            scan_slot_wait_ns: self.scan_slot_wait_ns.load(Ordering::Relaxed),
            invert_gate_wait_ns: self.invert_gate_wait_ns.load(Ordering::Relaxed),
            chunks_emitted: self.chunks_emitted.load(Ordering::Relaxed),
            cands_dispatched: self.cands_dispatched.load(Ordering::Relaxed),
            cold_hits: self.cold_hits.load(Ordering::Relaxed),
            tail_carry_bytes: self.tail_carry_bytes.load(Ordering::Relaxed),
            fp_prefiltered: self.fp_prefiltered.load(Ordering::Relaxed),
            fp_discarded: self.fp_discarded.load(Ordering::Relaxed),
            fallback_blocks: self.fallback_blocks.load(Ordering::Relaxed),
            blocks_decoded: self.blocks_decoded.load(Ordering::Relaxed),
            workers_spawned: self.workers_spawned.load(Ordering::Relaxed),
            scanners_spawned: self.scanners_spawned.load(Ordering::Relaxed),
        }
    }
}
