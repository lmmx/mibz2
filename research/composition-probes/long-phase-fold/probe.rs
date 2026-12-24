// Appended only to a scratch copy of program.rs. No fast path or timing.
use crate::{open::OpenCells, runs::Runs};
use std::collections::{BTreeMap, HashMap, HashSet};

type Lanes = [u128; 4];
type Power = [u64; 2];

fn power(groups: usize) -> Power {
    let exponent = u32::try_from(groups * 512).unwrap();
    [crc::xpow_mod(exponent), crc::xpow_mod(exponent + 64)]
}

fn product(x: u64, mut p: u64) -> u128 {
    let mut v = 0;
    while p != 0 {
        v ^= u128::from(x) << p.trailing_zeros();
        p &= p - 1;
    }
    v
}

fn advance(x: Lanes, p: Power, y: Lanes) -> Lanes {
    std::array::from_fn(|i| product(x[i] as u64, p[0]) ^ product((x[i] >> 64) as u64, p[1]) ^ y[i])
}

fn lanes(chunk: &[u8]) -> Lanes {
    std::array::from_fn(|i| u128::from_be_bytes(chunk[16 * i..16 * i + 16].try_into().unwrap()))
}

fn summary(groups: &[u8]) -> Lanes {
    assert!(groups.len() >= 128 && groups.len() % 64 == 0);
    let mut value = lanes(groups);
    let step = power(1);
    for chunk in groups[64..].chunks_exact(64) {
        value = advance(value, step, lanes(chunk));
    }
    value
}

fn finish_tile(s: u32, bytes: &[u8], jumps: &[(usize, usize, Lanes)], powers: &[Power]) -> u32 {
    if bytes.len() < 128 {
        assert!(jumps.is_empty());
        return crc::update(s, bytes);
    }
    let mut x = lanes(bytes);
    x[0] ^= u128::from(s) << 96;
    let mut pos = 64;
    for &(at, count, value) in jumps {
        while pos < at {
            x = advance(x, powers[1], lanes(&bytes[pos..]));
            pos += 64;
        }
        assert_eq!(pos, at);
        x = advance(x, powers[count], value);
        pos += count * 64;
    }
    assert!(pos <= bytes.len());
    while bytes.len() - pos >= 64 {
        x = advance(x, powers[1], lanes(&bytes[pos..]));
        pos += 64;
    }
    let reduced = x.iter().fold(0, |a, v| crc::update(a, &v.to_be_bytes()));
    crc::update(reduced, &bytes[pos..])
}

#[derive(Default)]
struct Rle {
    byte: u8,
    count: u8,
    out: Vec<u8>,
}

impl Rle {
    fn consume(&mut self, raw: &[u8]) -> bool {
        let mut edited = false;
        for &b in raw {
            if self.count == 4 {
                self.out.resize(self.out.len() + usize::from(b), self.byte);
                self.count = 0;
                edited = true;
            } else {
                self.count = if self.byte == b { self.count + 1 } else { 1 };
                self.byte = b;
                self.out.push(b);
            }
        }
        edited
    }
    fn valid(&self) -> bool {
        self.count != 4
    }
}

fn inverse(l: &[u8], mut p: usize) -> Vec<u8> {
    let mut cnt = [0; 257];
    for &b in l {
        cnt[b as usize + 1] += 1
    }
    for i in 0..256 {
        cnt[i + 1] += cnt[i]
    }
    let mut next = vec![0; l.len()];
    for (i, &b) in l.iter().enumerate() {
        next[cnt[b as usize]] = i;
        cnt[b as usize] += 1;
    }
    (0..l.len())
        .map(|_| {
            p = next[p];
            l[p]
        })
        .collect()
}

fn checks(powers: &[Power]) {
    for len in 2..=17 {
        for tail in 0..64 {
            let data: Vec<u8> = (0..(len + 2) * 64 + tail)
                .map(|i| (i * 31 + i / 11) as u8)
                .collect();
            let jam = [(64, len, summary(&data[64..64 + len * 64]))];
            let init = (0x812b7493u32).rotate_left((len + tail) as u32);
            assert_eq!(
                finish_tile(init, &data, &jam, powers),
                crc::update_bytewise(init, &data)
            );
        }
    }
    for b in 0..=255 {
        let mut r = Rle::default();
        assert!(!r.consume(b"aaa"));
        assert!(!r.consume(b"a"));
        assert!(!r.valid());
        assert!(r.consume(&[b]));
        assert!(r.valid());
        assert_eq!(r.out, vec![b'a'; 4 + usize::from(b)]);
    }
}

impl Program {
    fn word(&self, c: usize) -> &[u8] {
        if self.widths[c] == super::LONG {
            super::long_word(&self.slots[c], &self.long)
        } else {
            &self.slots[c][..self.widths[c] as usize]
        }
    }

    pub(crate) fn probe() {
        let k = Kernels::detect();
        assert!(k.avx2 && k.clmul);
        let mut powers = vec![power(0), power(1)];
        for _ in 2..=17 {
            powers.push(power(powers.len()));
        }
        checks(&powers);
        let file = std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
        let mut input = file.as_slice();
        let mut seen = 0;
        let mut kernel = OpenCells::default();
        let mut plan = Program::default();
        let mut work = vec![];
        let mut scratch = vec![];
        let mut header = false;
        for i in 0..431 {
            let [index, orig, n, expected, open, size] = std::array::from_fn(|_| {
                let v = u32::from_le_bytes(input[..4].try_into().unwrap()) as usize;
                input = &input[4..];
                v
            });
            assert_eq!(index, i);
            let l = &input[..n];
            input = &input[n..];
            let raw = inverse(l, orig);
            if open == 0 {
                let mut ref_out = Rle::default();
                ref_out.consume(&raw);
                assert!(ref_out.valid());
                assert_eq!(ref_out.out.len(), size);
                assert_eq!(crc::crc32(&ref_out.out, k), expected as u32);
                continue;
            }
            seen += 1;
            let runs = Runs::of_column(l);
            let accepted =
                kernel.try_program(&runs, n, orig as u32, &mut work, &mut scratch, &mut plan, k);
            assert_eq!(accepted, Some(size), "block {i}");
            assert!(size > 0 && size <= 2 * n);
            let mut target = vec![0; size];
            assert_eq!(plan.finish(&scratch, &mut target, k), Some(expected as u32));
            assert!(plan.finish(&scratch, &mut target[..size - 1], k).is_none());
            let edits = kernel.open.rle_meta.revert.len();
            let stop = plan.widths.len() - edits;
            let mut stat = BTreeMap::<&str, usize>::new();
            let mut tags = [u32::MAX; 4096];
            for key in "probes max_probes cap_hits adjacent marks_in_tile max_groups n out rows edits edited_long pages tiles
                 seeds tails long long_bytes len17_63 len64_127 len128_191 len192_255 len256_up repeat repeat_bytes entry0 entry1 entry2 entry3 entry4
                state_keys gap0 gap1_15 gap16_63 gap64_up gap_bytes eligible hits hit_bytes hit_groups
                hit_short_gaps state_hits misses built_groups relaxed_hits relaxed_groups seed_excluded peak_marks".split_whitespace(){
                stat.insert(key,0);
            }
            macro_rules! add {
                ($key:expr,$n:expr) => {
                    *stat.get_mut($key).unwrap() += $n
                };
                ($key:expr) => {
                    add!($key, 1)
                };
            }
            add!("n", n);
            add!("out", size);
            add!("edits", edits);
            let mut first = HashSet::new();
            let mut keys = HashSet::new();
            let mut generous = HashSet::new();
            let mut entry_keys = HashSet::new();
            let mut summaries = HashMap::new();
            let mut jumps = Vec::new();
            let mut r = Rle::default();
            let (mut last, mut tile, mut state) = (None, 0, !0u32);
            let mut cursor = 0;
            // Recover raw lengths from original codes saved in edit order.
            let m = plan
                .segments
                .iter()
                .map(|&(head, tail, count)| {
                    let mut p = head;
                    let mut n = count as usize;
                    while p != tail {
                        p = plan.arena.next_page[usize::from(p)];
                        n += PAGE_CODES;
                    }
                    n
                })
                .sum::<usize>();
            let width = m.next_power_of_two().trailing_zeros();
            for (segment, &(head, tail, count)) in plan.segments.iter().enumerate() {
                let mut p = head;
                loop {
                    add!("pages");
                    let words = if p == tail {
                        count as usize
                    } else {
                        PAGE_CODES
                    };
                    let page = page_start(scratch.len(), p, U16_PAGE_BYTES);
                    for pair in scratch[page..page + 2 * words].chunks_exact(2) {
                        let code = u16::from_le_bytes(pair.try_into().unwrap()) as usize;
                        let edited = code >= stop;
                        let original = if edited {
                            (kernel.open.rle_meta.revert[code - stop].1 >> width) as usize
                        } else {
                            code
                        };
                        let data = plan.word(original);
                        let w = plan.word(code);
                        let start = r.out.len();
                        let entry = (r.count, if r.count == 0 { 0 } else { r.byte });
                        assert_eq!(data, &raw[cursor..cursor + data.len()]);
                        cursor += data.len();
                        assert_eq!(r.consume(data), edited);
                        assert_eq!(w, &r.out[start..]);
                        add!("rows");
                        if edited && data.len() > 16 {
                            add!("edited_long");
                        }
                        if edited || w.len() <= 16 {
                            continue;
                        }
                        let len = w.len();
                        add!("long");
                        add!("long_bytes", len);
                        add!(match len {
                            17..=63 => "len17_63",
                            64..=127 => "len64_127",
                            128..=191 => "len128_191",
                            192..=255 => "len192_255",
                            _ => "len256_up",
                        });
                        add!(["entry0", "entry1", "entry2", "entry3", "entry4"][entry.0 as usize]);
                        entry_keys.insert((code, entry));
                        if !first.insert(code) {
                            add!("repeat");
                            add!("repeat_bytes", len);
                        }
                        if let Some(prev) = last {
                            let gap = start - prev;
                            add!(match gap {
                                0 => "gap0",
                                1..=15 => "gap1_15",
                                16..=63 => "gap16_63",
                                _ => "gap64_up",
                            });
                            add!("gap_bytes", gap);
                        }
                        last = Some(start + len);
                        let offset = start - tile;
                        let skip = (64 - offset % 64) % 64;
                        let groups = len.saturating_sub(skip) / 64;
                        if groups < 2 {
                            continue;
                        }
                        let key = (code, offset % 64);
                        if !generous.insert(key) {
                            add!("relaxed_hits");
                            add!("relaxed_groups", groups);
                        }
                        if offset == 0 {
                            add!("seed_excluded");
                            continue;
                        }
                        add!("eligible");
                        // Post-verdict shadow accounting only. Never change a hit.
                        let tag = (code as u32 * 64) + (offset % 64) as u32;
                        let home = (tag.wrapping_mul(0x9e37_79b9) >> 20) as usize;
                        let mut probe = 0;
                        loop {
                            let slot = (home + probe) % tags.len();
                            probe += 1;
                            assert!(probe <= tags.len());
                            if tags[slot] == tag || tags[slot] == u32::MAX {
                                assert_eq!(tags[slot] == tag, summaries.contains_key(&key));
                                tags[slot] = tag;
                                break;
                            }
                        }
                        if probe > 32 {
                            add!("cap_hits");
                        }
                        add!("probes", probe);
                        for (k, v) in [("max_probes", probe), ("max_groups", groups)] {
                            let peak = stat.get_mut(k).unwrap();
                            *peak = (*peak).max(v);
                        }
                        if !keys.insert((key, entry)) {
                            add!("state_hits");
                        }
                        let body = &w[skip..skip + 64 * groups];
                        if let Some(&value) = summaries.get(&key) {
                            add!("hits");
                            add!("hit_bytes", len);
                            add!("hit_groups", groups);
                            let at = offset + skip;
                            if let Some(&(prev, g, _)) = jumps.last() {
                                if at == prev + 64 * g {
                                    add!("adjacent");
                                }
                                if at - prev - 64 * g < 128 {
                                    add!("hit_short_gaps");
                                }
                            }
                            jumps.push((at, groups, value));
                        } else {
                            add!("misses");
                            add!("built_groups", groups);
                            summaries.insert(key, summary(body));
                        }
                    }
                    let end = r.out.len();
                    if end - tile >= TILE
                        || (p == tail && segment + 1 == plan.segments.len() && end > tile)
                    {
                        let piece = &target[tile..end];
                        add!("tiles");
                        if piece.len() >= 128 {
                            add!("seeds");
                            add!("tails", 64 + piece.len() % 64);
                        } else {
                            add!("tails", piece.len());
                        }
                        let max = jumps.iter().map(|&(_, g, _)| g).max().unwrap_or(0);
                        while powers.len() <= max {
                            powers.push(power(powers.len()));
                        }
                        state = finish_tile(state, piece, &jumps, &powers);
                        if !jumps.is_empty() {
                            add!("marks_in_tile");
                        }
                        let peak = stat.get_mut("peak_marks").unwrap();
                        *peak = (*peak).max(jumps.len());
                        tile = end;
                        jumps.clear();
                    }
                    if p == tail {
                        break;
                    }
                    p = plan.arena.next_page[usize::from(p)];
                }
            }
            assert!(r.valid());
            assert_eq!(cursor, n);
            assert_eq!(r.out, target);
            assert_eq!(!state, expected as u32);
            assert_eq!(m, stat["rows"]);
            assert_eq!(stat["eligible"], stat["hits"] + stat["misses"]);
            add!("state_keys", entry_keys.len());
            if !header {
                print!("block\tsplit");
                for key in stat.keys() {
                    print!("\t{key}");
                }
                println!();
                header = true;
            }
            print!("{i}\t{}", if seen <= 117 { "dev" } else { "held" });
            for value in stat.values() {
                print!("\t{value}");
            }
            println!();
        }
        assert!(input.is_empty() && seen == 233);
    }
}
