// Appended only to an archived copy of program.rs (forbid unsafe_code).
use std::collections::{BTreeMap, HashSet};

#[derive(Clone, Copy)]
struct Visit {
    code: u16,
    start: usize,
    end: usize,
    page: usize,
    tile: usize,
    clean: bool,
    long: bool,
}

#[derive(Clone, Copy, Default)]
struct Entry {
    key: u64,
    at: u32,
    len: u32,
    crc: u32,
    count: u32,
}

fn append(mut x: u32, len: usize, z: u32) -> u32 {
    // A slow reference for advancing x by len zero bytes, not a timed kernel.
    for _ in 0..8 * len {
        x = if x >> 31 == 0 {
            x << 1
        } else {
            (x << 1) ^ 0x04c11db7
        };
    }
    x ^ z
}

impl Program {
    fn value(&self, id: usize) -> &[u8] {
        let slot = &self.slots[id];
        if self.widths[id] == super::LONG {
            super::long_word(slot, &self.long)
        } else {
            &slot[..self.widths[id] as usize]
        }
    }

    fn observe(&self, scratch: &[u8], dst: &[u8], k: Kernels, check: u32) {
        let mut stats = BTreeMap::new();
        let mut add = |name: &'static str, n: usize| *stats.entry(name).or_insert(0usize) += n;
        let mut visits = Vec::new();
        let base = self.widths.len() - self.undo.len();
        let mut replay = Vec::new();
        let (mut letter, mut run) = (0u8, 0usize);
        let (mut page, mut tile, mut at) = (0, 0, 0);
        let mut states = HashSet::new();
        let mut seen = HashSet::new();
        for &(first, last, count) in &self.segments {
            let mut p = first;
            loop {
                let offset = page_start(scratch.len(), p, U16_PAGE_BYTES);
                let n = if p == last {
                    count as usize
                } else {
                    PAGE_CODES
                };
                for bytes in scratch[offset..offset + 2 * n].chunks_exact(2) {
                    let code = u16::from_le_bytes(bytes.try_into().unwrap());
                    let id = code as usize;
                    let clean = id < base;
                    let raw = self.value(if clean { id } else { self.undo[id - base] });
                    let long = raw.len() > INLINE;
                    let start = replay.len();
                    if long {
                        add("raw_long", 1);
                        add(["fresh", "in1", "in2", "in3", "count"][run], 1);
                        if clean {
                            add("long", 1);
                            add("bytes", raw.len());
                            let group = match raw.len() {
                                ..=32 => 0,
                                33..=64 => 1,
                                65..=128 => 2,
                                129..=256 => 3,
                                _ => 4,
                            };
                            add(["n32", "n64", "n128", "n256", "nplus"][group], 1);
                            if !seen.insert(code) {
                                add("repeat", 1);
                                add("repeat_bytes", raw.len());
                                add(["r32", "r64", "r128", "r256", "rplus"][group], 1);
                            }
                            if !states.insert((code, letter, run)) {
                                add("same_entry", 1);
                            }
                        }
                    }
                    let mut edited = false;
                    for &b in raw {
                        if run == 4 {
                            edited = true;
                            replay.resize(replay.len() + b as usize, letter);
                            (letter, run) = (0, 0);
                        } else {
                            run = if b == letter { run + 1 } else { 1 };
                            letter = b;
                            replay.push(b);
                        }
                    }
                    assert_eq!(edited, !clean);
                    assert_eq!(&replay[start..], self.value(id));
                    let end = replay.len();
                    visits.push(Visit {
                        code,
                        start,
                        end,
                        page,
                        tile,
                        clean,
                        long,
                    });
                }
                if replay.len() - at >= TILE {
                    tile += 1;
                    at = replay.len();
                }
                page += 1;
                if p == last {
                    break;
                }
                p = self.arena.next_page[p as usize];
            }
        }
        assert_ne!(run, 4);
        assert_eq!(replay, dst);
        add("tiles", tile + usize::from(at < dst.len()));
        add("pages", page);
        add("output", dst.len());
        add("codes", visits.len());
        let mut prior = HashSet::new();
        let mut table = [Entry::default(); 1024];
        assert_eq!(std::mem::size_of::<Entry>(), 24);
        let mut sum = !0u32;
        let mut span = 0;
        let mut skip = 0;
        let mut last = None;
        for (i, &v) in visits.iter().enumerate() {
            if i > 0 && visits[i - 1].tile != v.tile && span < v.start {
                sum = crc::update_with(sum, &dst[span..v.start], k);
                add("spans", 1);
                span = v.start;
            }
            if v.long && v.clean {
                if let Some(j) = last {
                    let prev: Visit = visits[j];
                    let gap = v.start - prev.end;
                    add(
                        match gap {
                            0 => "adjacent",
                            1..=16 => "gap16",
                            17..=63 => "gap63",
                            _ => "gap_more",
                        },
                        1,
                    );
                    add("gap_bytes", gap);
                    add("cross_page", usize::from(prev.page != v.page));
                    add("cross_tile", usize::from(prev.tile != v.tile));
                }
                last = Some(i);
            }
            if !v.long || !v.clean {
                continue;
            }
            let active = i >= skip;
            add("tested", usize::from(active));
            let mut key = v.code as u64;
            for j in i + 1..visits.len().min(i + 4) {
                let w = visits[j];
                if !w.clean || w.page != v.page {
                    break;
                }
                key |= (w.code as u64) << (16 * (j - i));
                if !w.long {
                    continue;
                }
                let count = (j - i + 1) as u32;
                let len = w.end - v.start;
                add("pairs", 1);
                if !prior.insert((key, count)) {
                    add(["free0", "free1", "free2"][j - i - 1], 1);
                    add("free_bytes", len);
                }
                if active {
                    add("probes", 1);
                    let index = (key.wrapping_mul(0x9e3779b97f4a7c15) >> 54) as usize;
                    let e = &mut table[index];
                    let src = e.at as usize;
                    if e.key == key && e.count == count && src + e.len as usize <= v.start {
                        assert_eq!(len, e.len as usize);
                        assert_eq!(dst[src..src + len], dst[v.start..w.end]);
                        if span < v.start {
                            sum = crc::update_with(sum, &dst[span..v.start], k);
                            add("spans", 1);
                            add("short_spans", usize::from(v.start - span < 64));
                        }
                        sum = append(sum, len, e.crc);
                        add(["hit0", "hit1", "hit2"][j - i - 1], 1);
                        add("hit_bytes", len);
                        span = w.end;
                        skip = j + 1;
                    } else {
                        // Pending until this entire source is committed. No overlapping hit can read it.
                        *e = Entry {
                            key,
                            count,
                            at: v.start as u32,
                            len: len as u32,
                            crc: crc::update_with(0, &dst[v.start..w.end], k),
                        };
                        add("builds", 1);
                        add("build_bytes", len);
                    }
                }
                break;
            }
        }
        if span < dst.len() {
            sum = crc::update_with(sum, &dst[span..], k);
            add("spans", 1);
        }
        assert_eq!(!sum, check);
        println!(
            "pair {check} {}",
            stats
                .iter()
                .map(|(s, v)| format!("{s}={v}"))
                .collect::<Vec<_>>()
                .join(" ")
        );
    }
}
