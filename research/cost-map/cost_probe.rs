//! Throwaway per-block abstract-cost counter & stage-wall timer (research/cost-map).
//! Never committed to `src/`; injected into a throwaway worktree only.

use std::cell::RefCell;
use std::time::Instant;

#[derive(Clone, Default)]
pub struct BlockCount {
    pub block: usize,
    pub is_open: bool,
    pub n: u32,
    pub out_bytes: usize,
    pub huff_syms: usize,
    pub mtf_runs: usize,
    pub m: u32,
    pub strips: usize,
    pub init_nodes: usize,
    pub final_nodes: usize,
    pub steps: u64,
    pub self_close: u64,
    pub bot_wins: u64,
    pub top_wins: u64,
    pub equal: u64,
    pub removed_sum: u64,
    pub removed_per_step: Vec<u32>,
    pub zorich_batches: u64,
    pub puts: u64,
    pub put_bytes: u64,
    pub bands: usize,
    pub bands_short: usize,
    pub bands_long: usize,
    pub tour_len: u64,
    pub spelled_len: u64,
    pub long_spells: u64,
    pub num_pages: usize,
    pub evac_codes: usize,
    pub rle1_runs: usize,
    pub rle1_extra_bytes: usize,
}

#[derive(Clone, Copy, Default)]
pub struct BlockTime {
    pub block: usize,
    pub is_open: bool,
    pub huffman_scan_ns: u64,
    pub mtf_rle2_ns: u64,
    pub pass1_ns: u64,
    pub elim_construct_ns: u64,
    pub elimination_ns: u64,
    pub elim_seal_ns: u64,
    pub induction_ns: u64,
    pub wiring_ns: u64,
    pub chase_or_walk_ns: u64,
    pub spelling_ns: u64,
    pub spell_settle_ns: u64,
    pub rle1_ns: u64,
    pub crc_ns: u64,
}

#[derive(Clone, Copy)]
pub enum Stage {
    HuffmanScan,
    MtfRle2,
    Pass1,
    ElimConstruct,
    Elimination,
    ElimSeal,
    Induction,
    Wiring,
    ChaseOrWalk,
    Spelling,
    SpellSettle,
    Rle1,
    Crc,
}

struct State {
    cur_count: BlockCount,
    counts: Vec<BlockCount>,
    cur_time: BlockTime,
    times: Vec<BlockTime>,
    last_kind: u8,
    dump_path: Option<String>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            cur_count: BlockCount::default(),
            counts: Vec::new(),
            cur_time: BlockTime::default(),
            times: Vec::new(),
            last_kind: 9,
            dump_path: std::env::var("COSTMAP_DUMP").ok(),
        }
    }
}

use std::sync::Mutex;

static GLOBAL_TIMES: Mutex<Vec<BlockTime>> = Mutex::new(Vec::new());
static GLOBAL_BLK: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

pub fn reset() {
    GLOBAL_BLK.store(0, std::sync::atomic::Ordering::SeqCst);
    GLOBAL_TIMES.lock().unwrap().clear();
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        s.counts.clear();
        s.times.clear();
        s.cur_count = BlockCount::default();
        s.cur_time = BlockTime::default();
        s.last_kind = 9;
    });
}

pub fn begin_block(block: usize) {
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        s.cur_count = BlockCount {
            block,
            ..Default::default()
        };
        s.cur_time = BlockTime {
            block,
            ..Default::default()
        };
        s.last_kind = 9;
    });
}

pub fn end_block() {
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        let c = std::mem::take(&mut s.cur_count);
        s.counts.push(c);
        let t = s.cur_time;
        GLOBAL_TIMES.lock().unwrap().push(t);
    });
}

pub struct BlockGuard;
impl BlockGuard {
    pub fn enter_auto() -> Self {
        let idx = GLOBAL_BLK.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        begin_block(idx);
        Self
    }
}
impl Drop for BlockGuard {
    fn drop(&mut self) {
        end_block();
    }
}

pub fn take_counts() -> Vec<BlockCount> {
    STATE.with(|s| std::mem::take(&mut s.borrow_mut().counts))
}

pub fn take_times() -> Vec<BlockTime> {
    std::mem::take(&mut *GLOBAL_TIMES.lock().unwrap())
}

pub fn mark_open() {
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        s.cur_count.is_open = true;
        s.cur_time.is_open = true;
    });
}

pub fn record_huff_syms(syms: usize) {
    STATE.with(|s| s.borrow_mut().cur_count.huff_syms = syms);
}

pub fn record_mtf(n: usize, mtf_runs: usize) {
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        s.cur_count.n = n as u32;
        s.cur_count.mtf_runs = mtf_runs;
    });
}

pub fn record_out_bytes(out_bytes: usize, rle1_runs: usize, rle1_extra_bytes: usize) {
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        s.cur_count.out_bytes = out_bytes;
        s.cur_count.rle1_runs = rle1_runs;
        s.cur_count.rle1_extra_bytes = rle1_extra_bytes;
    });
}

pub fn record_open_setup(m: u32, strips: usize, init_nodes: usize) {
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        s.cur_count.is_open = true;
        s.cur_time.is_open = true;
        s.cur_count.m = m;
        s.cur_count.strips = strips;
        s.cur_count.init_nodes = init_nodes;
        s.last_kind = 9;
    });
}

pub fn record_final_nodes(final_nodes: usize) {
    STATE.with(|s| s.borrow_mut().cur_count.final_nodes = final_nodes);
}

pub fn maybe_dump_arena(stride: u32, nodes: u32, n: u32, tape_len: u32, spirals: u32, arena: &[u32]) {
    STATE.with(|s| {
        let s = s.borrow();
        if let Some(ref path) = s.dump_path {
            use std::io::Write;
            let mut f = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(path)
                .expect("open COSTMAP_DUMP");
            let hdr = [s.cur_count.block as u32, stride, nodes, n, s.cur_count.m, tape_len, spirals];
            for h in hdr {
                f.write_all(&h.to_le_bytes()).unwrap();
            }
            for &w in arena {
                f.write_all(&w.to_le_bytes()).unwrap();
            }
        }
    });
}

/// kind: 0 = botWins (aw < bw), 1 = topWins (bw < aw), 2 = selfClose (x == y), 3 = equal (aw == bw)
#[inline(always)]
pub fn record_step(kind: u8, w: u32) {
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        let last = s.last_kind;
        if !(kind < 2 && kind == last) {
            s.cur_count.zorich_batches += 1;
        }
        s.last_kind = kind;
        let c = &mut s.cur_count;
        c.steps += 1;
        match kind {
            0 => c.bot_wins += 1,
            1 => c.top_wins += 1,
            2 => c.self_close += 1,
            3 => c.equal += 1,
            _ => unreachable!(),
        }
        c.removed_sum += u64::from(w);
        c.removed_per_step.push(w);
    });
}

#[inline(always)]
pub fn record_put(len: usize) {
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        s.cur_count.puts += 1;
        s.cur_count.put_bytes += len as u64;
    });
}

#[inline(always)]
pub fn record_band(is_long: bool, is_short: bool) {
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        s.cur_count.bands += 1;
        if is_long {
            s.cur_count.bands_long += 1;
        } else if is_short {
            s.cur_count.bands_short += 1;
        }
    });
}

pub fn record_tour_setup(tour_len: usize, num_pages: usize) {
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        s.cur_count.tour_len = tour_len as u64;
        s.cur_count.num_pages = num_pages;
    });
}

pub fn record_evac(evac_codes: usize) {
    STATE.with(|s| s.borrow_mut().cur_count.evac_codes = evac_codes);
}

#[inline(always)]
pub fn record_long_spell() {
    STATE.with(|s| s.borrow_mut().cur_count.long_spells += 1);
}

pub fn record_spelled_len(spelled_len: usize) {
    STATE.with(|s| s.borrow_mut().cur_count.spelled_len = spelled_len as u64);
}

pub struct Timer {
    stage: Stage,
    start: Instant,
}

impl Timer {
    #[inline(always)]
    pub fn enter(stage: Stage) -> Self {
        Self {
            stage,
            start: Instant::now(),
        }
    }
}

impl Drop for Timer {
    #[inline(always)]
    fn drop(&mut self) {
        let dt = self.start.elapsed().as_nanos() as u64;
        STATE.with(|s| {
            let t = &mut s.borrow_mut().cur_time;
            match self.stage {
                Stage::HuffmanScan => t.huffman_scan_ns += dt,
                Stage::MtfRle2 => t.mtf_rle2_ns += dt,
                Stage::Pass1 => t.pass1_ns += dt,
                Stage::ElimConstruct => t.elim_construct_ns += dt,
                Stage::Elimination => t.elimination_ns += dt,
                Stage::ElimSeal => t.elim_seal_ns += dt,
                Stage::Induction => t.induction_ns += dt,
                Stage::Wiring => t.wiring_ns += dt,
                Stage::ChaseOrWalk => t.chase_or_walk_ns += dt,
                Stage::Spelling => t.spelling_ns += dt,
                Stage::SpellSettle => t.spell_settle_ns += dt,
                Stage::Rle1 => t.rle1_ns += dt,
                Stage::Crc => t.crc_ns += dt,
            }
        });
    }
}
