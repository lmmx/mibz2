use cfe_sim::trace::{Trace, MARK};
fn main() { let t = Trace::load(&std::env::args().nth(1).unwrap()).unwrap(); println!("insts {} ids {}", t.insts.len(), t.ids.len()); for (k, &i) in t.ids.iter().enumerate() { if i & MARK == MARK { println!("{k} {}", i & 0xffff); } } }
