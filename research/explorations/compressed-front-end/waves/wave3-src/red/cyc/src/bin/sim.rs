//! usage: sim TRACE [name=value ...] [annotate=N]
use cfe_sim::{model, trace::Trace};
use iced_x86::{Formatter, IntelFormatter};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let t = Trace::load(&a[0]).unwrap();
    let mut c = model::Config::default();
    let mut show = 0usize;
    for x in &a[1..] {
        let (k, v) = x.split_once('=').expect("name=value");
        let n: u64 = v.parse().unwrap();
        match k {
            "rob" => c.rob = n as usize,
            "rs" => c.rs = n as usize,
            "restart" => c.restart = n,
            "l1" => c.l1 = n,
            "l2" => c.l2 = n,
            "l3" => c.l3 = n,
            "issue" => c.issue = n,
            "tlb" => c.tlb = n,
            "jcc" => c.jcc = n != 0,
            "prefetch" => c.prefetch = n != 0,
            "oracle" => c.oracle = n != 0,
            "flat" => c.flat = n != 0,
            "bind" => c.bind = n != 0,
            "gone" => c.gone = n,
            "share" => c.share = n as usize,
            "loose" => c.loose = n != 0,
            "way" => c.way = n != 0,
            "two" => c.two = n != 0,
            "width" => c.width = n,
            "alias" => c.alias = n,
            "plru" => c.plru = n != 0,
            "idq" => c.idq = n as usize,
            "glc" => {
                c = model::Config { issue: 6, rob: 512, rs: 200, idq: 144, loads: 192, stores: 112, fills: 16, restart: 15, l2: 15, l3: 70, glc: true, two: true, width: 8, shift: 6, gone: 8, ..c }
            }
            // the rules wave 1 was priced with
            "first" => (c.way, c.bind, c.share) = (false, false, 99),
            "annotate" => show = n as usize,
            _ => panic!("{k}"),
        }
    }
    let r = model::run(&t, &c);
    print!("{}", r.table());
    if c.alias > 0 {
        println!("aliased loads: {:?}", r.regions.iter().map(|(k, v)| (*k, v.alias)).collect::<Vec<_>>());
    }
    if c.share != 99 && show == 0 {
        println!("moves executed: {:?}", r.regions.iter().map(|(k, v)| (*k, v.moves)).collect::<Vec<_>>());
    }
    if !r.unknown.is_empty() {
        println!("no measured form: {}", r.unknown.join("; "));
    }
    if show > 0 {
        // code in address order, instructions run at least `show` times
        let mut k: Vec<usize> = (0..t.insts.len()).filter(|&k| r.per[k].0 >= show as u64).collect();
        k.sort_by_key(|&k| t.insts[k].ip());
        let mut f = IntelFormatter::new();
        let mut last = 0;
        for k in k {
            let i = &t.insts[k];
            if i.ip() != last {
                println!("  --");
            }
            last = i.ip() + i.len() as u64;
            let mut s = String::new();
            f.format(i, &mut s);
            let (n, q, m) = r.per[k];
            println!("{:12x} {n:9} {:6.2} {:6} {:6} {}  {s}", i.ip(), q as f64 / c.gone as f64 / n as f64, m, r.l1[k], if i.ip() >> 5 != (last - 1) >> 5 { "|" } else { " " });
        }
    }
}
