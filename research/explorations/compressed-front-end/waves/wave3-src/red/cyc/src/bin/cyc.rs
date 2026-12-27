//! usage: cyc TRACE [name=value ...]
use cfe_sim::{cycle, model, trace::Trace};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let t = Trace::load(&a[0]).unwrap();
    let mut r = cycle::Rules { c: model::Config::default(), pick: 0, wrong: 1, order: true, memrs: 0, ints: 164, vecs: 152, dsb: true, clear: 20, bind: true, cold: false };
    let mut raw = false;
    for x in &a[1..] {
        let (k, v) = x.split_once('=').expect("name=value");
        let n: u64 = v.parse().unwrap();
        match k {
            "pick" => r.pick = n as u8,
            "wrong" => r.wrong = n as u8,
            "order" => r.order = n != 0,
            "memrs" => r.memrs = n as usize,
            "ints" => r.ints = n as usize,
            "vecs" => r.vecs = n as usize,
            "cold" => r.cold = n != 0,
            "dsb" => r.dsb = n != 0,
            "clear" => r.clear = n,
            "bind" => r.bind = n != 0,
            "rob" => r.c.rob = n as usize,
            "rs" => r.c.rs = n as usize,
            "restart" => r.c.restart = n,
            "l1" => r.c.l1 = n,
            "l2" => r.c.l2 = n,
            "l3" => r.c.l3 = n,
            "jcc" => r.c.jcc = n != 0,
            "oracle" => r.c.oracle = n != 0,
            "flat" => r.c.flat = n != 0,
            "alias" => r.c.alias = n,
            "plru" => r.c.plru = n != 0,
            "stores" => r.c.stores = n as usize,
            "loads" => r.c.loads = n as usize,
            "raw" => raw = n != 0,
            _ => panic!("{k}"),
        }
    }
    let o = cycle::run(&t, &r);
    if raw {
        for (k, v) in &o {
            println!("{k:4} {v:?}");
        }
    }
    let mut s = cycle::Sum::default();
    let mut w = String::new();
    for (k, v) in o.iter().filter(|x| *x.0 < 100) {
        s.cycles += v.cycles;
        s.slots += v.slots;
        s.missed += v.missed;
        s.miss1 += v.miss1;
        s.miss2 += v.miss2;
        s.clears += v.clears;
        s.wrong += v.wrong;
        for q in 0..6 {
            s.stall[q] += v.stall[q];
        }
        w += &format!(" {k}:{:.1}", v.cycles as f64 / 1e3);
    }
    println!("{:8.1} k cycles {:8.1} k slots {:5} misp {:6} l1 {:6} l2 {:4} clears {:7.1} k wrong slots | stall k {:?} |{w}", s.cycles as f64 / 1e3, s.slots as f64 / 1e3, s.missed, s.miss1, s.miss2, s.clears, s.wrong as f64 / 1e3, s.stall.map(|x| x / 1000));
}
