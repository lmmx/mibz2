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
  8  OL M1's finish, capture side free: stashed non-LONG spans + real LONG copies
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
    pub(crate) type Spans = Arc<(Vec<u8>, Vec<(u32, u32)>)>;
    pub(crate) fn spans() -> &'static Mutex<HashMap<u64, Spans>> {
        static S: OnceLock<Mutex<HashMap<u64, Spans>>> = OnceLock::new();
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
        if xmode == 8 {
            // OL: M1's finish with its capture side free: pre-spelled non-LONG spans (stashed)
            // interleaved with real LONG copies from this program's dictionary, tile CRC hot
            let got = crate::xdig::spans().lock().unwrap().get(&self.key).cloned();
            if let Some(sp) = got {
                let (bytes, list) = (&sp.0, &sp.1);
                let (mut d, mut b, mut at, mut sum) = (0usize, 0usize, 0usize, !0u32);
                for &(span, code) in list.iter() {
                    let span = span as usize;
                    dst.get_mut(d..d + span)?.copy_from_slice(bytes.get(b..b + span)?);
                    d += span;
                    b += span;
                    if code != u32::MAX {
                        let w = code as usize;
                        let word = long_word(&self.slots[w], &self.long);
                        dst.get_mut(d..d + word.len())?.copy_from_slice(word);
                        d += word.len();
                    }
                    if d - at >= TILE {
                        sum = crc::update_with(sum, &dst[at..d], kernels);
                        at = d;
                    }
                }
                sum = crc::update_with(sum, &dst[at..d], kernels);
                return (d == self.len).then_some(!sum);
            }
            crate::xdig::MISSES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        let r = self.emit(scratch, dst, kernels);
        if xmode == 1 {
            // span form: bytes of every non-LONG code in order, and (span length, LONG code)
            let mut bytes = Vec::new();
            let mut list = Vec::new();
            let mut span = 0u32;
            for &(first, last, count) in &self.segments {
                let mut p = first;
                loop {
                    let words = if p == last { count as usize } else { PAGE_CODES };
                    let start = page_start(scratch.len(), p, U16_PAGE_BYTES);
                    for pair in scratch[start..start + words * 2].chunks_exact(2) {
                        let w = usize::from(u16::from_le_bytes([pair[0], pair[1]]));
                        let len = self.widths[w];
                        if len == LONG {
                            list.push((span, w as u32));
                            span = 0;
                        } else {
                            bytes.extend_from_slice(&self.slots[w][..usize::from(len)]);
                            span += u32::from(len);
                        }
                    }
                    if p == last {
                        break;
                    }
                    p = self.arena.next_page[usize::from(p)];
                }
            }
            list.push((span, u32::MAX));
            crate::xdig::spans().lock().unwrap().insert(self.key, std::sync::Arc::new((bytes, list)));
        }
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


M1_FIELDS_OLD = "    long: Vec<u8>,\n    key: u64,\n}\n"
M1_FIELDS_NEW = """    long: Vec<u8>,
    key: u64,
    /// m1post: pre-spelled bytes of every non-LONG code, in output order
    pre_bytes: Vec<u8>,
    /// m1post: (non-LONG bytes before this LONG, LONG code); a final (span, u32::MAX)
    pre_list: Vec<(u32, u32)>,
    pre_ok: bool,
}
"""
M1_CAPTURE_OLD = "        self.len = end;\n"
M1_CAPTURE_NEW = """        self.len = end;
        self.pre_ok = self.prespell(scratch).is_some();
"""
M1_FINISH_OLD = "        let r = self.emit(scratch, dst, kernels);\n        if xmode == 1 {\n            // span form"
M1_FINISH_NEW = """        if xmode == 0 && self.pre_ok {
            crate::xdig::C[4].fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            return self.emit_spans(dst, kernels);
        }
        let r = self.emit(scratch, dst, kernels);
        if xmode == 1 {
            // span form"""
M1_METHODS = r"""
    /// m1post: while the u16 tape is still hot in the planner, spell every non-LONG code into
    /// `pre_bytes` (the speller's own 16-byte stores) and list the LONG codes with the
    /// non-LONG byte count before each. `None` keeps the tape path (the tape is untouched).
    fn prespell(&mut self, scratch: &[u8]) -> Option<()> {
        let cap = self.len + 64;
        if self.pre_bytes.len() < cap {
            self.pre_bytes.resize(cap, 0);
        }
        self.pre_list.clear();
        let mut d = 0usize;
        let mut span_at = 0usize;
        let mut low = [0u8; 32];
        for si in 0..self.segments.len() {
            let (first, last, count) = self.segments[si];
            let mut p = first;
            loop {
                let words = if p == last { count as usize } else { PAGE_CODES };
                let start = page_start(scratch.len(), p, U16_PAGE_BYTES);
                let page = scratch.get(start..start + words * 2)?;
                let pre = &mut self.pre_bytes[..];
                let mut pos = 0usize;
                while pos + 32 <= page.len() && d + 16 * INLINE <= pre.len() {
                    let raw: &[u8; 32] = page[pos..pos + 32].try_into().unwrap();
                    let mut codes = [0u16; 16];
                    for q in 0..4 {
                        let v = u64::from_le_bytes(raw[q * 8..q * 8 + 8].try_into().unwrap());
                        codes[q * 4] = v as u16;
                        codes[q * 4 + 1] = (v >> 16) as u16;
                        codes[q * 4 + 2] = (v >> 32) as u16;
                        codes[q * 4 + 3] = (v >> 48) as u16;
                    }
                    let mut mask = 0u32;
                    for i in 0..16 {
                        low[i] = codes[i] as u8;
                        mask |= u32::from(codes[i] >= 256) << i;
                    }
                    let mut prev = 0;
                    while mask != 0 {
                        let i = mask.trailing_zeros() as usize;
                        pre[d..d + INLINE].copy_from_slice(&low[prev..prev + INLINE]);
                        d += i - prev;
                        let w = usize::from(codes[i]);
                        let len = *self.widths.get(w)?;
                        if len == LONG {
                            self.pre_list.push(((d - span_at) as u32, w as u32));
                            span_at = d;
                        } else {
                            pre[d..d + INLINE].copy_from_slice(self.slots.get(w)?);
                            d += usize::from(len);
                        }
                        prev = i + 1;
                        mask &= mask - 1;
                    }
                    if prev < 16 {
                        pre[d..d + INLINE].copy_from_slice(&low[prev..prev + INLINE]);
                        d += 16 - prev;
                    }
                    pos += 32;
                }
                for pair in page[pos..].chunks_exact(2) {
                    let w = usize::from(u16::from_le_bytes([pair[0], pair[1]]));
                    let len = *self.widths.get(w)?;
                    if len == LONG {
                        self.pre_list.push(((d - span_at) as u32, w as u32));
                        span_at = d;
                    } else {
                        let l = usize::from(len);
                        pre.get_mut(d..d + l)?.copy_from_slice(&self.slots.get(w)?[..l]);
                        d += l;
                    }
                }
                if p == last {
                    break;
                }
                p = *self.arena.next_page.get(usize::from(p))?;
            }
        }
        self.pre_list.push(((d - span_at) as u32, u32::MAX));
        Some(())
    }

    /// m1post finish: copy each pre-spelled span, then its LONG word; fold the tile CRC hot.
    #[inline(never)]
    fn emit_spans(&self, dst: &mut [u8], k: Kernels) -> Option<u32> {
        let (mut d, mut b, mut at, mut sum) = (0usize, 0usize, 0usize, !0u32);
        for &(span, code) in &self.pre_list {
            let span = span as usize;
            dst.get_mut(d..d + span)?.copy_from_slice(self.pre_bytes.get(b..b + span)?);
            d += span;
            b += span;
            if code != u32::MAX {
                let w = code as usize;
                let word = long_word(self.slots.get(w)?, &self.long);
                dst.get_mut(d..d + word.len())?.copy_from_slice(word);
                d += word.len();
            }
            if d - at >= TILE {
                sum = crc::update_with(sum, &dst[at..d], k);
                at = d;
            }
        }
        sum = crc::update_with(sum, &dst[at..d], k);
        (d == self.len).then_some(!sum)
    }

"""


def p_m1post(dest):
    f = dest / "src/open/out_tail_tour/program.rs"
    t = f.read_text()
    t = sub(t, M1_FIELDS_OLD, M1_FIELDS_NEW, "m1 fields")
    t = sub(t, M1_CAPTURE_OLD, M1_CAPTURE_NEW, "m1 capture")
    t = sub(t, M1_FINISH_OLD, M1_FINISH_NEW, "m1 finish")
    t = sub(t, SPELL_ANCHOR, M1_METHODS + SPELL_ANCHOR, "m1 methods")
    f.write_text(t)


def p_diag(dest):
    """Thread-local wall timers (diagnostic builds only): C[5] capture-side prespell ns,
    C[6] Program::finish ns, C[7] Program::capture ns."""
    f = dest / "src/open/out_tail_tour/program.rs"
    t = f.read_text()
    if "self.pre_ok = self.prespell(scratch).is_some();" in t:
        t = sub(t, "        self.pre_ok = self.prespell(scratch).is_some();\n",
                "        let t5 = std::time::Instant::now();\n        self.pre_ok = self.prespell(scratch).is_some();\n        crate::xdig::C[5].fetch_add(t5.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);\n", "diag prespell")
    t = sub(t, "        let (codes, spelled) = (o.lens.len(), o.spelling.len());\n",
            "        let t7 = std::time::Instant::now();\n        let (codes, spelled) = (o.lens.len(), o.spelling.len());\n", "diag capture start")
    t = sub(t, "        self.len = end;\n", "        self.len = end;\n        crate::xdig::C[7].fetch_add(t7.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);\n", "diag capture end")
    t = sub(t, "    pub(crate) fn finish(&self, scratch: &[u8], dst: &mut [u8], kernels: Kernels) -> Option<u32> {\n",
            "    pub(crate) fn finish(&self, scratch: &[u8], dst: &mut [u8], kernels: Kernels) -> Option<u32> {\n        let t6 = std::time::Instant::now();\n        let r = self.finish_inner(scratch, dst, kernels);\n        crate::xdig::C[6].fetch_add(t6.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);\n        r\n    }\n\n    fn finish_inner(&self, scratch: &[u8], dst: &mut [u8], kernels: Kernels) -> Option<u32> {\n", "diag finish")
    f.write_text(t)


def p_m1chase(dest):
    sys.path.insert(0, str(HERE))
    import m1chase as mc
    ott = dest / "src/open/out_tail_tour.rs"
    t = ott.read_text()
    t = sub(t, "\n#[inline(always)]\nfn trace_cycle(", mc.CHASE + "\n#[inline(always)]\nfn trace_cycle(", "m1chase chase")
    ott.write_text(t)
    f = dest / "src/open/out_tail_tour/program.rs"
    t = f.read_text()
    t = sub(t, mc.PROG_FIELDS_OLD, mc.PROG_FIELDS_NEW, "m1chase fields")
    t = sub(t, mc.CAPTURE_OLD, mc.CAPTURE_NEW, "m1chase capture")
    t = sub(t, mc.FINISH_OLD, mc.FINISH_NEW, "m1chase finish")
    t = sub(t, SPELL_ANCHOR, mc.EMIT_PRE + SPELL_ANCHOR, "m1chase emit_pre")
    t = sub(t, "use super::{page_start, Arena, INLINE, LONG, N, NONE_PAGE, PAGE_CODES, U16_PAGE_BYTES};",
            "use super::{page_start, Arena, INLINE, LONG, N, NONE_PAGE, PAGE_CODES, U16_PAGE_BYTES};\n#[allow(unused_imports)]\nuse super::Pre;", "m1chase import")
    f.write_text(t)


PATCHES = {"affinity-census": p_affinity_census, "m1post": p_m1post, "diag": p_diag, "m1chase": p_m1chase}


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
