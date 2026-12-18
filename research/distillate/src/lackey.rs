//! A second recorder: Valgrind Lackey's address trace (`--tool=lackey --trace-mem=yes`) of the
//! *real* decoder binary, converted to `dstl 1`. It has every data access of every thread in
//! the order Valgrind ran them, but no dependences (`dep` is always none) and no regions beyond
//! one covering the address space. Stages come from the recorder hook's marker stores
//! (recorder/distill_dump.rs): `before` until the target block's decode starts, `front` until
//! its walk starts (scan, move-to-front, Open's construction), `walk`, then `after`.
//! A Lackey `M` (modify) is one load and one store to the same address.
use crate::log::{Log, NONE};
use std::io::BufRead;

pub const STAGES: &[&str] = &["before", "front", "walk", "after"];

pub struct Converted {
    pub log: Log,
    pub instructions: [u64; 4],
}

pub fn convert(path: &std::path::Path, marks: [u64; 3]) -> Converted {
    let f = std::io::BufReader::with_capacity(1 << 20, std::fs::File::open(path).unwrap());
    let mut log = Log::new(STAGES);
    let all = log.region("address-space", 0, 1 << 62);
    let mut stage = 0u8;
    let mut instructions = [0u64; 4];
    for line in f.lines() {
        let line = line.unwrap();
        let b = line.as_bytes();
        if b.len() < 4 {
            continue;
        }
        if b[0] == b'I' {
            instructions[usize::from(stage)] += 1;
            continue;
        }
        if b[0] != b' ' {
            continue;
        }
        let kind = b[1];
        let rest = &line[3..];
        let Some((a, s)) = rest.split_once(',') else { continue };
        let addr = u64::from_str_radix(a.trim(), 16).unwrap();
        let size: usize = s.trim().parse().unwrap();
        if kind == b'S' || kind == b'M' {
            if let Some(k) = marks.iter().position(|&m| m == addr) {
                stage = k as u8 + 1;
                continue;
            }
        }
        match kind {
            b'L' => {
                log.ld(all, addr as usize, size, stage, NONE);
            }
            b'S' => log.st(all, addr as usize, size, stage, NONE),
            b'M' => {
                log.ld(all, addr as usize, size, stage, NONE);
                log.st(all, addr as usize, size, stage, NONE);
            }
            _ => {}
        }
    }
    log.meta("kernel", "the decoder binary (recorder worktree), traced by Valgrind Lackey: every thread's data accesses as Valgrind ran them");
    log.meta("dependences", "none recorded: Lackey sees addresses, not data flow");
    log.meta("instructions", format!("before {} front {} walk {} after {}", instructions[0], instructions[1], instructions[2], instructions[3]));
    Converted { log, instructions }
}
