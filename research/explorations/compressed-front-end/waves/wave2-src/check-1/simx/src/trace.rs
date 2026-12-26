//! The trace: distinct instructions, then the executed ones with their addresses.
use iced_x86::{
    Code, Decoder, DecoderOptions, Instruction, InstructionInfoFactory, InstructionInfoOptions,
    OpAccess, Register,
};
use std::collections::HashMap;
use std::io::{Read, Write};

/// A mark in the stream: `MARK | id`; id 0 leaves the region
pub const MARK: u32 = 0xFFFF_0000;

#[derive(Default)]
pub struct Trace {
    pub insts: Vec<Instruction>,
    /// instruction indices and marks
    pub ids: Vec<u32>,
    /// for each instruction the addresses of its memory operands, in `mem_ops` order
    pub addrs: Vec<u64>,
}

/// (base, index, scale, displacement, bytes, read, written) of each memory operand touched
pub struct MemOp {
    pub base: Register,
    pub index: Register,
    pub scale: u32,
    pub disp: u64,
    pub size: u32,
    pub read: bool,
    pub write: bool,
}

pub fn mem_ops(f: &mut InstructionInfoFactory, i: &Instruction) -> Vec<MemOp> {
    if i.code() == Code::Nop_rm16 || i.code() == Code::Nop_rm32 || i.code() == Code::Nop_rm64 {
        return Vec::new();
    }
    // A prefetch is a load whose instruction does not wait for its line
    if i.mnemonic() == iced_x86::Mnemonic::Prefetcht0 {
        return vec![MemOp { base: i.memory_base(), index: i.memory_index(), scale: i.memory_index_scale(), disp: 0, size: 1, read: true, write: false }];
    }
    f.info_options(i, InstructionInfoOptions::NONE)
        .used_memory()
        .iter()
        .filter(|m| m.access() != OpAccess::NoMemAccess && m.access() != OpAccess::None)
        .map(|m| MemOp {
            base: m.base(),
            index: m.index(),
            scale: m.scale(),
            disp: m.displacement(),
            size: m.memory_size().size() as u32,
            read: matches!(
                m.access(),
                OpAccess::Read | OpAccess::ReadWrite | OpAccess::CondRead | OpAccess::ReadCondWrite
            ),
            write: matches!(
                m.access(),
                OpAccess::Write | OpAccess::ReadWrite | OpAccess::CondWrite | OpAccess::ReadCondWrite
            ),
        })
        .collect()
}

impl Trace {
    pub fn save(&self, path: &str) -> std::io::Result<()> {
        let mut w = std::io::BufWriter::new(std::fs::File::create(path)?);
        w.write_all(&(self.insts.len() as u64).to_le_bytes())?;
        w.write_all(&(self.ids.len() as u64).to_le_bytes())?;
        w.write_all(&(self.addrs.len() as u64).to_le_bytes())?;
        for i in &self.insts {
            let mut b = [0u8; 16];
            b[15] = i.len() as u8;
            let mut e = Vec::new();
            RAW.with(|r| e.extend_from_slice(&r.borrow()[&i.ip()]));
            b[..e.len()].copy_from_slice(&e);
            w.write_all(&i.ip().to_le_bytes())?;
            w.write_all(&b)?;
        }
        for x in &self.ids {
            w.write_all(&x.to_le_bytes())?;
        }
        for x in &self.addrs {
            w.write_all(&x.to_le_bytes())?;
        }
        Ok(())
    }

    pub fn load(path: &str) -> std::io::Result<Trace> {
        let mut b = Vec::new();
        std::fs::File::open(path)?.read_to_end(&mut b)?;
        let u = |at: usize| u64::from_le_bytes(b[at..at + 8].try_into().unwrap());
        let (n, k, a) = (u(0) as usize, u(8) as usize, u(16) as usize);
        let mut at = 24;
        let mut t = Trace::default();
        for _ in 0..n {
            let ip = u(at);
            let raw = &b[at + 8..at + 24];
            let mut d = Decoder::with_ip(64, &raw[..raw[15] as usize], ip, DecoderOptions::NONE);
            t.insts.push(d.decode());
            at += 24;
        }
        t.ids = b[at..at + 4 * k]
            .chunks_exact(4)
            .map(|c| u32::from_le_bytes(c.try_into().unwrap()))
            .collect();
        at += 4 * k;
        t.addrs = b[at..at + 8 * a]
            .chunks_exact(8)
            .map(|c| u64::from_le_bytes(c.try_into().unwrap()))
            .collect();
        Ok(t)
    }
}

thread_local! {
    static RAW: std::cell::RefCell<HashMap<u64, Vec<u8>>> = Default::default();
}

/// The bytes of the program's files as they were mapped (`/proc/self/maps` lines)
struct Mapped {
    maps: Vec<(u64, u64, u64, String)>,
    files: HashMap<String, Vec<u8>>,
}

impl Mapped {
    fn bytes(&mut self, at: u64, n: usize) -> Vec<u8> {
        let m = self.maps.iter().find(|m| m.0 <= at && at < m.1).unwrap_or_else(|| panic!("no code at {at:x}"));
        let f = self.files.entry(m.3.clone()).or_insert_with(|| std::fs::read(&m.3).unwrap());
        let o = (at - m.0 + m.2) as usize;
        f[o..(o + n).min(f.len())].to_vec()
    }
}

/// Run `argv` under Valgrind's lackey and keep its marked regions.
///
/// The program is given `CFE_TRACE=FILE`. Before its first mark it writes to FILE the address of a
/// 256-byte pad and its own `/proc/self/maps`; a one-byte store at pad + id is the mark `id`.
pub fn record(argv: &[String], limit: usize) -> Trace {
    use std::io::BufRead;
    let side = format!("{}/cfe-maps-{}", std::env::temp_dir().display(), std::process::id());
    let _ = std::fs::remove_file(&side);
    let mut child = std::process::Command::new("valgrind")
        .args(["--tool=lackey", "--trace-mem=yes", "--basic-counts=no"])
        .args(argv)
        .env("CFE_TRACE", &side)
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("valgrind");
    let mut r = std::io::BufReader::with_capacity(1 << 20, child.stderr.take().unwrap());
    let mut t = Trace::default();
    let mut known: HashMap<u64, u32> = HashMap::new();
    let mut ops: Vec<Vec<MemOp>> = Vec::new();
    let mut f = InstructionInfoFactory::new();
    let mut code: Option<Mapped> = None;
    let mut pad = 0u64;
    let mut inside = false;
    // the instruction being read: its address, its accesses
    let mut now: Option<(u64, usize)> = None;
    let mut seen: Vec<(u8, u64)> = Vec::new();
    let mut line = Vec::new();
    loop {
        line.clear();
        let n = r.read_until(b'\n', &mut line).unwrap();
        let fetch = n > 0 && line[0] == b'I';
        let access = n > 0 && line[0] == b' ' && line.len() > 4;
        if n > 0 && !fetch && !access {
            if line.starts_with(b"==") {
                continue;
            }
            eprint!("{}", String::from_utf8_lossy(&line));
            continue;
        }
        let parse = |l: &[u8]| {
            let mut a = 0u64;
            let mut k = 3;
            while l[k] == b' ' {
                k += 1;
            }
            while l[k] != b',' {
                a = a << 4 | (l[k] as char).to_digit(16).unwrap() as u64;
                k += 1;
            }
            let mut n = 0;
            for &c in &l[k + 1..] {
                if c.is_ascii_digit() {
                    n = n * 10 + (c - b'0') as usize;
                }
            }
            (a, n)
        };
        if access {
            let (a, n) = parse(&line);
            if line[1] == b'S' && n == 1 {
                if code.is_none() {
                    if let Ok(s) = std::fs::read_to_string(&side) {
                        if let Some((p, maps)) = s.split_once('\n') {
                            if maps.ends_with("end\n") {
                                pad = p.parse().unwrap();
                                let maps = maps
                                    .lines()
                                    .filter(|l| l.contains('/'))
                                    .map(|l| {
                                        let c: Vec<&str> = l.split_whitespace().collect();
                                        let (x, y) = c[0].split_once('-').unwrap();
                                        let h = |s: &str| u64::from_str_radix(s, 16).unwrap();
                                        (h(x), h(y), h(c[2]), c[5].to_string())
                                    })
                                    .collect();
                                code = Some(Mapped { maps, files: HashMap::new() });
                            }
                        }
                    }
                }
                if pad != 0 && a >= pad && a < pad + 256 {
                    t.ids.push(MARK | (a - pad) as u32);
                    inside = a != pad;
                    now = None;
                    seen.clear();
                    continue;
                }
            }
            if now.is_some() {
                seen.push((line[1], a));
            }
            continue;
        }
        if let Some((ip, len)) = now.take() {
            let id = *known.entry(ip).or_insert_with(|| {
                let b = code.as_mut().unwrap().bytes(ip, len.max(1));
                let mut d = Decoder::with_ip(64, &b, ip, DecoderOptions::NONE);
                let i = d.decode();
                RAW.with(|r| r.borrow_mut().insert(ip, b[..i.len()].to_vec()));
                ops.push(mem_ops(&mut f, &i));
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
                // (a conditional access that did not happen has no address)
                t.addrs.push(k.map_or(0, |k| seen.remove(k).1));
            }
        }
        seen.clear();
        if n == 0 {
            break;
        }
        if inside {
            now = Some(parse(&line));
        }
        if t.ids.len() >= limit {
            eprintln!("trace stopped at {limit} instructions");
            let _ = child.kill();
            break;
        }
    }
    assert!(child.wait().unwrap().success(), "program failed");
    let _ = std::fs::remove_file(&side);
    t
}
