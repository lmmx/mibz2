//! projectors: answer one question each about any `dstl 1` access log (FORMAT.md).
//!
//!   projectors text LOG [N]                 the header and the first N records, one a line
//!   projectors footprint [OPTS] LOG         working set and reuse distance per stage
//!   projectors cache [OPTS] LOG...          where each access was served, per stage
//!   projectors latency [OPTS] LOG...        work, span and an estimated time, per log
//!   projectors compute [OPTS] LOG...        per-stage instruction counts, issue-rate and memory bounds
//!
//! OPTS: --machine i9|vm|cg (vm: the research VM; cg: Cachegrind's two levels, --D1=32768,8,64 --LL=262144,4,64)
//!       --cores K (logs run on K cores, log i on core i mod K, sharing the last level)
//!       --prefetch none|stream   --virtual (no physical page mapping)   --passes P   --seed S
//!       --fill-buffers F (latency: misses in flight)   --l3-latency CYCLES (override L3 latency)
//!       --ipc F (compute: default instructions/cycle, default 4.0)   --stage-ipc STAGE=F
//!       --stage-insns STAGE=COUNT   --insns-per-rec [STAGE=]F   --scale-insns STAGE=N/D
//!       --only STAGE[,STAGE] (keep only listed stages)   --drop-stage STAGE[,STAGE] (remove listed stages)
//!       --drop-region REGION[,REGION] (remove accesses in listed regions)
//!       --scale REGION=N/D (what if the region's elements were N/D their size; repeatable)
//!       --ring [STAGES:]REGION=BYTES (fold addresses in REGION modulo BYTES; repeatable)
//!       --thin-stores STAGE=N/D (keep N/D of stores in STAGE; repeatable)
//!       --thin-stage STAGE=N/D (keep N/D of records in STAGE; repeatable)
//!       --bin-stage STAGE=WINDOW (sort records by cache line within WINDOW-record chunks; repeatable)
//!       --bypass-cache REGION[,REGION] (stores to REGION bypass caches, non-temporal)
//!       --stagger (phase-stagger each core's start offset)
//!       --shared-region REGION[,REGION] (map REGION to shared frames per --share-group G cores)
//!       --share-group G (cores per shared-region group, default 2; 0 = all cores)
//!       --rotate-region REGION=W (rotate REGION across W distinct physical slots across blocks/passes)
//!       --partition-l3 (partition L3 sets evenly across physical cores)
//!       --smt N (hardware threads sharing each physical core's L1+L2, default 1)
//!       --interleave Q (interleave multiple logs on one core in chunks of Q records)
//!       --l3 lru|dip (the last level's insertion policy; default lru)   --non-inclusive (L3 does not back-invalidate)
//!       --l3-ns K:NS[,K:NS...]  --dram-ns K:NS[,K:NS...]  (latency: load-dependent L3 and DRAM
//!         latencies, ns against busy cores K, linear between points, read at --busy K, default
//!         the --cores count, and converted at the machine's clock)   --ghz G (the clock)
use projectors::cache::{self, Machine, Prefetch};
use projectors::compute::{self, ComputeOpts};
use projectors::{footprint, latency, log::Log};
use std::path::Path;

fn load(p: &str) -> Log {
    Log::read(Path::new(p)).unwrap_or_else(|e| {
        eprintln!("{e}");
        std::process::exit(1)
    })
}

struct Opts {
    machine: Machine,
    copts: cache::Options,
    comp: ComputeOpts,
    fill_buffers: Option<usize>,
    only: Option<String>,
    drop_stage: Vec<String>,
    drop_region: Vec<String>,
    scale: Vec<(String, u64, u64)>,
    ring: Vec<(Option<String>, String, u64)>,
    thin_stores: Vec<(String, u64, u64)>,
    thin_stage: Vec<(String, u64, u64)>,
    bin_stage: Vec<(String, usize)>,
    logs: Vec<String>,
    l3_ns: Option<Vec<(f64, f64)>>,
    dram_ns: Option<Vec<(f64, f64)>>,
    busy: Option<f64>,
}

/// `K:NS,K:NS,...`, sorted by K
fn curve(s: &str) -> Vec<(f64, f64)> {
    let mut c: Vec<(f64, f64)> = s
        .split(',')
        .map(|p| {
            let (k, v) = p.split_once(':').unwrap_or_else(|| panic!("curve point {p}: want K:NS"));
            (k.parse().unwrap(), v.parse().unwrap())
        })
        .collect();
    c.sort_by(|a, b| a.0.total_cmp(&b.0));
    c
}

/// the curve at `k`, linear between its points and flat beyond its ends
fn at(c: &[(f64, f64)], k: f64) -> f64 {
    if k <= c[0].0 {
        return c[0].1;
    }
    for w in c.windows(2) {
        if k <= w[1].0 {
            return w[0].1 + (w[1].1 - w[0].1) * (k - w[0].0) / (w[1].0 - w[0].0);
        }
    }
    c[c.len() - 1].1
}

fn parse_ratio(x: &str) -> (String, u64, u64) {
    let (r, f) = x.split_once('=').unwrap_or_else(|| panic!("expected NAME=N/D, got {x}"));
    let (n, d) = f.split_once('/').unwrap_or_else(|| panic!("expected N/D, got {f}"));
    (r.to_string(), n.parse().unwrap(), d.parse().unwrap())
}

fn parse_ring(x: &str) -> (Option<String>, String, u64) {
    let (lhs, b) = x.split_once('=').unwrap_or_else(|| panic!("expected [STAGES:]REGION=BYTES, got {x}"));
    let bytes: u64 = b.parse().unwrap();
    if let Some((st, reg)) = lhs.split_once(':') {
        (Some(st.to_string()), reg.to_string(), bytes)
    } else {
        (None, lhs.to_string(), bytes)
    }
}

fn opts(a: &[String]) -> Opts {
    let mut o = Opts {
        machine: Machine::i9_10900k(),
        copts: cache::Options::default(),
        comp: ComputeOpts::default(),
        fill_buffers: None,
        only: None,
        drop_stage: Vec::new(),
        drop_region: Vec::new(),
        scale: Vec::new(),
        ring: Vec::new(),
        thin_stores: Vec::new(),
        thin_stage: Vec::new(),
        bin_stage: Vec::new(),
        logs: vec![],
        l3_ns: None,
        dram_ns: None,
        busy: None,
    };
    let mut i = 0;
    while i < a.len() {
        let v = || a.get(i + 1).cloned().unwrap_or_default();
        match a[i].as_str() {
            "--machine" => {
                o.machine = match v().as_str() {
                    "i9" => Machine::i9_10900k(),
                    "vm" => Machine::xeon_vm(),
                    "cg" => Machine::cachegrind_like(
                        cache::Level { bytes: 32768, ways: 8, latency: 1.0 },
                        cache::Level { bytes: 262_144, ways: 4, latency: 1.0 },
                    ),
                    m => panic!("unknown machine {m}"),
                };
                i += 1;
            }
            "--cores" => { o.copts.cores = v().parse().unwrap(); i += 1; }
            "--prefetch" => { o.copts.prefetch = if v() == "stream" { Prefetch::Stream } else { Prefetch::None }; i += 1; }
            "--virtual" => o.copts.physical = false,
            "--passes" => { o.copts.passes = v().parse().unwrap(); i += 1; }
            "--seed" => { o.copts.seed = v().parse().unwrap(); i += 1; }
            "--non-inclusive" => o.machine.inclusive_l3 = false,
            "--l3" => { o.copts.l3_policy = if v() == "dip" { cache::Policy::Dip } else { cache::Policy::Lru }; i += 1; }
            "--l3-latency" => { o.machine.l3.latency = v().parse().unwrap(); i += 1; }
            "--ipc" => { o.comp.ipc = v().parse().unwrap(); i += 1; }
            "--stage-ipc" => {
                let x = v();
                let (s, val) = x.split_once('=').unwrap();
                o.comp.stage_ipc.insert(s.to_string(), val.parse().unwrap());
                i += 1;
            }
            "--stage-insns" => {
                let x = v();
                let (s, val) = x.split_once('=').unwrap();
                o.comp.stage_insns.insert(s.to_string(), val.parse().unwrap());
                i += 1;
            }
            "--insns-per-rec" => {
                let x = v();
                if let Some((s, val)) = x.split_once('=') {
                    o.comp.stage_insns_per_rec.insert(s.to_string(), val.parse().unwrap());
                } else {
                    o.comp.default_insns_per_rec = Some(x.parse().unwrap());
                }
                i += 1;
            }
            "--scale-insns" => { o.comp.scale_insns.push(parse_ratio(&v())); i += 1; }
            "--scale" => { o.scale.push(parse_ratio(&v())); i += 1; }
            "--ring" => { o.ring.push(parse_ring(&v())); i += 1; }
            "--thin-stores" => { o.thin_stores.push(parse_ratio(&v())); i += 1; }
            "--thin-stage" => { o.thin_stage.push(parse_ratio(&v())); i += 1; }
            "--bin-stage" => {
                let x = v();
                let (s, w) = x.split_once('=').unwrap();
                o.bin_stage.push((s.to_string(), w.parse().unwrap()));
                i += 1;
            }
            "--only" => { o.only = Some(v()); i += 1; }
            "--drop-stage" => { o.drop_stage.push(v()); i += 1; }
            "--drop-region" => { o.drop_region.push(v()); i += 1; }
            "--bypass-cache" => {
                o.copts.bypass_store_regions.extend(v().split(',').map(|s| s.to_string()));
                i += 1;
            }
            "--stagger" => o.copts.stagger = true,
            "--shared-region" => {
                o.copts.shared_regions.extend(v().split(',').map(|s| s.to_string()));
                i += 1;
            }
            "--share-group" => { o.copts.share_group = v().parse().unwrap(); i += 1; }
            "--rotate-region" => {
                let x = v();
                let (r, w) = x.split_once('=').unwrap();
                o.copts.rotate_region = Some((r.to_string(), w.parse().unwrap()));
                i += 1;
            }
            "--partition-l3" => o.copts.partition_l3 = true,
            "--smt" => { o.copts.smt = v().parse().unwrap(); i += 1; }
            "--interleave" => { o.copts.interleave_quantum = v().parse().unwrap(); i += 1; }
            "--fill-buffers" => { o.fill_buffers = Some(v().parse().unwrap()); i += 1; }
            "--l3-ns" => { o.l3_ns = Some(curve(&v())); i += 1; }
            "--dram-ns" => { o.dram_ns = Some(curve(&v())); i += 1; }
            "--busy" => { o.busy = Some(v().parse().unwrap()); i += 1; }
            "--ghz" => { o.machine.ghz = v().parse().unwrap(); i += 1; }
            x => o.logs.push(x.to_string()),
        }
        i += 1;
    }
    // load-dependent latencies: read at the busy cores, in cycles at the machine's clock
    let busy = o.busy.unwrap_or(o.copts.cores as f64);
    if let Some(c) = &o.l3_ns {
        o.machine.l3.latency = at(c, busy) * o.machine.ghz;
    }
    if let Some(c) = &o.dram_ns {
        o.machine.dram_latency = at(c, busy) * o.machine.ghz;
    }
    o
}

fn transform_log(mut l: Log, o: &Opts) -> Log {
    if let Some(s) = &o.only {
        l = l.only_stage(s);
    }
    for s in &o.drop_stage {
        l = l.drop_stage(s);
    }
    for r in &o.drop_region {
        l = l.drop_region(r);
    }
    for (r, n, d) in &o.scale {
        l = l.scale_region(r, *n, *d);
    }
    for (st, r, b) in &o.ring {
        l = l.ring_region(st.as_deref(), r, *b);
    }
    for (s, n, d) in &o.thin_stores {
        l = l.thin_stores(s, *n, *d);
    }
    for (s, n, d) in &o.thin_stage {
        l = l.thin_stage(s, *n, *d);
    }
    for (s, w) in &o.bin_stage {
        l = l.bin_stage(s, *w);
    }
    l
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    match a.get(1).map(|s| s.as_str()) {
        Some("text") => {
            let l = load(&a[2]);
            let k: usize = a.get(3).map_or(20, |x| x.parse().unwrap());
            for (key, v) in &l.meta {
                println!("meta {key} {v}");
            }
            for r in &l.regions {
                println!("region {} {} {:#x} {}", r.id, r.name, r.base, r.bytes);
            }
            println!("index\tkind\tstage\taddr\tsize\tregion\toffset\tdep");
            for (i, r) in l.recs.iter().take(k).enumerate() {
                let g = l.region_of(r.addr);
                println!("{i}\t{}\t{}\t{:#x}\t{}\t{}\t{}\t{}", if r.is_load() { "L" } else { "S" }, l.stage_name(r.stage), r.addr, r.size,
                    g.map_or("-", |g| g.name.as_str()), g.map_or(0, |g| r.addr - g.base),
                    if r.dep == u32::MAX { "-".into() } else { r.dep.to_string() });
            }
        }
        Some("footprint") => {
            let o = opts(&a[2..]);
            for p in &o.logs {
                let l = transform_log(load(p), &o);
                print!("{}", footprint::report(&l, &footprint::project(&l)));
            }
        }
        Some("cache") => {
            let o = opts(&a[2..]);
            let logs: Vec<Log> = o.logs.iter().map(|p| transform_log(load(p), &o)).collect();
            let refs: Vec<&Log> = logs.iter().collect();
            let r = cache::run(&o.machine, &refs, &o.copts);
            print!("{}", cache::report(&o.machine, &refs, &r));
        }
        Some("latency") => {
            let o = opts(&a[2..]);
            let logs: Vec<Log> = o.logs.iter().map(|p| transform_log(load(p), &o)).collect();
            let refs: Vec<&Log> = logs.iter().collect();
            let r = cache::run(&o.machine, &refs, &o.copts);
            println!("# machine {}: L1 {} L2 {} L3 {:.1} cycles, DRAM {:.1} cycles, {} GHz", o.machine.name, o.machine.l1.latency, o.machine.l2.latency, o.machine.l3.latency, o.machine.dram_latency, o.machine.ghz);
            let mut p = latency::Params::of(&o.machine);
            if let Some(f) = o.fill_buffers {
                p.fill_buffers = f;
            }
            for (i, l) in logs.iter().enumerate() {
                println!("## log {i}: {}", o.logs[i]);
                print!("{}", latency::report(l, &latency::project(&o.machine, p, l, &r.levels[i])));
            }
        }
        Some("compute") => {
            let o = opts(&a[2..]);
            let logs: Vec<Log> = o.logs.iter().map(|p| transform_log(load(p), &o)).collect();
            let refs: Vec<&Log> = logs.iter().collect();
            let r = cache::run(&o.machine, &refs, &o.copts);
            let mut p = latency::Params::of(&o.machine);
            if let Some(f) = o.fill_buffers {
                p.fill_buffers = f;
            }
            for (i, l) in logs.iter().enumerate() {
                println!("## log {i}: {}", o.logs[i]);
                let lat = latency::project(&o.machine, p, l, &r.levels[i]);
                print!("{}", compute::report(&compute::project(&o.machine, p, l, &lat, &o.comp)));
            }
        }
        _ => {
            eprintln!("usage: projectors text|footprint|cache|latency|compute ... (see src/main.rs)");
            std::process::exit(2);
        }
    }
}
