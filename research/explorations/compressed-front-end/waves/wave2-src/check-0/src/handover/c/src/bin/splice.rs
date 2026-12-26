use cfe_sim::{model, trace::{mem_ops, Trace, MARK}};
use iced_x86::{Decoder, DecoderOptions, InstructionInfoFactory, Mnemonic, Register, OpKind};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut t = Trace::load(&a[1]).unwrap();
    let mode = a[2].as_str(); // old, new
    let k = std::fs::read("/tmp/cfe/wave2/check-0/src/handover/c/asm/k.bin").unwrap();
    let sy = std::fs::read_to_string("/tmp/cfe/wave2/check-0/src/handover/c/asm/k.sym").unwrap();
    let at = |n: &str| -> u64 { sy.lines().find(|l| l.ends_with(&format!(" {n}"))).map(|l| u64::from_str_radix(&l[..16], 16).unwrap()).unwrap() };
    let mut f = InstructionInfoFactory::new();
    let base = 0x4000_0000u64;
    let mut add = |t: &mut Trace, x: &str, y: &str| -> Vec<u32> { let (p, q) = (at(x), at(y)); let mut d = Decoder::with_ip(64, &k[p as usize..q as usize], base + p, DecoderOptions::NONE); let mut v = vec![]; while d.can_decode() { let i = d.decode(); v.push(t.insts.len() as u32); t.insts.push(i); } v };
    let xs = add(&mut t, "X0", "X1"); let xw = add(&mut t, "X1", "X2"); let xf = add(&mut t, "X2", "X3"); let xb = add(&mut t, "B0", "B1");
    let ops: Vec<usize> = t.insts.iter().map(|i| mem_ops(&mut f, i).len()).collect();
    let is_b0 = |i: u32, t: &Trace| { let x = &t.insts[i as usize]; x.mnemonic() == Mnemonic::Mov && x.op0_kind() == OpKind::Memory && x.memory_base() == Register::RSI && x.memory_index() == Register::None && x.op1_kind() == OpKind::Register && x.op1_register() == Register::DL };
    let (mut ids, mut addrs) = (vec![], vec![]);
    let (mut p, mut region, mut n, mut runs, mut row, mut flushed) = (0usize, 0u32, 0usize, 0u64, 0u64, 0u64);
    let src = std::mem::take(&mut t.ids); let sa = std::mem::take(&mut t.addrs);
    let dv = 0x7f60_0000_0010u64; let tile = 0x7ffe_0100_0000u64; let bits = 0x7f38_0000_0010u64;
    // widths are read back from the block, in run order
    let widths: Vec<u32> = std::fs::read(&a[3]).unwrap().chunks(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect();
    let mut j = 0;
    while j < src.len() {
        let i = src[j];
        if i & MARK == MARK { region = i & 0xffff; if region == 1 || region == 2 { ids.push(i); } else if region == 6 && ids.len() > 0 { ids.push(MARK); } if region == 3 { break; } j += 1; continue; }
        if region != 1 && region != 2 { p += ops[i as usize]; j += 1; continue; }
        if region == 2 && mode != "old" && is_b0(i, &t) && j + 3 < src.len() && t.insts[src[j + 3] as usize].mnemonic() == Mnemonic::Add {
            let cnt = sa[p + 2];
            let w = widths[runs as usize + 1] as u64; // the opening run is not here
            let v = if mode == "new" { &xs } else { &xw };
            ids.extend(v);
            if mode == "new" { addrs.extend([cnt, tile + (row & 16383), cnt, dv + 4 * runs]); } else { addrs.extend([cnt, tile + (1 << 21) + runs, cnt, dv + 4 * runs]); }
            row += w; runs += 1; n += 1;
            p += ops[src[j] as usize] + ops[src[j + 1] as usize] + ops[src[j + 2] as usize] + ops[src[j + 3] as usize]; j += 4;
            // crossing a word: the check, then the flush when 8 KB of marks are full
            if mode == "new" && n % 40 == 0 { ids.extend(&xf); if row - flushed >= 8192 { while row - flushed >= 32 { ids.extend(&xb); let o = tile + (flushed & 16383); addrs.extend([o, o, bits + flushed / 8]); flushed += 32; } } }
            continue;
        }
        ids.push(i); for _ in 0..ops[i as usize] { addrs.push(sa[p]); p += 1; } j += 1;
    }
    ids.push(MARK);
    t.ids = ids; t.addrs = addrs;
    let r = model::run(&t, &model::Config::default());
    if !r.unknown.is_empty() { println!("unknown {:?}", r.unknown); }
    let x = &r.regions[&2];
    println!("{} {mode}: replaced {n} cycles {} slots {} insts {} missed {}", a[1], x.cycles, x.slots, x.insts, x.missed);
}
