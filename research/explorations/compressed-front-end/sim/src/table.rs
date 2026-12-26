//! uops.info's measured forms (`tables/cfl.tsv`) looked up for a decoded instruction.
use iced_x86::{Instruction, Mnemonic, OpKind, Register};
use std::collections::HashMap;

#[derive(Clone, Debug)]
pub struct Form {
    pub slots: u32,
    pub slots_indexed: u32,
    /// (count, port mask)
    pub ports: Vec<(u32, u8)>,
    pub ports_indexed: Vec<(u32, u8)>,
    pub latency: u32,
    pub fuses: bool,
}

pub struct Table(HashMap<String, Form>);

fn ports(s: &str) -> Vec<(u32, u8)> {
    s.split('+')
        .filter(|p| !p.is_empty())
        .map(|p| {
            let (n, m) = p.split_once("*p").unwrap();
            (n.parse().unwrap(), m.bytes().fold(0u8, |a, b| a | 1 << (b - b'0')))
        })
        .collect()
}

/// iced's condition names against uops.info's
fn rename(m: &str) -> String {
    for (pre, len) in [("CMOV", 4), ("SET", 3), ("J", 1)] {
        if let Some(c) = m.strip_prefix(pre) {
            if m == "JMP" {
                break;
            }
            let c = match c {
                "E" => "Z",
                "NE" => "NZ",
                "AE" => "NB",
                "A" => "NBE",
                "GE" => "NL",
                "G" => "NLE",
                c => c,
            };
            return format!("{}{c}", &m[..len]);
        }
    }
    match m {
        "CALL" => "CALL_NEAR".into(),
        "RET" => "RET_NEAR".into(),
        m => m.into(),
    }
}

fn operand(i: &Instruction, k: u32) -> Option<String> {
    Some(match i.op_kind(k) {
        OpKind::Register => {
            let r = i.op_register(k);
            if r.is_xmm() {
                "XMM".into()
            } else if r.is_ymm() {
                "YMM".into()
            } else if r.is_gpr8() {
                let high = matches!(r, Register::AH | Register::BH | Register::CH | Register::DH);
                if high { "R8h" } else { "R8l" }.into()
            } else if r.is_gpr() {
                format!("R{}", 8 * r.size())
            } else {
                return None;
            }
        }
        OpKind::Memory => format!("M{}", 8 * i.memory_size().size()),
        OpKind::NearBranch64 => "Rel32".into(),
        OpKind::Immediate8 | OpKind::Immediate8to16 | OpKind::Immediate8to32 | OpKind::Immediate8to64 => {
            "I8".into()
        }
        OpKind::Immediate16 => "I16".into(),
        OpKind::Immediate32 | OpKind::Immediate32to64 => "I32".into(),
        OpKind::Immediate64 => "I64".into(),
        _ => return None,
    })
}

impl Table {
    pub fn load() -> Table {
        let mut t = HashMap::new();
        for l in include_str!("../tables/cfl.tsv").lines() {
            let c: Vec<&str> = l.split('\t').collect();
            let f = Form {
                slots: c[1].parse().unwrap(),
                slots_indexed: c[2].parse().unwrap(),
                ports: ports(c[3]),
                ports_indexed: ports(c[4]),
                latency: c[5].parse().unwrap(),
                fuses: c[7] == "1",
            };
            // `MOV_89 (R64, R64)` also as `MOV (R64, R64)`: the encodings do not differ in cost
            if let Some((name, rest)) = c[0].split_once(" (") {
                if let Some((short, tail)) = name.split_once('_') {
                    if tail.len() == 2 {
                        t.entry(format!("{short} ({rest}")).or_insert(f.clone());
                    }
                }
            }
            t.insert(c[0].to_string(), f);
        }
        Table(t)
    }

    pub fn find(&self, i: &Instruction) -> Option<Form> {
        let name = rename(&format!("{:?}", i.mnemonic()).to_uppercase());
        if i.mnemonic() == Mnemonic::Lea {
            let (b, x, d) = (
                i.memory_base() != Register::None,
                i.memory_index() != Register::None,
                i.memory_displ_size() != 0 && i.memory_displacement64() != 0,
            );
            let three = b && x && d;
            return Some(Form {
                slots: 1,
                slots_indexed: 1,
                ports: vec![(1, if three { 0b10 } else { 0b10_0010 })],
                ports_indexed: vec![(1, if three { 0b10 } else { 0b10_0010 })],
                latency: if three { 3 } else { 1 },
                fuses: false,
            });
        }
        if i.mnemonic() == Mnemonic::Prefetcht0 {
            return Some(Form { slots: 1, slots_indexed: 1, ports: vec![(1, 0b1100)], ports_indexed: vec![(1, 0b1100)], latency: 1, fuses: false });
        }
        let ops: Option<Vec<String>> = (0..i.op_count()).map(|k| operand(i, k)).collect();
        let ops = ops?;
        let form = |name: &str, ops: &[String]| {
            if ops.is_empty() {
                name.to_string()
            } else {
                format!("{name} ({})", ops.join(", "))
            }
        };
        let mut tries = vec![form(&name, &ops)];
        // shifts by one or by CL, imm8 forms, a repeated destination written once
        for (from, to) in [("I8", "1"), ("I8", "0"), ("I8", "I32"), ("R8l", "CL"), ("I32", "I8")] {
            let mut o = ops.clone();
            if let Some(l) = o.last_mut() {
                if l == from && (to != "CL" || i.op_register(i.op_count() - 1) == Register::CL) {
                    *l = to.into();
                    tries.push(form(&name, &o));
                }
            }
        }
        // 32-bit accumulator forms are listed by register name
        if ops.len() == 2 && ops[1].starts_with('I') {
            for (w, r) in [("R64", "RAX"), ("R32", "EAX"), ("R16", "AX"), ("R8l", "AL")] {
                if ops[0] == w {
                    tries.push(form(&name, &[r.into(), ops[1].clone()]));
                    tries.push(form(&name, &[r.into(), "I32".into()]));
                }
            }
        }
        if ops.last().is_some_and(|o| o == "Rel32") {
            tries.push(format!("{name} (Rel8)"));
        }
        for s in ["_NEAR", "_R0", "_XMM", "_R4"] {
            tries.push(form(&format!("{name}{s}"), &ops));
        }
        tries.iter().find_map(|k| self.0.get(k).cloned())
    }

    pub fn key(i: &Instruction) -> String {
        let ops: Vec<String> = (0..i.op_count())
            .map(|k| operand(i, k).unwrap_or_else(|| format!("{:?}", i.op_kind(k))))
            .collect();
        format!("{:?} ({})", i.mnemonic(), ops.join(", "))
    }
}
