#![forbid(unsafe_code)]
//! Deterministic three-level LRU replay of reconstructed access traces (distinct-residency, W2).
//!
//! Trace format (little-endian u64 per entry), written by ../streams.py:
//!   bit 0       write flag
//!   bits 1..6   stream id (0..62); 63 = marker
//!   bits 8..63  64-byte line address (for a marker: the phase tag, see below)
//! Marker entries (stream 63) carry `tag = block_slot << 8 | phase`; counters are accumulated per
//! (block_slot, stream) from the most recent marker on. A block slot with bit 31 of the tag set is a
//! warm-up pass whose counts are discarded by the caller.
//!
//! Geometry (args): L1 bytes/ways, L2 bytes/ways, L3 bytes/ways, inclusive flag (1 = an L3 eviction
//! back-invalidates L1 and L2, as on the i9's inclusive LLC). Every level allocates on read and write
//! miss (write-allocate). Dirty state is kept at the L3: a dirty L3 eviction is one DRAM write-back.
//!
//! Output: TSV `slot stream acc l1m l2m l3m wb`, `wb` = dirty L3 evictions charged to the stream whose
//! access caused them.
use std::{env, fs, io::Write};

struct Level {
    sets: usize,
    ways: usize,
    tags: Vec<u64>, // sets * ways, MRU first; u64::MAX = empty
}

impl Level {
    fn new(bytes: usize, ways: usize) -> Level {
        let sets = bytes / 64 / ways;
        assert!(sets.is_power_of_two(), "sets must be a power of two");
        Level { sets, ways, tags: vec![u64::MAX; sets * ways] }
    }
    /// Look up `line`; on a hit move it to MRU and return true. On a miss insert it at MRU and
    /// return (false, evicted line if any).
    fn access(&mut self, line: u64) -> (bool, Option<u64>) {
        let s = (line as usize) & (self.sets - 1);
        let row = &mut self.tags[s * self.ways..(s + 1) * self.ways];
        if let Some(i) = row.iter().position(|&t| t == line) {
            row[..=i].rotate_right(1);
            return (true, None);
        }
        let victim = row[self.ways - 1];
        row.rotate_right(1);
        row[0] = line;
        (false, if victim == u64::MAX { None } else { Some(victim) })
    }
    fn invalidate(&mut self, line: u64) {
        let s = (line as usize) & (self.sets - 1);
        let row = &mut self.tags[s * self.ways..(s + 1) * self.ways];
        if let Some(i) = row.iter().position(|&t| t == line) {
            row[i..].rotate_left(1);
            row[self.ways - 1] = u64::MAX;
        }
    }
}

fn main() {
    let a: Vec<String> = env::args().collect();
    if a.len() != 9 {
        eprintln!("usage: dr-lru TRACE L1B L1W L2B L2W L3B L3W INCLUSIVE");
        std::process::exit(2);
    }
    let p = |i: usize| a[i].parse::<usize>().unwrap();
    let raw = fs::read(&a[1]).unwrap();
    assert_eq!(raw.len() % 8, 0);
    let (mut l1, mut l2, mut l3) = (Level::new(p(2), p(3)), Level::new(p(4), p(5)), Level::new(p(6), p(7)));
    let inclusive = p(8) == 1;
    // dirty set for L3-resident lines
    let mut dirty: std::collections::HashSet<u64> = std::collections::HashSet::new();
    // counters[slot][stream] = [acc, l1m, l2m, l3m, wb]
    let mut counters: std::collections::BTreeMap<(u32, u32), [u64; 5]> = std::collections::BTreeMap::new();
    let mut slot: u32 = 0;
    for chunk in raw.chunks_exact(8) {
        let e = u64::from_le_bytes(chunk.try_into().unwrap());
        let stream = ((e >> 1) & 63) as u32;
        let addr = e >> 8;
        if stream == 63 {
            slot = (addr >> 8) as u32;
            continue;
        }
        let w = e & 1 == 1;
        let c = counters.entry((slot, stream)).or_insert([0; 5]);
        c[0] += 1;
        let (h1, _) = l1.access(addr);
        if !h1 {
            c[1] += 1;
            let (h2, _) = l2.access(addr);
            if !h2 {
                c[2] += 1;
                let (h3, ev) = l3.access(addr);
                if !h3 {
                    c[3] += 1;
                }
                if let Some(v) = ev {
                    if dirty.remove(&v) {
                        c[4] += 1;
                    }
                    if inclusive {
                        l1.invalidate(v);
                        l2.invalidate(v);
                    }
                }
            }
        }
        if w {
            dirty.insert(addr);
        }
    }
    let mut out = std::io::stdout().lock();
    writeln!(out, "slot\tstream\tacc\tl1m\tl2m\tl3m\twb").unwrap();
    for ((s, st), c) in counters {
        writeln!(out, "{s}\t{st}\t{}\t{}\t{}\t{}\t{}", c[0], c[1], c[2], c[3], c[4]).unwrap();
    }
}
