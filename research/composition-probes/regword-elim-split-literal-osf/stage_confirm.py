#!/usr/bin/env python3
"""Stage 4 clean, separate, uninstrumented release binaries for 2x2 factorial confirmation:
  1. confirm_stock      : unmodified origin/master (shipped OSF)
  2. confirm_ordered    : origin/master + Persistent II §248 ordered_only
  3. confirm_packed     : origin/master + PackedQuantumV4 tour (pure tour isolation)
  4. confirm_ord_packed : origin/master + §248 ordered_only + PackedQuantumV4 tour
Zero probe_mode branches, zero timers, zero extra Arena fields.
"""
from pathlib import Path
import shutil
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
STAGE = ROOT / "target" / "regword-stage" / "confirm"

# Import ORDERED_ONLY_APPEND from stage_bench.py to stay bit-for-bit identical
sys.path.insert(0, str(HERE))
from stage_bench import ORDERED_ONLY_APPEND

CONFIRM_BIN = r"""
use std::hint::black_box;
use std::io::Read;
use std::time::Instant;

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for chunk in bytes.chunks_exact(8) {
        h ^= u64::from_le_bytes(chunk.try_into().unwrap());
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    for &b in bytes.chunks_exact(8).remainder() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

fn vm_hwm_kb() -> usize {
    if let Ok(s) = std::fs::read_to_string("/proc/self/status") {
        for line in s.lines() {
            if let Some(rest) = line.strip_prefix("VmHWM:") {
                if let Some(tok) = rest.split_whitespace().next() {
                    if let Ok(v) = tok.parse::<usize>() {
                        return v;
                    }
                }
            }
        }
    }
    0
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mode = args.get(1).map(|s| s.as_str()).unwrap_or("pool");
    let bz2_path = &args[2];
    let copies: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(1);
    let workers: usize = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(1);
    let iters: usize = args.get(5).and_then(|s| s.parse().ok()).unwrap_or(1);

    let bz2_1 = std::fs::read(bz2_path).expect("read bz2");
    let mut bz2 = Vec::with_capacity(bz2_1.len() * copies);
    for _ in 0..copies {
        bz2.extend_from_slice(&bz2_1);
    }

    // One warmup pass if iters > 1
    if iters > 1 {
        match mode {
            "pool" => {
                mibz2::pooled::decode_pooled_with(&bz2, workers + 1, workers, |c| {
                    black_box(c[0]);
                })
                .expect("warmup");
            }
            "whole" => {
                let v = mibz2::decode_parallel(&bz2, workers).expect("warmup");
                black_box(v.len());
            }
            "seq" => {
                let mut rdr = mibz2::BzReader::new(std::io::Cursor::new(&bz2));
                let mut out = Vec::new();
                rdr.read_to_end(&mut out).expect("warmup");
                black_box(out.len());
            }
            _ => panic!("unknown mode {mode}"),
        }
    }

    for i in 0..iters {
        let t0 = Instant::now();
        let (bytes, hash) = match mode {
            "pool" => {
                let mut len = 0usize;
                let mut h = 0u64;
                mibz2::pooled::decode_pooled_with(&bz2, workers + 1, workers, |c| {
                    len += c.len();
                    h = h.wrapping_add(fnv1a(c));
                })
                .expect("pool");
                (len, h)
            }
            "whole" => {
                let v = mibz2::decode_parallel(&bz2, workers).expect("whole");
                let len = v.len();
                let h = fnv1a(&v);
                black_box(v);
                (len, h)
            }
            "seq" => {
                let mut rdr = mibz2::BzReader::new(std::io::Cursor::new(&bz2));
                let mut out = Vec::new();
                rdr.read_to_end(&mut out).expect("seq");
                let len = out.len();
                let h = fnv1a(&out);
                black_box(out);
                (len, h)
            }
            _ => panic!("unknown mode {mode}"),
        };
        let dt_ms = t0.elapsed().as_secs_f64() * 1e3;
        println!("{i}\t{dt_ms:.3}\t{bytes}\t{hash:016x}\t{}", vm_hwm_kb());
    }
}
"""

def strip_timers_from_v4(text: str) -> str:
    """Remove all probe_mode timer references so the confirmatory build is 100% uninstrumented."""
    lines = text.splitlines()
    out = []
    skip = 0
    i = 0
    while i < len(lines):
        line = lines[i]
        if "probe_mode::PROFILE" in line:
            # skip the 5-line `let t_pX = if ... { Some(...) } else { None };` block
            i += 5
            continue
        if "probe_mode::T_PHASE" in line:
            # skip 3-line `if let Some(t) = ... { ... }` block (previous line was `if let Some(t)`)
            if out and "if let Some(t)" in out[-1]:
                out.pop()
            # skip until closing brace `}`
            while i < len(lines) and lines[i].strip() != "}":
                i += 1
            i += 1
            continue
        out.append(line)
        i += 1
    return "\n".join(out) + "\n"

def make_crate(name: str, use_ordered: bool, use_packed: bool):
    cdir = STAGE / name
    if cdir.exists():
        shutil.rmtree(cdir)
    cdir.mkdir(parents=True)

    for item in ["Cargo.toml", "src", "README.md"]:
        src = ROOT / item
        dst = cdir / item
        if src.is_dir():
            shutil.copytree(src, dst)
        else:
            shutil.copy2(src, dst)

    # Patch Cargo.toml: keep library name `mibz2` inside crate package `name`, strip profiles/examples/benches
    ct = (cdir / "Cargo.toml").read_text()
    cuts = [ct.find(k) for k in ("\n[[bench]]", "\n[[example]]", "\n[profile.release]")]
    cuts = [c for c in cuts if c != -1]
    if cuts:
        ct = ct[:min(cuts)]
    ct = ct.replace('name = "mibz2"', f'name = "{name}"', 2)
    ct += f'\n[[bin]]\nname = "{name}"\npath = "src/bin/run.rs"\n'
    (cdir / "Cargo.toml").write_text(ct)

    (cdir / "src" / "bin").mkdir(exist_ok=True)
    (cdir / "src" / "bin" / "run.rs").write_text(f"use {name} as mibz2;\n" + CONFIRM_BIN)

    if use_ordered:
        osf = cdir / "src" / "open" / "endpoint" / "out_scratch_flat.rs"
        ordered_wrapper = """
impl Kernel {
    pub(in crate::open) fn induced_ordered_only_clean(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
        scratch_out: &mut [u8],
    ) -> [usize; 256] {
        let most = Self::nodes_most(ns);
        let res = if self.wide(ns) {
            self.induced_out_scratch_flat_with_ordered::<Wide>(ns, n, thin, stats, most, scratch_out)
        } else {
            self.induced_out_scratch_flat_with_ordered::<Narrow>(ns, n, thin, stats, most, scratch_out)
        };
        match res {
            Some(cursors) => cursors,
            None => {
                self.bands.clear();
                self.spelling.clear();
                self.induced_inline_short(ns, n, thin, stats)
            }
        }
    }
}
"""
        osf.write_text(osf.read_text() + ORDERED_ONLY_APPEND + ordered_wrapper)
        open_rs = (cdir / "src" / "open.rs").read_text()
        anchor = '        #[cfg(feature = "out-scratch-flat")]\n        return self.induced_out_scratch_flat(ns, n, thin, stats, tail);'
        assert anchor in open_rs
        repl = '        #[cfg(feature = "out-scratch-flat")]\n        return self.induced_ordered_only_clean(ns, n, thin, stats, tail);'
        open_rs = open_rs.replace(anchor, repl, 1)
        (cdir / "src" / "open.rs").write_text(open_rs)

    if use_packed:
        v4_clean = strip_timers_from_v4((HERE / "src" / "packed_quantum_v4.rs").read_text())
        assert "probe_mode" not in v4_clean
        (cdir / "src" / "open" / "packed_quantum_v4.rs").write_text(v4_clean)
        open_rs = (cdir / "src" / "open.rs").read_text()
        open_rs = open_rs.replace(
            '#[cfg(feature = "out-scratch-flat")]\nmod out_tail_tour;',
            '#[cfg(feature = "out-scratch-flat")]\nmod out_tail_tour;\n#[cfg(feature = "out-scratch-flat")]\nmod packed_quantum_v4;',
            1,
        )
        open_rs = open_rs.replace(
            '    #[cfg(feature = "out-scratch-flat")]\n    tour: out_tail_tour::Arena,',
            '    #[cfg(feature = "out-scratch-flat")]\n    tour: packed_quantum_v4::PackedQuantumV4Arena,',
            1,
        )
        open_rs = open_rs.replace(
            'if self.tour.try_walk(',
            'if self.tour.try_walk::<true, true>(',
            1,
        )
        (cdir / "src" / "open.rs").write_text(open_rs)

def stage():
    STAGE.mkdir(parents=True, exist_ok=True)
    shutil.copy2(ROOT / "Cargo.lock", STAGE / "Cargo.lock")
    shutil.copy2(ROOT / "rust-toolchain.toml", STAGE / "rust-toolchain.toml")

    make_crate("confirm_stock", False, False)
    make_crate("confirm_ordered", True, False)
    make_crate("confirm_packed", False, True)
    make_crate("confirm_ord_packed", True, True)

    ws = (
        '[workspace]\n'
        'resolver = "2"\n'
        'members = ["confirm_stock", "confirm_ordered", "confirm_packed", "confirm_ord_packed"]\n'
        '\n[profile.release]\n'
        'codegen-units = 1\n'
        'debug = "line-tables-only"\n'
        'lto = "fat"\n'
        '\n[profile.test]\n'
        'opt-level = 3\n'
    )
    (STAGE / "Cargo.toml").write_text(ws)
    print("Staged 4 uninstrumented confirmatory crates in", STAGE)

if __name__ == "__main__":
    stage()
