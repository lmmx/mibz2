//! Research only, behind the `phase-counters` feature (off by default): per-phase counts of
//! Cells' induction and writer, per worker thread. Built for the phase attribution of Cells'
//! memory traffic (#145, LOG 6884716103; verdict LOG 6886389292, at e3cfd694, whose recipe
//! and hardware passes it still holds) and trimmed since to the scopes and the software pass
//! (#145, LOG 6893084445). Without the feature this module is not compiled and nothing in
//! the decoder refers to it.
//!
//! **What it counts.** One counter pass a process, chosen by `MIBZ2_PHASE_PASS` when the
//! process first asks (`pass`): `SW`, software events (the task clock and page faults), or
//! unset, which counts nothing. Every event counts user and kernel mode both, never the
//! hypervisor, and only the thread that opened it (pid 0, any CPU, not inherited). Opening
//! even software events can need a permissive `perf_event_paranoid` (or sudo).
//!
//! **The scopes, per worker thread.** Each thread that decodes a block in the parallel
//! decoder's `worker` (`whole_begin` / `whole_end`, around `decode_block`) opens, the first
//! time, three groups of the pass's events:
//! - **whole**, enabled for each block's `decode_block`;
//! - **phase**, enabled only inside `induce_cells` (the induction) and `write_cells` (the
//!   writer), one at a time (`Scope`), counting beside whole;
//! - **empty**, enabled and at once disabled after each block, once for each phase scope the
//!   block had: the counts an empty scope takes, its overhead.
//!
//! At each phase scope's edges the whole group is read too, so that its own counts inside
//! the induction and writer windows are known: rest = whole less those, and the phase
//! group's counts can be checked against the whole group's over the same windows: two
//! counters of one event, independently scheduled. Each window's time enabled and time
//! running are summed, and a window that ran less than it was enabled is counted as
//! multiplexed (`mux`).
//!
//! `report` gives the process's sums as one JSON object, for `examples/ab.rs`'s child record.

use std::cell::RefCell;
use std::sync::{Mutex, OnceLock};

/// The most events a pass counts (the phase passes count two; the part passes, below, five)
const MAX: usize = 5;

/// One event: perf's type, its config, its config1, its name
pub type Event = (u32, u64, u64, &'static str);

const SOFTWARE: u32 = 1;

/// The passes: `SW`, software events, which count on any machine perf_event_open allows
pub const PASSES: [(&str, &[Event]); 1] = [(
    "SW",
    &[
        (SOFTWARE, 1, 0, "task-clock (software)"),
        (SOFTWARE, 2, 0, "page-faults (software)"),
    ],
)];

/// The phases a scope can be
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// `induce_cells`
    Induction = 0,
    /// `write_cells`
    Writer = 1,
}

/// This process's pass: its name and events, from `MIBZ2_PHASE_PASS` (unset or empty: none)
pub fn pass() -> Option<(&'static str, &'static [Event])> {
    static PASS: OnceLock<Option<(&'static str, &'static [Event])>> = OnceLock::new();
    *PASS.get_or_init(|| {
        let name = std::env::var("MIBZ2_PHASE_PASS").ok()?;
        if name.is_empty() {
            return None;
        }
        let p = PASSES.iter().find(|(n, _)| *n == name);
        assert!(p.is_some(), "MIBZ2_PHASE_PASS is SW (or unset)");
        p.copied()
    })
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
}

const IOC_ENABLE: u64 = 0x2400;
const IOC_DISABLE: u64 = 0x2401;
/// PERF_IOC_FLAG_GROUP: the request applies to the whole group
const FLAG_GROUP: u64 = 1;
/// read_format: total time enabled, total time running, the group's values in one read
const READ_FORMAT: u64 = 1 | 2 | 8;

fn errno() -> i32 {
    std::io::Error::last_os_error().raw_os_error().unwrap_or(0)
}

/// One event of a group opened: the leader where `group` is -1 (disabled until enabled),
/// else a member following it. User and kernel mode both, not the hypervisor, not inherited
fn open(ev: &Event, group: i32) -> Result<i32, String> {
    let Some(nr) = SYS_PERF_EVENT_OPEN else {
        return Err("perf_event_open is not available on this target".into());
    };
    // struct perf_event_attr, its first 64 bytes (PERF_ATTR_SIZE_VER0, which holds config1),
    // the rest zero: type and size, config, sample period and type (none), read_format,
    // the flags (bit 0 disabled, for the leader; bit 6 exclude_hv), wakeup and bp_type
    // (none), config1
    let mut attr = [0u64; 8];
    attr[0] = ev.0 as u64 | (64 << 32);
    attr[1] = ev.1;
    attr[4] = READ_FORMAT;
    attr[5] = if group < 0 { 1 } else { 0 } | 1 << 6;
    attr[7] = ev.2;
    // SAFETY: the attribute is a valid perf_event_attr of the size it declares; pid 0 (this
    // thread), any CPU, the group's leader or -1, close-on-exec (PERF_FLAG_FD_CLOEXEC)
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
        Err(format!("perf_event_open {}: errno {}", ev.3, errno()))
    } else {
        Ok(fd as i32)
    }
}

/// A group's reading: time enabled, time running, the values (ns, ns, counts)
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
struct Snap {
    enabled: u64,
    running: u64,
    v: [u64; MAX],
}

/// One group of the pass's events, the leader first
struct Group {
    fds: Vec<i32>,
}

impl Group {
    fn open(events: &[Event]) -> Result<Group, String> {
        if events.is_empty() || events.len() > MAX {
            return Err(format!(
                "a group counts 1 to {MAX} events, not {}",
                events.len()
            ));
        }
        let mut g = Group { fds: Vec::new() };
        for ev in events {
            let leader = g.fds.first().copied().unwrap_or(-1);
            g.fds.push(open(ev, leader)?);
        }
        Ok(g)
    }
    fn ctl(&self, req: u64) -> Result<(), String> {
        // SAFETY: an open perf event descriptor, the group flag its argument
        let r = unsafe { ioctl(self.fds[0], req as std::ffi::c_ulong, FLAG_GROUP) };
        if r != 0 {
            return Err(format!("ioctl {req:#x}: errno {}", errno()));
        }
        Ok(())
    }
    fn read(&self) -> Result<Snap, String> {
        let mut buf = [0u64; 3 + MAX];
        let want = 8 * (3 + self.fds.len());
        // SAFETY: the buffer holds `want` bytes: nr, time enabled, time running, a value an
        // event (PERF_FORMAT_GROUP with the two times)
        let n = unsafe { read(self.fds[0], buf.as_mut_ptr().cast(), want) };
        if n != want as isize || buf[0] as usize != self.fds.len() {
            return Err(format!("read: {n} bytes, errno {}", errno()));
        }
        let mut s = Snap {
            enabled: buf[1],
            running: buf[2],
            v: [0; MAX],
        };
        s.v[..self.fds.len()].copy_from_slice(&buf[3..3 + self.fds.len()]);
        Ok(s)
    }
}

impl Drop for Group {
    fn drop(&mut self) {
        for &fd in self.fds.iter().rev() {
            // SAFETY: a descriptor this group opened and owns, closed once
            unsafe {
                close(fd);
            }
        }
    }
}

/// A sum of windows: values, times enabled and running, windows, and those multiplexed
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Win {
    pub v: [u64; MAX],
    pub enabled: u64,
    pub running: u64,
    pub windows: u64,
    pub mux: u64,
}

impl Win {
    fn add(&mut self, a: Snap, b: Snap) {
        let (e, r) = (
            b.enabled.wrapping_sub(a.enabled),
            b.running.wrapping_sub(a.running),
        );
        for i in 0..MAX {
            self.v[i] += b.v[i].wrapping_sub(a.v[i]);
        }
        self.enabled += e;
        self.running += r;
        self.windows += 1;
        self.mux += u64::from(r != e);
    }
    fn merge(&mut self, o: &Win) {
        for i in 0..MAX {
            self.v[i] += o.v[i];
        }
        self.enabled += o.enabled;
        self.running += o.running;
        self.windows += o.windows;
        self.mux += o.mux;
    }
    fn json(&self, n: usize) -> String {
        let v: Vec<String> = self.v[..n].iter().map(u64::to_string).collect();
        format!(
            "{{\"values\":[{}],\"enabled\":{},\"running\":{},\"windows\":{},\"mux\":{}}}",
            v.join(","),
            self.enabled,
            self.running,
            self.windows,
            self.mux
        )
    }
}

/// A process's (or a thread's) sums
#[derive(Clone, Default, Debug)]
pub struct Sums {
    pub threads: u64,
    pub blocks: u64,
    /// the whole group over each block's `decode_block`
    pub whole: Win,
    /// the whole group inside the induction's and the writer's windows
    pub whole_in: [Win; 2],
    /// the phase group in the induction's and the writer's windows
    pub phase: [Win; 2],
    /// the empty scopes: enabled and at once disabled
    pub empty: Win,
    /// the empty scopes' own wall time (ns): an enable, a disable and two reads each
    pub empty_ns: u64,
    pub errors: Vec<String>,
}

impl Sums {
    fn merge(&mut self, o: &Sums) {
        self.threads += o.threads;
        self.blocks += o.blocks;
        self.whole.merge(&o.whole);
        for p in 0..2 {
            self.whole_in[p].merge(&o.whole_in[p]);
            self.phase[p].merge(&o.phase[p]);
        }
        self.empty.merge(&o.empty);
        self.empty_ns += o.empty_ns;
        self.errors.extend(o.errors.iter().cloned());
    }
}

static TOTALS: Mutex<Option<Sums>> = Mutex::new(None);

/// A thread's groups, and where it is
struct Counting {
    whole: Group,
    phase: Group,
    empty: Group,
    /// the whole group at the block's start, and at the open phase scope's start
    at_block: Snap,
    at_scope: Option<(Phase, Snap, Snap)>,
    /// phase scopes this block, each matched by an empty scope after it
    scopes: u64,
    sums: Sums,
}

enum State {
    Idle,
    Counting(Box<Counting>),
    /// opening failed, or a control or read did: counted no further (the error is kept)
    Failed,
}

thread_local! {
    static STATE: RefCell<State> = const { RefCell::new(State::Idle) };
}

fn fail(e: String) {
    let mut t = TOTALS.lock().unwrap_or_else(|p| p.into_inner());
    t.get_or_insert_with(Sums::default).errors.push(e);
    STATE.with(|s| *s.borrow_mut() = State::Failed);
}

/// The start of a block's `decode_block` on a worker: the thread's groups opened the first
/// time, the whole group read and enabled
pub fn whole_begin() {
    let Some((_, events)) = pass() else { return };
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        if matches!(*s, State::Idle) {
            let opened = (|| {
                Ok::<_, String>(Counting {
                    whole: Group::open(events)?,
                    phase: Group::open(events)?,
                    empty: Group::open(events)?,
                    at_block: Snap::default(),
                    at_scope: None,
                    scopes: 0,
                    sums: Sums {
                        threads: 1,
                        ..Default::default()
                    },
                })
            })();
            match opened {
                Ok(c) => *s = State::Counting(Box::new(c)),
                Err(e) => {
                    drop(s);
                    return fail(e);
                }
            }
        }
        let State::Counting(c) = &mut *s else { return };
        let r = c.whole.read().and_then(|a| {
            c.at_block = a;
            c.scopes = 0;
            c.whole.ctl(IOC_ENABLE)
        });
        if let Err(e) = r {
            drop(s);
            fail(e);
        }
    })
}

/// The end of the block's `decode_block`: the whole group disabled and read, then an empty
/// scope for each phase scope the block had, and the thread's sums so far added to the
/// process's
pub fn whole_end() {
    if pass().is_none() {
        return;
    }
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        let State::Counting(c) = &mut *s else { return };
        let r = (|| {
            c.whole.ctl(IOC_DISABLE)?;
            let b = c.whole.read()?;
            c.sums.whole.add(c.at_block, b);
            c.sums.blocks += 1;
            let t0 = std::time::Instant::now();
            for _ in 0..c.scopes {
                let a = c.empty.read()?;
                c.empty.ctl(IOC_ENABLE)?;
                c.empty.ctl(IOC_DISABLE)?;
                let b = c.empty.read()?;
                c.sums.empty.add(a, b);
            }
            c.sums.empty_ns += t0.elapsed().as_nanos() as u64;
            let mut t = TOTALS.lock().unwrap_or_else(|p| p.into_inner());
            t.get_or_insert_with(Sums::default).merge(&c.sums);
            // (the thread is counted once)
            c.sums = Sums::default();
            Ok::<_, String>(())
        })();
        if let Err(e) = r {
            drop(s);
            fail(e);
        }
    })
}

/// A phase scope: the phase group enabled from here until it is dropped, the whole group
/// read at both edges. Nothing where the thread is not counting (no pass, the calling
/// thread's decode, or a failed thread)
pub struct Scope(bool);

impl Scope {
    #[inline]
    pub fn new(p: Phase) -> Scope {
        if pass().is_none() {
            return Scope(false);
        }
        STATE.with(|s| {
            let mut s = s.borrow_mut();
            let State::Counting(c) = &mut *s else {
                return Scope(false);
            };
            let r = (|| {
                let ph = c.phase.read()?;
                let w = c.whole.read()?;
                c.at_scope = Some((p, w, ph));
                c.phase.ctl(IOC_ENABLE)
            })();
            match r {
                Ok(()) => Scope(true),
                Err(e) => {
                    drop(s);
                    fail(e);
                    Scope(false)
                }
            }
        })
    }
}

impl Drop for Scope {
    #[inline]
    fn drop(&mut self) {
        if !self.0 {
            return;
        }
        STATE.with(|s| {
            let mut s = s.borrow_mut();
            let State::Counting(c) = &mut *s else { return };
            let r = (|| {
                c.phase.ctl(IOC_DISABLE)?;
                let w = c.whole.read()?;
                let ph = c.phase.read()?;
                let (p, w0, ph0) = c.at_scope.take().ok_or("a scope ended that never began")?;
                c.sums.whole_in[p as usize].add(w0, w);
                c.sums.phase[p as usize].add(ph0, ph);
                c.scopes += 1;
                Ok::<_, String>(())
            })();
            if let Err(e) = r {
                drop(s);
                fail(e.to_string());
            }
        })
    }
}

/// The process's sums so far
pub fn totals() -> Sums {
    TOTALS
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .clone()
        .unwrap_or_default()
}

/// The process's sums as one JSON object: the pass and its events, the modes counted, the
/// whole, whole-in-window, phase and empty windows, the empty scopes' wall time, the errors
pub fn report() -> String {
    let Some((name, events)) = pass() else {
        return "null".into();
    };
    let s = totals();
    let n = events.len();
    let names: Vec<String> = events.iter().map(|e| format!("\"{}\"", e.3)).collect();
    let errors: Vec<String> = s
        .errors
        .iter()
        .map(|e| format!("\"{}\"", e.replace('"', "'")))
        .collect();
    format!(
        "{{\"pass\":\"{name}\",\"events\":[{}],\"modes\":\"user+kernel\",\"threads\":{},\"blocks\":{},\
         \"whole\":{},\"whole_in_induction\":{},\"whole_in_writer\":{},\"induction\":{},\"writer\":{},\
         \"empty\":{},\"empty_ns\":{},\"errors\":[{}]}}",
        names.join(","),
        s.threads,
        s.blocks,
        s.whole.json(n),
        s.whole_in[0].json(n),
        s.whole_in[1].json(n),
        s.phase[0].json(n),
        s.phase[1].json(n),
        s.empty.json(n),
        s.empty_ns,
        errors.join(",")
    )
}

/// **Per-thread parts** (decoder-composition--pool-thread-counters): a partition of each
/// counting thread's time, from its first mark to its flush, into the parts it was in, counted
/// by one group of core events that stays enabled throughout. Chosen by `MIBZ2_PART_PASS`
/// (unset or empty: nothing), independent of `MIBZ2_PHASE_PASS` (the two are never set
/// together; the child sets only this one). Counting only while `part_set_active(true)`, so the
/// record and check passes count nothing; a thread's first mark while active opens its group.
///
/// Each `part(p)` reads the group once and adds the counts since the thread's previous mark to
/// the part it was in, then makes `p` the current part; `part_flush` (or the guard's drop)
/// reads it a last time, adds the open part's counts, and hands the thread's sums to the
/// process. Every count between a thread's first mark and its flush lands in exactly one part.
pub mod parts {
    use super::{Group, Snap, Win, MAX, SOFTWARE};
    use std::cell::RefCell;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Mutex, OnceLock};

    const HARDWARE: u32 = 0;
    const RAW: u32 = 4;

    /// The parts a thread's time is split into
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Part {
        /// anything else: waiting, locks, the chain, delivery and consumption
        Other = 0,
        /// a block's Huffman reading (the pool worker's `read_item`; the stream scanner's
        /// `next`)
        Read = 1,
        /// `decode_owned` up to the inverse: the move-to-front and RLE2 (`runs::front`), and
        /// the output buffer's taking
        Front = 2,
        /// the inverse (`InvertStart` to `InvertEnd`): construction and the walk
        Invert = 3,
        /// after the inverse to `decode_owned`'s return: RLE1, the CRC, the output's bytes
        Finish = 4,
    }

    pub const PARTS: [&str; 5] = ["other", "read", "front", "invert", "finish"];

    /// The passes. `H1`, `H2`, `H3`: i9-10900K (Comet Lake) core events, encoded event |
    /// umask << 8 | cmask << 24 (Intel SDM vol. 3B, the Skylake client tables; the offcore
    /// and L2 encodings are those the phase attribution registered and ran on this machine,
    /// LOG 6884975709); cycles and instructions are the generic hardware events. At most three
    /// general counters each beside cycles and instructions, so a group fits the four general
    /// counters a logical CPU has even if a watchdog holds the fixed cycle counter. `SW`:
    /// software events, for machines without a PMU (tests and the VM smoke; never a verdict).
    pub const PASSES: [(&str, &[super::Event]); 4] = [
        (
            "H1",
            &[
                (HARDWARE, 0, 0, "cycles"),
                (HARDWARE, 1, 0, "instructions"),
                (
                    RAW,
                    0x0400_04a3,
                    0,
                    "CYCLE_ACTIVITY.STALLS_TOTAL (0xa3/0x04, cmask 4)",
                ),
                (
                    RAW,
                    0x0500_05a3,
                    0,
                    "CYCLE_ACTIVITY.STALLS_L2_MISS (0xa3/0x05, cmask 5)",
                ),
                (
                    RAW,
                    0x0600_06a3,
                    0,
                    "CYCLE_ACTIVITY.STALLS_L3_MISS (0xa3/0x06, cmask 6)",
                ),
            ],
        ),
        (
            "H2",
            &[
                (HARDWARE, 0, 0, "cycles"),
                (HARDWARE, 1, 0, "instructions"),
                (RAW, 0x412e, 0, "LONGEST_LAT_CACHE.MISS (0x2e/0x41)"),
                (RAW, 0x08b0, 0, "OFFCORE_REQUESTS.ALL_DATA_RD (0xb0/0x08)"),
                (RAW, 0x04b0, 0, "OFFCORE_REQUESTS.DEMAND_RFO (0xb0/0x04)"),
            ],
        ),
        (
            "H3",
            &[
                (HARDWARE, 0, 0, "cycles"),
                (HARDWARE, 1, 0, "instructions"),
                (RAW, 0x02f2, 0, "L2_LINES_OUT.NON_SILENT (0xf2/0x02)"),
                (RAW, 0x3824, 0, "L2_RQSTS.PF_MISS (0x24/0x38)"),
                (
                    RAW,
                    0x10b0,
                    0,
                    "OFFCORE_REQUESTS.L3_MISS_DEMAND_DATA_RD (0xb0/0x10)",
                ),
            ],
        ),
        (
            "SW",
            &[
                (SOFTWARE, 1, 0, "task-clock (software, smoke only)"),
                (SOFTWARE, 2, 0, "page-faults (software, smoke only)"),
            ],
        ),
    ];

    /// This process's part pass, from `MIBZ2_PART_PASS` (unset or empty: none)
    pub fn pass() -> Option<(&'static str, &'static [super::Event])> {
        static PASS: OnceLock<Option<(&'static str, &'static [super::Event])>> = OnceLock::new();
        *PASS.get_or_init(|| {
            let name = std::env::var("MIBZ2_PART_PASS").ok()?;
            if name.is_empty() {
                return None;
            }
            let p = PASSES.iter().find(|(n, _)| *n == name);
            assert!(
                p.is_some(),
                "MIBZ2_PART_PASS is H1, H2, H3 or SW (or unset)"
            );
            p.copied()
        })
    }

    static ACTIVE: AtomicBool = AtomicBool::new(false);

    /// Count from here (`true`) or no longer (`false`): threads mark nothing while inactive
    pub fn set_active(on: bool) {
        ACTIVE.store(on, Ordering::SeqCst);
    }

    /// One thread's sums: its name, a window a part, its marks
    #[derive(Clone, Debug, Default)]
    pub struct ThreadSums {
        pub name: String,
        pub parts: [Win; 5],
        pub marks: u64,
        /// the wall time from the thread's first mark to its flush (ns)
        pub span_ns: u64,
    }

    struct Counting {
        group: Group,
        at: Snap,
        current: Part,
        t0: std::time::Instant,
        sums: ThreadSums,
    }

    enum State {
        Idle,
        Counting(Box<Counting>),
        Failed,
    }

    thread_local! {
        static STATE: RefCell<State> = const { RefCell::new(State::Idle) };
    }

    struct Totals {
        threads: Vec<ThreadSums>,
        errors: Vec<String>,
    }

    static TOTALS: Mutex<Totals> = Mutex::new(Totals {
        threads: Vec::new(),
        errors: Vec::new(),
    });

    fn fail(e: String) {
        TOTALS
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .errors
            .push(e);
        STATE.with(|s| *s.borrow_mut() = State::Failed);
    }

    /// This thread now in part `p`: the counts since its previous mark added to the part it
    /// was in. The first mark while active opens the thread's group (enabled at once)
    #[inline]
    pub fn part(p: Part) {
        let Some((_, events)) = pass() else { return };
        if !ACTIVE.load(Ordering::Relaxed) {
            return;
        }
        let r = STATE.with(|s| {
            let mut s = s.borrow_mut();
            if matches!(*s, State::Idle) {
                let g = Group::open(events)?;
                g.ctl(super::IOC_ENABLE)?;
                let at = g.read()?;
                let name = std::thread::current()
                    .name()
                    .unwrap_or("unnamed")
                    .to_owned();
                *s = State::Counting(Box::new(Counting {
                    group: g,
                    at,
                    current: p,
                    t0: std::time::Instant::now(),
                    sums: ThreadSums {
                        name,
                        ..Default::default()
                    },
                }));
                return Ok(());
            }
            let State::Counting(c) = &mut *s else {
                return Ok(());
            };
            let b = c.group.read()?;
            c.sums.parts[c.current as usize].add(c.at, b);
            c.sums.marks += 1;
            c.at = b;
            c.current = p;
            Ok::<_, String>(())
        });
        if let Err(e) = r {
            fail(e);
        }
    }

    /// This thread's last reading: the open part's counts added and the thread's sums handed
    /// to the process; the group closed. Nothing where the thread never counted
    pub fn flush() {
        if pass().is_none() {
            return;
        }
        let r = STATE.with(|s| {
            let mut s = s.borrow_mut();
            let State::Counting(c) = &mut *s else {
                return Ok(());
            };
            let b = c.group.read()?;
            c.sums.parts[c.current as usize].add(c.at, b);
            c.sums.marks += 1;
            c.sums.span_ns = c.t0.elapsed().as_nanos() as u64;
            let sums = std::mem::take(&mut c.sums);
            *s = State::Idle;
            TOTALS
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .threads
                .push(sums);
            Ok::<_, String>(())
        });
        if let Err(e) = r {
            fail(e);
        }
    }

    /// Flushes this thread when dropped (a worker's whole body, so its sums are handed over
    /// before the thread is joined)
    pub struct Guard;

    impl Drop for Guard {
        fn drop(&mut self) {
            flush();
        }
    }

    /// The overhead of one mark, measured on this thread outside the timed decode: `n` marks
    /// between two readings of a fresh group, all into one window
    pub fn empty_marks(n: u64) -> Option<(Win, u64)> {
        let (_, events) = pass()?;
        let g = Group::open(events).ok()?;
        g.ctl(super::IOC_ENABLE).ok()?;
        let t0 = std::time::Instant::now();
        let a = g.read().ok()?;
        let mut last = a;
        for _ in 0..n {
            last = g.read().ok()?;
        }
        let ns = t0.elapsed().as_nanos() as u64;
        let mut w = Win::default();
        w.add(a, last);
        Some((w, ns))
    }

    /// The threads' sums so far, taken (the process's list emptied), and the errors
    pub fn take() -> (Vec<ThreadSums>, Vec<String>) {
        let mut t = TOTALS.lock().unwrap_or_else(|p| p.into_inner());
        (
            std::mem::take(&mut t.threads),
            std::mem::take(&mut t.errors),
        )
    }

    /// The pass, its events and the threads' sums as one JSON object
    pub fn report(threads: &[ThreadSums], errors: &[String]) -> String {
        let Some((name, events)) = pass() else {
            return "null".into();
        };
        let n = events.len().min(MAX);
        let names: Vec<String> = events.iter().map(|e| format!("\"{}\"", e.3)).collect();
        let ts: Vec<String> = threads
            .iter()
            .map(|t| {
                let parts: Vec<String> = t
                    .parts
                    .iter()
                    .zip(PARTS)
                    .map(|(w, p)| format!("\"{p}\":{}", w.json(n)))
                    .collect();
                format!(
                    "{{\"name\":{:?},\"marks\":{},\"span_ns\":{},\"parts\":{{{}}}}}",
                    t.name,
                    t.marks,
                    t.span_ns,
                    parts.join(",")
                )
            })
            .collect();
        let errors: Vec<String> = errors.iter().map(|e| format!("{e:?}")).collect();
        format!(
            "{{\"pass\":\"{name}\",\"events\":[{}],\"modes\":\"user+kernel\",\"threads\":[{}],\"errors\":[{}]}}",
            names.join(","),
            ts.join(","),
            errors.join(",")
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn win_sums_deltas_and_flags_multiplexing() {
        let mut w = Win::default();
        let a = Snap {
            enabled: 10,
            running: 10,
            v: [5, 7, 0, 0, 0],
        };
        let b = Snap {
            enabled: 30,
            running: 30,
            v: [9, 8, 0, 0, 0],
        };
        w.add(a, b);
        assert_eq!(
            (w.v, w.enabled, w.running, w.windows, w.mux),
            ([4, 1, 0, 0, 0], 20, 20, 1, 0)
        );
        let c = Snap {
            enabled: 50,
            running: 45,
            v: [10, 8, 0, 0, 0],
        };
        w.add(b, c);
        assert_eq!((w.v, w.windows, w.mux), ([5, 1, 0, 0, 0], 2, 1));
        assert!(w.json(1).starts_with("{\"values\":[5],"));
    }

    #[test]
    fn the_part_passes_fit_a_group() {
        for (_, evs) in parts::PASSES {
            assert!(!evs.is_empty() && evs.len() <= MAX);
        }
        assert_eq!(parts::PASSES.map(|p| p.0), ["H1", "H2", "H3", "SW"]);
    }

    #[test]
    fn the_software_pass() {
        assert_eq!(PASSES.map(|p| p.0), ["SW"]);
        for (_, evs) in PASSES {
            assert!(evs.len() <= MAX);
            assert!(evs.iter().all(|e| e.0 == SOFTWARE && e.2 == 0));
        }
    }
}
