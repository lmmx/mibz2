//! Live allocation and ownership census for `BzReader::parallel`.
//!
//! Usage:
//!   stream_plateau_census FILE COPIES THREADS PAUSE_MS [SAMPLE_MIB] [--json]
//!
//! Compiles both with `RUSTFLAGS="--cfg stream_census"` (full internal ownership breakdown from
//! `ComposedStream`) and without (OS RSS/smaps + global allocator + glibc `mallinfo2`, e.g. on
//! exact `0.5.43`).

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::collections::HashMap;
use std::io::Read;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[global_allocator]
static ALLOC: TrackingAlloc = TrackingAlloc;

struct TrackingAlloc;

static LIVE_BYTES: AtomicUsize = AtomicUsize::new(0);
static PEAK_BYTES: AtomicUsize = AtomicUsize::new(0);

// Size buckets: 0: <64K, 1: 64K..512K, 2: 512K..2M, 3: >=2M
static ALLOC_CNT: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
static DEALLOC_CNT: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
static REALLOC_CNT: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];

static XTHREAD_DEALLOC_CNT: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
static XTHREAD_DEALLOC_BYTES: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];

static NEXT_TID: AtomicU64 = AtomicU64::new(1);
static LARGE_MAP: Mutex<Option<HashMap<usize, (usize, u64)>>> = Mutex::new(None);

thread_local! {
    static IN_TRACK: Cell<bool> = const { Cell::new(false) };
    static MY_TID: u64 = NEXT_TID.fetch_add(1, Ordering::Relaxed);
}

#[inline]
fn bucket(size: usize) -> usize {
    if size < (64 << 10) {
        0
    } else if size < (512 << 10) {
        1
    } else if size < (2 << 20) {
        2
    } else {
        3
    }
}

#[inline]
fn add_live(n: usize) {
    let cur = LIVE_BYTES.fetch_add(n, Ordering::Relaxed) + n;
    let mut peak = PEAK_BYTES.load(Ordering::Relaxed);
    while cur > peak {
        match PEAK_BYTES.compare_exchange_weak(peak, cur, Ordering::Relaxed, Ordering::Relaxed) {
            Ok(_) => break,
            Err(p) => peak = p,
        }
    }
}

#[inline]
fn sub_live(n: usize) {
    let _ = LIVE_BYTES.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |cur| {
        Some(cur.saturating_sub(n))
    });
}

fn with_track<F: FnOnce(u64)>(f: F) {
    let _ = IN_TRACK.try_with(|flag| {
        if !flag.get() {
            flag.set(true);
            let tid = MY_TID.try_with(|t| *t).unwrap_or(0);
            f(tid);
            flag.set(false);
        }
    });
}

unsafe impl GlobalAlloc for TrackingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(layout) };
        if !p.is_null() {
            let sz = layout.size();
            add_live(sz);
            let b = bucket(sz);
            ALLOC_CNT[b].fetch_add(1, Ordering::Relaxed);
            if sz >= (64 << 10) {
                with_track(|tid| {
                    let mut g = LARGE_MAP.lock().unwrap_or_else(|e| e.into_inner());
                    g.get_or_insert_with(HashMap::new).insert(p as usize, (sz, tid));
                });
            }
        }
        p
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        let sz = layout.size();
        sub_live(sz);
        let b = bucket(sz);
        DEALLOC_CNT[b].fetch_add(1, Ordering::Relaxed);
        if sz >= (64 << 10) {
            with_track(|tid| {
                let mut g = LARGE_MAP.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(m) = g.as_mut() {
                    if let Some((orig_sz, orig_tid)) = m.remove(&(ptr as usize)) {
                        if orig_tid != tid {
                            let ob = bucket(orig_sz);
                            XTHREAD_DEALLOC_CNT[ob].fetch_add(1, Ordering::Relaxed);
                            XTHREAD_DEALLOC_BYTES[ob].fetch_add(orig_sz as u64, Ordering::Relaxed);
                        }
                    }
                }
            });
        }
        unsafe { System.dealloc(ptr, layout) };
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let old_sz = layout.size();
        let np = unsafe { System.realloc(ptr, layout, new_size) };
        if !np.is_null() {
            if new_size >= old_sz {
                add_live(new_size - old_sz);
            } else {
                sub_live(old_sz - new_size);
            }
            REALLOC_CNT[bucket(new_size)].fetch_add(1, Ordering::Relaxed);
            if old_sz >= (64 << 10) || new_size >= (64 << 10) {
                with_track(|tid| {
                    let mut g = LARGE_MAP.lock().unwrap_or_else(|e| e.into_inner());
                    let m = g.get_or_insert_with(HashMap::new);
                    if old_sz >= (64 << 10) {
                        if let Some((orig_sz, orig_tid)) = m.remove(&(ptr as usize)) {
                            if np != ptr && orig_tid != tid {
                                let ob = bucket(orig_sz);
                                XTHREAD_DEALLOC_CNT[ob].fetch_add(1, Ordering::Relaxed);
                                XTHREAD_DEALLOC_BYTES[ob]
                                    .fetch_add(orig_sz as u64, Ordering::Relaxed);
                            }
                        }
                    }
                    if new_size >= (64 << 10) {
                        m.insert(np as usize, (new_size, tid));
                    }
                });
            }
        }
        np
    }
}

#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
struct MallInfo2 {
    arena: usize,
    ordblks: usize,
    smblks: usize,
    hblks: usize,
    hblkhd: usize,
    usmblks: usize,
    fsmblks: usize,
    uordblks: usize,
    fordblks: usize,
    keepcost: usize,
}

#[cfg(target_os = "linux")]
extern "C" {
    fn mallinfo2() -> MallInfo2;
}

#[cfg(target_os = "linux")]
fn get_mallinfo2() -> MallInfo2 {
    unsafe { mallinfo2() }
}

#[cfg(not(target_os = "linux"))]
fn get_mallinfo2() -> MallInfo2 {
    MallInfo2::default()
}

fn read_kb_field(path: &str, key: &str) -> usize {
    let Ok(s) = std::fs::read_to_string(path) else {
        return 0;
    };
    for line in s.lines() {
        if let Some(rest) = line.strip_prefix(key) {
            if let Some(tok) = rest.trim_start_matches(':').split_whitespace().next() {
                if let Ok(kb) = tok.parse::<usize>() {
                    return kb * 1024;
                }
            }
        }
    }
    0
}

struct Copies {
    f: std::fs::File,
    path: String,
    left: usize,
}

impl Read for Copies {
    fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
        loop {
            let n = self.f.read(b)?;
            if n > 0 || self.left <= 1 {
                return Ok(n);
            }
            self.left -= 1;
            self.f = std::fs::File::open(&self.path)?;
        }
    }
}

fn mib(b: usize) -> f64 {
    b as f64 / (1024.0 * 1024.0)
}

fn print_snapshot(
    label: &str,
    delivered: u64,
    elapsed_s: f64,
    json: bool,
    #[cfg(stream_census)] c: Option<&mibz2::StreamCensus>,
) {
    let vm_rss = read_kb_field("/proc/self/status", "VmRSS");
    let vm_hwm = read_kb_field("/proc/self/status", "VmHWM");
    let vm_size = read_kb_field("/proc/self/status", "VmSize");
    let smaps_rss = read_kb_field("/proc/self/smaps_rollup", "Rss");
    let smaps_pss = read_kb_field("/proc/self/smaps_rollup", "Pss");
    let smaps_anon = read_kb_field("/proc/self/smaps_rollup", "Anonymous");
    let smaps_dirty = read_kb_field("/proc/self/smaps_rollup", "Private_Dirty");
    let live = LIVE_BYTES.load(Ordering::Relaxed);
    let peak = PEAK_BYTES.load(Ordering::Relaxed);
    let mi = get_mallinfo2();
    let alloc_retention = vm_rss.saturating_sub(live);

    let xdc: Vec<u64> = (0..4).map(|i| XTHREAD_DEALLOC_CNT[i].load(Ordering::Relaxed)).collect();
    let xdb: Vec<u64> = (0..4).map(|i| XTHREAD_DEALLOC_BYTES[i].load(Ordering::Relaxed)).collect();
    let ac: Vec<u64> = (0..4).map(|i| ALLOC_CNT[i].load(Ordering::Relaxed)).collect();
    let dc: Vec<u64> = (0..4).map(|i| DEALLOC_CNT[i].load(Ordering::Relaxed)).collect();
    let rc: Vec<u64> = (0..4).map(|i| REALLOC_CNT[i].load(Ordering::Relaxed)).collect();

    if json {
        let mut s = format!(
            "{{\"label\":\"{label}\",\"out_bytes\":{delivered},\"elapsed_s\":{elapsed_s:.4},\
             \"vm_rss\":{vm_rss},\"vm_hwm\":{vm_hwm},\"vm_size\":{vm_size},\
             \"smaps_rss\":{smaps_rss},\"smaps_pss\":{smaps_pss},\
             \"smaps_anon\":{smaps_anon},\"smaps_dirty\":{smaps_dirty},\
             \"live_alloc\":{live},\"peak_alloc\":{peak},\"alloc_retention\":{alloc_retention},\
             \"mi_arena\":{},\"mi_ordblks\":{},\"mi_hblks\":{},\"mi_hblkhd\":{},\
             \"mi_uordblks\":{},\"mi_fordblks\":{},\"mi_keepcost\":{},\
             \"alloc_cnt\":{ac:?},\"dealloc_cnt\":{dc:?},\"realloc_cnt\":{rc:?},\
             \"xthread_dealloc_cnt\":{xdc:?},\"xthread_dealloc_bytes\":{xdb:?}",
            mi.arena, mi.ordblks, mi.hblks, mi.hblkhd, mi.uordblks, mi.fordblks, mi.keepcost
        );
        #[cfg(stream_census)]
        if let Some(c) = c {
            let logical = c.logical_live_bytes();
            let owned = c.owned_capacity_bytes();
            let w_tot = c.worker_total_cap();
            s.push_str(&format!(
                ",\"logical_live\":{logical},\"owned_cap\":{owned},\
                 \"max_workers\":{},\"window\":{},\"floor\":{},\"workers_spawned\":{},\
                 \"segs_count\":{},\"segs_logical\":{},\"segs_cap\":{},\"segs_strong_hist\":{:?},\
                 \"free_in_count\":{},\"free_in_cap\":{},\"carry_len\":{},\"carry_cap\":{},\
                 \"seam_len\":{},\"seam_cap\":{},\
                 \"cands_len\":{},\"cands_cap_bytes\":{},\"cands_open\":{},\"cands_claimed\":{},\
                 \"cands_ready_some\":{},\"cands_ready_none\":{},\"ahead\":{},\"unclaimed\":{},\
                 \"shelf_queues_count\":{},\"shelf_queues_cap\":{},\
                 \"shelf_syms_count\":{},\"shelf_syms_cap\":{},\
                 \"worker_total_cap\":{w_tot},\
                 \"w_ll\":{},\"w_chk\":{},\"w_rle\":{},\"w_runs\":{},\"w_rle_runs\":{},\
                 \"w_settled\":{},\"w_settled_q\":{},\"w_open\":{},\"w_fallback\":{},\
                 \"w_scan\":{},\"w_front\":{},\"w_ranks\":{},\
                 \"c_ll\":{},\"c_open\":{},\"c_fallback\":{},\"c_scan\":{},\"c_front\":{},\"c_ranks\":{},\
                 \"c_settled\":{},\
                 \"ready_count\":{},\"ready_logical\":{},\"ready_cap\":{},\
                 \"free_out_count\":{},\"free_out_bytes\":{},\"cur_len\":{},\"cur_cap\":{},\
                 \"seg_alloc_fresh\":{},\"seg_pop_hit\":{},\"seg_recycle_hit\":{},\
                 \"seg_recycle_fail_shared\":{},\"seg_recycle_fail_cap\":{},\"seg_recycle_fail_full\":{},\
                 \"syms_pop_hit\":{},\"syms_alloc_fresh\":{},\"syms_put_hit\":{},\
                 \"syms_put_drop_cap\":{},\"syms_put_drop_full\":{},\
                 \"queues_pop_hit\":{},\"queues_alloc_fresh\":{},\"queues_put_hit\":{},\
                 \"queues_put_drop_cap\":{},\"queues_put_drop_full\":{},\
                 \"out_pop_hit\":{},\"out_alloc_fresh\":{},\"out_realloc\":{},\
                 \"out_recycle_hit\":{},\"out_recycle_drop_small\":{},\"out_recycle_drop_maxcap\":{},\
                 \"out_recycle_drop_count\":{},\"out_recycle_drop_bytes\":{},\
                 \"blocks_delivered\":{},\"blocks_open\":{},\"blocks_fallback\":{},\"blocks_repaired\":{},\
                 \"seg_drops_to_os\":{},\"seg_drops_to_os_bytes\":{},\
                 \"seg_pool_cap_peak\":{},\"ready_cap_peak\":{},\
                 \"worker_wait_events\":{},\"caller_wait_events\":{}",
                c.max_workers, c.window, c.floor, c.workers_spawned,
                c.segs_count, c.segs_logical, c.segs_cap, c.segs_strong_hist,
                c.free_in_count, c.free_in_cap, c.carry_len, c.carry_cap,
                c.seam_len, c.seam_cap,
                c.cands_len, c.cands_cap_bytes, c.cands_open, c.cands_claimed,
                c.cands_ready_some, c.cands_ready_none, c.ahead, c.unclaimed,
                c.shelf_queues_count, c.shelf_queues_cap,
                c.shelf_syms_count, c.shelf_syms_cap,
                c.workers_dec.ll_cap, c.workers_dec.checkpoints_cap, c.workers_dec.rle_cap,
                c.workers_dec.runs_cap, c.workers_dec.rle_runs_cap,
                c.workers_dec.settled_cap, c.workers_dec.settled_queues_cap,
                c.workers_dec.open_cap, c.workers_dec.fallback_cap,
                c.workers_dec.scan_cap, c.workers_dec.front_cap, c.workers_dec.ranks_cap,
                c.caller_dec.ll_cap, c.caller_dec.open_cap, c.caller_dec.fallback_cap,
                c.caller_dec.scan_cap, c.caller_dec.front_cap, c.caller_dec.ranks_cap,
                c.caller_dec.settled_cap,
                c.ready_count, c.ready_logical, c.ready_cap,
                c.free_out_count, c.free_out_bytes, c.cur_len, c.cur_cap,
                c.seg_alloc_fresh, c.seg_pop_hit, c.seg_recycle_hit,
                c.seg_recycle_fail_shared, c.seg_recycle_fail_cap, c.seg_recycle_fail_full,
                c.syms_pop_hit, c.syms_alloc_fresh, c.syms_put_hit,
                c.syms_put_drop_cap, c.syms_put_drop_full,
                c.queues_pop_hit, c.queues_alloc_fresh, c.queues_put_hit,
                c.queues_put_drop_cap, c.queues_put_drop_full,
                c.out_pop_hit, c.out_alloc_fresh, c.out_realloc,
                c.out_recycle_hit, c.out_recycle_drop_small, c.out_recycle_drop_maxcap,
                c.out_recycle_drop_count, c.out_recycle_drop_bytes,
                c.blocks_delivered, c.blocks_open_decoded, c.blocks_fallback_decoded,
                c.blocks_repaired,
                c.seg_drops_to_os, c.seg_drops_to_os_bytes,
                c.seg_pool_cap_peak, c.ready_cap_peak,
                c.worker_wait_events, c.caller_wait_events
            ));
        }
        s.push('}');
        println!("{s}");
    } else {
        println!(
            "[{label}] out={:.1}MB t={elapsed_s:.2}s | VmRSS={:.1} VmHWM={:.1} Anon={:.1} Dirty={:.1} | live={:.1} peak={:.1} ret={:.1} | mi(arena={:.1} hblk={}/{:.1} uord={:.1} ford={:.1}) | xfree=[{},{},{},{}]",
            delivered as f64 / 1e6,
            mib(vm_rss), mib(vm_hwm), mib(smaps_anon), mib(smaps_dirty),
            mib(live), mib(peak), mib(alloc_retention),
            mib(mi.arena), mi.hblks, mib(mi.hblkhd), mib(mi.uordblks), mib(mi.fordblks),
            xdc[0], xdc[1], xdc[2], xdc[3]
        );
        #[cfg(stream_census)]
        if let Some(c) = c {
            println!(
                "  tiers: logical={:.1} owned_cap={:.1} live_alloc={:.1} VmRSS={:.1} (delta_owned={:+.1} delta_ret={:.1})",
                mib(c.logical_live_bytes()), mib(c.owned_capacity_bytes()),
                mib(live), mib(vm_rss),
                mib(live) - mib(c.owned_capacity_bytes()),
                mib(alloc_retention)
            );
            println!(
                "  slabs: segs={}(log={:.1},cap={:.1},sc={:?}) free_in={}(cap={:.1}) carry={:.2}/{:.2} seam={:.2}/{:.2}",
                c.segs_count, mib(c.segs_logical), mib(c.segs_cap), c.segs_strong_hist,
                c.free_in_count, mib(c.free_in_cap),
                mib(c.carry_len), mib(c.carry_cap), mib(c.seam_len), mib(c.seam_cap)
            );
            println!(
                "  cands: len={}/cap={:.2} open={} clm={} rdy={} none={} ahead={} unclaim={}",
                c.cands_len, mib(c.cands_cap_bytes), c.cands_open, c.cands_claimed,
                c.cands_ready_some, c.cands_ready_none, c.ahead, c.unclaimed
            );
            println!(
                "  shelf: q={}(cap={:.1}) syms={}(cap={:.1}) | rdy={}(log={:.1},cap={:.1},pk={:.1}) free_out={}(cap={:.1}) cur={:.2}/{:.2}",
                c.shelf_queues_count, mib(c.shelf_queues_cap),
                c.shelf_syms_count, mib(c.shelf_syms_cap),
                c.ready_count, mib(c.ready_logical), mib(c.ready_cap), mib(c.ready_cap_peak),
                c.free_out_count, mib(c.free_out_bytes), mib(c.cur_len), mib(c.cur_cap)
            );
            println!(
                "  wdec({}w): tot={:.1} [ll={:.1} chk={:.1} rle={:.1} runs={:.1} settled={:.1}(q={:.1}) open={:.1} fb={:.1} scan={:.1} front={:.1} ranks={:.1}] | cdec: open={:.1} fb={:.1} scan={:.1} front={:.1} ranks={:.1} settled={:.1}",
                c.workers_spawned, mib(c.worker_total_cap()),
                mib(c.workers_dec.ll_cap), mib(c.workers_dec.checkpoints_cap),
                mib(c.workers_dec.rle_cap), mib(c.workers_dec.runs_cap),
                mib(c.workers_dec.settled_cap), mib(c.workers_dec.settled_queues_cap),
                mib(c.workers_dec.open_cap), mib(c.workers_dec.fallback_cap),
                mib(c.workers_dec.scan_cap), mib(c.workers_dec.front_cap), mib(c.workers_dec.ranks_cap),
                mib(c.caller_dec.open_cap), mib(c.caller_dec.fallback_cap),
                mib(c.caller_dec.scan_cap), mib(c.caller_dec.front_cap), mib(c.caller_dec.ranks_cap),
                mib(c.caller_dec.settled_cap)
            );
            println!(
                "  cnts: seg(fresh={},pop={},rec={},fail_sh={},fail_cap={},fail_full={},os_drop={}/{:.1}M) out(fresh={},pop={},re={},rec={},drp_sm={},drp_max={},drp_cnt={},drp_M={:.1}) blocks(del={},open={},fb={},rep={}) waits(w={},c={})",
                c.seg_alloc_fresh, c.seg_pop_hit, c.seg_recycle_hit,
                c.seg_recycle_fail_shared, c.seg_recycle_fail_cap, c.seg_recycle_fail_full,
                c.seg_drops_to_os, c.seg_drops_to_os_bytes as f64 / (1024.0 * 1024.0),
                c.out_alloc_fresh, c.out_pop_hit, c.out_realloc, c.out_recycle_hit,
                c.out_recycle_drop_small, c.out_recycle_drop_maxcap, c.out_recycle_drop_count,
                c.out_recycle_drop_bytes as f64 / (1024.0 * 1024.0),
                c.blocks_delivered, c.blocks_open_decoded, c.blocks_fallback_decoded, c.blocks_repaired,
                c.worker_wait_events, c.caller_wait_events
            );
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let json = args.iter().any(|a| a == "--json");
    let pos: Vec<&str> = args[1..].iter().map(|s| s.as_str()).filter(|s| !s.starts_with("--")).collect();
    if pos.len() < 4 {
        eprintln!("usage: stream_plateau_census FILE COPIES THREADS PAUSE_MS [SAMPLE_MIB] [--json]");
        std::process::exit(2);
    }
    let path = pos[0].to_string();
    let copies: usize = pos[1].parse().unwrap();
    let threads: usize = pos[2].parse().unwrap();
    let pause_ms: u64 = pos[3].parse().unwrap();
    let sample_bytes: u64 = pos.get(4).map(|s| s.parse::<u64>().unwrap() << 20).unwrap_or(50 << 20);

    let m = mibz2::parallel::Machine::of(threads.max(1), 2, 20 << 20);
    let mut out = vec![0u8; 1 << 20];
    let mut total = 0u64;
    let mut next_sample = sample_bytes;
    let mut peak_rss = 0usize;
    let t0 = Instant::now();
    let f = std::fs::File::open(&path).unwrap();

    mibz2::parallel::with_machine(m, || {
        let mut r = mibz2::BzReader::parallel(Copies { f, path: path.clone(), left: copies }, threads);
        loop {
            let n = r.read(&mut out).unwrap();
            if n == 0 {
                break;
            }
            total += n as u64;
            let rss = read_kb_field("/proc/self/status", "VmRSS");
            if rss > peak_rss {
                peak_rss = rss;
                if total >= (20 << 20) && rss >= (peak_rss) && (total >= next_sample / 2) {
                    // Track last peak cleanly at end too
                }
            }
            if sample_bytes > 0 && total >= next_sample {
                #[cfg(stream_census)]
                let snap = r.stream_census();
                print_snapshot(
                    "sample",
                    total,
                    t0.elapsed().as_secs_f64(),
                    json,
                    #[cfg(stream_census)]
                    snap.as_ref(),
                );
                while next_sample <= total {
                    next_sample += sample_bytes;
                }
            }
            if pause_ms > 0 {
                std::thread::sleep(Duration::from_millis(pause_ms));
            }
        }
        #[cfg(stream_census)]
        let snap = r.stream_census();
        print_snapshot(
            "pre_drop",
            total,
            t0.elapsed().as_secs_f64(),
            json,
            #[cfg(stream_census)]
            snap.as_ref(),
        );
    });
    print_snapshot(
        "post_drop",
        total,
        t0.elapsed().as_secs_f64(),
        json,
        #[cfg(stream_census)]
        None,
    );
}
