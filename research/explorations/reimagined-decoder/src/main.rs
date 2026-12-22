//! Census for the three reimagined decoders (P places-first, Q phrases, S settled).
//! Usage: reimagined-decoder [corpora/wikidata.bz2 | --sample PATH N]
mod common;
use common::*;

/// Set-associative LRU of 64-byte lines (i9 L2: 256 KiB, 4 ways).
struct Cache {
    sets: usize,
    ways: usize,
    tag: Vec<u64>,
    age: Vec<u64>,
    clock: u64,
}
impl Cache {
    fn new(bytes: usize, ways: usize) -> Self {
        let sets = bytes / 64 / ways;
        Cache { sets, ways, tag: vec![u64::MAX; sets * ways], age: vec![0; sets * ways], clock: 0 }
    }
    /// true on a miss
    fn touch(&mut self, line: u64) -> bool {
        self.clock += 1;
        let s = (line as usize % self.sets) * self.ways;
        let (t, a) = (&mut self.tag[s..s + self.ways], &mut self.age[s..s + self.ways]);
        for w in 0..t.len() {
            if t[w] == line {
                a[w] = self.clock;
                return false;
            }
        }
        let v = (0..t.len()).min_by_key(|&w| a[w]).unwrap();
        t[v] = line;
        a[v] = self.clock;
        true
    }
}

#[derive(Default, Clone, Copy)]
struct Row {
    n: u64,
    m: u64,
    lines: u64,
    p_l2_miss: u64,
    p_l1_miss: u64,
    t_l1_miss: u64,
    p_page_switch: u64,
    t_page_switch: u64,
    len1: u64,
    len2_16: u64,
    len17_63: u64,
    len64: u64,
    bytes64: u64,
    long_visits: u64,
    distinct_words: u64,
}

fn census(b: &Block) -> Row {
    let st = build(b);
    let m = st.psi_m.len();
    let t = tour(&st);
    let n: u64 = (0..m).map(|k| word(&st, k).len() as u64).sum();
    let mut off = vec![0u32; m];
    let mut acc = 0u32;
    for &k in &t {
        off[k as usize] = acc;
        acc += word(&st, k as usize).len() as u32;
    }
    let mut r = Row { n, m: m as u64, lines: n.div_ceil(64), ..Row::default() };
    // P: row-order emission
    let (mut l2, mut l1) = (Cache::new(256 << 10, 4), Cache::new(32 << 10, 8));
    let mut last_page = u64::MAX;
    for k in 0..m {
        let len = word(&st, k).len() as u64;
        let (a, e) = (off[k] as u64, off[k] as u64 + len - 1);
        for line in a / 64..=e / 64 {
            r.p_l2_miss += l2.touch(line) as u64;
            r.p_l1_miss += l1.touch(line) as u64;
        }
        if a / 4096 != last_page {
            r.p_page_switch += 1;
        }
        last_page = e / 4096;
    }
    // today: tour-order emission is sequential
    let mut l1t = Cache::new(32 << 10, 8);
    last_page = u64::MAX;
    for &k in &t {
        let len = word(&st, k as usize).len() as u64;
        let (a, e) = (off[k as usize] as u64, off[k as usize] as u64 + len - 1);
        for line in a / 64..=e / 64 {
            r.t_l1_miss += l1t.touch(line) as u64;
        }
        if a / 4096 != last_page {
            r.t_page_switch += 1;
        }
        last_page = e / 4096;
    }
    // S: piece lengths (one CRC combine per visit) and distinct words
    let mut seen = std::collections::HashSet::new();
    for k in 0..m {
        let w = word(&st, k);
        match w.len() {
            1 => r.len1 += 1,
            2..=16 => r.len2_16 += 1,
            17..=63 => r.len17_63 += 1,
            _ => {
                r.len64 += 1;
                r.bytes64 += w.len() as u64
            }
        }
        if w.len() > 16 {
            r.long_visits += 1;
        }
        seen.insert(w);
    }
    r.distinct_words = seen.len() as u64;
    r
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (blocks, label) = if args.len() >= 4 && args[1] == "--sample" {
        let max: usize = args[3].parse().unwrap();
        (load_large_blocks(&args[2], 800_000, max), "distinct-sample")
    } else {
        (load_open_blocks(args.get(1).map(|s| s.as_str()).unwrap_or("corpora/wikidata.bz2")), "wikidata-open-233")
    };
    println!("block\tn\tm\tlines\tp_l2_miss\tp_l1_miss\tt_l1_miss\tp_page_switch\tt_page_switch\tlen1\tlen2_16\tlen17_63\tlen64\tbytes64\tlong_visits\tdistinct_words");
    let mut tot = Row::default();
    for b in &blocks {
        let r = census(b);
        println!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            b.id, r.n, r.m, r.lines, r.p_l2_miss, r.p_l1_miss, r.t_l1_miss, r.p_page_switch,
            r.t_page_switch, r.len1, r.len2_16, r.len17_63, r.len64, r.bytes64, r.long_visits,
            r.distinct_words
        );
        macro_rules! add { ($($f:ident),*) => { $( tot.$f += r.$f; )* } }
        add!(n, m, lines, p_l2_miss, p_l1_miss, t_l1_miss, p_page_switch, t_page_switch, len1, len2_16, len17_63, len64, bytes64, long_visits, distinct_words);
    }
    let f = |x: u64| x as f64;
    eprintln!("# {label}: {} blocks", blocks.len());
    eprintln!("n={} m={} m/n={:.4} mean_piece={:.2} B", tot.n, tot.m, f(tot.m) / f(tot.n), f(tot.n) / f(tot.m));
    eprintln!("P row-order L2(256K/4w) line misses={} = {:.3}/word, {:.2}x compulsory lines {}", tot.p_l2_miss, f(tot.p_l2_miss) / f(tot.m), f(tot.p_l2_miss) / f(tot.lines), tot.lines);
    eprintln!("P row-order L1 misses={} ({:.3}/word); tour-order L1 misses={} ({:.3}/word)", tot.p_l1_miss, f(tot.p_l1_miss) / f(tot.m), tot.t_l1_miss, f(tot.t_l1_miss) / f(tot.m));
    eprintln!("page switches: row order {} ({:.3}/word), tour order {}", tot.p_page_switch, f(tot.p_page_switch) / f(tot.m), tot.t_page_switch);
    eprintln!("pieces: len1 {:.2}% len2-16 {:.2}% len17-63 {:.2}% len>=64 {:.2}% (bytes {:.2}%); LONG(>16) visits {}; distinct words {}",
        100.0 * f(tot.len1) / f(tot.m), 100.0 * f(tot.len2_16) / f(tot.m), 100.0 * f(tot.len17_63) / f(tot.m),
        100.0 * f(tot.len64) / f(tot.m), 100.0 * f(tot.bytes64) / f(tot.n), tot.long_visits, tot.distinct_words);
}
