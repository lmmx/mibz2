"""NX overlap probe (research only): can Huffman-shaped work hide inside the spelling loop?

Usage: python3 -B stage_nx.py ORACLE_TREE DEST
ORACLE_TREE is the output of stage.py. Adds a synthetic Huffman-shaped decode chain (`jr::Syn`:
one 4 KiB u32 LUT lookup a step on a 64-bit MSB-first bit buffer, a 4-byte symbol store, an
unconditional branch-free refill every 4 steps, i.e. the shipped `decode_run` fast path) sized
per block at the block's real lookup count (symbols / 2.08, the shipped census). Arms:
- S: the chain runs after the block's spelling (`Program::emit`), standalone;
- I: the same number of steps is threaded through `spell`'s 16-code groups (a fixed number of
  4-step batches a group, remainder after).
The output is untouched (the chain writes a private ring), so every round stays exact.
(S - none) prices the work; (S - I) is the overlap any cross-stage interleave (NX) could win.
"""
import shutil
import sys
from pathlib import Path

SYN = r'''
    static NX: AtomicU32 = AtomicU32::new(0);
    pub fn nx_set(arm: &str) {
        let mut f = 0;
        if arm.contains('S') { f = 1; }
        if arm.contains('I') { f = 2; }
        NX.store(f, Relaxed);
    }
    #[inline(always)]
    pub fn nx_mode() -> u32 { NX.load(Relaxed) }
    pub static SINK: AtomicU64 = AtomicU64::new(0);
    pub struct SynTables { pub lut: [u32; 1024], pub data: Vec<u8> }
    pub fn syn_tables() -> &'static SynTables {
        static T: OnceLock<SynTables> = OnceLock::new();
        T.get_or_init(|| {
            let mut x = 0x9E37_79B9_7F4A_7C15u64;
            let mut next = || { x ^= x << 13; x ^= x >> 7; x ^= x << 17; x };
            let mut lut = [0u32; 1024];
            for (i, e) in lut.iter_mut().enumerate() {
                // 1..3 symbols, 4..11 bits (mean ~2 symbols in ~7.5 bits, as the census)
                let cnt = 1 + (i % 3) as u32;
                let len = 4 + ((i >> 7) & 7) as u32;
                let syms = (next() as u32) & 0x00ff_ffff;
                *e = (cnt << 30) | (syms << 6) | len;
            }
            let data = (0..(1 << 16) + 64).map(|_| next() as u8).collect();
            SynTables { lut, data }
        })
    }
    pub struct Syn {
        buf: u64,
        live: u32,
        pos: usize,
        ck: usize,
        lut: *const u32,
        data: *const u8,
        out: *mut u8,
    }
    thread_local! {
        static RING: *mut u8 = Box::leak(vec![0u8; 65536 + 8].into_boxed_slice()).as_mut_ptr();
    }
    impl Syn {
        pub fn new() -> Syn {
            let t = syn_tables();
            let out = RING.with(|r| *r);
            let mut s = Syn { buf: 0, live: 0, pos: 0, ck: 0, lut: t.lut.as_ptr(), data: t.data.as_ptr(), out };
            s.refill();
            s
        }
        // SAFETY (research probe): pos <= DATA + 8 < data.len(); lut index < 1024; ring
        // index <= 65535 + 4 < 65544
        #[inline(always)]
        fn refill(&mut self) {
            let v = unsafe { (self.data.add(self.pos) as *const u64).read_unaligned() }.swap_bytes();
            self.buf |= v >> self.live;
            self.pos += ((63 - self.live) >> 3) as usize;
            self.live |= 56;
            if self.pos > DATA { self.pos = 0; }
        }
        #[inline(always)]
        fn step(&mut self) {
            let e = unsafe { *self.lut.add((self.buf >> 54) as usize) };
            let len = e & 15;
            self.buf <<= len;
            self.live -= len;
            unsafe { (self.out.add(self.ck & 0xffff) as *mut u32).write_unaligned(e >> 6) };
            self.ck += (e >> 30) as usize;
        }
        /// four lookups, then the refill (as the shipped multi-symbol batch)
        #[inline(always)]
        pub fn batch(&mut self) {
            self.step(); self.step(); self.step(); self.step();
            self.refill();
        }
        pub fn done(&self) {
            SINK.fetch_add(self.buf ^ self.ck as u64, Relaxed);
        }
    }
    const DATA: usize = 1 << 16;
'''

PATCHES = [
    ("src/lib.rs", "    pub fn start_recording() {", SYN + "    pub fn start_recording() {"),
    ("src/placed/contiguous.rs",
     "struct Buffer {\n",
     "struct Buffer {\n    nsyms: usize,\n"),
    ("src/placed/contiguous.rs",
     "        let ptr = b.orig_ptr;\n",
     "        let ptr = b.orig_ptr;\n        buf.nsyms = b.syms.bytes.len();\n"),
    ("src/placed/contiguous.rs",
     "                return prog.finish(&self.pre, dst, k);",
     "                return prog.finish_nx(&self.pre, dst, k, self.nsyms);"),
    ("src/open/out_tail_tour/program.rs",
     "    pub(crate) fn finish(&self, scratch: &[u8], dst: &mut [u8], kernels: Kernels) -> Option<u32> {",
     r'''    pub(crate) fn finish_nx(&self, scratch: &[u8], dst: &mut [u8], k: Kernels, nsyms: usize) -> Option<u32> {
        let mode = crate::jr::nx_mode();
        if mode == 0 {
            return self.finish(scratch, dst, k);
        }
        if self.len != dst.len() {
            return None;
        }
        // the block's lookups (symbols / 2.08) in 4-step batches
        let batches = nsyms * 100 / 208 / 4;
        let mut syn = crate::jr::Syn::new();
        let r = if mode == 1 {
            let r = self.emit(scratch, dst, k);
            for _ in 0..batches {
                syn.batch();
            }
            r
        } else {
            // codes (16 a group) in this block's pages, for a fixed batch count a group
            let mut words = 0usize;
            for &(first, last, count) in &self.segments {
                let mut p = first;
                loop {
                    words += if p == last { count as usize } else { PAGE_CODES };
                    if p == last { break; }
                    p = self.arena.next_page[usize::from(p)];
                }
            }
            let groups = (words / 16).max(1);
            let per = (batches + groups / 2) / groups;
            let mut left = batches;
            let r = self.emit_nx(scratch, dst, k, &mut syn, per, &mut left);
            for _ in 0..left {
                syn.batch();
            }
            r
        };
        syn.done();
        r
    }

    #[inline(never)]
    fn emit_nx(&self, scratch: &[u8], dst: &mut [u8], k: Kernels, syn: &mut crate::jr::Syn, per: usize, left: &mut usize) -> Option<u32> {
        let mut d = 0;
        let mut at = 0;
        let mut sum = !0;
        for &(first, last, count) in &self.segments {
            let mut p = first;
            loop {
                let words = if p == last {
                    count as usize
                } else {
                    PAGE_CODES
                };
                let start = page_start(scratch.len(), p, U16_PAGE_BYTES);
                let raw = scratch.get(start..start + words * 2)?;
                d += self.spell_nx(raw, dst.get_mut(d..)?, syn, per, left)?;
                if d - at >= TILE {
                    sum = crc::update_with(sum, &dst[at..d], k);
                    at = d;
                }
                if p == last {
                    break;
                }
                p = self.arena.next_page[usize::from(p)];
            }
        }
        sum = crc::update_with(sum, &dst[at..d], k);
        (d == self.len).then_some(!sum)
    }

    #[inline(never)]
    fn spell_nx(&self, page: &[u8], dst: &mut [u8], syn: &mut crate::jr::Syn, per: usize, left: &mut usize) -> Option<usize> {
        let mut low = [0u8; 32];
        let mut d = 0usize;
        let mut pos = 0usize;
        'groups: while pos + 32 <= page.len() && d + 16 * INLINE <= dst.len() {
            if *left >= per {
                *left -= per;
                for _ in 0..per {
                    syn.batch();
                }
            }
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
                dst[d..d + INLINE].copy_from_slice(&low[prev..prev + INLINE]);
                d += i - prev;
                let w = usize::from(codes[i]);
                let len = self.widths[w];
                if len == LONG {
                    let bytes = long_word(&self.slots[w], &self.long);
                    dst.get_mut(d..d + bytes.len())?.copy_from_slice(bytes);
                    d += bytes.len();
                    if d + (15 - i) * INLINE > dst.len() {
                        pos += 2 * (i + 1);
                        break 'groups;
                    }
                } else {
                    dst[d..d + INLINE].copy_from_slice(&self.slots[w]);
                    d += usize::from(len);
                }
                prev = i + 1;
                mask &= mask - 1;
            }
            if prev < 16 {
                dst[d..d + INLINE].copy_from_slice(&low[prev..prev + INLINE]);
                d += 16 - prev;
            }
            pos += 32;
        }
        for pair in page[pos..].chunks_exact(2) {
            let w = usize::from(u16::from_le_bytes([pair[0], pair[1]]));
            let len = self.widths[w];
            let bytes = if len == LONG {
                long_word(&self.slots[w], &self.long)
            } else {
                &self.slots[w][..usize::from(len)]
            };
            dst.get_mut(d..d + bytes.len())?.copy_from_slice(bytes);
            d += bytes.len();
        }
        Some(d)
    }

    pub(crate) fn finish(&self, scratch: &[u8], dst: &mut [u8], kernels: Kernels) -> Option<u32> {'''),
]


def main():
    src, dest = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve()
    if dest.exists():
        shutil.rmtree(dest)
    shutil.copytree(src, dest)
    for rel, old, new in PATCHES:
        p = dest / rel
        t = p.read_text()
        if t.count(old) != 1:
            raise SystemExit(f"{rel}: expected 1 match, found {t.count(old)}: {old[:60]!r}")
        p.write_text(t.replace(old, new, 1))
    lib = dest / "src/lib.rs"
    t = lib.read_text()
    t = t.replace('pub const NAMES: [&str; 3] = ["candidates", "huff", "front"];',
                  'pub const NAMES: [&str; 4] = ["candidates", "huff", "front", "finish"];')
    t = t.replace("[AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];",
                  "[AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];")
    lib.write_text(t)
    c = dest / "src/placed/contiguous.rs"
    t = c.read_text()
    t = t.replace("                return prog.finish_nx(&self.pre, dst, k, self.nsyms);",
                  "                let _sp = crate::jr::start(3);\n                let r = prog.finish_nx(&self.pre, dst, k, self.nsyms);\n                _sp.stop();\n                return r;")
    c.write_text(t)
    d = dest / "examples/jr.rs"
    t = d.read_text()
    t = t.replace("    let blocks = mibz2::jr::freeze(&arm);",
                  "    let blocks = mibz2::jr::freeze(&arm);\n    mibz2::jr::nx_set(&arm);")
    d.write_text(t)
    print(f"staged at {dest}")


if __name__ == "__main__":
    main()
