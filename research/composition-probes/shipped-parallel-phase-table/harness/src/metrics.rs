#![forbid(unsafe_code)]
#![allow(dead_code)]

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::Mutex;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RouteKind {
    OpenOutright,
    OpenDenseNoPrescan,
    OpenDensePrescan,
    FallbackSegCapPrescan,
    FallbackSegPass1Abort,
    FallbackSegRunsDirect,
    FallbackSegColumn,
    LazyCells,
    FallbackSegLazyFloor,
    FallbackSegLazyBudget,
    EagerCells,
    FallbackSegEagerFloor,
    FallbackSegEagerBudget,
}

impl RouteKind {
    pub fn as_str(self) -> &'static str {
        match self {
            RouteKind::OpenOutright => "open_outright",
            RouteKind::OpenDenseNoPrescan => "open_dense_noprescan",
            RouteKind::OpenDensePrescan => "open_dense_prescan",
            RouteKind::FallbackSegCapPrescan => "fallback_seg_cap_prescan",
            RouteKind::FallbackSegPass1Abort => "fallback_seg_pass1_abort",
            RouteKind::FallbackSegRunsDirect => "fallback_seg_runs_direct",
            RouteKind::FallbackSegColumn => "fallback_seg_column",
            RouteKind::LazyCells => "lazy_cells",
            RouteKind::FallbackSegLazyFloor => "fallback_seg_lazy_floor",
            RouteKind::FallbackSegLazyBudget => "fallback_seg_lazy_budget",
            RouteKind::EagerCells => "eager_cells",
            RouteKind::FallbackSegEagerFloor => "fallback_seg_eager_floor",
            RouteKind::FallbackSegEagerBudget => "fallback_seg_eager_budget",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct BlockRec {
    pub route: RouteKind,
    pub n_rows: usize,
    pub n_records: usize,
    pub slot_prep_ns: u64,
    pub induction_ns: u64,
    pub wire_ns: u64,
    pub emission_ns: u64,
    pub failed_attempt_ns: u64,
    pub fallback_invert_ns: u64,
}

struct WorkerBucket {
    name: String,
    recs: Vec<BlockRec>,
}

impl Drop for WorkerBucket {
    fn drop(&mut self) {
        if !self.recs.is_empty() {
            let recs = std::mem::take(&mut self.recs);
            let name = std::mem::take(&mut self.name);
            COLLECTED.lock().unwrap().push((name, recs));
        }
    }
}

static COLLECTED: Mutex<Vec<(String, Vec<BlockRec>)>> = Mutex::new(Vec::new());

thread_local! {
    static LOCAL: RefCell<WorkerBucket> = RefCell::new(WorkerBucket {
        name: std::thread::current().name().unwrap_or("main").to_string(),
        recs: Vec::new(),
    });
}

#[inline]
pub fn record_block(rec: BlockRec) {
    LOCAL.with(|b| b.borrow_mut().recs.push(rec));
}

pub fn reset() {
    COLLECTED.lock().unwrap().clear();
    LOCAL.with(|b| b.borrow_mut().recs.clear());
}

pub fn take_blocks() -> BTreeMap<String, Vec<BlockRec>> {
    LOCAL.with(|b| {
        let mut bm = b.borrow_mut();
        if !bm.recs.is_empty() {
            let recs = std::mem::take(&mut bm.recs);
            COLLECTED.lock().unwrap().push((bm.name.clone(), recs));
        }
    });
    let mut map: BTreeMap<String, Vec<BlockRec>> = BTreeMap::new();
    for (name, recs) in COLLECTED.lock().unwrap().drain(..) {
        map.entry(name).or_default().extend(recs);
    }
    map
}

#[derive(Default, Clone, Debug)]
pub struct RouteSummary {
    pub blocks: u64,
    pub n_rows: u64,
    pub decoded_bytes: u64,
    pub slot_prep_ns: u64,
    pub induction_ns: u64,
    pub wire_ns: u64,
    pub emission_ns: u64,
    pub failed_attempt_ns: u64,
    pub fallback_invert_ns: u64,
}

#[cfg(feature = "profile")]
pub struct ProfileReport {
    pub worker_threads_observed: usize,
    pub total_blocks: u64,
    pub total_decoded_bytes: u64,
    pub wall_trace_ns: u64,
    // Serial scanner
    pub scan_huffman_ns: u64,
    pub scan_send_ns: u64,
    pub scan_wait_slot_ns: u64,
    pub scan_wait_input_ns: u64,
    pub scan_cpu_ns: u64,
    pub scan_run_ns: u64,
    pub scan_sched_wait_ns: u64,
    pub first_issue_ns: u64,
    pub last_issue_ns: u64,
    pub tail_after_last_issue_ns: u64,
    // Workers (summed across all worker threads)
    pub worker_wait_job_ns: u64,
    pub worker_starve_before_last_issue_ns: u64,
    pub worker_starve_while_scanner_scanning_ns: u64,
    pub worker_starve_while_scanner_waiting_ns: u64,
    pub worker_run_formation_ns: u64,
    pub worker_invert_total_ns: u64,
    pub worker_slot_prep_ns: u64,
    pub worker_induction_ns: u64,
    pub worker_wire_ns: u64,
    pub worker_emission_ns: u64,
    pub worker_failed_attempt_ns: u64,
    pub worker_fallback_invert_ns: u64,
    pub worker_rle1_crc_ns: u64,
    pub worker_ready_publish_ns: u64,
    pub worker_cpu_ns: u64,
    pub worker_run_ns: u64,
    pub worker_sched_wait_ns: u64,
    pub active_workers_mean: f64,
    pub active_workers_hist: Vec<f64>,
    pub median_issue_to_take_ns: u64,
    pub median_take_to_ready_ns: u64,
    pub median_ready_to_read_ns: u64,
    // Reader
    pub reader_wait_ns: u64,
    pub reader_consume_ns: u64,
    // Route breakdown
    pub routes: BTreeMap<&'static str, RouteSummary>,
    // Cross-check
    pub matched_blocks: u64,
    pub unmatched_blocks: u64,
}

#[cfg(feature = "profile")]
fn interval_overlap(a: &[(u64, u64)], b: &[(u64, u64)]) -> u64 {
    let (mut i, mut j, mut total) = (0usize, 0usize, 0u64);
    while i < a.len() && j < b.len() {
        let s = a[i].0.max(b[j].0);
        let e = a[i].1.min(b[j].1);
        if e > s {
            total += e - s;
        }
        if a[i].1 < b[j].1 {
            i += 1;
        } else {
            j += 1;
        }
    }
    total
}

#[cfg(feature = "profile")]
fn median_u64(v: &mut [u64]) -> u64 {
    if v.is_empty() {
        return 0;
    }
    v.sort_unstable();
    let mid = v.len() / 2;
    if v.len() % 2 == 1 {
        v[mid]
    } else {
        (v[mid - 1] + v[mid]) / 2
    }
}

#[cfg(feature = "profile")]
pub fn analyze_profile(
    traces: Vec<mibz2::trace::ThreadTrace>,
    blocks_by_thread: BTreeMap<String, Vec<BlockRec>>,
    wall_ns: u64,
) -> ProfileReport {
    use mibz2::trace::{Kind, UNREAD};

    let mut scan_huffman_ns = 0u64;
    let mut scan_send_ns = 0u64;
    let mut scan_wait_slot_ns = 0u64;
    let mut scan_wait_input_ns = 0u64;
    let mut scan_cpu_ns = 0u64;
    let mut scan_run_ns = 0u64;
    let mut scan_sched_wait_ns = 0u64;
    let mut first_issue_ns = u64::MAX;
    let mut last_issue_ns = 0u64;
    let mut scan_active_intervals: Vec<(u64, u64)> = Vec::new();
    let mut scan_wait_intervals: Vec<(u64, u64)> = Vec::new();
    let mut issued_at: BTreeMap<u64, u64> = BTreeMap::new();
    let mut taken_job_at: BTreeMap<u64, u64> = BTreeMap::new();
    let mut ready_at: BTreeMap<u64, u64> = BTreeMap::new();
    let mut read_at: BTreeMap<u64, u64> = BTreeMap::new();

    let mut worker_threads_observed = 0usize;
    let mut worker_wait_job_ns = 0u64;
    let mut worker_wait_intervals: Vec<(u64, u64)> = Vec::new();
    let mut worker_active_events: Vec<(u64, i32)> = Vec::new();
    let mut worker_run_formation_ns = 0u64;
    let mut worker_invert_total_ns = 0u64;
    let mut worker_rle1_crc_ns = 0u64;
    let mut worker_ready_publish_ns = 0u64;
    let mut worker_cpu_ns = 0u64;
    let mut worker_run_ns = 0u64;
    let mut worker_sched_wait_ns = 0u64;

    let mut reader_wait_ns = 0u64;
    let mut reader_consume_ns = 0u64;

    let mut routes: BTreeMap<&'static str, RouteSummary> = BTreeMap::new();
    let mut matched_blocks = 0u64;
    let mut unmatched_blocks = 0u64;
    let mut total_blocks = 0u64;
    let mut total_decoded_bytes = 0u64;

    let mut min_ns = u64::MAX;
    let mut max_ns = 0u64;
    for t in &traces {
        for m in &t.marks {
            min_ns = min_ns.min(m.ns);
            max_ns = max_ns.max(m.ns);
        }
    }
    let wall_trace_ns = if max_ns >= min_ns && min_ns != u64::MAX {
        max_ns - min_ns
    } else {
        wall_ns
    };

    for t in traces {
        if t.name == "mibz2-scan" {
            let mut slot_wait_start: Option<u64> = None;
            let mut input_wait_start: Option<u64> = None;
            let mut scan_seg_start: Option<u64> = None;
            let mut issued_start: Option<u64> = None;
            let mut start_cpu: Option<(u64, u64, u64)> = None;
            for m in &t.marks {
                match m.kind {
                    Kind::ThreadStart => {
                        if m.cpu_ns != UNREAD {
                            start_cpu = Some((m.cpu_ns, m.run_ns, m.wait_ns));
                        }
                    }
                    Kind::ThreadEnd => {
                        if let (Some((c0, r0, w0)), true) = (start_cpu, m.cpu_ns != UNREAD) {
                            scan_cpu_ns = m.cpu_ns.saturating_sub(c0);
                            if m.run_ns != UNREAD && r0 != UNREAD {
                                scan_run_ns = m.run_ns.saturating_sub(r0);
                            }
                            if m.wait_ns != UNREAD && w0 != UNREAD {
                                scan_sched_wait_ns = m.wait_ns.saturating_sub(w0);
                            }
                        }
                    }
                    Kind::SlotWait => {
                        slot_wait_start = Some(m.ns);
                    }
                    Kind::SlotGot => {
                        if let Some(s) = slot_wait_start.take() {
                            let d = m.ns.saturating_sub(s);
                            scan_wait_slot_ns += d;
                            if d > 0 {
                                scan_wait_intervals.push((s, m.ns));
                            }
                        }
                        scan_seg_start = Some(m.ns);
                    }
                    Kind::InputWait => {
                        if let Some(s) = scan_seg_start.take() {
                            let d = m.ns.saturating_sub(s);
                            scan_huffman_ns += d;
                            if d > 0 {
                                scan_active_intervals.push((s, m.ns));
                            }
                        }
                        input_wait_start = Some(m.ns);
                    }
                    Kind::InputGot | Kind::InputEnd => {
                        if let Some(s) = input_wait_start.take() {
                            let d = m.ns.saturating_sub(s);
                            scan_wait_input_ns += d;
                            if d > 0 {
                                scan_wait_intervals.push((s, m.ns));
                            }
                        }
                        scan_seg_start = Some(m.ns);
                    }
                    Kind::Issued => {
                        if let Some(s) = scan_seg_start.take() {
                            let d = m.ns.saturating_sub(s);
                            scan_huffman_ns += d;
                            if d > 0 {
                                scan_active_intervals.push((s, m.ns));
                            }
                        }
                        first_issue_ns = first_issue_ns.min(m.ns);
                        last_issue_ns = last_issue_ns.max(m.ns);
                        issued_at.insert(m.place, m.ns);
                        issued_start = Some(m.ns);
                    }
                    Kind::Enqueued => {
                        if let Some(s) = issued_start.take() {
                            let d = m.ns.saturating_sub(s);
                            scan_send_ns += d;
                            if d > 0 {
                                scan_active_intervals.push((s, m.ns));
                            }
                        }
                    }
                    _ => {}
                }
            }
        } else if t.name.starts_with("mibz2-") {
            worker_threads_observed += 1;
            let mut job_wait_start: Option<u64> = None;
            let mut decode_start: Option<u64> = None;
            let mut invert_start: Option<(u64, u64)> = None;
            let mut invert_end: Option<u64> = None;
            let mut decode_end: Option<u64> = None;
            let mut start_cpu: Option<(u64, u64, u64)> = None;
            // Collect per-block `(n_rows, decoded_bytes)` in exact execution order on this worker.
            let mut inv_blocks: Vec<(u64, u64)> = Vec::new();
            let mut cur_inv_rows: Option<u64> = None;
            for m in &t.marks {
                match m.kind {
                    Kind::ThreadStart => {
                        if m.cpu_ns != UNREAD {
                            start_cpu = Some((m.cpu_ns, m.run_ns, m.wait_ns));
                        }
                    }
                    Kind::ThreadEnd => {
                        if let (Some((c0, r0, w0)), true) = (start_cpu, m.cpu_ns != UNREAD) {
                            worker_cpu_ns += m.cpu_ns.saturating_sub(c0);
                            if m.run_ns != UNREAD && r0 != UNREAD {
                                worker_run_ns += m.run_ns.saturating_sub(r0);
                            }
                            if m.wait_ns != UNREAD && w0 != UNREAD {
                                worker_sched_wait_ns += m.wait_ns.saturating_sub(w0);
                            }
                        }
                    }
                    Kind::JobLock => {
                        job_wait_start = Some(m.ns);
                    }
                    Kind::JobGot => {
                        if let Some(s) = job_wait_start.take() {
                            let d = m.ns.saturating_sub(s);
                            worker_wait_job_ns += d;
                            if d > 0 {
                                worker_wait_intervals.push((s, m.ns));
                            }
                        }
                        taken_job_at.insert(m.place, m.ns);
                    }
                    Kind::DecodeStart => {
                        decode_start = Some(m.ns);
                        worker_active_events.push((m.ns, 1));
                        cur_inv_rows = None;
                        invert_end = None;
                    }
                    Kind::InvertStart => {
                        if let Some(ds) = decode_start {
                            worker_run_formation_ns += m.ns.saturating_sub(ds);
                        }
                        invert_start = Some((m.ns, m.len));
                        cur_inv_rows = Some(m.len);
                    }
                    Kind::InvertEnd => {
                        if let Some((is, _)) = invert_start.take() {
                            worker_invert_total_ns += m.ns.saturating_sub(is);
                        }
                        invert_end = Some(m.ns);
                    }
                    Kind::DecodeEnd => {
                        if let Some(ie) = invert_end.take() {
                            worker_rle1_crc_ns += m.ns.saturating_sub(ie);
                        } else if let Some(ds) = decode_start {
                            // Block with zero rows / skipped invert (if any).
                            worker_rle1_crc_ns += m.ns.saturating_sub(ds);
                        }
                        worker_active_events.push((m.ns, -1));
                        decode_start = None;
                        decode_end = Some(m.ns);
                        let dec_bytes = if m.len != UNREAD { m.len } else { 0 };
                        total_blocks += 1;
                        total_decoded_bytes += dec_bytes;
                        if let Some(rows) = cur_inv_rows.take() {
                            inv_blocks.push((rows, dec_bytes));
                        }
                    }
                    Kind::Ready => {
                        if let Some(de) = decode_end.take() {
                            worker_ready_publish_ns += m.ns.saturating_sub(de);
                        }
                        ready_at.insert(m.place, m.ns);
                    }
                    _ => {}
                }
            }
            if let Some(recs) = blocks_by_thread.get(&t.name) {
                if recs.len() == inv_blocks.len() {
                    for (rec, &(rows, dec_bytes)) in recs.iter().zip(inv_blocks.iter()) {
                        let e = routes.entry(rec.route.as_str()).or_default();
                        e.blocks += 1;
                        e.n_rows += rec.n_rows as u64;
                        e.decoded_bytes += dec_bytes;
                        e.slot_prep_ns += rec.slot_prep_ns;
                        e.induction_ns += rec.induction_ns;
                        e.wire_ns += rec.wire_ns;
                        e.emission_ns += rec.emission_ns;
                        e.failed_attempt_ns += rec.failed_attempt_ns;
                        e.fallback_invert_ns += rec.fallback_invert_ns;
                        if rows == rec.n_rows as u64 {
                            matched_blocks += 1;
                        } else {
                            unmatched_blocks += 1;
                        }
                    }
                } else {
                    // Fallback aggregation if a block skipped invert_runs or counts differed.
                    for rec in recs {
                        let e = routes.entry(rec.route.as_str()).or_default();
                        e.blocks += 1;
                        e.n_rows += rec.n_rows as u64;
                        e.decoded_bytes += rec.n_rows as u64;
                        e.slot_prep_ns += rec.slot_prep_ns;
                        e.induction_ns += rec.induction_ns;
                        e.wire_ns += rec.wire_ns;
                        e.emission_ns += rec.emission_ns;
                        e.failed_attempt_ns += rec.failed_attempt_ns;
                        e.fallback_invert_ns += rec.fallback_invert_ns;
                        unmatched_blocks += 1;
                    }
                }
            }
        } else {
            // Calling/reader thread.
            let mut wait_start: Option<u64> = None;
            let mut first_r = u64::MAX;
            let mut last_r = 0u64;
            for m in &t.marks {
                first_r = first_r.min(m.ns);
                last_r = last_r.max(m.ns);
                match m.kind {
                    Kind::ReadWait => {
                        wait_start = Some(m.ns);
                    }
                    Kind::Taken => {
                        if let Some(s) = wait_start.take() {
                            reader_wait_ns += m.ns.saturating_sub(s);
                        }
                        read_at.insert(m.place, m.ns);
                    }
                    _ => {}
                }
            }
            if last_r > first_r && first_r != u64::MAX {
                reader_consume_ns = (last_r - first_r).saturating_sub(reader_wait_ns);
            }
        }
    }

    // Worker starvation before last issue, split into while scanner scanning vs waiting.
    scan_active_intervals.sort_unstable();
    scan_wait_intervals.sort_unstable();
    let mut worker_starve_before_last_issue_ns = 0u64;
    let mut worker_starve_while_scanner_scanning_ns = 0u64;
    let mut worker_starve_while_scanner_waiting_ns = 0u64;
    if last_issue_ns > 0 {
        for &(s, e) in &worker_wait_intervals {
            let cs = s.min(last_issue_ns);
            let ce = e.min(last_issue_ns);
            if ce > cs {
                worker_starve_before_last_issue_ns += ce - cs;
                worker_starve_while_scanner_scanning_ns +=
                    interval_overlap(&[(cs, ce)], &scan_active_intervals);
                worker_starve_while_scanner_waiting_ns +=
                    interval_overlap(&[(cs, ce)], &scan_wait_intervals);
            }
        }
    }

    // Active worker occupancy over [first_issue_ns, max_ns].
    worker_active_events.sort_unstable_by_key(|&(t, d)| (t, -d));
    let w_cap = worker_threads_observed.max(1);
    let mut hist_ns = vec![0u64; w_cap + 1];
    let mut cur_active = 0i32;
    let mut prev_t = if first_issue_ns != u64::MAX {
        first_issue_ns
    } else {
        min_ns
    };
    let span_end = max_ns.max(prev_t);
    for (t, delta) in worker_active_events {
        let ct = t.clamp(prev_t, span_end);
        let dt = ct.saturating_sub(prev_t);
        if dt > 0 {
            let idx = (cur_active.max(0) as usize).min(w_cap);
            hist_ns[idx] += dt;
        }
        cur_active += delta;
        prev_t = ct;
    }
    if span_end > prev_t {
        let idx = (cur_active.max(0) as usize).min(w_cap);
        hist_ns[idx] += span_end - prev_t;
    }
    let span_ns = span_end.saturating_sub(if first_issue_ns != u64::MAX {
        first_issue_ns
    } else {
        min_ns
    });
    let mut active_workers_hist = vec![0.0f64; w_cap + 1];
    let mut active_workers_mean = 0.0f64;
    if span_ns > 0 {
        for (k, &ns) in hist_ns.iter().enumerate() {
            let share = ns as f64 / span_ns as f64;
            active_workers_hist[k] = share;
            active_workers_mean += (k as f64) * share;
        }
    }

    let mut issue_to_take = Vec::new();
    let mut take_to_ready = Vec::new();
    let mut ready_to_read = Vec::new();
    for (&place, &iss) in &issued_at {
        if let Some(&tak) = taken_job_at.get(&place) {
            issue_to_take.push(tak.saturating_sub(iss));
            if let Some(&rdy) = ready_at.get(&place) {
                take_to_ready.push(rdy.saturating_sub(tak));
                if let Some(&rd) = read_at.get(&place) {
                    ready_to_read.push(rd.saturating_sub(rdy));
                }
            }
        }
    }

    let mut worker_slot_prep_ns = 0u64;
    let mut worker_induction_ns = 0u64;
    let mut worker_wire_ns = 0u64;
    let mut worker_emission_ns = 0u64;
    let mut worker_failed_attempt_ns = 0u64;
    let mut worker_fallback_invert_ns = 0u64;
    for r in routes.values() {
        worker_slot_prep_ns += r.slot_prep_ns;
        worker_induction_ns += r.induction_ns;
        worker_wire_ns += r.wire_ns;
        worker_emission_ns += r.emission_ns;
        worker_failed_attempt_ns += r.failed_attempt_ns;
        worker_fallback_invert_ns += r.fallback_invert_ns;
    }

    let rel_first_issue = if first_issue_ns != u64::MAX && first_issue_ns >= min_ns {
        first_issue_ns - min_ns
    } else {
        0
    };
    let rel_last_issue = if last_issue_ns >= min_ns && min_ns != u64::MAX {
        last_issue_ns - min_ns
    } else {
        0
    };
    let tail_after_last_issue_ns = wall_trace_ns.saturating_sub(rel_last_issue);

    ProfileReport {
        worker_threads_observed,
        total_blocks,
        total_decoded_bytes,
        wall_trace_ns,
        scan_huffman_ns,
        scan_send_ns,
        scan_wait_slot_ns,
        scan_wait_input_ns,
        scan_cpu_ns,
        scan_run_ns,
        scan_sched_wait_ns,
        first_issue_ns: rel_first_issue,
        last_issue_ns: rel_last_issue,
        tail_after_last_issue_ns,
        worker_wait_job_ns,
        worker_starve_before_last_issue_ns,
        worker_starve_while_scanner_scanning_ns,
        worker_starve_while_scanner_waiting_ns,
        worker_run_formation_ns,
        worker_invert_total_ns,
        worker_slot_prep_ns,
        worker_induction_ns,
        worker_wire_ns,
        worker_emission_ns,
        worker_failed_attempt_ns,
        worker_fallback_invert_ns,
        worker_rle1_crc_ns,
        worker_ready_publish_ns,
        worker_cpu_ns,
        worker_run_ns,
        worker_sched_wait_ns,
        active_workers_mean,
        active_workers_hist,
        median_issue_to_take_ns: median_u64(&mut issue_to_take),
        median_take_to_ready_ns: median_u64(&mut take_to_ready),
        median_ready_to_read_ns: median_u64(&mut ready_to_read),
        reader_wait_ns,
        reader_consume_ns,
        routes,
        matched_blocks,
        unmatched_blocks,
    }
}
