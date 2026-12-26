//! Shared: code blocks named and assembled with iced, emitted with addresses into a trace for the core model.
use cfe_sim::model::{self, Config};
use cfe_sim::trace::{Trace, MARK};
use iced_x86::code_asm::*;
use iced_x86::{Decoder, DecoderOptions, Instruction};
use std::collections::BTreeMap;
pub struct Code { pub insts: Vec<Instruction>, pub at: BTreeMap<String, (usize, usize)> }
pub struct B { pub a: CodeAssembler, pub marks: Vec<(String, usize)> }
impl B {
    pub fn new() -> B { B { a: CodeAssembler::new(64).unwrap(), marks: vec![] } }
    pub fn name(&mut self, s: &str) { let n = self.a.instructions().len(); self.marks.push((s.into(), n)); }
    pub fn done(mut self, ip: u64) -> Code {
        let n = self.a.instructions().len();
        let bytes = self.a.assemble(ip).unwrap();
        let mut d = Decoder::with_ip(64, &bytes, ip, DecoderOptions::NONE);
        let mut insts = Vec::new();
        while d.can_decode() { insts.push(d.decode()); }
        assert_eq!(insts.len(), n);
        let mut at = BTreeMap::new();
        for k in 0..self.marks.len() {
            let e = self.marks.get(k + 1).map_or(n, |m| m.1);
            assert!(at.insert(self.marks[k].0.clone(), (self.marks[k].1, e)).is_none(), "{}", self.marks[k].0);
        }
        Code { insts, at }
    }
}
pub struct Em<'a> { pub c: &'a Code, pub nmem: Vec<usize>, pub t: Trace, pub n: BTreeMap<String, u64> }
impl<'a> Em<'a> {
    pub fn new(c: &'a Code) -> Self {
        let mut f = iced_x86::InstructionInfoFactory::new();
        let nmem = c.insts.iter().map(|i| cfe_sim::trace::mem_ops(&mut f, i).len()).collect();
        let mut t = Trace::default();
        t.insts = c.insts.clone();
        Em { c, nmem, t, n: BTreeMap::new() }
    }
    pub fn go(&mut self, name: &str, addrs: &[u64]) {
        let r = *self.c.at.get(name).unwrap_or_else(|| panic!("no {name}"));
        let mut k = 0;
        for i in r.0..r.1 {
            self.t.ids.push(i as u32);
            for _ in 0..self.nmem[i] { self.t.addrs.push(*addrs.get(k).unwrap_or_else(|| panic!("{name}: needs more than {k}"))); k += 1; }
        }
        assert_eq!(k, addrs.len(), "{name}");
    }
    pub fn mark(&mut self, id: u32) { self.t.ids.push(MARK | id); }
}
pub struct Out { pub cycles: u64, pub slots: u64, pub misp: u64, pub m1: u64, pub m2: u64 }
pub fn price(name: &str, t: &Trace, c: &Config) -> Out {
    let r = model::run(t, c);
    if !r.unknown.is_empty() { println!("unknown: {:?}", r.unknown); }
    let x = &r.regions[&1];
    println!("{:58} cycles {:8} slots {:8} misp {:6} l1miss {:7} l2miss {:6} stall {:?}", name, x.cycles, x.slots, x.missed, x.miss1, x.miss2, x.stall);
    Out { cycles: x.cycles, slots: x.slots, misp: x.missed, m1: x.miss1, m2: x.miss2 }
}
