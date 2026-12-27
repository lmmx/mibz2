#!/usr/bin/env python3
"""The decoder with the joined front end: the lean Huffman lanes, their tables and the dense front in `placed::contiguous`.

usage: make.py [TO] [--lanes 1|2] [--on PATCH] [--marks] [--probe]    writes the source tree TO (target/cfe-join/src-j)
       make.py --patches                                     writes patches/{j,j1}.patch and patches/digests.json
       make.py --stock TO [--marks]                          the base alone, for comparisons

--lanes 1  arm J1: one lane, no blocks paired
--on       applies another arm's patch to the base first (b2v9.patch, lb64.patch)
--probe    with `--cfg join_census`: every block's front is also made by the shipped one, and all that the constructor may read compared
--kernels  another directory with kern/, lanes/ and tables/, to try a change to them
--marks    marks at the stage boundaries for the tracer, those of `../shipped/make.py`, and `examples/joined.rs`

The kernels are read from `../kern/src/dense.rs`, `../lanes/src` and `../tables` when this runs; every place edited in them and in
the decoder must be found, or this stops. The base is commit BASE from git, not what is checked out.
"""
import argparse
import hashlib
import json
import os
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
# where the kernels are (--kernels)
FROM = HERE.parent
ROOT = HERE.parents[3]
BASE = "29ce1ebc829a26a770188988df7dc0b1af9ec30c"
STOCK = "c5e194c234dcd6c8fc5bcd3bb8795e424551d97367f2bc86e0c193a7fafbeb7d"
SOURCES = ["Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "README.md", "src", "examples", "tests", "benches"]
KERNELS = ["kern/src/dense.rs", "lanes/src/head.rs", "lanes/src/lanes.rs", "lanes/src/lanes.s", "lanes/src/tree.rs",
           "tables/src/lib.rs", "tables/src/fast.rs", "tables/with-lanes/src/lib.rs"]
GLUE = ["claim.rs", "joined.rs", "joined/front.rs", "joined/made.rs", "joined/tests.rs"]


def identity(tree):
    """As `identity` of the constructor comparison's `i9/arms.py`."""
    h = hashlib.sha256()
    for path in sorted(p for name in SOURCES for p in [tree / name, *(tree / name).rglob("*")] if p.is_file()):
        h.update(path.relative_to(tree).as_posix().encode() + b"\0" + hashlib.sha256(path.read_bytes()).digest())
    return h.hexdigest()


def kernel_digests():
    return {k: hashlib.sha256((FROM / k).read_bytes()).hexdigest() for k in KERNELS}


def apply(patch, tree):
    # (inside another repository's tree `git apply` does nothing and says nothing)
    subprocess.run(["git", "apply", "--whitespace=nowarn", str(pathlib.Path(patch).resolve())], cwd=tree, check=True,
                   env={**os.environ, "GIT_CEILING_DIRECTORIES": str(tree.parent)})


def base(tree):
    tree.mkdir(parents=True)
    tar = subprocess.run(["git", "-C", str(ROOT), "archive", BASE, "--", *SOURCES], check=True, stdout=subprocess.PIPE).stdout
    subprocess.run(["tar", "-x", "-C", str(tree)], input=tar, check=True)
    assert identity(tree) == STOCK, "the base is not the registered one"


class Text:
    """A file's text, each edit of which must find its place."""

    def __init__(self, name, text):
        self.name, self.s = name, text

    def put(self, old, new, n=1):
        assert self.s.count(old) == n, f"{self.name}: {self.s.count(old)} places, not {n}, for: {old!r}"
        self.s = self.s.replace(old, new)
        return self

    def sub(self, pattern, new, least=1):
        self.s, n = re.subn(pattern, new, self.s, flags=re.M)
        assert n >= least, f"{self.name}: {n} places for {pattern!r}"
        return self

    def cut(self, start, end, new=""):
        """From `start` up to `end`, which stays; to the file's end if `end` is None."""
        assert self.s.count(start) == 1, f"{self.name}: {self.s.count(start)} places for {start!r}"
        i = self.s.index(start)
        j = len(self.s) if end is None else self.s.index(end, i)
        self.s = self.s[:i] + new + self.s[j:]
        return self


def old_rust(t):
    """What Rust 1.80, the crate's oldest, does not have yet: the same in its words."""
    t.sub(r"&raw mut \(\*(\w+)\)\.(\w+)", r"std::ptr::addr_of_mut!((*\1).\2)", 0)
    t.sub(r"\.expose_provenance\(\)", " as usize", 0)
    t.sub(r"\.addr\(\)", " as usize", 0)
    # features on a safe function (1.86): the callers have them, and say so
    t.sub(r"(#\[target_feature\([^)]*\)\]\n(?:#\[[^\n]*\]\n)*(?:pub(?:\([^)]*\))? )?)fn ", r"\1unsafe fn ", 0)
    for word in ("&raw", "_provenance", "as_chunks", "repeat_n", "select_unpredictable", "new_zeroed", "is_none_or", "naked"):
        assert word not in t.s, f"{t.name}: {word} is newer than Rust 1.80"
    assert not re.search(r'unsafe extern "\w+" \{', t.s), f"{t.name}: an unsafe block of foreign functions is newer than Rust 1.80"
    return t


def kernel(path):
    return Text(path, (FROM / path).read_text())


def tables(joined, marks):
    t = kernel("tables/src/lib.rs")
    t.cut("//! A block's Huffman tables", "/// Entries of a root table", '''//! How a lane's Huffman table looks to the builder (`fast`).

''')
    t.cut("/// The layout of `src/huff.rs`", "/// The layout of `../lanes/src/tree.rs`")
    t.cut("/// Room between the fields that a check fills", None)
    t.put("/// The layout of `../lanes/src/tree.rs` (`with-lanes` tells whether it still is): as `Lean`, but `w`, in the upper half of an exceptional\n/// entry, is counted from",
          "/// The layout of `tree`, which says it too. Byte 0 = bits used | symbols << 6, bytes 1 to 3 the symbols from the first up. An exceptional\n/// entry has byte 0 = 0, byte 1 = 64 - d for the next `d` bits, and `w`, in its upper half, is counted from")
    t.cut("/// So a layout cannot be made in safe code:", "pub unsafe trait Layout")
    t.put("/// `FIRST_CELL`. (What is about constants alone is asserted where a builder is compiled.)\n///\n", "/// `FIRST_CELL`. (What is about constants alone is asserted where a builder is compiled.)\n")
    t.cut("    /// The entry of a symbol `s` below 256 with a code of `l` bits:", "    /// How far above its place in a cell")
    t.put("ordinary symbols is the sum of `literal(0, ..)`, `literal(1, ..)` and `literal(2, ..)`,\n/// with no carry between its fields.",
          "ordinary symbols is the sum of what each adds: its cell, the symbol `PLACE[k]` higher\n/// for the `k`th, and `HIGH`; with no carry between its fields.")
    (joined / "layout.rs").write_text(old_rust(t).s)

    t = kernel("tables/src/fast.rs")
    t.put("use crate::{Layout, Lens, Tab, BLOCK, FILL, GUARD, LONGEST, ROOT, SPARE};", "use super::layout::{Layout, Lens, BLOCK, LONGEST, ROOT, SPARE};")
    t.put("//! The builder: the root from a table of suffixes, that table's narrow levels from its widest (`README.md` has the idea;\n//! the invariants of the unsafe code are beside it).",
          "//! The builder of a Huffman table: the root from a table of suffixes, that table's narrow levels from its widest. (The invariants of\n//! the unsafe code are beside it.)")
    # the filled words between the fields, for a check that stays behind
    t.sub(r"^ +guard\d: \[u32; GUARD\],\n", "", 7)
    t.sub(r"^ +guard\d: \[FILL; GUARD\],\n", "", 7)
    t.put("own: [[u32; 304 + GUARD]; 3],", "own: [[u32; 304]; 3],")
    t.put("own: [std::array::from_fn(|i| if i < 304 { 0 } else { FILL }); 3],", "own: [[0; 304]; 3],")
    t.cut("    /// The table of `alpha` symbols (3 to 258, the last the end symbol)", "    /// The same to any place.")
    t.put("    /// The same to any place. `None`, and nothing written, if a length is outside 1 to 20.\n",
          "    /// The table of `alpha` symbols (3 to 258, the last the end symbol) with code lengths `lens`, with entries of up to two\n"
          "    /// symbols if `pairs` and up to three if `triples` too. Every set of lengths of 1 to 20 is taken, complete or not. `None`, and\n"
          "    /// nothing written, if a length is outside 1 to 20.\n")
    t.cut("    /// Whether nothing was written between the tables", "/// Cuts an over-subscribed set", "}\n\n")
    t.s = t.s.replace("    }\n\n}\n\n/// Cuts", "    }\n}\n\n/// Cuts")
    t.put("    /// the shortest code\n    pub min: u32,\n    /// cells of long codes\n    pub cells: u32,\n", "")
    t.put("Some(Made { min, cells: used as u32, end })", "Some(Made { end })")
    assert "guard" not in t.s.lower() and "Tab" not in re.sub(r"[Tt]ables?|TABLES", "", t.s), "fast.rs: something of the checks is left"
    (joined / "fast.rs").write_text(old_rust(t).s)

    t = kernel("tables/with-lanes/src/lib.rs")
    t.cut("//! The fast builder as the lanes'", "use cfe_lanes", '''//! The fast builder (`fast`) as the lanes' `Build`, for their `Tree`. It takes every set of lengths that the trait allows,
//! over-subscribed ones too.
''')
    t.put("use cfe_lanes::tree::{", "use super::tree::{")
    t.put("use cfe_tables::{fast::Maker, fast::Parts, Lane, Layout, Lens, BLOCK, ROOT, SPARE};",
          "use super::fast::{Maker, Parts};\nuse super::layout::{Lane, Layout, Lens, BLOCK, ROOT, SPARE};")
    t.put("    const STRAIGHT: bool = true;\n", "")
    t.put("(`main.rs`\n// compares them with `Plain`'s)", "(`tests`\n// compares them with `Plain`'s)")
    (joined / "quick.rs").write_text(old_rust(t).s)


def lanes(joined, marks):
    for name in ("head.rs", "lanes.rs", "tree.rs", "lanes.s"):
        t = kernel("lanes/src/" + name)
        t.sub(r"\bcrate::(head|tree|lanes)::", r"super::\1::", 0)
        if name == "head.rs":
            t.put("use super::tree::{turn, Build,", "use super::tree::{Build,")
            t.put("            mibz2::cfe::mark(7);\n", "            crate::cfe::mark(7);\n" if marks else "")
            t.put("            mibz2::cfe::mark(1);\n", "            crate::cfe::mark(1);\n" if marks else "")
            # (the fast builder leaves the entries as the loops read them)
            t.put("            if !B::STRAIGHT {\n                turn(&mut tree.root);\n            }\n", "")
            t.put("/// What the lanes rely on, after `Some`:", "/// # Safety\n/// The processor has the features.\n///\n/// What the lanes rely on, after `Some`:")
            t.put("d.as_ptr().add(pos)", "d.as_ptr().add(pos)")
        if name == "tree.rs":
            t.put("//! One Huffman table as the lanes read it, and a plain builder written from the format's definition.\n//!\n//! The interface for a faster builder is `Build`:",
                  "//! One Huffman table as the lanes read it, and for the tests a plain builder written from the format's definition.\n//!\n//! The interface for a builder is `Build`:")
            t.cut("/// The byte order of a builder that is not `STRAIGHT`, and back", "impl Default for Tree {")
            t.cut("    /// Whether `build` leaves root entries as `Tree` says.", "    fn build(&mut self, lens")
            t.sub(r"`src/[^`]*` tests a builder by .*$", "`tests` compares a builder's output with the plain one's.")
            t.put("/// libbzip2's three arrays (", "#[cfg(test)]\n/// libbzip2's three arrays (")
            t.put("impl Canon {\n", "#[cfg(test)]\nimpl Canon {\n")
            t.put("/// The slow builder: each entry decoded on its own by `walk`\n", "/// The slow builder: each entry decoded on its own by `walk`\n#[cfg(test)]\n")
            t.put("// SAFETY: every entry is written, from `walk`;", "#[cfg(test)]\n// SAFETY: every entry is written, from `walk`;")
            t.put("/// Whether a code of `l > 10` bits starts with the root index `w`\n", "/// Whether a code of `l > 10` bits starts with the root index `w`\n#[cfg(test)]\n")
            t.sub(r"^ +// \(the order of a builder that is not `STRAIGHT`.*\n", "")
            t.put("        t.root.iter_mut().for_each(|e| *e = *e & 255 | (*e & !255).swap_bytes() << 8);\n", "")
            t.put("pub const COUNT: u32", "#[cfg(test)]\npub const COUNT: u32")
            t.put("const WIDE: u32", "#[cfg(test)]\nconst WIDE: u32")
        if name == "lanes.rs":
            t.put("//! The lookup loops: one lane, two over two blocks, three over three. The assembly is in `lanes.s`.",
                  "//! The lookup loops: one lane, or two over two blocks. The assembly is in `lanes.s`.")
            # Names and labels of the assembly's text are made from a static's mangled name, which no other build of the crate has: neither another
            # version, nor the same version from another source, with link-time optimisation or without (`tests/two_copies.py`)
            t.cut("// (`targets.sh` assembles all three", "/// Beside the lane's number:", '''/// Its mangled name is this build's own, and the lanes' names and labels are made from it: so any two copies of this crate may be
/// linked into one program, with link-time optimisation too, which makes one text of both copies' assembly. (A `static`, for
/// one is never merged with another of the same value; `used`, or an optimiser may rename it after the text has its name.)
#[used]
static HERE: u8 = 0;

// (1: ELF. The macros' names are given back at the end, for the same reason.)
core::arch::global_asm!(".set OBJ, 1", include_str!("lanes.s"), "LANES .L{0}, {0}_lane", @PURGE@, sym HERE);

/// Runs the lanes of `r`, one or two of them, until one cannot go on: its number, and perhaps `GUARD`
type Loop = unsafe extern "sysv64" fn(r: *mut Regs) -> u64;

/// The loop of `lanes.s` for `n` lanes. Only the assembler knows its name, so it is asked for the address.
fn lanes_loop(n: usize) -> Loop {
    let f: *const ();
    // SAFETY: each takes the address of a function that `LANES` has made, of this type, and does nothing else
    unsafe {
        match n {
            1 => core::arch::asm!("lea {0}, [rip + {1}_lane_one]", out(reg) f, sym HERE, options(pure, nomem, nostack, preserves_flags)),
            2 => core::arch::asm!("lea {0}, [rip + {1}_lane_two]", out(reg) f, sym HERE, options(pure, nomem, nostack, preserves_flags)),
            n => panic!("{n} lanes"),
        }
        std::mem::transmute::<*const (), Loop>(f)
    }
}

''')
            macros = re.findall(r"^\.macro (\w+)", (FROM / "lanes/src/lanes.s").read_text(), re.M)
            macros.remove("THREE")
            t.put("@PURGE@", ", ".join(f'".purgem {m}"' for m in macros))
            t.put("pub const MOST: usize = 3;", "pub const MOST: usize = 2;")
            t.cut("            match l.len() {\n", "        };\n        let n = l.len();", "            lanes(p)\n")
            t.put("    let mut r = [Regs::default(); MOST];\n", "    let (lanes, mut r) = (lanes_loop(l.len()), [Regs::default(); MOST]);\n")
            # room for what the block's own runs may hold, and not for what any block's may
            t.put("        let most: usize = MAX_OUT + SLACK;\n",
                  "        let most = room.list[..h.runs].iter().map(|x| (x >> 32) as usize).sum::<usize>() + SLACK;\n        assert!(most <= MAX_OUT + SLACK);\n")
            t.put("        out.reserve(most);\n", "        out.reserve_exact(most);\n")
            t.put("        assert!(n < MAX_OUT);\n", "        assert!(n < self.out.capacity());\n")
            t.put("2. Output. `stop` is at most `MAX_OUT` bytes into the buffer", "2. Output. `stop` is at most as many bytes into the buffer as the block's runs have symbols, `MAX_OUT` or fewer")
            t.put("which is before `stop` and at most `MAX_OUT`; `SLACK` holds the rest.", "which is before `stop` and at most that many; `SLACK` holds the rest.")
            assert "cfe_lane" not in t.s
        if name == "lanes.s":
            # the loop of three lanes is not used
            t.cut(".macro THREE p, name\n", ".macro LANES local, name\n")
            t.put("    THREE   \\local, \\name\\()_three\n", "")
            t.put("# The lookup loops of one, two and three lanes,", "# The lookup loops of one and two lanes,")
            t.put("`LANES local, name` at the end of the assembly makes `name_one`, `name_two` and `name_three`:", "`LANES local, name` at the end of the assembly makes `name_one` and `name_two`:")
        else:
            old_rust(t)
        (joined / name).write_text(t.s)


def offsets(t):
    """Where the fields of `State` stand, for the assembly (constants as operands are newer than Rust 1.80); the source asserts them."""
    const = {}
    for name, value in re.findall(r"^const (\w+): (?:usize|u32) = ([^;]+);", t, re.M):
        try:
            const[name] = eval(value.replace("/", "//").replace(" as usize", ""), {}, const)
        except (NameError, SyntaxError):
            pass
    body = re.search(r"^struct State \{\n(.*?)^\}\n", t, re.S | re.M)[1]
    size = {"u8": (1, 1), "bool": (1, 1), "u16": (2, 2), "u32": (4, 4), "u64": (8, 8), "usize": (8, 8), "(u32, u32)": (8, 4)}
    at, where = 0, {}
    for name, kind in re.findall(r"^    (\w+): (.+),$", body, re.M):
        many = re.fullmatch(r"\[(.+); (.+)\]", kind)
        (bytes_, align), n = size[many[1] if many else kind], eval(many[2].replace("/", "//"), {}, const) if many else 1
        at = -(-at // align) * align
        where[name] = at
        at += bytes_ * n
    return where, const


def dense(joined, marks):
    t = kernel("kern/src/dense.rs")
    t.put("//! over batches of `BATCH` symbols. `README.md`'s section on this kernel has the design and prices.", "//! over batches of `BATCH` symbols.")
    t.put("//!\n//! With the feature `portable` (and under Miri) the parts in assembly have stand-ins in plain code.\n", "")
    t.put("use crate::Front;\nuse mibz2::cfe::{Canon, Syms};\n", "use crate::block::CompactSymbols;\nuse crate::runs::ranks::Ranks;\n")
    # the stand-ins for the assembly stay behind: this module is not compiled where they are used
    t.s, n = re.subn(r'(?:^///[^\n]*\n)*^#\[cfg\(any\(miri, feature = "portable"\)\)\]\n(?:#\[[^\n]*\n)*(?:unsafe )?fn .*?^\}\n\n', "", t.s, flags=re.S | re.M)
    assert n == 3, n
    t.put('                #[cfg(any(miri, feature = "portable"))]\n                let x = m.rotate_right($by);\n', "")
    t.sub(r'^ *#\[cfg\(not\(any\(miri, feature = "portable"\)\)\)\]\n', "", 6)
    # the comparison's reader and the constructors of its checks
    t.cut("impl Dense {\n    /// For the caller that passes `short`", "/// Where the shipped front asks for too many", HAND_OVER)
    t.put("    unsafe fn attempt(&mut self, s: &Syms) -> Option<()> {", "    unsafe fn made(&mut self, s: &CompactSymbols) -> Option<()> {")
    t.put("let b = &Block { syms: s.bytes(), seq: s.seq(), eob: s.alphabet(), max_len: s.max_len(), p: s.orig_ptr() };",
          "let b = &Block { syms: &s.syms.bytes, seq: &s.seq_to_unseq, eob: usize::from(s.eob), max_len: s.max_len, p: s.orig_ptr };")
    t.cut("/// The tracer's mark where a part begins", "/// For each set of literals among eight")
    t.sub(r"^ +part\(\d+\);\n", "", 5)
    t.put("(`README.md`, prices)", "(by the model's prices)")
    t.put("pub struct Dense {", "pub(super) struct Dense {")
    t.put("    way: Way,\n}\n", "    pub(super) way: Way,\n}\n")
    t.put("/// How a block is run: all but `Own` are for tests\n#[derive(Clone, Copy, PartialEq)]\nenum Way {",
          "/// How a block is run: all but `Own` are for tests\n#[derive(Clone, Copy, PartialEq)]\n#[cfg_attr(not(test), allow(dead_code))]\npub(super) enum Way {")
    t.put("        // SAFETY: every field is an integer, an array of them or a bool, and may be zero\n        let st = unsafe { Box::<State>::new_zeroed().assume_init() };\n",
          "        let st = zeroed();\n")
    t.put("#[repr(C, align(64))]\nstruct State {", """/// A `State` of zeros, made where it stands: it is too large for the stack
fn zeroed() -> Box<State> {
    use std::alloc::{alloc_zeroed, handle_alloc_error, Layout};
    let layout = Layout::new::<State>();
    // SAFETY: the layout has a size; the memory is new, of a `State`'s layout from the global allocator, and zeros are a
    // `State`, every field being an integer, an array of them or a bool
    unsafe {
        let p = alloc_zeroed(layout).cast::<State>();
        if p.is_null() {
            handle_alloc_error(layout);
        }
        Box::from_raw(p)
    }
}

#[repr(C, align(64))]
struct State {""")
    # numbers for the assembly's constant operands (1.82), each asserted
    where, const = offsets(t.s)
    said = {}

    def number(m):
        name, field, less = m[1], m[2], m[3]
        value = where[field] - (where[less] if less else 0)
        rust = f"offset_of!(State, {field})" + (f" - offset_of!(State, {less})" if less else "")
        assert said.setdefault(name, (value, rust)) == (value, rust) or name not in said, name
        return ""

    parts = re.split(r"(?=^unsafe fn )", t.s, flags=re.M)
    asserts = []
    for i, part in enumerate(parts):
        said.clear()
        part = re.sub(r"^ +(\w+) = const offset_of!\(State, (\w+)\)(?: as isize - offset_of!\(State, (\w+)\) as isize)?,\n", number, part, flags=re.M)
        if "most = const DIGITS,\n" in part:
            part = part.replace("        most = const DIGITS,\n", "")
            said["most"] = (const["DIGITS"], "DIGITS")
        for name, (value, rust) in said.items():
            assert part.count(f"{{{name}}}") >= 1, name
            part = part.replace(f"{{{name}}}", str(value))
            asserts.append(f"    assert!({rust} == {value});\n")
        parts[i] = part
    t.s = "".join(parts)
    assert len(asserts) == 11 and "= const " not in t.s, asserts
    t.put("// what the aligned loads and stores rest on,", "// the numbers in the assembly\nconst _: () = {\n" + "".join(asserts) + "};\n// what the aligned loads and stores rest on,")
    # Two changes that the kernel may have by the time this runs; then they are not made again, and this says so
    if t.s.count(ASKED) == 1:
        # the slow count is asked for by the first block of every worker, where the buffer grows
        t.put(ASKED, "self.syms.len() - literals >= 4 * most && self.perhaps_long() > most && self.long_runs() > most\n")
        t.put("    /// 64 for each word of the shipped front's bitmaps", PERHAPS + "    /// 64 for each word of the shipped front's bitmaps")
    else:
        print("dense.rs: `declined` no longer asks for the slow count as it did")
    (joined / "dense.rs").write_text(old_rust(t).s)


ASKED = "self.syms.len() - literals >= 4 * most && self.long_runs() > most\n"
PERHAPS = '''    /// No fewer than `long_runs`: the literals with four run symbols after them (three are 14 rows at most), all looked at alike
    fn perhaps_long(&self) -> usize {
        let Some(n) = self.syms.len().checked_sub(4) else { return 0 };
        let [a, b, c, d, e] = [0, 1, 2, 3, 4].map(|k| &self.syms[k..k + n]);
        (0..n).map(|i| usize::from((a[i] > 1) & (b[i] < 2) & (c[i] < 2) & (d[i] < 2) & (e[i] < 2))).sum()
    }

'''


HAND_OVER = '''impl Dense {
    /// The block's rows once its queues are in `out` and `r` is filled, both as `runs::ranks::try_front` leaves them; or `None`, and that
    /// function says so too.
    ///
    /// # Safety
    /// The CPU has the features, and `runs::ranks::admits` takes the block.
    #[target_feature(enable = "avx,avx2,bmi1,bmi2,lzcnt,popcnt")]
    pub(super) unsafe fn attempt(&mut self, b: &CompactSymbols, r: &mut Ranks, out: &mut Vec<u8>) -> Option<usize> {
        // (their room, and that `out` keeps its length, are as they are for the shipped front)
        std::mem::swap(&mut self.out, out);
        std::mem::swap(&mut self.strips, &mut r.strips);
        let made = self.made(b);
        std::mem::swap(&mut self.out, out);
        std::mem::swap(&mut self.strips, &mut r.strips);
        made?;
        // the links of the chunks taken, the cuts and the tables, 4 to 7 KiB, from this kernel's books to the decoder's
        let in_out = (out.len() / (2 * STRIDE as usize)) as u32;
        let (next, cuts) = r.queues.begin(in_out as usize, self.cuts.len());
        assert!(self.st.chunks <= in_out && self.st.chunks as usize <= CHUNKS);
        // SAFETY: `begin` made room for `in_out` links and these cuts
        unsafe {
            std::ptr::copy_nonoverlapping(self.st.next.as_ptr(), next, self.st.chunks as usize);
            std::ptr::copy_nonoverlapping(self.cuts.as_ptr().cast(), cuts, 256 * self.cuts.len());
        }
        r.queues.finish(self.st.heads, in_out, self.st.chunks, self.cuts.len());
        (r.rows.0, r.thin.0, r.thick.0) = (self.rows, self.thin, self.thick);
        (r.m, r.n, r.mark, r.runs) = (self.m, self.n, self.mark, self.runs);
        Some(r.n)
    }
}

'''


def decoder(tree, count):
    joined = tree / "src/joined"
    shutil.copy(HERE / "src/claim.rs", tree / "src/placed/contiguous/claim.rs")
    shutil.copy(HERE / "src/joined/front.rs", joined / "front.rs")
    shutil.copy(HERE / "src/joined/made.rs", joined / "made.rs")
    shutil.copy(HERE / "src/joined/tests.rs", joined / "tests.rs")
    t = Text("joined.rs", (HERE / "src/joined.rs").read_text())
    if count != 2:
        t.put("pub(crate) const LANES: usize = 2;", f"pub(crate) const LANES: usize = {count};")
    (tree / "src/joined.rs").write_text(t.s)

    def edit(path, *changes):
        t = Text(path, (tree / path).read_text())
        for c in changes:
            t.put(*c)
        (tree / path).write_text(t.s)

    edit("Cargo.toml", ('check-cfg = ["cfg(mibz2_alternatives)"]', 'check-cfg = ["cfg(join_census)", "cfg(join_pairs)", "cfg(mibz2_alternatives)"]'))
    edit("src/lib.rs", ("mod huff;\n", "mod huff;\n// the direct placement's front end for full blocks: two blocks' Huffman symbols in one loop, and the dense literal front\nmod joined;\n#[cfg(join_census)]\n#[doc(hidden)]\npub use joined::census as join_census;\n"))
    # the shipped reader for the pool: room for what the block's own selectors allow
    edit("src/block.rs",
         ("""pub(crate) fn read_item_compact_with_scratch(
    br: &mut Bits,
    level: u32,
    mut syms: SymBuf,
    scratch: &mut ScanScratch,
) -> Result<(CompactItem, Option<SymBuf>), (ErrorKind, SymBuf)> {
""", """pub(crate) fn read_item_compact_with_scratch(
    br: &mut Bits,
    level: u32,
    syms: SymBuf,
    scratch: &mut ScanScratch,
) -> Result<(CompactItem, Option<SymBuf>), (ErrorKind, SymBuf)> {
    compact_item(br, level, syms, scratch, false)
}

/// The same, with `syms` made only as large as this block's selectors allow, where it is smaller, and not as large as any block's may.
/// For a caller whose buffers are of the size of the blocks that they had: such a one would grow to twice that.
pub(crate) fn read_item_compact_fitted(
    br: &mut Bits,
    level: u32,
    syms: SymBuf,
    scratch: &mut ScanScratch,
) -> Result<(CompactItem, Option<SymBuf>), (ErrorKind, SymBuf)> {
    compact_item(br, level, syms, scratch, true)
}

fn compact_item(
    br: &mut Bits,
    level: u32,
    mut syms: SymBuf,
    scratch: &mut ScanScratch,
    fitted: bool,
) -> Result<(CompactItem, Option<SymBuf>), (ErrorKind, SymBuf)> {
"""),
         ("""    if syms.bytes.capacity() < MAX_SYMS {
        syms.bytes.reserve(MAX_SYMS);
    }
""", """    if fitted {
        let groups = scratch.runs[..n_runs].iter().map(|&(_, n)| usize::from(n));
        syms.bytes.reserve_exact(groups.sum::<usize>() * GROUP);
    } else if syms.bytes.capacity() < MAX_SYMS {
        syms.bytes.reserve(MAX_SYMS);
    }
"""))
    edit("src/placed/contiguous.rs",
         ("use crate::bwt::{InverseBwt, OpenCells};\n", "use crate::bwt::{InverseBwt, OpenCells};\nuse crate::joined::{self, tally, Front, Job, LANES};\n"),
         ("use std::sync::{Condvar, Mutex};\n", "use std::sync::{Condvar, Mutex};\n\nmod claim;\nuse claim::{Claim, Claims, Hand, Seen};\n"),
         ("    scan: ScanScratch,\n    syms: SymBuf,\n",
          "    scan: ScanScratch,\n    /// for symbols, whoever reads them: as many as blocks are read at once, and each as large as those blocks were\n    syms: Vec<SymBuf>,\n    /// made for the first full block, where the lanes can run\n    joined: Option<Box<Front>>,\n"),
         ("impl Decoder {\n", READ),
         ("        level: u32,\n        buf: &mut Buffer,\n        k: Kernels,\n    ) -> Option<Plan> {\n        let mut br = Bits::at(item_window(data, bit), bit);\n", PLAN),
         ('''        let (CompactItem::Block(b), _) = block::read_item_compact_with_scratch(
            &mut br,
            level,
            mem::take(&mut self.syms),
            &mut self.scan,
        )
        .ok()?
        else {
            return None;
        };
        if br.overran() {
            return None;
        }
''', ""),
         ("                if let Some(n) = runs::ranks::try_front(&b, &mut self.ranks, &mut s.rle, k, false) {\n",
          '''                let rows = match &mut self.joined {
                    Some(front) if by_lane && full => front.front(&b, &mut self.ranks, &mut s.rle, k),
                    _ => runs::ranks::try_front(&b, &mut self.ranks, &mut s.rle, k, false),
                };
                if let Some(n) = rows {
'''),
         ("self.syms = b.syms;", "self.syms.push(b.syms);", 3),
         ("end: br.bit_pos(),", "end,", 3),
         ("impl Buffer {\n", BYTES),
         ("    Plan(usize, Buffer),\n", "    /// with the claim's first buffer and, for two lanes, what there is of a second one for symbols\n    Plan(Claim, Buffer, Option<SymBuf>),\n"),
         ("    /// Candidate i is planned at most once, and exactly once on success.\n", "    /// Candidate i is planned at most once, and exactly once on success. Those before `next` are\n    /// planned or claimed by a worker that will plan them before it waits for anything.\n"),
         ("    moved: Condvar,\n    window: usize,\n", "    moved: Condvar,\n    window: usize,\n    workers: usize,\n    claims: &'c Claims,\n"),
         ("struct Pool<'a> {", "struct Pool<'a, 'c> {"),
         ("impl<'a> Pool<'a> {", "impl<'a> Pool<'a, '_> {"),
         ("            if st.next < st.pending.len() && st.next - i < self.window {\n",
          "            let hand = Hand {\n                front: i,\n                seconds: st.seconds.len(),\n                held: st.held / self.workers,\n                extra: self.claims.extra(&st.seen, self.workers),\n            };\n            if st.next < st.pending.len() && self.claims.open(&hand, self.window, st.next) {\n                #[cfg(join_census)]\n                if hand.held > claim::FREE {\n                    tally!(Held);\n                }\n"),
         ("                let n = st.next;\n                st.next += 1;\n                return Some(Work::Plan(n, st.free.pop().unwrap_or_default()));\n",
          "                let claim = self.claims.claim(&hand, st.next, self.window, self.workers);\n                st.next = claim.last + 1;\n                let mut spare = None;\n                if claim.first < claim.last {\n                    st.seconds.push(claim.last);\n                    spare = st.spare.pop();\n                }\n                return Some(Work::Plan(claim, self.buffer(&mut st, claim.first), spare));\n"),
         ("    Finish(Buffer, &'a mut [u8], u32),\n", "    Finish(usize, Buffer, &'a mut [u8], u32),\n"),
         ("                return Some(Work::Finish(buf, dst, plan.crc));\n",
          "                if self.claims.small(i) {\n                    st.held -= buf.bytes();\n                }\n                return Some(Work::Finish(i, buf, dst, plan.crc));\n"),
         ("                Work::Finish(buf, dst, stored) => {\n", "                Work::Finish(i, buf, dst, stored) => {\n"),
         ("                    self.state.lock().unwrap().free.push(buf);\n", "                    let mut st = self.state.lock().unwrap();\n                    st.seconds.retain(|&s| s != i);\n                    self.free(&mut st, i).push(buf);\n"),
         ("    free: Vec<Buffer>,\n", "    free: Vec<Buffer>,\n    /// the same for `Claims::small`\n    small: Vec<Buffer>,\n    /// what the buffers of such blocks hold which are planned and wait\n    held: usize,\n    /// the last blocks of the pairs that are claimed, until they are written\n    seconds: Vec<usize>,\n    /// for the symbols of such blocks: no more than are read at once\n    spare: Vec<SymBuf>,\n    seen: Seen,\n"),
         ("            free: Vec::new(),\n", "            free: Vec::new(),\n            small: Vec::new(),\n            held: 0,\n            seconds: Vec::new(),\n            spare: Vec::new(),\n            seen: Seen::default(),\n"),
         ("            free: self.free,\n", "            free: self.free,\n            small: self.small,\n            held: self.held,\n            seconds: self.seconds,\n            spare: self.spare,\n            seen: self.seen,\n"),
         ("    /// A ready finish takes precedence.", "    /// Where a buffer for candidate `i` comes from and goes to\n    fn free<'s>(&self, st: &'s mut State<'_>, i: usize) -> &'s mut Vec<Buffer> {\n        if self.claims.small(i) {\n            &mut st.small\n        } else {\n            &mut st.free\n        }\n    }\n\n"
          "    fn buffer(&self, st: &mut State<'_>, i: usize) -> Buffer {\n        self.free(st, i).pop().unwrap_or_default()\n    }\n\n    /// A ready finish takes precedence."),
         ('''                Work::Plan(i, mut buf) => {
                    let plan = decoder.plan(data, bits[i], levels[i], &mut buf, k)?;
                    let mut st = self.state.lock().unwrap();
                    st.plans[i] = Some(plan);
                    st.pending[i] = Some(buf);
                    if i == st.front {
                        self.moved.notify_all();
                    }
                }
''', WORK),
         ("    levels: Vec<u32>,\n    decoders: Vec<Decoder>,\n", "    levels: Vec<u32>,\n    claims: Claims,\n    decoders: Vec<Decoder>,\n"),
         ("        Some(Decode {\n            data,\n            bits,\n            levels,\n            decoders: (0..workers).map(|_| Decoder::default()).collect(),\n            k: Kernels::detect(),\n",
          "        let k = Kernels::detect();\n        // (`candidates` has seen that the input's bits can be counted)\n        let eof = data.len() as u64 * 8;\n        Some(Decode {\n            data,\n            bits,\n            claims: Claims::new(bits, &levels, eof, joined::able(k), |bit| {\n                let odd = joined::all_bytes(data, bit);\n                if odd {\n                    tally!(Wide);\n                }\n                odd\n            }),\n            levels,\n            decoders: (0..workers).map(|_| Decoder::default()).collect(),\n            k,\n"),
         ("        let levels = bits\n", "        let levels: Vec<u32> = bits\n"),
         ("            window: self.decoders.len() * WINDOW_PER_WORKER,\n", "            window: self.decoders.len() * WINDOW_PER_WORKER,\n            workers: self.decoders.len(),\n            claims: &self.claims,\n"),
         )
    # which way the ranks went (nothing without the cfg)
    t = Text("src/placed/contiguous.rs", (tree / "src/placed/contiguous.rs").read_text())
    i = t.s.index("s.inverse.try_program_ranks(")
    j = t.s.index("self.syms.push(b.syms);", i)
    t.s = t.s[:j] + "tally!(Built);\n                            " + t.s[j:]
    t.put("                            });\n                        }\n                    }\n                }\n            }\n",
          "                            });\n                        }\n                        tally!(NoRanks);\n                    } else {\n                        tally!(FewRows);\n                    }\n                }\n            }\n")
    t.put("#[cfg(all(test, not(miri)))]\nmod pooled_contiguous_tests {\n", "#[cfg(all(test, not(miri)))]\nmod pooled_contiguous_tests {\n")
    t.put("\npub(crate) mod budget;\n", "\n#[cfg(all(test, not(miri)))]\nmod claim_tests;\n\npub(crate) mod budget;\n")
    (tree / "src/placed/contiguous.rs").write_text(t.s)
    shutil.copy(HERE / "tests/claim_tests.rs", tree / "src/placed/contiguous/claim_tests.rs")


READ = '''impl Decoder {
    /// The largest buffer for symbols, for the shipped reader: so of two the smaller stays as it is
    fn largest(&mut self) -> SymBuf {
        let i = (0..self.syms.len()).max_by_key(|&i| self.syms[i].bytes.capacity());
        i.map_or_else(SymBuf::default, |i| self.syms.swap_remove(i))
    }

    /// The smaller of two buffers for symbols, once a pair is planned: a worker keeps one
    fn spare(&mut self) -> Option<SymBuf> {
        if self.syms.len() < 2 {
            return None;
        }
        let i = (0..self.syms.len()).min_by_key(|&i| self.syms[i].bytes.capacity());
        i.map(|i| self.syms.swap_remove(i))
    }

    /// A small block's bytes into a buffer of about their size. A block of few runs is written in the worker's own room, which is for the largest there may be,
    /// and that room then changes places with the buffer: here it goes back
    fn fit(&mut self, buf: &mut Buffer) {
        let own = &mut self.scratch.ll;
        if own.capacity().max(2 * buf.pre.len()) < buf.pre.capacity() {
            own.clear();
            own.extend_from_slice(&buf.pre);
            mem::swap(own, &mut buf.pre);
        }
    }

    /// The symbols of the claim's first block and, where that is another, its last by the lanes, both in one loop; `None` for a block that
    /// they are not asked for or do not take, which `plan` then reads as if there were no lanes.
    fn read(
        &mut self,
        data: &[u8],
        bits: &[u64],
        levels: &[u32],
        claims: &Claims,
        claim: Claim,
        k: Kernels,
    ) -> [Option<joined::Read>; LANES] {
        if !claims.lane(claim.first) {
            return Default::default();
        }
        if self.joined.is_none() {
            self.joined = Front::new(k).map(Box::new);
        }
        let Some(front) = &mut self.joined else {
            return Default::default();
        };
        let job = |i: usize| Job {
            data: item_window(data, bits[i]),
            bit: bits[i],
            until: bits.get(i + 1).copied().unwrap_or(data.len() as u64 * 8),
            level: levels[i],
        };
        if claim.first == claim.last {
            front.read(&[job(claim.first)], &mut self.syms)
        } else {
            front.read(&[job(claim.first), job(claim.last)], &mut self.syms)
        }
    }

'''

BYTES = '''impl Buffer {
    /// What a planned block keeps allocated, near enough: a program has its dictionary beside the tape in `pre`
    fn bytes(&self) -> usize {
        #[cfg(feature = "out-scratch-flat")]
        let program = if self.program.is_some() { 256 << 10 } else { 0 };
        #[cfg(not(feature = "out-scratch-flat"))]
        let program = 0;
        self.pre.capacity() + self.runs.capacity() * mem::size_of::<Run>() + program
    }

'''

PLAN = '''        level: u32,
        read: Option<joined::Read>,
        full: bool,
        buf: &mut Buffer,
        k: Kernels,
    ) -> Option<Plan> {
        let by_lane = read.is_some();
        let _ = full; // (unused where there is no rank front)
        let (b, end) = match read {
            Some(read) => read,
            None => {
                tally!(Asked);
                let mut br = Bits::at(item_window(data, bit), bit);
                let (CompactItem::Block(b), _) = block::read_item_compact_fitted(
                    &mut br,
                    level,
                    self.largest(),
                    &mut self.scan,
                )
                .ok()?
                else {
                    return None;
                };
                if br.overran() {
                    return None;
                }
                tally!(Reread);
                (b, br.bit_pos())
            }
        };
'''

WORK = '''                Work::Plan(claim, mut buf, spare) => {
                    decoder.syms.extend(spare);
                    #[cfg(join_census)]
                    if !self.claims.full(claim.first) {
                        tally!(Tiny);
                    } else if claim.first == claim.last {
                        tally!(Alone);
                    } else {
                        tally!(Pair);
                    }
                    let mut read = decoder.read(data, bits, levels, self.claims, claim, k);
                    for i in claim.first..=claim.last {
                        let read = if i == claim.first {
                            read[0].take()
                        } else if i == claim.last {
                            read[LANES - 1].take()
                        } else {
                            tally!(Inside);
                            let alone = Claim { first: i, last: i };
                            decoder.read(data, bits, levels, self.claims, alone, k)[0].take()
                        };
                        let full = self.claims.full(i);
                        let plan = decoder.plan(data, bits[i], levels[i], read, full, &mut buf, k)?;
                        let small = self.claims.small(i);
                        if small {
                            decoder.fit(&mut buf);
                        }
                        let spare = if i == claim.last { decoder.spare() } else { None };
                        let mut st = self.state.lock().unwrap();
                        st.spare.extend(spare);
                        if full {
                            st.seen.add(plan.len);
                        }
                        if small {
                            st.held += buf.bytes();
                            #[cfg(join_census)]
                            joined::census::most(st.held / self.workers);
                        }
                        st.plans[i] = Some(plan);
                        st.pending[i] = Some(buf);
                        if i == st.front {
                            self.moved.notify_all();
                        }
                        // (what is left of a claim is planned even where a block waits for room, so
                        // that every candidate before `next` is planned when the epoch has joined)
                        if i == claim.last || st.failed {
                            break;
                        }
                        buf = self.buffer(&mut st, i + 1);
                    }
                }
'''


PROBE = '''
/// All that a constructor may read, in an order of its own: the totals; each byte's rows; the records; the lengths at each 2^16; and
/// each byte's ranks, chunk by chunk as the links have them, every chunk but its last full and none in two queues
#[cfg(join_census)]
fn interface(r: &Ranks, out: &[u8]) -> impl PartialEq {
    let (heads, in_out, used, next, cuts) = r.queues.raw();
    assert!(used <= in_out && in_out as usize == out.len() / 2048);
    let mut taken = vec![false; used as usize];
    let ranks: Vec<Vec<u8>> = (0..256)
        .map(|a| {
            let (mut left, mut id, mut v) = (r.thin.0[a] as usize, heads[a], Vec::new());
            assert_eq!(id == u32::MAX, left == 0, "a head");
            while left > 0 {
                assert!(!std::mem::replace(&mut taken[id as usize], true), "a chunk in two places");
                let (from, n) = (id as usize * 2048, left.min(1008));
                v.extend_from_slice(&out[from..from + 2 * n]);
                left -= n;
                id = next[id as usize];
            }
            assert_eq!(id, u32::MAX, "a queue's end");
            v
        })
        .collect();
    (
        (r.m, r.n, r.mark, r.runs, in_out),
        (r.rows.0, r.thin.0, r.thick.0),
        r.strips.clone(),
        cuts.to_vec(),
        ranks,
    )
}
'''


def put_probe(tree):
    for path, old, new in (
        ("src/open/outq.rs", "    pub(crate) fn finish(&mut self, heads: [u32; 256], in_out: u32, chunks: u32, cuts: usize) {\n",
         "    #[cfg(join_census)]\n    pub(crate) fn raw(&self) -> (&[u32; 256], u32, u32, &[u32], &[[u32; 256]]) {\n        let h = self.heads.as_ref().expect(\"finished\");\n"
         "        (&h.heads, h.in_out, h.used_chunks, &self.spill.next, &self.spill.cuts)\n    }\n\n"),
        ("src/joined/front.rs", "            if ranks::try_front(b, &mut shipped, &mut queues, k, false) != rows {\n",
         "            queues.resize(out.len(), 0);\n"),
        ("src/joined/dense.rs", "                    widen(st, bytes);\n", "                    crate::joined::tally!(Wide64);\n"),
        ("src/joined.rs", "        FewRows: \"", "        Plain: \"dense front: done a symbol at a time, chunks having run out\",\n        Wide64: \"dense front: gone on with 64 slots\",\n"),
    ):
        t = Text(path, (tree / path).read_text())
        t.put(old, new + old)
        if "front.rs" in path:
            t.put("                tally!(Differs);\n            }\n", "                tally!(Differs);\n            } else if rows.is_some() {\n"
                  "                assert!(interface(r, out) == interface(&shipped, &queues), \"what the constructor reads\");\n                tally!(Same);\n            }\n")
            t.s += PROBE
        if "dense.rs" in path:
            t.put("found = self.plain(b);\n", "crate::joined::tally!(Plain);\n            found = self.plain(b);\n")
        (tree / path).write_text(t.s)


def put_marks(tree, joined):
    subprocess.run([sys.executable, str(HERE / "tests/marks.py"), str(tree), "joined" if joined else "stock"], check=True)


def make(tree, count=2, on=None, marks=False, probe=False):
    """The whole source tree, new, in `tree`."""
    base(tree)
    if on:
        apply(on, tree)
    joined = tree / "src/joined"
    joined.mkdir()
    tables(joined, marks)
    lanes(joined, marks)
    dense(joined, marks)
    decoder(tree, count)
    if marks:
        put_marks(tree, True)
    if probe:
        put_probe(tree)
    # by the toolchain that the tree pins, so everywhere the same
    subprocess.run(["rustfmt", "--edition", "2021", "--config", "skip_children=true", "src/joined.rs", "src/placed/contiguous.rs",
                    *(f"src/placed/contiguous/{f}.rs" for f in ("claim", "claim_tests")), *sorted(str(p.relative_to(tree)) for p in joined.glob("*.rs"))],
                   cwd=tree, check=True)


def place(work, to):
    """`work` in place of what stands at `to`, files that are the same left untouched."""
    to.mkdir(parents=True, exist_ok=True)
    new = {p.relative_to(work) for p in work.rglob("*") if p.is_file()}
    for p in [p for p in to.rglob("*") if p.is_file() and p.relative_to(to) not in new]:
        p.unlink()
    for r in new:
        (to / r).parent.mkdir(parents=True, exist_ok=True)
        if not (to / r).is_file() or (to / r).read_bytes() != (work / r).read_bytes():
            shutil.copyfile(work / r, to / r)


def patches(tmp):
    base(tmp / "a")
    said = {"base": BASE, "stock": STOCK, "kernels": kernel_digests(),
            "glue": {g: hashlib.sha256((HERE / "src" / g).read_bytes()).hexdigest() for g in GLUE}, "arms": {}}
    for name, count in (("j", 2), ("j1", 1)):
        shutil.rmtree(tmp / "b", ignore_errors=True)
        make(tmp / "b", count)
        r = subprocess.run(["git", "diff", "--no-index", "--no-color", "--no-renames", "--no-prefix", "--full-index", "a", "b"], cwd=tmp, stdout=subprocess.PIPE,
                           env={**os.environ, "GIT_CEILING_DIRECTORIES": str(tmp.parent), "GIT_CONFIG_GLOBAL": "/dev/null"})
        assert r.returncode == 1
        out = tmp / f"{name}.patch"
        out.write_bytes(r.stdout)
        # and back: the patch on a new base must give the same tree
        shutil.rmtree(tmp / "c", ignore_errors=True)
        base(tmp / "c")
        apply(out, tmp / "c")
        want = identity(tmp / "b")
        assert identity(tmp / "c") == want != STOCK
        (HERE / "patches").mkdir(exist_ok=True)
        shutil.copy(out, HERE / f"patches/{name}.patch")
        said["arms"][name] = {"tree": want, "patch": hashlib.sha256(r.stdout).hexdigest()}
        print(name, want)
    (HERE / "patches/digests.json").write_text(json.dumps(said, indent=1) + "\n")


if __name__ == "__main__":
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    a.add_argument("to", nargs="?", type=pathlib.Path)
    a.add_argument("--lanes", type=int, choices=(1, 2), default=2)
    a.add_argument("--on", type=pathlib.Path)
    a.add_argument("--marks", action="store_true")
    a.add_argument("--probe", action="store_true")
    a.add_argument("--kernels", type=pathlib.Path, default=FROM)
    a.add_argument("--stock", action="store_true")
    a.add_argument("--patches", action="store_true")
    a = a.parse_args()
    FROM = a.kernels.resolve()
    with tempfile.TemporaryDirectory(prefix="join-") as tmp:
        tmp = pathlib.Path(tmp).resolve()
        if a.patches:
            patches(tmp)
            sys.exit()
        work = tmp / "tree"
        if a.stock:
            assert a.to, "say where"
            base(work)
            if a.on:
                apply(a.on, work)
            if a.marks:
                put_marks(work, False)
        else:
            make(work, a.lanes, a.on, a.marks, a.probe)
        to = (a.to or ROOT / "target/cfe-join/src-j").resolve()
        place(work, to)
        print(to, identity(to))
