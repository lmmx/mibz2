//! The cache projector: replays one or more logs through a model of a machine's data caches and
//! reports, per stage, where each access was served (L1, L2, L3 or DRAM), with DRAM traffic.
//!
//! The model: private L1d and L2 per core, a shared last-level cache, 64-byte lines, true LRU in
//! every set, write-back and write-allocate, and an optionally inclusive L3 (an L3 eviction
//! removes the line from every core's L1 and L2). Several logs run on several cores at once,
//! one record each in turn, sharing the L3. A core given more logs than one runs them one after
//! another in the same address space (a worker reusing its buffers block after block).
//!
//! Physical addresses: a log's addresses are virtual. L1 is indexed by bits a page offset holds,
//! so it sees them as they are; L2 and L3 index physical bits above the page offset, which a
//! 4 KiB page maps to an arbitrary frame. Each virtual page is given a pseudo-random frame
//! (a fixed hash, seedable), and each core's address space is kept apart.
//!
//! Optional stream prefetcher (`Prefetch::Stream`): per core, when a demand access misses L2 on
//! line `x` and line `x - 1` of the same 4 KiB page was accessed among the core's last few L2
//! accesses, lines `x + 1 ..= x + DEGREE` of that page are fetched into L2 (and the L3). It is
//! a simplification of the L2 streamer, stated so its effect can be switched off.
use crate::log::Log;

#[derive(Clone, Copy, Debug)]
pub struct Level {
    pub bytes: u64,
    pub ways: usize,
    /// load-to-use latency in core cycles, unloaded
    pub latency: f64,
}

#[derive(Clone, Debug)]
pub struct Machine {
    pub name: &'static str,
    pub l1: Level,
    pub l2: Level,
    pub l3: Level,
    pub inclusive_l3: bool,
    /// a dirty line evicted from L1 (L2) is written into L2 (L3), allocating it if absent;
    /// false: write-backs are not simulated (Cachegrind's simulator)
    pub writeback_alloc: bool,
    /// DRAM load-to-use latency, cycles
    pub dram_latency: f64,
    /// core clock, GHz
    pub ghz: f64,
    /// L1d misses that can be outstanding at once (line fill buffers)
    pub fill_buffers: usize,
    /// loads and stores that can be in flight in the core's window
    pub load_buffer: usize,
    pub store_buffer: usize,
}

impl Machine {
    /// Intel Core i9-10900K (Comet Lake-S, 10 cores): 32 KiB 8-way L1d and 256 KiB 4-way L2 per
    /// core, a 20 MiB 16-way shared inclusive L3 (Intel's specifications). Latencies: L1 5 and
    /// L2 14 cycles (Skylake-family figures); L3 65 cycles under load (measured on the i9,
    /// research/performance-model/README.md); DRAM 80 ns (assumed, DDR4). 12 fill buffers,
    /// 72-entry load and 56-entry store buffers (Skylake-family). 4.9 GHz, the clock the
    /// measured 65 cycles = 13.3 ns implies.
    pub fn i9_10900k() -> Machine {
        Machine {
            name: "i9-10900K",
            l1: Level { bytes: 32 << 10, ways: 8, latency: 5.0 },
            l2: Level { bytes: 256 << 10, ways: 4, latency: 14.0 },
            l3: Level { bytes: 20 << 20, ways: 16, latency: 65.0 },
            inclusive_l3: true,
            writeback_alloc: true,
            dram_latency: 80.0 * 4.9,
            ghz: 4.9,
            fill_buffers: 12,
            load_buffer: 72,
            store_buffer: 56,
        }
    }
    /// The research VM's core: a Golden Cove-class Xeon guest with 48 KiB 12-way L1d and 2 MiB
    /// 16-way L2 per core and 260 MiB of shared 20-way L3, as its kernel reports them,
    /// non-inclusive. Latencies measured on the VM by `distillate probe` (random pointer chase,
    /// 4 KiB pages; research/distillate/results/probe-vm.tsv): L1 1.55 ns, L2 5.0 ns (its flat
    /// part, 64 KiB to 384 KiB; past 1 MiB the TLB adds up to 5 ns, which this model leaves
    /// out), L3 50 ns, DRAM 170 ns; clock 3.5 GHz (dependent adds measured 3.4 to 3.7). 16 fill
    /// buffers, 192-entry load and 114-entry store buffers (Golden Cove).
    pub fn xeon_vm() -> Machine {
        let ghz = 3.5;
        Machine {
            name: "research VM (Xeon)",
            l1: Level { bytes: 48 << 10, ways: 12, latency: 1.55 * ghz },
            l2: Level { bytes: 2 << 20, ways: 16, latency: 5.0 * ghz },
            l3: Level { bytes: 260 << 20, ways: 20, latency: 50.0 * ghz },
            inclusive_l3: false,
            writeback_alloc: true,
            dram_latency: 170.0 * ghz,
            ghz,
            fill_buffers: 16,
            load_buffer: 192,
            store_buffer: 114,
        }
    }
    /// The same caches as Valgrind's Cachegrind configured `--D1=32768,8,64 --LL=262144,4,64`
    /// (two levels, no L3): a check of this simulator against Cachegrind's on the same trace
    pub fn cachegrind_like(d1: Level, ll: Level) -> Machine {
        Machine {
            name: "cachegrind-like",
            l1: d1,
            l2: ll,
            l3: Level { bytes: 0, ways: 1, latency: 0.0 },
            inclusive_l3: false,
            writeback_alloc: false,
            dram_latency: 0.0,
            ghz: 1.0,
            fill_buffers: 12,
            load_buffer: 72,
            store_buffer: 56,
        }
    }
    pub fn latency(&self, level: u8) -> f64 {
        match level {
            1 => self.l1.latency,
            2 => self.l2.latency,
            3 => self.l3.latency,
            _ => self.dram_latency,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Prefetch {
    None,
    Stream,
}
const DEGREE: u64 = 4;
const HISTORY: usize = 16;

#[derive(Clone, Copy, PartialEq)]
pub enum Index {
    /// set = line mod sets (L1, and Cachegrind's simulator)
    Modulo,
    /// set = a hash of the line (Intel's L3 slice and set hash is not public)
    Hash,
}

/// Replacement on insertion. `Lru`: a new line enters at the most recently used position.
/// `Dip`: dynamic insertion (Qureshi et al., ISCA 2007): 32 leader sets insert by LRU, 32 by
/// bimodal insertion (at the least recently used position, but at the most recently used one
/// time in 32), and the others follow whichever leaders miss less, so a working set larger
/// than the cache keeps part of itself instead of thrashing. Intel has used adaptive insertion
/// of this kind in its L3 since Ivy Bridge; the exact policy is not public.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Policy {
    Lru,
    Dip,
}

struct Cache {
    policy: Policy,
    psel: i32,
    bip: u64,
    sets: usize,
    ways: usize,
    index: Index,
    tags: Vec<u64>,
    stamp: Vec<u64>,
    dirty: Vec<bool>,
    clock: u64,
}

const EMPTY: u64 = u64::MAX;

fn mix(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

impl Cache {
    fn new(l: Level, index: Index, policy: Policy) -> Cache {
        let lines = (l.bytes / 64) as usize;
        let sets = (lines / l.ways).max(1);
        Cache { policy, psel: 512, bip: 0, sets, ways: l.ways, index, tags: vec![EMPTY; sets * l.ways], stamp: vec![0; sets * l.ways], dirty: vec![false; sets * l.ways], clock: 0 }
    }
    fn set(&self, line: u64) -> usize {
        let h = match self.index {
            Index::Modulo => line,
            Index::Hash => mix(line),
        };
        (h % self.sets as u64) as usize * self.ways
    }
    fn find(&self, line: u64) -> Option<usize> {
        let s = self.set(line);
        (s..s + self.ways).find(|&i| self.tags[i] == line)
    }
    /// a hit refreshes the line (and dirties it on a store)
    fn hit(&mut self, line: u64, store: bool) -> bool {
        if let Some(i) = self.find(line) {
            self.clock += 1;
            self.stamp[i] = self.clock;
            self.dirty[i] |= store;
            true
        } else {
            false
        }
    }
    /// insert a line not present; the victim, if one was evicted, with its dirty bit
    fn insert(&mut self, line: u64, dirty: bool) -> Option<(u64, bool)> {
        let s = self.set(line);
        let i = (s..s + self.ways).min_by_key(|&i| if self.tags[i] == EMPTY { 0 } else { self.stamp[i] }).unwrap();
        let victim = (self.tags[i] != EMPTY).then_some((self.tags[i], self.dirty[i]));
        self.clock += 1;
        self.tags[i] = line;
        self.stamp[i] = self.clock;
        if self.policy == Policy::Dip {
            // this insertion is a miss in set s / ways
            let leader = (s / self.ways) % 64;
            match leader {
                0 => self.psel = (self.psel + 1).min(1023),
                1 => self.psel = (self.psel - 1).max(0),
                _ => {}
            }
            let bimodal = leader == 1 || (leader != 0 && self.psel > 512);
            if bimodal {
                self.bip += 1;
                if self.bip % 32 != 0 {
                    self.stamp[i] = 1; // least recently used: the next victim unless reused
                }
            }
        }
        self.dirty[i] = dirty;
        victim
    }
    fn remove(&mut self, line: u64) -> Option<bool> {
        let i = self.find(line)?;
        self.tags[i] = EMPTY;
        Some(std::mem::take(&mut self.dirty[i]))
    }
    fn set_dirty(&mut self, line: u64) -> bool {
        match self.find(line) {
            Some(i) => {
                self.dirty[i] = true;
                true
            }
            None => false,
        }
    }
}

struct Core {
    l1: Cache,
    l2: Cache,
    recent: Vec<u64>,
}

pub struct Hierarchy {
    pub m: Machine,
    cores: Vec<Core>,
    l3: Option<Cache>,
    prefetch: Prefetch,
    seed: u64,
    /// lines written back to DRAM, and fetched from it (demand and prefetch)
    pub dram_writebacks: u64,
    pub dram_fills: u64,
    pub prefetches: u64,
}

impl Hierarchy {
    pub fn new(m: Machine, cores: usize, prefetch: Prefetch, seed: u64, l3_policy: Policy) -> Hierarchy {
        let cores = (0..cores)
            .map(|_| Core { l1: Cache::new(m.l1, Index::Modulo, Policy::Lru), l2: Cache::new(m.l2, Index::Modulo, Policy::Lru), recent: vec![] })
            .collect();
        let l3 = (m.l3.bytes > 0).then(|| Cache::new(m.l3, Index::Hash, l3_policy));
        Hierarchy { m, cores, l3, prefetch, seed, dram_writebacks: 0, dram_fills: 0, prefetches: 0 }
    }

    /// virtual address on `core` to a physical line
    pub fn phys_line(&self, core: usize, addr: u64, physical: bool) -> u64 {
        if !physical {
            return addr / 64;
        }
        let vpage = (addr >> 12) ^ ((core as u64) << 44);
        let frame = mix(vpage ^ self.seed) & ((1 << 30) - 1);
        (frame << 6) | ((addr >> 6) & 63)
    }

    fn l2_victim(&mut self, c: usize, v: Option<(u64, bool)>) {
        if let Some((line, true)) = v {
            match &mut self.l3 {
                Some(l3) => {
                    if !l3.set_dirty(line) {
                        if let Some((_, d)) = l3.insert(line, true) {
                            self.dram_writebacks += d as u64;
                        }
                    }
                }
                None => self.dram_writebacks += 1,
            }
        }
        let _ = c;
    }

    fn l1_victim(&mut self, c: usize, v: Option<(u64, bool)>) {
        if !self.m.writeback_alloc {
            return;
        }
        if let Some((line, true)) = v {
            if !self.cores[c].l2.set_dirty(line) {
                let v2 = self.cores[c].l2.insert(line, true);
                self.l2_victim(c, v2);
            }
        }
    }

    /// fill the L3 with a line from DRAM, back-invalidating an inclusive L3's victim
    fn l3_fill(&mut self, line: u64) {
        self.dram_fills += 1;
        let Some(l3) = &mut self.l3 else { return };
        if let Some((victim, mut dirty)) = l3.insert(line, false) {
            if self.m.inclusive_l3 {
                for core in &mut self.cores {
                    dirty |= core.l1.remove(victim).unwrap_or(false);
                    dirty |= core.l2.remove(victim).unwrap_or(false);
                }
            }
            self.dram_writebacks += dirty as u64;
        }
    }

    fn l2_fill(&mut self, c: usize, line: u64) {
        let v = self.cores[c].l2.insert(line, false);
        if self.m.writeback_alloc {
            self.l2_victim(c, v);
        }
    }

    /// one line access on `core`: the level that served it (1 L1, 2 L2, 3 L3, 4 DRAM)
    pub fn access(&mut self, c: usize, line: u64, store: bool) -> u8 {
        if self.cores[c].l1.hit(line, store) {
            return 1;
        }
        let level = if self.cores[c].l2.hit(line, false) {
            2
        } else {
            let in_l3 = self.l3.as_mut().is_some_and(|l3| l3.hit(line, false));
            let level = if in_l3 {
                3
            } else {
                self.l3_fill(line);
                4
            };
            self.l2_fill(c, line);
            if self.prefetch == Prefetch::Stream {
                let page = line >> 6;
                let seq = self.cores[c].recent.contains(&(line.wrapping_sub(1)));
                if seq {
                    for k in 1..=DEGREE {
                        let p = line + k;
                        if p >> 6 != page {
                            break;
                        }
                        if self.cores[c].l2.find(p).is_none() {
                            self.prefetches += 1;
                            let in_l3 = self.l3.as_mut().is_some_and(|l3| l3.hit(p, false));
                            if !in_l3 {
                                self.l3_fill(p);
                            }
                            self.l2_fill(c, p);
                        }
                    }
                }
            }
            level
        };
        if self.prefetch == Prefetch::Stream {
            let r = &mut self.cores[c].recent;
            if r.len() == HISTORY {
                r.remove(0);
            }
            r.push(line);
        }
        let v = self.cores[c].l1.insert(line, store);
        self.l1_victim(c, v);
        level
    }
}

#[derive(Default, Clone, Debug)]
pub struct StageCache {
    /// records, and those any of whose lines missed L1, and missed L2 (Cachegrind counts a
    /// reference once, as a miss if any of its lines missed)
    pub records: [u64; 2],
    pub rec_l1_miss: [u64; 2],
    pub rec_l2_miss: [u64; 2],
    pub line_accesses: u64,
    pub load_lines: u64,
    pub served: [u64; 5],
    pub load_served: [u64; 5],
}

pub struct Run {
    /// per log: the level that served each record (the worst of its lines)
    pub levels: Vec<Vec<u8>>,
    /// per log, per stage
    pub stages: Vec<Vec<StageCache>>,
    pub dram_fills: u64,
    pub dram_writebacks: u64,
    pub prefetches: u64,
}

pub struct Options {
    pub cores: usize,
    pub prefetch: Prefetch,
    pub physical: bool,
    pub seed: u64,
    /// replay each core's logs this many times, keeping only the last pass (warm caches)
    pub passes: usize,
    /// the last level's insertion policy
    pub l3_policy: Policy,
}

/// Replays `logs` on `opts.cores` cores: log `i` on core `i % cores`, cores interleaved one
/// record at a time, each core's logs one after another
pub fn run(m: &Machine, logs: &[&Log], opts: &Options) -> Run {
    let mut h = Hierarchy::new(m.clone(), opts.cores, opts.prefetch, opts.seed, opts.l3_policy);
    let per_core: Vec<Vec<usize>> = (0..opts.cores).map(|c| (c..logs.len()).step_by(opts.cores).collect()).collect();
    let mut levels: Vec<Vec<u8>> = logs.iter().map(|l| vec![0; l.recs.len()]).collect();
    let mut stages: Vec<Vec<StageCache>> = logs.iter().map(|l| vec![StageCache::default(); l.stages.len()]).collect();
    let (mut f0, mut w0, mut p0) = (0, 0, 0);
    for pass in 0..opts.passes.max(1) {
        let last = pass + 1 == opts.passes.max(1);
        if last {
            (f0, w0, p0) = (h.dram_fills, h.dram_writebacks, h.prefetches);
        }
        // (log index in per_core[c], record index) for each core
        let mut pos: Vec<(usize, usize)> = vec![(0, 0); opts.cores];
        loop {
            let mut any = false;
            for c in 0..opts.cores {
                let (k, i) = pos[c];
                let Some(&li) = per_core[c].get(k) else { continue };
                any = true;
                let r = logs[li].recs[i];
                let (a, b) = r.lines();
                let mut worst = 1u8;
                for l in a..=b {
                    let pl = h.phys_line(c, l * 64, opts.physical);
                    let lv = h.access(c, pl, !r.is_load());
                    worst = worst.max(lv);
                    if last {
                        let s = &mut stages[li][usize::from(r.stage)];
                        s.line_accesses += 1;
                        s.served[usize::from(lv)] += 1;
                        if r.is_load() {
                            s.load_lines += 1;
                            s.load_served[usize::from(lv)] += 1;
                        }
                    }
                }
                if last {
                    levels[li][i] = worst;
                    let s = &mut stages[li][usize::from(r.stage)];
                    let k = usize::from(r.kind);
                    s.records[k] += 1;
                    s.rec_l1_miss[k] += (worst > 1) as u64;
                    s.rec_l2_miss[k] += (worst > 2) as u64;
                }
                pos[c] = if i + 1 == logs[li].recs.len() { (k + 1, 0) } else { (k, i + 1) };
            }
            if !any {
                break;
            }
        }
    }
    Run { levels, stages, dram_fills: h.dram_fills - f0, dram_writebacks: h.dram_writebacks - w0, prefetches: h.prefetches - p0 }
}

pub fn report(m: &Machine, logs: &[&Log], r: &Run) -> String {
    use std::fmt::Write;
    let mut s = String::new();
    let _ = writeln!(s, "# cache: {} on {} log(s); DRAM fills {} lines ({:.1} KiB), writebacks {} lines, prefetches {}",
        m.name, logs.len(), r.dram_fills, r.dram_fills as f64 / 16.0, r.dram_writebacks, r.prefetches);
    let _ = writeln!(s, "log\tstage\tline_acc\tL1\tL2\tL3\tDRAM\tload_lines\tload_L1miss\tload_L2miss\tload_L3miss\tloads\tstores\tload_rec_L1miss\tstore_rec_L1miss\tload_rec_L2miss\tstore_rec_L2miss");
    for (li, st) in r.stages.iter().enumerate() {
        let mut tot = StageCache::default();
        for (si, x) in st.iter().enumerate() {
            if x.line_accesses == 0 {
                continue;
            }
            let _ = writeln!(s, "{li}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}", logs[li].stage_name(si as u8), x.line_accesses,
                x.served[1], x.served[2], x.served[3], x.served[4], x.load_lines,
                x.load_served[2] + x.load_served[3] + x.load_served[4], x.load_served[3] + x.load_served[4], x.load_served[4],
                x.records[0], x.records[1], x.rec_l1_miss[0], x.rec_l1_miss[1], x.rec_l2_miss[0], x.rec_l2_miss[1]);
            tot.line_accesses += x.line_accesses;
            tot.load_lines += x.load_lines;
            for k in 0..2 {
                tot.records[k] += x.records[k];
                tot.rec_l1_miss[k] += x.rec_l1_miss[k];
                tot.rec_l2_miss[k] += x.rec_l2_miss[k];
            }
            for k in 0..5 {
                tot.served[k] += x.served[k];
                tot.load_served[k] += x.load_served[k];
            }
        }
        let x = tot;
        let _ = writeln!(s, "{li}\tALL\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}", x.line_accesses, x.served[1], x.served[2], x.served[3], x.served[4],
            x.load_lines, x.load_served[2] + x.load_served[3] + x.load_served[4], x.load_served[3] + x.load_served[4], x.load_served[4],
            x.records[0], x.records[1], x.rec_l1_miss[0], x.rec_l1_miss[1], x.rec_l2_miss[0], x.rec_l2_miss[1]);
    }
    s
}
