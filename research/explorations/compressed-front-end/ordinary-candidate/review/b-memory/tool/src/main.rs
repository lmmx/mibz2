mod gen;
use gen::*;
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::*};
struct C;
static NOW: AtomicUsize = AtomicUsize::new(0);
static MOST: AtomicUsize = AtomicUsize::new(0);
/// a request that grows a buffer holds the old one too until the bytes are moved
static BOTH: AtomicBool = AtomicBool::new(false);
static LOG: AtomicBool = AtomicBool::new(false);
static EV: [AtomicUsize; 40000] = [const { AtomicUsize::new(0) }; 40000];
static EN: AtomicUsize = AtomicUsize::new(0);
fn ev(k: usize, a: usize, b: usize) { if LOG.load(Relaxed) && a.max(b) >= 2000 { let i = EN.fetch_add(4, Relaxed); if i + 4 < 40000 { EV[i].store(k, Relaxed); EV[i + 1].store(a, Relaxed); EV[i + 2].store(b, Relaxed); EV[i + 3].store(NOW.load(Relaxed), Relaxed); } } }
fn more(n: usize) { MOST.fetch_max(NOW.fetch_add(n, Relaxed) + n, Relaxed); }
unsafe impl GlobalAlloc for C {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { more(l.size()); ev(0, 0, l.size()); System.alloc(l) }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 { more(l.size()); ev(1, 0, l.size()); System.alloc_zeroed(l) }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { NOW.fetch_sub(l.size(), Relaxed); ev(2, l.size(), 0); System.dealloc(p, l) }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        if BOTH.load(Relaxed) { more(n); NOW.fetch_sub(l.size(), Relaxed); }
        else if n > l.size() { more(n - l.size()) } else { NOW.fetch_sub(l.size() - n, Relaxed); }
        ev(3, l.size(), n);
        System.realloc(p, l, n)
    }
}
#[global_allocator]
static A: C = C;
static AT: AtomicUsize = AtomicUsize::new(0);
static HELD: AtomicUsize = AtomicUsize::new(0);
struct Refused;
static STOP: AtomicBool = AtomicBool::new(true);
fn refused() { AT.store(MOST.load(SeqCst), SeqCst); HELD.store(NOW.load(SeqCst), SeqCst); if STOP.load(SeqCst) { std::panic::panic_any(Refused) } }

macro_rules! both { ($m:ident $as:ident) => { mod $as {
    use super::*;
    use std::io::Read;
    pub fn hooks() { let _ = ::$m::placed::contiguous::REFUSED.set(refused); }
    /// peak, and a word on what came out
    pub fn run(route: &str, d: &[u8], w: usize) -> (usize, String) {
        std::thread::scope(|s| s.spawn(move || {
            let k = ::$m::Kernels::detect(); let st: &'static [u8] = unsafe { std::mem::transmute(d) };
            let before = NOW.load(SeqCst);
            MOST.store(before, SeqCst);
            AT.store(0, SeqCst);
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Result<Vec<u8>, String> {
                let e = |e: ::$m::Error| format!("{e:?}");
                match route {
                    "pool" => ::$m::placed::contiguous::decode_direct_within(d, w, usize::MAX, usize::MAX).map(|x| x.0).map_err(e),
                    "decode" => ::$m::decode(d).map_err(e),
                    "seg" => ::$m::decode_with::<::$m::bwt::Segmented>(d, k).map_err(e),
                    "open" => ::$m::decode_with::<::$m::bwt::OpenCells>(d, k).map_err(e),
                    "reader" => { // (what is read is dropped as it comes: the reader's own memory)
                        let mut r = ::$m::BzReader::new(d); let mut b = vec![0u8; 65536]; let mut n = 0;
                        loop { match r.read(&mut b) { Ok(0) => break Ok(vec![0; 1 + n % 251]), Ok(k) => n += k, Err(e) => break Err(format!("{e:?} after {n}")) } }
                    }
                    "range" => { let mut out = Vec::new(); let l = d.get(3).map_or(9, |x| u32::from(x.wrapping_sub(48))).clamp(1, 9);
                        ::$m::decode_blocks(d, 32, d.len() as u64 * 8, l, k, &mut out).map(|_| out).map_err(e) }
                    "par" => ::$m::decode_parallel(d, w).map_err(e),
                    "preader" => { let mut r = ::$m::BzReader::parallel(std::io::Cursor::new(st), w); let mut b = vec![0u8; 65536]; let mut n = 0;
                        loop { match r.read(&mut b) { Ok(0) => break Ok(vec![0; 1 + n % 251]), Ok(k) => n += k, Err(e) => break Err(format!("{e:?} after {n}")) } } }
                    "teams" => { let mut r = ::$m::BzReader::parallel_pipelined(std::io::Cursor::new(st), 1, w, 2 * w, k); let mut b = vec![0u8; 65536]; let mut n = 0;
                        loop { match r.read(&mut b) { Ok(0) => break Ok(vec![0; 1 + n % 251]), Ok(k) => n += k, Err(e) => break Err(format!("{e:?} after {n}")) } } }
                    _ => panic!("route"),
                }
            }));
            let m = MOST.load(SeqCst);
            match r {
                Err(_) => (AT.load(SeqCst) - before, format!("refused, {} held", HELD.load(SeqCst) as i64 - before as i64)),
                Ok(Ok(v)) => (m - before, format!("sound {}", v.len())),
                Ok(Err(e)) => (m - before, e),
            }
        }).join().unwrap())
    }
    pub fn forget() { ::$m::placed::contiguous::turn::forget() }
    pub fn least() -> Vec<String> { ::$m::placed::contiguous::turn::LEAST.lock().unwrap().iter().map(|(k, v)| format!("{}.{} {:.2}", k.0, k.1, *v as f64 / 1e6)).collect() }
    pub fn turns(on: bool, seed: u64, stay: usize) {
        use ::$m::placed::contiguous::turn as t;
        t::ON.store(on, SeqCst); t::SEED.store(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1, SeqCst); t::STAY.store(stay, SeqCst); t::CLOCK.store(stay == 99, SeqCst);
    }
} } }
both!(stock s); both!(text t);

fn random(g: &mut Rnd) -> Spec {
    let level = if g.below(2) == 0 { 9 } else { 1 + g.below(9) as u8 };
    let most = u32::from(level) * 100_000;
    let rows = match g.below(8) {
        0 | 1 => most,
        2 => most / 2 + g.below(most as usize / 2) as u32,
        3 => 1 + g.below(most as usize) as u32,
        4 => 1 + g.below(300) as u32,
        5 => 20 + g.below(most as usize / 10) as u32,
        6 => g.of(&[65_535, 65_536, 65_537, 4095, 4096, 4097]),
        _ => g.of(&[26_000, 28_000, 36_000, 45_000, 50_000, 60_000]),
    };
    let rec = match g.below(6) { 0 => g.of(&[14, 15, 16, 17, 99, 100, 101, 149, 150, 151, 209, 210, 211]), 1 => 1 + g.below(30) as u32, 2 => 50 + g.below(200) as u32, 3 => 250 + g.below(300) as u32, 4 => 700 + g.below(301) as u32, _ => 1 + g.below(1000) as u32 };
    let thin = match g.below(5) { 0 => 1000, 1 => 268 + g.below(5) as u32, 2 => g.below(270) as u32, 3 => 900 + g.below(100) as u32, _ => g.below(1001) as u32 };
    let strips = match g.below(5) { 0 => 16_382 + g.below(5) as u32, 1 => 1 + g.below(5) as u32, 2 => 1 + g.below(3000) as u32, _ => 1 + g.below(50_000) as u32 };
    Spec { level, rows, alpha: g.of(&[2, 3, 5, 26, 40, 90, 190, 194, 200, 255, 256, 256]), rec, thin, strips, near: g.below(3) as u8, p: g.u() as u32, hurt: 0,
        cycle: g.below(4) != 0, seed: g.below(1 << 20) as u32, sel: if g.below(10) == 0 { g.below(18_000) as u16 } else { 0 }, pad: 0, join: g.below(3) == 0 }
}
fn mutate(v: &[Spec], g: &mut Rnd, hurt: bool) -> Vec<Spec> {
    let mut v = v.to_vec();
    for _ in 0..1 + g.below(3) {
        let i = g.below(v.len());
        match g.below(16) {
            0 | 1 if v.len() < 9 => { let s = random(g); v.insert(i, s) }
            2 if v.len() > 1 => { v.remove(i); }
            3 => { let j = g.below(v.len()); v.swap(i, j) }
            4 if v.len() < 9 => { let s = v[i].clone(); v.insert(i, s) }
            5 => { let s = random(g); v[i].level = s.level }
            6 => { let s = random(g); v[i].rows = s.rows }
            7 => { let k = 1 + g.below(2000) as u32; v[i].rows = if g.below(2) == 0 { v[i].rows + k } else { v[i].rows.saturating_sub(k).max(1) } }
            8 => { let s = random(g); v[i].rec = s.rec }
            9 => { let k = 1 + g.below(20) as u32; v[i].rec = if g.below(2) == 0 { v[i].rec + k } else { v[i].rec.saturating_sub(k).max(1) } }
            10 => { let s = random(g); v[i].thin = s.thin }
            11 => { let s = random(g); v[i].strips = s.strips }
            12 => { let s = random(g); (v[i].alpha, v[i].near) = (s.alpha, s.near) }
            13 => { v[i].cycle ^= true }
            14 => { v[i].rows = v[i].rows * (50 + g.below(150) as u32) / 100 + 1 }
            _ if hurt => { v[i].hurt = g.of(&[0, 1, 2, 3, 4, 5]) }
            _ => { v[i].p = g.u() as u32 }
        }
    }
    for s in &mut v {
        let most = u32::from(s.level) * 100_000;
        if s.hurt == 4 { s.rows = most + 1 + s.seed % 40 } else { s.rows = s.rows.min(most) }
        s.rows = s.rows.max(1);
    }
    v
}
fn main() {
    std::panic::set_hook(Box::new(|i| if i.payload().downcast_ref::<Refused>().is_none() { eprintln!("{i}") }));
    s::hooks(); t::hooks();
    if std::env::var_os("TALK").is_some() { ::stock::placed::contiguous::turn::TALK.store(true, SeqCst); ::text::placed::contiguous::turn::TALK.store(true, SeqCst); }
    STOP.store(std::env::var_os("WHOLE").is_none(), SeqCst);
    BOTH.store(std::env::var_os("BOTH").is_some(), SeqCst);
    let a: Vec<String> = std::env::args().skip(1).collect();
    match a[0].as_str() {
        // search ROUTE WORKERS SEED SECONDS HURT OUTFILE
        "search" => {
            let (route, w, seed, secs, hurt) = (&a[1], a[2].parse::<usize>().unwrap(), a[3].parse::<u64>().unwrap(), a[4].parse::<u64>().unwrap(), a[5] == "1");
            let mut g = Rnd(0x9e37_79b9_7f4a_7c15 ^ (seed + 7).wrapping_mul(0x2545_f491_4f6c_dd1d));
            let mut cache = Default::default();
            let t0 = std::time::Instant::now();
            // (8 lines that go on by themselves)
            let mut pop: Vec<(f64, i64, Vec<Spec>)> = (0..8).map(|_| (f64::MIN, 0, (0..1 + g.below(4)).map(|_| random(&mut g)).collect())).collect();
            let (mut n, mut differ, mut most) = (0u64, 0, i64::MIN);
            let mut held = 0;
            while t0.elapsed().as_secs() < secs {
                let i = g.below(pop.len());
                let v = if pop[i].0 == f64::MIN { mutate(&pop[i].2, &mut g, hurt) } else if g.below(40) == 0 { (0..1 + g.below(5)).map(|_| random(&mut g)).collect() } else { mutate(&pop[i].2, &mut g, hurt) };
                let d = file(&v, &mut cache);
                if w > 1 { s::turns(true, n + seed, (n % 4) as usize); }
                let x = s::run(route, &d, w);
                if w > 1 { s::turns(false, 1, 0); t::turns(true, n + seed, (n % 4) as usize); }
                let y = t::run(route, &d, w);
                if w > 1 { t::turns(false, 1, 0); }
                n += 1;
                if x.1.split(",").next() != y.1.split(",").next() { differ += 1; if differ < 4 { println!("DIFFERENT {} | {} {v:?}", x.1, y.1) } }
                held += u64::from(x.1 != y.1);
                let r = y.0 as f64 / x.0.max(1) as f64 - 1.0;
                most = most.max(y.0 as i64 - x.0 as i64);
                if r >= pop[i].0 { pop[i] = (r, y.0 as i64 - x.0 as i64, v); }
                // now and then the best goes over the worst
                if n % 400 == 0 { pop.sort_by(|a, b| b.0.total_cmp(&a.0)); pop[7] = pop[0].clone(); pop[6] = (f64::MIN, 0, (0..1 + g.below(4)).map(|_| random(&mut g)).collect()); }
            }
            let _ = held;
            pop.sort_by(|a, b| b.0.total_cmp(&a.0));
            println!("{route}, {w} workers, seed {seed}, hurt {hurt}, both {}: {n} files, {differ} of different ends; largest ratio {:+.4}% ({} bytes), most bytes more in any {most}", BOTH.load(SeqCst), 100.0 * pop[0].0, pop[0].1);
            for p in pop.iter().take(3) { println!("  {:+.4}% {} {:?}", 100.0 * p.0, p.1, p.2) }
            if let Some(o) = a.get(6) { std::fs::write(o, file(&pop[0].2, &mut cache)).unwrap(); }
        }
        // files ROUTE WORKERS FILE..
        "files" => for f in &a[3..] {
            let d = std::fs::read(f).unwrap();
            let w = a[2].parse().unwrap();
            let (x, y) = (s::run(&a[1], &d, w), t::run(&a[1], &d, w));
            println!("{:+.3}% {} {} {} {} | {}", 100.0 * y.0 as f64 / x.0.max(1) as f64 - 100.0, x.0, y.0, f.rsplit('/').next().unwrap(), x.1, if x.1 == y.1 { "same" } else { &y.1 });
        }
        // sched WORKERS FROM COUNT FILE..: the same orders of turns in both
        "sched" => {
            let (w, from, n): (usize, u64, u64) = (a[1].parse().unwrap(), a[2].parse().unwrap(), a[3].parse().unwrap());
            for f in &a[4..] {
                let d = std::fs::read(f).unwrap();
                let (mut worst, mut hs, mut ht, mut ls) = (i64::MIN, 0, 0, usize::MAX);
                let mut wr = f64::MIN; let mut diff = 0;
                for i in from..from + n {
                    s::turns(true, i, (i % 4) as usize); let x = s::run("pool", &d, w); s::turns(false, 1, 0);
                    t::turns(true, i, (i % 4) as usize); let y = t::run("pool", &d, w); t::turns(false, 1, 0);
                    diff += usize::from(x.1 != y.1);
                    worst = worst.max(y.0 as i64 - x.0 as i64); wr = wr.max(y.0 as f64 / x.0 as f64 - 1.0);
                    hs = hs.max(x.0); ht = ht.max(y.0); ls = ls.min(x.0);
                }
                println!("{} {w} workers {n} orders: same order, ours above by at most {worst} bytes ({:+.3}%); highest {hs} {ht} ({:+.3}%), shipped's lowest {ls}; different ends {diff}", f.rsplit('/').next().unwrap(), 100.0 * wr, 100.0 * ht as f64 / hs as f64 - 100.0);
            }
        }
        // make OUT BLOCK..: a block is `l9,n900000,a90,r530,t900,s5000,d2,c1,x5,p7,h0,e0,w1000,j0` in any order; what is not said is as below
        "make" => {
            let v: Vec<Spec> = a[2..].iter().map(|b| {
                let mut s = Spec { level: 9, rows: 900_000, alpha: 90, rec: 530, thin: 950, strips: 1000, near: 2, p: 0, hurt: 0, cycle: true, seed: 1, sel: 0, pad: 0, join: false };
                for f in b.split(',') { let v: u32 = f[1..].parse().unwrap(); match &f[..1] {
                    "l" => s.level = v as u8, "n" => s.rows = v, "a" => s.alpha = v as u16, "r" => s.rec = v, "t" => s.thin = v, "s" => s.strips = v, "d" => s.near = v as u8,
                    "c" => s.cycle = v == 1, "x" => s.seed = v, "p" => s.p = v, "h" => s.hurt = v as u8, "e" => s.sel = v as u16, "w" => s.pad = v, "j" => s.join = v == 1, _ => panic!("{f}") } }
                s }).collect();
            std::fs::write(&a[1], file(&v, &mut Default::default())).unwrap();
        }
        // turns WORKERS RUNS MS FILE..: the pool by the clock, both programs in turn, MS a wait behind and before large requests
        "clock" => {
            let (w, n): (usize, usize) = (a[1].parse().unwrap(), a[2].parse().unwrap());
            let part = if std::env::var_os("WHOLE").is_some() { "whole decode" } else { "attempt" }; println!("{w} workers, {n} runs, {part}");
            for f in &a[3..] {
                let d = std::fs::read(f).unwrap();
                let (mut x, mut y, mut e) = (vec![], vec![], String::new());
                let own = std::env::var_os("OWN").is_some(); s::forget(); t::forget(); let least = |f: &str| if own && std::env::var_os("LEASTS").is_some() { println!("{f}: shipped {:?}\n   text {:?}", s::least(), t::least()) };
                if own { for _ in 0..(std::env::var("WARM").map_or(40, |v| v.parse().unwrap())) { for k in 0..2 { if k == 0 { s::turns(true, 1, 99); s::run("pool", &d, w); s::turns(false, 1, 0); } else { t::turns(true, 1, 99); t::run("pool", &d, w); t::turns(false, 1, 0); } } } }
                for i in 0..n { for k in 0..2 { if (i + k) % 2 == 0 { s::turns(own, 1, 99); let r = s::run("pool", &d, w); s::turns(false, 1, 0); x.push(r.0); e = r.1 } else { t::turns(own, 1, 99); y.push(t::run("pool", &d, w).0); t::turns(false, 1, 0); } } }
                x.sort(); y.sort();
                println!("{:+7.2}% {:+7.2}% median {} {} highest {} {} lowest {} {} {} {e}", 100.0 * y[n / 2] as f64 / x[n / 2] as f64 - 100.0, 100.0 * y[n - 1] as f64 / x[n - 1] as f64 - 100.0, x[n / 2], y[n / 2], x[n - 1], y[n - 1], x[0], y[0], f.rsplit('/').next().unwrap());
                least(f); if std::env::var_os("ALL").is_some() { let mid = |v: &[usize]| { let mut o = String::new(); let mut i = 0; while i < v.len() { let j = v[i..].iter().take_while(|&&q| q < v[i] + v[i] / 100).count(); o += &format!(" {}x{:.2}M", j, v[i] as f64 / 1e6); i += j } o }; println!("    shipped{}\n    text   {}", mid(&x), mid(&y)); }
            }
        }
        // worst WORKERS FROM COUNT FILE: the seed of the order with the largest ratio, then every large request of both programs in that order
        "worst" => { let (w, from, n): (usize, u64, u64) = (a[1].parse().unwrap(), a[2].parse().unwrap(), a[3].parse().unwrap()); let d = std::fs::read(&a[4]).unwrap();
            let mut best = (f64::MIN, 0);
            for i in from..from + n { s::turns(true, i, (i % 4) as usize); let x = s::run("pool", &d, w); s::turns(false, 1, 0); t::turns(true, i, (i % 4) as usize); let y = t::run("pool", &d, w); t::turns(false, 1, 0);
                let r = y.0 as f64 / x.0 as f64 - 1.0; if r > best.0 { best = (r, i) } }
            println!("seed {} {:+.3}%", best.1, 100.0 * best.0);
            for k in 0..2 { EN.store(0, SeqCst); let b = NOW.load(SeqCst); LOG.store(true, SeqCst);
                let r = if k == 0 { s::turns(true, best.1, (best.1 % 4) as usize); let r = s::run("pool", &d, w); s::turns(false, 1, 0); r } else { t::turns(true, best.1, (best.1 % 4) as usize); let r = t::run("pool", &d, w); t::turns(false, 1, 0); r };
                LOG.store(false, SeqCst); println!("== {} {:?}", ["shipped", "text"][k], r);
                for i in (0..EN.load(SeqCst).min(39990)).step_by(4) { let g = |j: usize| EV[i + j].load(SeqCst); if g(1).max(g(2)) >= 60000 { println!("{} {} -> {}  held {}", ["get", "zeroed", "give", "grow"][g(0)], g(1), g(2), g(3) as i64 - b as i64) } } } }
        "one" => { let d = std::fs::read(&a[4]).unwrap(); let w = a[3].parse().unwrap(); if std::env::var_os("STOP0").is_some() { STOP.store(false, SeqCst) } let r = if a[1] == "0" { s::run(&a[2], &d, w) } else { t::run(&a[2], &d, w) }; println!("{} {}", r.0, r.1) }
        "log" => { let d = std::fs::read(&a[1]).unwrap(); let w = a[2].parse().unwrap(); let route = std::env::var("ROUTE").unwrap_or("pool".into());
            for k in 0..2 { EN.store(0, SeqCst); LOG.store(true, SeqCst); let b = NOW.load(SeqCst); let own = std::env::var_os("OWN").is_some(); let r = if k == 0 { s::turns(own, 1, 99); let r = s::run(&route, &d, w); s::turns(false, 1, 0); r } else { t::turns(own, 1, 99); let r = t::run(&route, &d, w); t::turns(false, 1, 0); r }; LOG.store(false, SeqCst);
                println!("== {} {:?}", ["shipped", "text"][k], r);
                for i in (0..EN.load(SeqCst).min(39990)).step_by(4) { let g = |j: usize| EV[i + j].load(SeqCst); println!("{} {} -> {}  held {}", ["get", "zeroed", "give", "grow"][g(0)], g(1), g(2), g(3) as i64 - b as i64) } } }
        // hunt WORKERS SEED COUNT WARM OUT: random files of full blocks and small padded ones, or of blocks of any size; each decoded in the order that the workers' own times give; how the peaks compare
        "hunt" => {
            let (w, seed, n, warm): (usize, u64, usize, usize) = (a[1].parse().unwrap(), a[2].parse().unwrap(), a[3].parse().unwrap(), a[4].parse().unwrap());
            let mut g = Rnd(0x9e37_79b9_7f4a_7c15 ^ (seed + 7).wrapping_mul(0x2545_f491_4f6c_dd1d));
            let mut cache = Default::default(); let mut r: Vec<(f64, usize, usize, usize)> = vec![];
            for i in 0..n {
                let style = g.below(3);
                let v: Vec<Spec> = (0..3 + g.below(8 * w - 2)).map(|_| {
                    let mut s = Spec { level: 9, rows: 900_000, alpha: 90, rec: g.of(&[530, 700]), thin: 950, strips: 1000, near: 2, p: 0, hurt: 0, cycle: true, seed: g.below(2) as u32, sel: 0, pad: 0, join: false };
                    let small = |s: &mut Spec, g: &mut Rnd| { s.level = 1; s.rows = 1_000; s.pad = 200_000 + g.below(5_000_000) as u32 };
                    match style { 0 => if g.below(2) == 0 { small(&mut s, &mut g) },
                        1 => { if g.below(2) == 0 { small(&mut s, &mut g) } else { s.rows = g.of(&[900_000, 900_000, 450_000, 200_000, 700_000]); if g.below(3) == 0 { s.pad = g.below(3_000_000) as u32 } } }
                        _ => s.rows = g.of(&[900_000, 900_000, 450_000, 200_000, 700_000]) }
                    s }).collect();
                let d = file(&v, &mut cache);
                if cache.len() > 60 { cache.clear(); }
                s::forget(); t::forget();
                let (mut x, mut y) = (0, 0);
                for _ in 0..=warm { s::turns(true, 1, 99); x = s::run("pool", &d, w).0; s::turns(false, 1, 0); t::turns(true, 1, 99); y = t::run("pool", &d, w).0; t::turns(false, 1, 0); }
                r.push((y as f64 / x as f64 - 1.0, i, x, y));
                if r.iter().all(|q| q.0 <= r.last().unwrap().0) { if let Some(o) = a.get(5) { std::fs::write(o, &d).unwrap(); } }
            }
            r.sort_by(|a, b| a.0.total_cmp(&b.0));
            println!("{w} workers, seed {seed}, {n} files: above 5% {}, above 0 {}; mean {:+.2}%, median {:+.2}%, highest {}", r.iter().filter(|q| q.0 > 0.05).count(), r.iter().filter(|q| q.0 > 0.001).count(), 100.0 * r.iter().map(|q| q.0).sum::<f64>() / n as f64, 100.0 * r[n / 2].0, r.iter().rev().take(4).map(|q| format!("{:+.1}% ({} {})", 100.0 * q.0, q.2, q.3)).collect::<Vec<_>>().join(", "));
        }
        // each FILE N: every one of N times of one worker, processor time of this thread, both programs
        "each" => { let d = std::fs::read(&a[1]).unwrap(); let n: usize = a[2].parse().unwrap();
            for k in 0..2 { let v: Vec<String> = (0..n).map(|_| { let t0 = std::time::Instant::now(); if k == 0 { s::run("pool", &d, 1); } else { t::run("pool", &d, 1); } format!("{:.1}", t0.elapsed().as_secs_f64() * 1e3) }).collect(); println!("{}", v.join(" ")); } }
        // corpus DIR SEED COUNT HURT(of 100 blocks) MOST-BLOCKS
        "corpus" => { std::fs::create_dir_all(&a[1]).unwrap(); let seed: u64 = a[2].parse().unwrap(); let mut g = Rnd(77 + seed.wrapping_mul(0x9e37_79b9_7f4a_7c15));
            let (n, h, most): (usize, usize, usize) = (a[3].parse().unwrap(), a[4].parse().unwrap(), a[5].parse().unwrap());
            for i in 0..n { let v: Vec<Spec> = (0..1 + g.below(most)).map(|_| { let mut s = random(&mut g); if g.below(100) < h { s.hurt = 1 + g.below(5) as u8; if s.hurt == 4 { s.rows = u32::from(s.level) * 100_000 + 1 + s.seed % 40 } } s }).collect();
                std::fs::write(format!("{}/c{seed}-{i}.bz2", a[1]), file(&v, &mut Default::default())).unwrap(); } }
        // ms FILE: milliseconds of one worker, least of 15, both programs (to lay out files, no measurement)
        "ms" => for f in &a[1..] {
            let d = std::fs::read(f).unwrap();
            let mut m = [f64::MAX; 2];
            for _ in 0..15 { for k in 0..2 { let t0 = std::time::Instant::now(); if k == 0 { s::run("pool", &d, 1); } else { t::run("pool", &d, 1); } m[k] = m[k].min(t0.elapsed().as_secs_f64() * 1e3); } }
            println!("{:.2} {:.2} {}", m[0], m[1], f.rsplit('/').next().unwrap());
        }
        // rss 0|1 ROUTE WORKERS FILE: kB resident before and at most
        "rss" => {
            let d = std::fs::read(&a[4]).unwrap();
            let hwm = || std::fs::read_to_string("/proc/self/status").unwrap().lines().find(|l| l.starts_with("VmHWM")).unwrap().split_whitespace().nth(1).unwrap().parse::<usize>().unwrap();
            let before = hwm();
            let w = a[3].parse().unwrap();
            let _ = if a[1] == "0" { s::run(&a[2], &d, w) } else { t::run(&a[2], &d, w) };
            println!("{before} {}", hwm());
        }
        _ => panic!("what"),
    }
}
