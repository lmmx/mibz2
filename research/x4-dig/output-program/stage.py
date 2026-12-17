#!/usr/bin/env python3
"""Stage an isolated copy of a pinned commit for the x4-dig output-program lens.

Usage: stage.py PIN DEST [PATCH ...]

Always applied: the #3630 `dtwc_decode` entry (attempt_budget, fallback charged), the
`xdig` oracle switchboard in lib.rs, the oracle hooks in Program::capture/finish, and the
xdig driver. The oracle arms (OD1, OD2, OB) and the control (Q) run from ONE binary, chosen by
XDIG_ARM at run time, so code layout is identical across them.

Oracle hooks (MODE, set by the driver):
  0  production path (control Q, and every prototype arm)
  1  stash: run production, then record per program (keyed by n, m, root, len) the exact
     output bytes + CRC (finish) and the linear u16 tape (capture)
  2  OD1 spelling free: finish copies the stashed bytes; the CRC is still folded over dst
  3  OD2 spelling and CRC free: finish copies the stashed bytes and returns the stashed CRC
  6  OJ joint: no chase or tape at capture; finish copies stashed bytes, stashed CRC
  5  OC CRC free: spell normally, return the stashed CRC
  4  OB capture chase free: capture writes the stashed linear tape into the scratch pages
     instead of chasing the links; the finish spells normally
Prototype patches are named extra arguments (see PATCHES).
"""

import pathlib
import subprocess
import sys

HERE = pathlib.Path(__file__).resolve().parent


def sub(text: str, old: str, new: str, what: str) -> str:
    n = text.count(old)
    if n != 1:
        sys.exit(f"stage: {what}: expected 1 match, found {n}")
    return text.replace(old, new)


DTWC_BUDGET_FN = r"""
/// Research entry (x4-dig staged copies only): `attempt_budget` with the fallback charged.
pub fn dtwc_decode(data: &[u8], workers: usize) -> Result<(Vec<u8>, usize), crate::Error> {
    if let Some(out) = attempt_budget(data, workers, MAX_OUTPUT) {
        return Ok(out);
    }
    crate::decode_parallel_shaped(data, workers, crate::whole::Shape::for_input(data.len()))
        .map(|out| (out, 0))
}
"""

XDIG_MOD = r"""
/// x4-dig oracle switchboard (staged research copies only)
pub mod xdig {
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicU64, AtomicU8};
    use std::sync::{Arc, Mutex, OnceLock};
    pub static MODE: AtomicU8 = AtomicU8::new(0);
    pub static MISSES: AtomicU64 = AtomicU64::new(0);
    /// census counters (patch `affinity-census`): 0 same-worker finishes, 1 cross-worker, 2 delay ns sum, 3 finishes
    pub static C: [AtomicU64; 8] = [const { AtomicU64::new(0) }; 8];
    pub(crate) type Out = Arc<(Vec<u8>, Option<u32>)>;
    pub(crate) fn outs() -> &'static Mutex<HashMap<u64, Out>> {
        static S: OnceLock<Mutex<HashMap<u64, Out>>> = OnceLock::new();
        S.get_or_init(Default::default)
    }
    pub(crate) fn tapes() -> &'static Mutex<HashMap<u64, Arc<Vec<u8>>>> {
        static S: OnceLock<Mutex<HashMap<u64, Arc<Vec<u8>>>>> = OnceLock::new();
        S.get_or_init(Default::default)
    }
    pub(crate) fn key(n: usize, m: usize, root: u32, len: usize) -> u64 {
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        for v in [n as u64, m as u64, root as u64, len as u64] {
            h = (h ^ v).wrapping_mul(0x0100_0000_01b3);
        }
        h
    }
}
"""

CAPTURE_OLD = "        self.record(&mut o.edges[..m], root, bits, stop, n, pages, scratch)?;\n"
CAPTURE_NEW = r"""        self.key = crate::xdig::key(n, m, root, end);
        let xmode = crate::xdig::MODE.load(std::sync::atomic::Ordering::Relaxed);
        if xmode == 6 && crate::xdig::outs().lock().unwrap().contains_key(&self.key) {
            // OJ: the whole program path free (no chase, no tape); finish copies stashed bytes
            self.segments.clear();
        } else {
        let stashed = if xmode == 4 {
            crate::xdig::tapes().lock().unwrap().get(&self.key).cloned()
        } else {
            None
        };
        if let Some(tape) = stashed {
            // OB: the chase's answer supplied (linear tape into consecutive pages)
            let bytes = pages.checked_mul(U16_PAGE_BYTES)?;
            if scratch.len() < bytes {
                scratch.reserve_exact(bytes - scratch.len());
                scratch.resize(bytes, 0);
            }
            let used = tape.len().div_ceil(U16_PAGE_BYTES).max(1);
            if used > pages {
                return None;
            }
            let total = scratch.len();
            for (p, chunk) in tape.chunks(U16_PAGE_BYTES).enumerate() {
                let start = page_start(total, p as u16, U16_PAGE_BYTES);
                scratch[start..start + chunk.len()].copy_from_slice(chunk);
            }
            self.arena.next_page.clear();
            self.arena.next_page.extend((1..=used as u16).map(|x| if x as usize == used { NONE_PAGE } else { x }));
            self.segments.clear();
            let last_count = (tape.len() / 2) - (used - 1) * PAGE_CODES;
            self.segments.push((0, (used - 1) as u16, last_count as u16));
        } else {
            if xmode == 4 {
                crate::xdig::MISSES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            }
            self.record(&mut o.edges[..m], root, bits, stop, n, pages, scratch)?;
            if xmode == 1 {
                let mut lin = Vec::new();
                for &(first, last, count) in &self.segments {
                    let mut p = first;
                    loop {
                        let words = if p == last { count as usize } else { PAGE_CODES };
                        let start = page_start(scratch.len(), p, U16_PAGE_BYTES);
                        lin.extend_from_slice(&scratch[start..start + words * 2]);
                        if p == last {
                            break;
                        }
                        p = self.arena.next_page[usize::from(p)];
                    }
                }
                crate::xdig::tapes().lock().unwrap().insert(self.key, std::sync::Arc::new(lin));
            }
        }
        }
"""

FINISH_OLD = "        self.emit(scratch, dst, kernels)\n    }\n"
FINISH_NEW = r"""        let xmode = crate::xdig::MODE.load(std::sync::atomic::Ordering::Relaxed);
        if xmode == 2 || xmode == 3 || xmode == 6 {
            let got = crate::xdig::outs().lock().unwrap().get(&self.key).cloned();
            if let Some(s) = got {
                if s.0.len() == dst.len() {
                    if xmode == 3 || xmode == 6 {
                        dst.copy_from_slice(&s.0);
                        return s.1;
                    }
                    // OD1: copy one 32 KiB tile, then fold its CRC while it is hot (as emit does)
                    let mut sum = !0;
                    for (d, c) in dst.chunks_mut(TILE).zip(s.0.chunks(TILE)) {
                        d.copy_from_slice(c);
                        sum = crc::update_with(sum, d, kernels);
                    }
                    return Some(!sum);
                }
            }
            crate::xdig::MISSES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        if xmode == 5 {
            // OC: CRC free (spell normally, return the stashed CRC)
            let got = crate::xdig::outs().lock().unwrap().get(&self.key).map(|s| s.1);
            if let Some(crc) = got {
                let d = self.spell_only(scratch, dst)?;
                return (d == self.len).then_some(crc?);
            }
            crate::xdig::MISSES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        let r = self.emit(scratch, dst, kernels);
        if xmode == 1 {
            crate::xdig::outs()
                .lock()
                .unwrap()
                .insert(self.key, std::sync::Arc::new((dst.to_vec(), r)));
        }
        r
    }
"""

SPELL_ANCHOR = '''    // Each vector store can overshoot the *committed* prefix only within'''
SPELL_ONLY = r'''    fn spell_only(&self, scratch: &[u8], dst: &mut [u8]) -> Option<usize> {
        let mut d = 0;
        for &(first, last, count) in &self.segments {
            let mut p = first;
            loop {
                let words = if p == last { count as usize } else { PAGE_CODES };
                let start = page_start(scratch.len(), p, U16_PAGE_BYTES);
                let raw = scratch.get(start..start + words * 2)?;
                d += self.spell(raw, dst.get_mut(d..)?)?;
                if p == last {
                    break;
                }
                p = self.arena.next_page[usize::from(p)];
            }
        }
        Some(d)
    }

    // Each vector store can overshoot the *committed* prefix only within'''

def p_affinity_census(dest):
    f = dest / "src/placed/contiguous.rs"
    t = f.read_text()
    t = sub(t, "    settled_crc: Option<u32>,\n}\n", "    settled_crc: Option<u32>,\n    planner: usize,\n    at: Option<std::time::Instant>,\n}\n", "buffer fields")
    t = sub(t, """                    let plan = decoder.plan(data, bits[i], levels[i], &mut buf, k)?;
""", """                    let plan = decoder.plan(data, bits[i], levels[i], &mut buf, k)?;
                    buf.planner = decoder as *const Decoder as usize;
                    buf.at = Some(std::time::Instant::now());
""", "plan stamp")
    t = sub(t, """                Work::Finish(buf, dst, stored) => {
""", """                Work::Finish(buf, dst, stored) => {
                    {
                        use std::sync::atomic::Ordering::Relaxed;
                        let me = decoder as *const Decoder as usize;
                        crate::xdig::C[if me == buf.planner { 0 } else { 1 }].fetch_add(1, Relaxed);
                        if let Some(at) = buf.at {
                            crate::xdig::C[2].fetch_add(at.elapsed().as_nanos() as u64, Relaxed);
                        }
                        crate::xdig::C[3].fetch_add(1, Relaxed);
                    }
""", "finish census")
    f.write_text(t)


PATCHES = {"affinity-census": p_affinity_census}


def main() -> None:
    if len(sys.argv) < 3:
        sys.exit(__doc__)
    pin, dest = sys.argv[1], pathlib.Path(sys.argv[2])
    patches = sys.argv[3:]
    if dest.exists():
        sys.exit(f"stage: {dest} exists")
    dest.mkdir(parents=True)
    root = subprocess.check_output(
        ["git", "-C", str(HERE), "rev-parse", "--show-toplevel"], text=True
    ).strip()
    archive = subprocess.run(
        ["git", "-C", root, "archive", pin, "Cargo.toml", "Cargo.lock", "src", "examples",
         "tests", "benches"],
        check=True, capture_output=True,
    ).stdout
    subprocess.run(["tar", "-x", "-C", str(dest)], input=archive, check=True)

    contig = dest / "src/placed/contiguous.rs"
    contig.write_text(sub(contig.read_text(), "pub(crate) mod budget;", "pub mod budget;", "budget"))
    budget = dest / "src/placed/contiguous/budget.rs"
    budget.write_text(sub(budget.read_text(), "    Some((dst, shape.workers))\n}\n",
                          "    Some((dst, shape.workers))\n}\n" + DTWC_BUDGET_FN, "dtwc_decode"))
    lib = dest / "src/lib.rs"
    lib.write_text(sub(lib.read_text(), "pub mod bits;\n", XDIG_MOD + "pub mod bits;\n", "xdig mod"))

    prog = dest / "src/open/out_tail_tour/program.rs"
    pt = prog.read_text()
    pt = sub(pt, "    long: Vec<u8>,\n}\n", "    long: Vec<u8>,\n    key: u64,\n}\n", "key field")
    pt = sub(pt, CAPTURE_OLD, CAPTURE_NEW, "capture hook")
    pt = sub(pt, FINISH_OLD, FINISH_NEW, "finish hook")
    pt = sub(pt, SPELL_ANCHOR, SPELL_ONLY, "spell_only")
    prog.write_text(pt)

    for name in patches:
        if name not in PATCHES:
            sys.exit(f"unknown patch {name}")
        PATCHES[name](dest)

    (dest / "examples/xdig.rs").write_text((HERE / "xdig.rs").read_text())
    print(f"staged pin={pin[:12]} patches={patches} -> {dest}")


if __name__ == "__main__":
    main()
