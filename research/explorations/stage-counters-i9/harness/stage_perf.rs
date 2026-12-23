//! Research diagnostic only (injected into a throwaway v0.5.33 worktree behind the
//! `stage-counters` feature): per-thread, multi-PMU `perf_event_open` stage counters.
//!
//! Zero external crate dependencies. Driven by the TSV plan generated at runtime by
//! `discover_pmu.py` (`MIBZ2_STAGE_PLAN`, `MIBZ2_STAGE_PASS`). Never inspects CPU model
//! names; opens one `PERF_FORMAT_GROUP` per advertised CPU PMU (e.g. `cpu_core` and
//! `cpu_atom` on hybrid parts, or `cpu` on homogeneous parts) and records `sched_getcpu()`
//! mapped to each PMU's CPU mask so core-type attribution is exact per stage.
//!
//! Accounting invariant: counters run continuously on each thread from `ThreadGuard` entry
//! to exit; every stage transition takes a single snapshot `now`, credits `now - prev` to
//! the stage being left, and sets `prev = now`. Thus `sum_stages(delta) == total_delta`
//! with zero unattributed gaps between stages.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

/// Maximum events in a single `perf_event_open` group.
pub const MAX_EVENTS: usize = 8;
/// Maximum simultaneous core PMUs (e.g. `cpu_core` + `cpu_atom` = 2).
pub const MAX_PMUS: usize = 4;

/// Pipeline stages matching `examples/phases.rs` and Neon round 2's Cachegrind split.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Stage {
    Other = 0,
    MagicScan = 1,
    HuffmanScan = 2,
    MtfRle2 = 3,
    Pass1 = 4,
    Induction = 5,
    Wiring = 6,
    ChaseOrWalk = 7,
    FallbackBwt = 8,
    Spelling = 9,
    SpellSettle = 10,
    Rle1 = 11,
    Crc = 12,
}

pub const NUM_STAGES: usize = 13;

pub const STAGE_NAMES: [&str; NUM_STAGES] = [
    "other_overhead",
    "magic_scan",
    "huffman_scan",
    "mtf_rle2",
    "pass1",
    "induction",
    "wiring",
    "chase_or_walk",
    "fallback_bwt",
    "spelling",
    "spell_settle",
    "rle1",
    "crc",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Role {
    Main = 0,
    Scanner = 1,
    Worker = 2,
    Feeder = 3,
    Reader = 4,
}

pub const NUM_ROLES: usize = 5;

pub const ROLE_NAMES: [&str; NUM_ROLES] = ["main", "scanner", "worker", "feeder", "reader"];

#[derive(Clone, Debug)]
struct EventSpec {
    label: String,
    ev_type: u32,
    config: u64,
    config1: u64,
    scale: f64,
}

#[derive(Clone, Debug)]
struct PmuSpec {
    name: String,
    cpus: Vec<usize>,
    events: Vec<EventSpec>,
}

#[derive(Clone, Debug)]
struct Plan {
    pass_name: String,
    pmus: Vec<PmuSpec>,
    /// Map CPU id -> index in `pmus` (or `None` if unknown).
    cpu_to_pmu: Vec<Option<usize>>,
}

static PLAN: OnceLock<Option<Plan>> = OnceLock::new();

fn load_plan() -> Option<&'static Plan> {
    PLAN.get_or_init(|| {
        let plan_path = std::env::var("MIBZ2_STAGE_PLAN").ok()?;
        let pass_name = std::env::var("MIBZ2_STAGE_PASS").unwrap_or_else(|_| "wall".into());
        if plan_path.is_empty() {
            return None;
        }
        let text = std::fs::read_to_string(&plan_path).ok()?;
        let mut pmu_order: Vec<String> = Vec::new();
        let mut pmu_cpus: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        let mut pmu_events: BTreeMap<String, Vec<EventSpec>> = BTreeMap::new();
        let mut max_cpu = 0usize;

        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let f: Vec<&str> = line.split('\t').collect();
            match f.as_slice() {
                ["PMU", name, _ty, cpus_csv] => {
                    if !pmu_cpus.contains_key(*name) && pmu_order.len() < MAX_PMUS {
                        pmu_order.push((*name).to_string());
                    }
                    let mut cpus = Vec::new();
                    for tok in cpus_csv.split(',') {
                        if let Ok(c) = tok.trim().parse::<usize>() {
                            max_cpu = max_cpu.max(c);
                            cpus.push(c);
                        }
                    }
                    pmu_cpus.insert((*name).to_string(), cpus);
                }
                ["EVENT", p_name, pmu_name, label, ty_s, cfg_s, cfg1_s, scale_s]
                    if *p_name == pass_name =>
                {
                    let ev_type = ty_s.parse::<u32>().ok()?;
                    let config = cfg_s.parse::<u64>().ok()?;
                    let config1 = cfg1_s.parse::<u64>().ok()?;
                    let scale = scale_s.parse::<f64>().unwrap_or(1.0);
                    let list = pmu_events.entry((*pmu_name).to_string()).or_default();
                    if list.len() < MAX_EVENTS {
                        list.push(EventSpec {
                            label: (*label).to_string(),
                            ev_type,
                            config,
                            config1,
                            scale,
                        });
                    }
                }
                _ => {}
            }
        }

        let mut pmus = Vec::new();
        for name in pmu_order {
            let cpus = pmu_cpus.remove(&name).unwrap_or_default();
            let events = pmu_events.remove(&name).unwrap_or_default();
            pmus.push(PmuSpec { name, cpus, events });
        }
        let mut cpu_to_pmu = vec![None; max_cpu + 1];
        for (idx, pmu) in pmus.iter().enumerate() {
            for &c in &pmu.cpus {
                if c < cpu_to_pmu.len() {
                    cpu_to_pmu[c] = Some(idx);
                }
            }
        }
        Some(Plan {
            pass_name,
            pmus,
            cpu_to_pmu,
        })
    })
    .as_ref()
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
const SYS_PERF_EVENT_OPEN: Option<i64> = Some(298);
#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
const SYS_PERF_EVENT_OPEN: Option<i64> = Some(241);
#[cfg(not(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
)))]
const SYS_PERF_EVENT_OPEN: Option<i64> = None;

extern "C" {
    fn syscall(num: std::ffi::c_long, ...) -> std::ffi::c_long;
    fn ioctl(fd: std::ffi::c_int, request: std::ffi::c_ulong, ...) -> std::ffi::c_int;
    fn read(fd: std::ffi::c_int, buf: *mut std::ffi::c_void, n: usize) -> isize;
    fn close(fd: std::ffi::c_int) -> std::ffi::c_int;
    fn sched_getcpu() -> std::ffi::c_int;
}

const IOC_ENABLE: u64 = 0x2400;
const IOC_DISABLE: u64 = 0x2401;
const FLAG_GROUP: u64 = 1;
const READ_FORMAT: u64 = 1 | 2 | 8; // TOTAL_TIME_ENABLED | TOTAL_TIME_RUNNING | GROUP

fn errno() -> i32 {
    std::io::Error::last_os_error().raw_os_error().unwrap_or(0)
}

fn current_cpu() -> Option<usize> {
    // SAFETY: sched_getcpu takes no arguments and returns current CPU or -1.
    let c = unsafe { sched_getcpu() };
    if c >= 0 {
        Some(c as usize)
    } else {
        None
    }
}

fn open_event(ev: &EventSpec, group: i32) -> Result<i32, String> {
    let Some(nr) = SYS_PERF_EVENT_OPEN else {
        return Err("perf_event_open unavailable on this target".into());
    };
    // struct perf_event_attr (64 bytes, PERF_ATTR_SIZE_VER0):
    // attr[0]: type (u32) | size (u32 << 32)
    // attr[1]: config
    // attr[4]: read_format
    // attr[5]: flags (bit 0 disabled on leader, bit 6 exclude_hv)
    // attr[7]: config1
    let mut attr = [0u64; 8];
    attr[0] = (ev.ev_type as u64) | (64u64 << 32);
    attr[1] = ev.config;
    attr[4] = READ_FORMAT;
    attr[5] = if group < 0 { 1 } else { 0 } | (1 << 6);
    attr[7] = ev.config1;
    // SAFETY: valid 64-byte perf_event_attr, pid=0 (calling thread), cpu=-1 (any),
    // group leader or -1, PERF_FLAG_FD_CLOEXEC (8).
    let fd = unsafe {
        syscall(
            nr as std::ffi::c_long,
            attr.as_ptr(),
            0i64,
            -1i64,
            group as i64,
            8u64,
        )
    };
    if fd < 0 {
        Err(format!(
            "perf_event_open {} (type={} cfg={:#x}): errno {}",
            ev.label,
            ev.ev_type,
            ev.config,
            errno()
        ))
    } else {
        Ok(fd as i32)
    }
}

#[derive(Clone, Copy, Default)]
struct GroupSnap {
    enabled: u64,
    running: u64,
    v: [u64; MAX_EVENTS],
}

struct Group {
    fds: Vec<i32>,
}

impl Group {
    fn open(events: &[EventSpec]) -> Result<Self, String> {
        let mut g = Group { fds: Vec::new() };
        for ev in events {
            let leader = g.fds.first().copied().unwrap_or(-1);
            g.fds.push(open_event(ev, leader)?);
        }
        Ok(g)
    }

    fn ctl(&self, req: u64) -> Result<(), String> {
        if self.fds.is_empty() {
            return Ok(());
        }
        // SAFETY: valid group leader fd owned by self.
        let r = unsafe { ioctl(self.fds[0], req as std::ffi::c_ulong, FLAG_GROUP) };
        if r != 0 {
            return Err(format!("ioctl {req:#x}: errno {}", errno()));
        }
        Ok(())
    }

    fn read(&self) -> Result<GroupSnap, String> {
        let n_ev = self.fds.len();
        if n_ev == 0 {
            return Ok(GroupSnap::default());
        }
        let mut buf = [0u64; 3 + MAX_EVENTS];
        let want = 8 * (3 + n_ev);
        // SAFETY: buf has space for 3 + MAX_EVENTS u64s and n_ev <= MAX_EVENTS.
        let got = unsafe { read(self.fds[0], buf.as_mut_ptr().cast(), want) };
        if got != want as isize || buf[0] as usize != n_ev {
            return Err(format!("read: {got}/{want} bytes, errno {}", errno()));
        }
        let mut s = GroupSnap {
            enabled: buf[1],
            running: buf[2],
            v: [0; MAX_EVENTS],
        };
        s.v[..n_ev].copy_from_slice(&buf[3..3 + n_ev]);
        Ok(s)
    }
}

impl Drop for Group {
    fn drop(&mut self) {
        for &fd in self.fds.iter().rev() {
            // SAFETY: descriptor owned by self, closed once.
            unsafe {
                close(fd);
            }
        }
    }
}

#[derive(Clone, Default)]
struct Bucket {
    v: [u64; MAX_EVENTS],
    enabled: u64,
    running: u64,
    windows: u64,
    mux: u64,
}

impl Bucket {
    fn add(&mut self, a: &GroupSnap, b: &GroupSnap, n_ev: usize) {
        let e = b.enabled.wrapping_sub(a.enabled);
        let r = b.running.wrapping_sub(a.running);
        for i in 0..n_ev {
            self.v[i] = self.v[i].saturating_add(b.v[i].wrapping_sub(a.v[i]));
        }
        self.enabled = self.enabled.saturating_add(e);
        self.running = self.running.saturating_add(r);
        self.windows = self.windows.saturating_add(1);
        if r != e && e > 0 {
            self.mux = self.mux.saturating_add(1);
        }
    }

    fn merge(&mut self, o: &Bucket, n_ev: usize) {
        for i in 0..n_ev {
            self.v[i] = self.v[i].saturating_add(o.v[i]);
        }
        self.enabled = self.enabled.saturating_add(o.enabled);
        self.running = self.running.saturating_add(o.running);
        self.windows = self.windows.saturating_add(o.windows);
        self.mux = self.mux.saturating_add(o.mux);
    }
}

#[derive(Clone, Default)]
struct StageAccum {
    ns: u64,
    entries: u64,
    /// Wall nanoseconds observed on each PMU index (plus last slot = unknown PMU).
    pmu_ns: [u64; MAX_PMUS + 1],
    /// Event buckets per PMU index.
    pmus: [Bucket; MAX_PMUS],
}

impl StageAccum {
    fn merge(&mut self, o: &StageAccum, pmu_ev_lens: &[usize]) {
        self.ns = self.ns.saturating_add(o.ns);
        self.entries = self.entries.saturating_add(o.entries);
        for i in 0..=MAX_PMUS {
            self.pmu_ns[i] = self.pmu_ns[i].saturating_add(o.pmu_ns[i]);
        }
        for (p, &n_ev) in pmu_ev_lens.iter().enumerate() {
            self.pmus[p].merge(&o.pmus[p], n_ev);
        }
    }
}

#[derive(Clone)]
struct RoleAccum {
    threads: u64,
    stages: Vec<StageAccum>,
    empty_reads: u64,
    empty_ns: u64,
    empty_pmus: [Bucket; MAX_PMUS],
}

impl Default for RoleAccum {
    fn default() -> Self {
        RoleAccum {
            threads: 0,
            stages: vec![StageAccum::default(); NUM_STAGES],
            empty_reads: 0,
            empty_ns: 0,
            empty_pmus: std::array::from_fn(|_| Bucket::default()),
        }
    }
}

struct GlobalReport {
    active: bool,
    roles: Vec<RoleAccum>,
    errors: Vec<String>,
}

impl Default for GlobalReport {
    fn default() -> Self {
        GlobalReport {
            active: false,
            roles: vec![RoleAccum::default(); NUM_ROLES],
            errors: Vec::new(),
        }
    }
}

static REPORT: OnceLock<Mutex<GlobalReport>> = OnceLock::new();

fn global_report() -> &'static Mutex<GlobalReport> {
    REPORT.get_or_init(|| Mutex::new(GlobalReport::default()))
}

/// Reset global accumulators and mark a measurement repetition active.
pub fn begin_rep() {
    let _ = load_plan();
    let mut g = global_report().lock().unwrap_or_else(|e| e.into_inner());
    *g = GlobalReport {
        active: true,
        roles: vec![RoleAccum::default(); NUM_ROLES],
        errors: Vec::new(),
    };
}

/// Finish the measurement repetition and serialize the report as JSON.
pub fn finish_rep_json() -> String {
    let plan = load_plan();
    let mut g = global_report().lock().unwrap_or_else(|e| e.into_inner());
    g.active = false;

    let pass_name = plan.map_or("disabled", |p| p.pass_name.as_str());
    let mut out = String::with_capacity(8192);
    out.push_str("{\"pass\":\"");
    push_escaped(&mut out, pass_name);
    out.push_str("\",\"pmus\":[");
    if let Some(p) = plan {
        for (pi, pmu) in p.pmus.iter().enumerate() {
            if pi > 0 {
                out.push(',');
            }
            out.push_str("{\"name\":\"");
            push_escaped(&mut out, &pmu.name);
            out.push_str("\",\"events\":[");
            for (ei, ev) in pmu.events.iter().enumerate() {
                if ei > 0 {
                    out.push(',');
                }
                out.push_str("{\"label\":\"");
                push_escaped(&mut out, &ev.label);
                out.push_str("\",\"scale\":");
                out.push_str(&format!(
                    "{}",
                    if ev.scale.is_finite() { ev.scale } else { 1.0 }
                ));
                out.push('}');
            }
            out.push_str("]}");
        }
    }
    out.push_str("],\"roles\":{");
    let mut first_role = true;
    for (ri, rname) in ROLE_NAMES.iter().enumerate() {
        let ra = &g.roles[ri];
        if ra.threads == 0 {
            continue;
        }
        if !first_role {
            out.push(',');
        }
        first_role = false;
        out.push('"');
        out.push_str(rname);
        out.push_str("\":{\"threads\":");
        out.push_str(&ra.threads.to_string());
        out.push_str(",\"empty_reads\":");
        out.push_str(&ra.empty_reads.to_string());
        out.push_str(",\"empty_ns\":");
        out.push_str(&ra.empty_ns.to_string());
        out.push_str(",\"empty_pmus\":{");
        if let Some(p) = plan {
            for (pi, pmu) in p.pmus.iter().enumerate() {
                if pi > 0 {
                    out.push(',');
                }
                out.push('"');
                push_escaped(&mut out, &pmu.name);
                out.push_str("\":");
                push_bucket_json(&mut out, &ra.empty_pmus[pi], pmu.events.len());
            }
        }
        out.push_str("},\"stages\":{");
        for (si, sname) in STAGE_NAMES.iter().enumerate() {
            if si > 0 {
                out.push(',');
            }
            let st = &ra.stages[si];
            out.push('"');
            out.push_str(sname);
            out.push_str("\":{\"ns\":");
            out.push_str(&st.ns.to_string());
            out.push_str(",\"entries\":");
            out.push_str(&st.entries.to_string());
            out.push_str(",\"core_type_ns\":{");
            let mut first_ct = true;
            if let Some(p) = plan {
                for (pi, pmu) in p.pmus.iter().enumerate() {
                    if !first_ct {
                        out.push(',');
                    }
                    first_ct = false;
                    out.push('"');
                    push_escaped(&mut out, &pmu.name);
                    out.push_str("\":");
                    out.push_str(&st.pmu_ns[pi].to_string());
                }
            }
            if st.pmu_ns[MAX_PMUS] > 0 {
                if !first_ct {
                    out.push(',');
                }
                out.push_str("\"unknown\":");
                out.push_str(&st.pmu_ns[MAX_PMUS].to_string());
            }
            out.push_str("},\"pmus\":{");
            if let Some(p) = plan {
                for (pi, pmu) in p.pmus.iter().enumerate() {
                    if pi > 0 {
                        out.push(',');
                    }
                    out.push('"');
                    push_escaped(&mut out, &pmu.name);
                    out.push_str("\":");
                    push_bucket_json(&mut out, &st.pmus[pi], pmu.events.len());
                }
            }
            out.push_str("}}");
        }
        out.push_str("}}");
    }
    out.push_str("},\"errors\":[");
    for (i, err) in g.errors.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push('"');
        push_escaped(&mut out, err);
        out.push('"');
    }
    out.push_str("]}");
    out
}

fn push_bucket_json(out: &mut String, b: &Bucket, n_ev: usize) {
    out.push_str("{\"v\":[");
    for i in 0..n_ev {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&b.v[i].to_string());
    }
    out.push_str("],\"en\":");
    out.push_str(&b.enabled.to_string());
    out.push_str(",\"rn\":");
    out.push_str(&b.running.to_string());
    out.push_str(",\"w\":");
    out.push_str(&b.windows.to_string());
    out.push_str(",\"mux\":");
    out.push_str(&b.mux.to_string());
    out.push('}');
}

fn push_escaped(out: &mut String, s: &str) {
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
}

struct ThreadState {
    role: Role,
    depth: u32,
    groups: Vec<Option<Group>>,
    pmu_ev_lens: Vec<usize>,
    stack: Vec<Stage>,
    prev_snaps: [GroupSnap; MAX_PMUS],
    prev_t: Instant,
    stages: Vec<StageAccum>,
    empty_reads: u64,
    empty_ns: u64,
    empty_pmus: [Bucket; MAX_PMUS],
    errors: Vec<String>,
}

impl ThreadState {
    fn new(role: Role) -> Self {
        let mut groups = Vec::new();
        let mut pmu_ev_lens = Vec::new();
        let mut errors = Vec::new();
        if let Some(plan) = load_plan() {
            for pmu in &plan.pmus {
                pmu_ev_lens.push(pmu.events.len());
                if pmu.events.is_empty() {
                    groups.push(None);
                    continue;
                }
                match Group::open(&pmu.events) {
                    Ok(g) => {
                        if let Err(e) = g.ctl(IOC_ENABLE) {
                            errors.push(format!("{}: {e}", pmu.name));
                            groups.push(None);
                        } else {
                            groups.push(Some(g));
                        }
                    }
                    Err(e) => {
                        errors.push(format!("{}: {e}", pmu.name));
                        groups.push(None);
                    }
                }
            }
        }

        let mut st = ThreadState {
            role,
            depth: 1,
            groups,
            pmu_ev_lens,
            stack: vec![Stage::Other],
            prev_snaps: [GroupSnap::default(); MAX_PMUS],
            prev_t: Instant::now(),
            stages: vec![StageAccum::default(); NUM_STAGES],
            empty_reads: 0,
            empty_ns: 0,
            empty_pmus: std::array::from_fn(|_| Bucket::default()),
            errors,
        };

        // Measure exact empty-bracket overhead (64 back-to-back reads) before starting.
        if st.groups.iter().any(Option::is_some) {
            let t0 = Instant::now();
            let s0 = st.read_all();
            let mut last = s0;
            for _ in 0..64 {
                last = st.read_all();
            }
            let dt = t0.elapsed().as_nanos().min(u64::MAX as u128) as u64;
            st.empty_reads = 64;
            st.empty_ns = dt;
            for (pi, &n_ev) in st.pmu_ev_lens.iter().enumerate() {
                if st.groups[pi].is_some() {
                    st.empty_pmus[pi].add(&s0[pi], &last[pi], n_ev);
                }
            }
            st.prev_snaps = last;
            st.prev_t = Instant::now();
        } else {
            st.prev_t = Instant::now();
        }
        st
    }

    fn read_all(&mut self) -> [GroupSnap; MAX_PMUS] {
        let mut snaps = [GroupSnap::default(); MAX_PMUS];
        for (pi, grp) in self.groups.iter().enumerate() {
            if let Some(g) = grp {
                match g.read() {
                    Ok(s) => snaps[pi] = s,
                    Err(e) => {
                        if self.errors.len() < 8 {
                            self.errors.push(e);
                        }
                    }
                }
            }
        }
        snaps
    }

    fn credit_current(&mut self) {
        let now_snaps = self.read_all();
        let now_t = Instant::now();
        let dt = now_t
            .saturating_duration_since(self.prev_t)
            .as_nanos()
            .min(u64::MAX as u128) as u64;
        let cur = *self.stack.last().unwrap_or(&Stage::Other) as usize;
        let acc = &mut self.stages[cur];
        acc.ns = acc.ns.saturating_add(dt);

        let pmu_idx = current_cpu()
            .and_then(|c| load_plan().and_then(|p| p.cpu_to_pmu.get(c).copied().flatten()))
            .unwrap_or(MAX_PMUS);
        acc.pmu_ns[pmu_idx] = acc.pmu_ns[pmu_idx].saturating_add(dt);

        for (pi, &n_ev) in self.pmu_ev_lens.iter().enumerate() {
            if self.groups[pi].is_some() {
                acc.pmus[pi].add(&self.prev_snaps[pi], &now_snaps[pi], n_ev);
            }
        }
        self.prev_snaps = now_snaps;
        self.prev_t = now_t;
    }

    fn push(&mut self, stage: Stage) {
        self.credit_current();
        self.stages[stage as usize].entries += 1;
        self.stack.push(stage);
    }

    fn pop(&mut self) {
        self.credit_current();
        if self.stack.len() > 1 {
            self.stack.pop();
        }
    }

    fn finish(mut self) {
        self.credit_current();
        for grp in &self.groups {
            if let Some(g) = grp {
                let _ = g.ctl(IOC_DISABLE);
            }
        }
        let mut g = global_report().lock().unwrap_or_else(|e| e.into_inner());
        if !g.active {
            return;
        }
        let ra = &mut g.roles[self.role as usize];
        ra.threads += 1;
        ra.empty_reads += self.empty_reads;
        ra.empty_ns += self.empty_ns;
        for (pi, &n_ev) in self.pmu_ev_lens.iter().enumerate() {
            ra.empty_pmus[pi].merge(&self.empty_pmus[pi], n_ev);
        }
        for si in 0..NUM_STAGES {
            ra.stages[si].merge(&self.stages[si], &self.pmu_ev_lens);
        }
        for e in self.errors {
            if g.errors.len() < 32 {
                g.errors.push(e);
            }
        }
    }
}

thread_local! {
    static TLS: RefCell<Option<ThreadState>> = const { RefCell::new(None) };
}

/// RAII guard for a participating thread's lifetime inside a measured decode.
pub struct ThreadGuard {
    active: bool,
}

impl ThreadGuard {
    pub fn enter(role: Role) -> Self {
        let is_active = global_report().lock().map(|g| g.active).unwrap_or(false);
        if !is_active {
            return ThreadGuard { active: false };
        }
        TLS.with(|cell| {
            let mut slot = cell.borrow_mut();
            if let Some(st) = slot.as_mut() {
                st.depth += 1;
            } else {
                *slot = Some(ThreadState::new(role));
            }
        });
        ThreadGuard { active: true }
    }
}

impl Drop for ThreadGuard {
    fn drop(&mut self) {
        if !self.active {
            return;
        }
        let finished = TLS.with(|cell| {
            let mut slot = cell.borrow_mut();
            if let Some(st) = slot.as_mut() {
                st.depth -= 1;
                if st.depth == 0 {
                    return slot.take();
                }
            }
            None
        });
        if let Some(st) = finished {
            st.finish();
        }
    }
}

/// RAII guard bracketing one pipeline stage on the calling thread.
pub struct StageGuard {
    active: bool,
}

impl StageGuard {
    #[inline]
    pub fn enter(stage: Stage) -> Self {
        let pushed = TLS.with(|cell| {
            let mut slot = cell.borrow_mut();
            if let Some(st) = slot.as_mut() {
                st.push(stage);
                true
            } else {
                false
            }
        });
        StageGuard { active: pushed }
    }
}

impl Drop for StageGuard {
    #[inline]
    fn drop(&mut self) {
        if self.active {
            TLS.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    st.pop();
                }
            });
        }
    }
}
