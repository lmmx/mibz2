"""usage: make.py : a copy of the marked decoder (`target/cfe-shipped/head`) whose Huffman stage builds its tables with
`src/fast.rs`, in `target/cfe-tables/inplace`; and `digest`, `made` and `stage` as examples of both copies."""
import pathlib
import re
import shutil

here = pathlib.Path(__file__).resolve().parent
target = here / "../../../../../target"
old, new = target / "cfe-shipped/head", target / "cfe-tables/inplace"
shutil.rmtree(new, ignore_errors=True)
shutil.copytree(old, new)
base = target / "cfe-tables/head"
shutil.rmtree(base, ignore_errors=True)
shutil.copytree(old, base)
for d in (new, base):
    shutil.copy(here / "digest.rs", d / "examples/digest.rs")
    shutil.copy(here / "../../kern/src/bin/stage.rs", d / "examples/stage.rs")
    (d / "examples/made").mkdir()
    shutil.copy(here / "made.rs", d / "examples/made/main.rs")
    shutil.copy(here / "../src/sets.rs", d / "examples/made/sets.rs")

# the builder as a module of the decoder
m = new / "src/tables"
m.mkdir()
(m / "fast.rs").write_text((here / "../src/fast.rs").read_text().replace("use crate::{", "use super::{"))
s = (here / "../src/lib.rs").read_text()
s = s[: s.index("pub trait Builder {")]
for x in ('#[cfg(feature = "guard")]\npub mod memcheck;\n', "pub mod sets;\n", "pub mod slow;\n"):
    assert s.count(x) == 1, x
    s = s.replace(x, "")
(m / "mod.rs").write_text(s.replace("//! A block's", "#![allow(dead_code)]\n//! A block's", 1))


def edit(name, changes):
    p = new / "src" / name
    t = p.read_text()
    for a, b in changes:
        assert t.count(a) >= 1, (name, a)
        t = t.replace(a, b)
    p.write_text(t)


edit("lib.rs", [("mod huff;", "mod huff;\nmod tables;")])
edit("huff.rs", [
    ("#![forbid(unsafe_code)]\n", ""),
    ("const MAX_CODE_LEN: usize = 23;", "const MAX_CODE_LEN: usize = 24;"),
    ("pub(crate) struct Huff {\n    pub(crate) lut: [u32; LUT_LEN],\n", "#[repr(C, align(64))]\npub(crate) struct Huff {\n    pub(crate) lut: [u32; LUT_LEN],\n    over: [u32; crate::tables::BLOCK],\n"),
    ("sub_lut: [u16; SUB_CAP],", "sub_lut: [u16; SUB_CAP + crate::tables::SPARE],"),
    ("perm: [u16; MAX_ALPHA],", "perm: [u16; 272],"),
    ("            sub_lut: [0; SUB_CAP],", "            over: [0; crate::tables::BLOCK],\n            sub_lut: [0; SUB_CAP + crate::tables::SPARE],"),
    ("perm: [0; MAX_ALPHA],", "perm: [0; 272],"),
    ("            && self.sub_lut == o.sub_lut\n", "            && self.sub_lut[..self.reach()] == o.sub_lut[..self.reach()]\n"),
    ("            && self.perm == o.perm\n", "            && self.perm[..self.alpha as usize] == o.perm[..self.alpha as usize]\n"),
    ("            && self.sym_len == o.sym_len\n", "            && self.sym_len[..(self.alpha as usize).min(256)] == o.sym_len[..(self.alpha as usize).min(256)]\n"),
    ("    pub(crate) fn build_into(&mut self,", '''    /// The cells that a root entry leads to
    #[cfg(test)]
    fn reach(&self) -> usize {
        self.lut.iter().filter(|e| *e >> 27 == 1).map(|e| (e & 0xffff) as usize + (1 << (e >> 16 & 15))).max().unwrap_or(0)
    }

    /// `build_into` from padded lengths. (The shipped builder is left for processors without the features only: `parts` takes every
    /// set of lengths of 1 to 20, and the header's reader lets no other through.)
    #[inline(always)]
    pub(crate) fn build_padded(&mut self, m: &mut Option<crate::tables::fast::Maker>, lens: &crate::tables::Lens, alpha: usize, build_pairs: bool, build_triples: bool) {
        if let Some(m) = m.as_mut().filter(|_| alpha >= 3) {
            let all: *mut Huff = self;
            // SAFETY: `over` and the longer arrays are the room that `Parts` asks for, and `all` reaches the whole table
            let made = unsafe {
                let p = crate::tables::fast::Parts {
                    root: all.cast(),
                    sub: (&raw mut (*all).sub_lut).cast(),
                    lens: (&raw mut (*all).sym_len).cast(),
                    limit: (&raw mut (*all).limit).cast(),
                    base: (&raw mut (*all).base).cast(),
                    perm: (&raw mut (*all).perm).cast(),
                };
                m.parts::<crate::tables::Wide>(p, lens, alpha, build_pairs, build_triples)
            };
            let x = made.expect("lengths of 1 to 20");
            self.min_len = x.min;
            self.alpha = alpha as i32;
            self.eob = (alpha - 1) as u16;
            self.multi = build_pairs && 2 * x.min <= LUT_BITS;
            return;
        }
        self.build_shipped(&lens.0[..alpha], build_pairs, build_triples);
    }

    /// (for the tests, which bring plain slices)
    #[allow(dead_code)]
    pub(crate) fn build_into(&mut self, lens: &[u8], build_pairs: bool, build_triples: bool) {
        let mut l = crate::tables::Lens([0xee; 288]);
        l.0[..lens.len()].copy_from_slice(lens);
        self.build_padded(&mut crate::tables::fast::Maker::new(), &l, lens.len(), build_pairs, build_triples);
    }

    pub(crate) fn build_shipped(&mut self,'''),
])
edit("block.rs", [
    ("    patches: Box<Patches>,\n}", "    patches: Box<Patches>,\n    maker: Option<crate::tables::fast::Maker>,\n}"),
    ("            patches: Box::default(),\n        }", "            patches: Box::default(),\n            maker: crate::tables::fast::Maker::new(),\n        }"),
    ("    let mut lens = [0u8; MAX_ALPHA];\n    for g in 0..n_groups {\n        if let Err(k) = read_lengths(&mut r, data, &mut lens[..alpha]) {", "    let mut lens = crate::tables::Lens::default();\n    for g in 0..n_groups {\n        if let Err(k) = read_lengths(&mut r, data, &mut lens.0[..alpha]) {"),
    ("            scratch.tables[g].build_into(&lens[..alpha], build_pairs, build_triples);", "            scratch.tables[g].build_padded(&mut scratch.maker, &lens, alpha, build_pairs, build_triples);"),
    # Inlined in the whole block reader, the selectors' loop keeps its bits in a register or on the stack by chance: 6,000 cycles a block
    # between two builds that differ elsewhere. As a function of its own it depends less on what stands beside it.
    ("#[inline(always)]\nfn read_selectors(", "#[inline(never)]\nfn read_selectors("),
])
c = new / "Cargo.toml"
print(re.search(r'^version = .*$', c.read_text(), re.M)[0], "->", new.resolve().relative_to(target.resolve()))
