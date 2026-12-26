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
            "annotate" => show = n as usize,
            _ => panic!("{k}"),
        }
    }
    let r = model::run(&t, &c);
    print!("{}", r.table());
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
            println!("{:12x} {n:9} {:6.2} {:6} {}  {s}", i.ip(), q as f64 / 4.0 / n as f64, m, if i.ip() >> 5 != (last - 1) >> 5 { "|" } else { " " });
        }
    }
}
