//! `trace::record` with the binary tool `steps` in place of lackey's text. The rules by which a
//! program's steps become a trace are `trace.rs`'s own. A trace is never cut: past `limit` this fails.
use crate::trace::{mem_ops, Mapped, MemOp, Trace, MARK, RAW};
use iced_x86::{Decoder, DecoderOptions, InstructionInfoFactory};
use std::collections::HashMap;
use std::io::Read;

pub fn record(argv: &[String], tools: &str, limit: usize) -> Trace {
    let side = format!("{}/meter-{}", std::env::temp_dir().display(), std::process::id());
    let pipe = format!("{side}.pipe");
    let _ = std::fs::remove_file(&side);
    let _ = std::fs::remove_file(&pipe);
    assert!(std::process::Command::new("mkfifo").arg(&pipe).status().unwrap().success());
    let mut child = std::process::Command::new("valgrind")
        .args(["--tool=steps", "-q", "--vex-guest-chase=no", &format!("--out={pipe}")])
        .args(argv)
        .env("VALGRIND_LIB", tools)
        .env_remove("VALGRIND_OPTS")
        .env("METER", "trace")
        .env("CFE_TRACE", &side)
        .stdout(std::process::Stdio::null())
        .spawn()
        .expect("valgrind");
    let mut r = std::fs::File::open(&pipe).unwrap();
    let mut t = Trace::default();
    let mut known: HashMap<u64, u32> = HashMap::new();
    let mut ops: Vec<Vec<MemOp>> = Vec::new();
    let mut f = InstructionInfoFactory::new();
    let mut code: Option<Mapped> = None;
    let mut inside = false;
    let mut now: Option<(u64, usize)> = None;
    let mut seen: Vec<(u8, u64)> = Vec::new();
    let mut b = vec![0u8; 8 << 17];
    let mut have = 0;
    loop {
        let n = r.read(&mut b[have..]).unwrap();
        have += n;
        for w in b[..have / 8 * 8].chunks_exact(8) {
            let x = u64::from_le_bytes(w.try_into().unwrap());
            let (kind, size, a) = (x >> 56, (x >> 48 & 255) as usize, x & 0xffff_ffff_ffff);
            if kind == 5 {
                code.get_or_insert_with(|| maps(&side));
                t.ids.push(MARK | a as u32);
                inside = a != 0;
                now = None;
                seen.clear();
                continue;
            }
            if kind != 1 {
                if now.is_some() {
                    seen.push((b" LSM"[kind as usize - 1], a));
                }
                continue;
            }
            step(&mut t, &mut known, &mut ops, &mut f, &mut code, &mut now, &mut seen);
            if inside {
                now = Some((a, size));
            }
            assert!(t.ids.len() < limit, "over {limit} instructions: not cut, refused");
        }
        b.copy_within(have / 8 * 8..have, 0);
        have %= 8;
        if n == 0 {
            step(&mut t, &mut known, &mut ops, &mut f, &mut code, &mut now, &mut seen);
            break;
        }
    }
    assert!(child.wait().unwrap().success(), "program failed");
    assert!(have == 0 && !inside, "the trace does not end with the mark that leaves");
    let _ = std::fs::remove_file(&side);
    let _ = std::fs::remove_file(&pipe);
    t
}

fn maps(side: &str) -> Mapped {
    let s = std::fs::read_to_string(side).unwrap();
    let (_, maps) = s.split_once('\n').unwrap();
    let h = |s: &str| u64::from_str_radix(s, 16).unwrap();
    let maps = maps
        .lines()
        .filter(|l| l.contains('/'))
        .map(|l| {
            let c: Vec<&str> = l.split_whitespace().collect();
            let (x, y) = c[0].split_once('-').unwrap();
            (h(x), h(y), h(c[2]), c[5].to_string())
        })
        .collect();
    Mapped { maps, files: HashMap::new() }
}

/// The instruction that has just ended, with the addresses of its operands: as in `trace::record`
fn step(
    t: &mut Trace,
    known: &mut HashMap<u64, u32>,
    ops: &mut Vec<Vec<MemOp>>,
    f: &mut InstructionInfoFactory,
    code: &mut Option<Mapped>,
    now: &mut Option<(u64, usize)>,
    seen: &mut Vec<(u8, u64)>,
) {
    if let Some((ip, len)) = now.take() {
        let id = *known.entry(ip).or_insert_with(|| {
            let b = code.as_mut().unwrap().bytes(ip, len.max(1));
            let mut d = Decoder::with_ip(64, &b, ip, DecoderOptions::NONE);
            let i = d.decode();
            RAW.with(|r| r.borrow_mut().insert(ip, b[..i.len()].to_vec()));
            ops.push(mem_ops(f, &i));
            t.insts.push(i);
            t.insts.len() as u32 - 1
        });
        t.ids.push(id);
        for m in &ops[id as usize] {
            let k = seen.iter().position(|s| match (m.read, m.write) {
                (true, true) => true,
                (true, false) => s.0 != b'S',
                _ => s.0 != b'L',
            });
            t.addrs.push(k.map_or(0, |k| seen.remove(k).1));
        }
    }
    seen.clear();
}
