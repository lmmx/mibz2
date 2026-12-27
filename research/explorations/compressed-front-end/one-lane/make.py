#!/usr/bin/env python3
"""The decoder with the joined front end for one block at a time: the shipped pool as it is, and in `Decoder::plan` a lean Huffman lane,
its tables and the dense front.

usage: make.py [TO] [--on PATCH] [--marks] [--probe] [--kernels DIR]    writes the source tree TO (target/cfe-join/src-one)
       make.py --patches                                                writes patches/one.patch and patches/digests.json

Options as those of `../join/make.py`, whose arm J1 this replaces: there the pool was changed for pairs of blocks, which one lane never makes.
The kernels are the same, by the same edits; what serves a second lane is then taken out of them. `asm.py` compares the machine code.
"""
import argparse
import hashlib
import importlib.util
import json
import os
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
sys.dont_write_bytecode = True
spec = importlib.util.spec_from_file_location("join_make", HERE.parent / "join/make.py")
join = importlib.util.module_from_spec(spec)
spec.loader.exec_module(join)
Text = join.Text
GLUE = ["joined.rs", "joined/front.rs", "joined/made.rs", "joined/tests.rs", "pool_tests.rs"]


def settle(text):
    """`text` with the assembler's conditions decided that are the same for every use of one lane on ELF: no value lives in the frame."""
    out, stack = [], []  # stack: None for a condition that stays, else (whether this branch is taken, whether one was)
    for line in text.splitlines(keepends=True):
        s = line.strip()
        word = s.split(" ")[0]
        live = all(x is None or x[0] for x in stack)
        if word.startswith(".if"):
            known = None
            if m := re.fullmatch(r"\.(ifn?c) \\\w+, mem", s):
                known = m[1] == "ifnc"
            elif m := re.fullmatch(r"\.if OBJ (==|!=) (\d)", s):
                known = (m[1] == "==") == (m[2] == "1")
            stack.append(None if known is None else (known, known))
            if known is not None:
                continue
        elif word in (".elseif", ".else") and stack[-1] is not None:
            now = not stack[-1][1]
            if word == ".elseif":
                m = re.fullmatch(r"\.elseif OBJ == (\d)", s)
                now = now and m[1] == "1"
            stack[-1] = (now, stack[-1][1] or now)
            continue
        elif word == ".endif":
            if stack.pop() is not None:
                continue
        if live:
            out.append(line)
    assert not stack
    return "".join(out)


def one_lane(joined):
    p = joined / "lanes.s"
    t = Text("lanes.s", settle(p.read_text()))
    t.cut("# The lookup loops of one and two lanes,", "#\n# A lane is five values", '''# The lookup loop. Intel syntax; System V calling convention; BMI1 and BMI2. `LANE local, name` at the end of the assembly makes
# `name_one`: `local` is what makes a label local in the object format.
''')
    t.put("# A lane is five values, each in a register or, where they run out, in the frame (`mem`):", "# A lane is five values, each in a register:")
    t.put("then `fr`, 48 bytes a lane: inp,", "then `fr`, 48 bytes: inp,")
    t.put("# What a loop returns: the lane that left, and 4 if its guard stopped it.", "# What the loop returns: 4 if the guard stopped it, else 0.")
    t.put("`again`: the last lane's,\n# which closes the loop.", "`again`: it\n# closes the loop.")
    t.put(" (from stop: -1 to -3, the symbols that count; for a stop in the frame, the address)", " (from stop: -1 to -3, the symbols that count)")
    t.put(" (from stop; for a stop in the frame, the address).", " (from stop).")
    t.cut(".macro TWO p, name\n", ".macro LANES local, name\n")
    t.put("    TWO     \\local, \\name\\()_two\n", "")
    t.put(".macro LANES local, name\n", ".macro LANE local, name\n")
    assert "mem" not in t.s and "OBJ" not in t.s and "TWO" not in t.s, "something of a second lane is left"
    p.write_text(t.s)
    macros = re.findall(r"^\.macro (\w+)", t.s, re.M)

    p = joined / "lanes.rs"
    t = Text("lanes.rs", p.read_text())
    t.put("//! The lookup loops: one lane, or two over two blocks. The assembly is in `lanes.s`.", "//! The lookup loop. The assembly is in `lanes.s`.")
    t.put("sound, for each lane, whenever a loop is entered or a run begins in it:", "sound whenever the loop is entered or a run begins in it:")
    t.put("/// Its mangled name is this build's own, and the lanes' names and labels are made from it:", "/// Its mangled name is this build's own, and the loop's name and labels are made from it:")
    t.cut("core::arch::global_asm!(", "\n/// Runs the lanes of `r`",
          'core::arch::global_asm!(include_str!("lanes.s"), "LANE .L{0}, {0}_lane", ' + ", ".join(f'".purgem {m}"' for m in macros) + ", sym HERE);\n")
    t.put("// (1: ELF. The macros' names are given back at the end, for the same reason.)", "// (The macros' names are given back at the end, for the same reason.)")
    t.cut("/// Runs the lanes of `r`", "/// How a block ended", '''/// Runs the lane until it cannot go on: `GUARD` if its run may read past the input's end, else 0, and it stands at an entry that is not for the loop
type Loop = unsafe extern "sysv64" fn(r: *mut Regs) -> u64;
const GUARD: u64 = 4;

/// The loop of `lanes.s`. Only the assembler knows its name, so it is asked for the address.
fn lane_loop() -> Loop {
    let f: *const ();
    // SAFETY: takes the address of the function that `LANE` has made, of this type, and does nothing else
    unsafe {
        core::arch::asm!("lea {0}, [rip + {1}_lane_one]", out(reg) f, sym HERE, options(pure, nomem, nostack, preserves_flags));
        std::mem::transmute::<*const (), Loop>(f)
    }
}

''')
    # counts for the price's table, which nobody reads here
    t.cut("/// Counts of the loop's exits", "/// A block between header and end")
    t.put("    pub exits: Exits,\n", "")
    t.put(" exits: Exits::default(),", "")
    t.sub(r"^ +self\.exits\.\w+ \+= 1;\n", "", 4)
    t.cut("/// Runs all of `l` until one has ended.", None, '''/// Runs the lane to its block's end
///
/// # Safety
/// It is from `Lane::new`, whose contract still holds.
pub unsafe fn run(l: &mut Lane) -> End {
    let lane = lane_loop();
    loop {
        if let Some(end) = l.end {
            return end;
        }
        // SAFETY: points 1 to 5 above; `new` or `go` has set the lane up
        let why = unsafe { lane(&mut l.r) };
        l.meet(why == GUARD);
    }
}
''')
    p.write_text(t.s)


READ = '''impl Decoder {
    /// The block at `bit`, which ends before `until` if it is sound: its symbols, the bit after it, and whether the lane has read them.
    /// It reads full blocks, where it can run, but for those of all 256 byte values. The shipped reader has the others, and what the lane leaves: from its first bit.
    fn read(
        &mut self,
        data: &[u8],
        bit: u64,
        until: u64,
        level: u32,
        k: Kernels,
    ) -> Option<(CompactSymbols, u64, bool)> {
        let data = item_window(data, bit);
        if until.saturating_sub(bit) < joined::FULL {
            tally!(Tiny);
        } else if joined::all_bytes(data, bit) {
            tally!(Wide);
        } else {
            if self.joined.is_none() {
                self.joined = Front::new(k).map(Box::new);
            }
            if let Some(front) = &mut self.joined {
                match front.read(Job { data, bit, until, level }, mem::take(&mut self.syms)) {
                    Ok((b, end)) => return Some((b, end, true)),
                    Err(syms) => self.syms = syms,
                }
            }
        }
        tally!(Asked);
        self.scan.fitted = true;
        let mut br = Bits::at(data, bit);
        let (CompactItem::Block(b), _) = block::read_item_compact_with_scratch(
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
        tally!(Reread);
        Some((b, br.bit_pos(), false))
    }

'''


def decoder(tree):
    joined = tree / "src/joined"
    for name in GLUE[1:4]:
        shutil.copy(HERE / "src" / name, tree / "src" / name)
    shutil.copy(HERE / "src/joined.rs", tree / "src/joined.rs")
    (tree / "src/placed/contiguous").mkdir(exist_ok=True)
    shutil.copy(HERE / "src/pool_tests.rs", tree / "src/placed/contiguous/pool_tests.rs")

    def edit(path, *changes):
        t = Text(path, (tree / path).read_text())
        for c in changes:
            t.put(*c)
        (tree / path).write_text(t.s)

    edit("Cargo.toml", ('check-cfg = ["cfg(mibz2_alternatives)"]', 'check-cfg = ["cfg(join_census)", "cfg(mibz2_alternatives)"]'))
    edit("src/lib.rs", ("mod huff;\n", "mod huff;\n// the direct placement's front end for full blocks: its own lookup loop, and the dense literal front\nmod joined;\n"
                        "#[cfg(join_census)]\n#[doc(hidden)]\npub use joined::census as join_census;\n"))
    # the shipped reader for the pool: room for what the block's own selectors allow. The lane's state would else be over a twentieth of what a small file takes
    edit("src/block.rs",
         ("    chunk: Box<[u8; CHUNK_LEN]>,\n    patches: Box<Patches>,\n}\n",
          "    chunk: Box<[u8; CHUNK_LEN]>,\n    patches: Box<Patches>,\n    /// whether a buffer for symbols is only made as large as the block's own selectors allow, and not as large as any block's may.\n"
          "    /// For a caller whose buffers are of the size of the blocks that they had: such a one would grow to twice that\n    pub(crate) fitted: bool,\n}\n"),
         ("            patches: Box::default(),\n        }\n", "            patches: Box::default(),\n            fitted: false,\n        }\n"),
         ("    if syms.bytes.capacity() < MAX_SYMS {\n        syms.bytes.reserve(MAX_SYMS);\n    }\n",
          "    if scratch.fitted {\n        let groups = scratch.runs[..n_runs].iter().map(|&(_, n)| usize::from(n));\n        syms.bytes.reserve_exact(groups.sum::<usize>() * GROUP);\n"
          "    } else if syms.bytes.capacity() < MAX_SYMS {\n        syms.bytes.reserve(MAX_SYMS);\n    }\n"))
    edit("src/placed/contiguous.rs",
         ("use crate::block::{self, CompactItem, Item, ScanScratch, SymBuf, BLOCK_MAGIC, END_MAGIC};\n",
          "use crate::block::{\n    self, CompactItem, CompactSymbols, Item, ScanScratch, SymBuf, BLOCK_MAGIC, END_MAGIC,\n};\n"),
         ("use crate::bwt::{InverseBwt, OpenCells};\n", "use crate::bwt::{InverseBwt, OpenCells};\nuse crate::joined::{self, tally, Front, Job};\n"),
         ("    scan: ScanScratch,\n    syms: SymBuf,\n", "    scan: ScanScratch,\n    syms: SymBuf,\n    /// made for the first full block, where the lane can run\n    joined: Option<Box<Front>>,\n"),
         ("impl Decoder {\n", READ),
         ("        bit: u64,\n        level: u32,\n        buf: &mut Buffer,\n", "        bit: u64,\n        until: u64,\n        level: u32,\n        buf: &mut Buffer,\n"),
         ('''        let mut br = Bits::at(item_window(data, bit), bit);
        let (CompactItem::Block(b), _) = block::read_item_compact_with_scratch(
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
''', "        let (b, end, by_lane) = self.read(data, bit, until, level, k)?;\n        let _ = by_lane; // (unused where there is no rank front)\n"),
         ("                if let Some(n) = runs::ranks::try_front(&b, &mut self.ranks, &mut s.rle, k, false) {\n",
          '''                let rows = match &mut self.joined {
                    Some(front) if by_lane => front.front(&b, &mut self.ranks, &mut s.rle, k),
                    _ => runs::ranks::try_front(&b, &mut self.ranks, &mut s.rle, k, false),
                };
                if let Some(n) = rows {
'''),
         ("end: br.bit_pos(),", "end,", 3),
         ("                    let plan = decoder.plan(data, bits[i], levels[i], &mut buf, k)?;\n",
          "                    let until = bits.get(i + 1).copied().unwrap_or(data.len() as u64 * 8);\n"
          "                    let plan = decoder.plan(data, bits[i], until, levels[i], &mut buf, k)?;\n"),
         ("\npub(crate) mod budget;\n", "\n#[cfg(all(test, not(miri)))]\nmod pool_tests;\n\npub(crate) mod budget;\n"),
         )
    # which way the ranks went (nothing without the cfg)
    t = Text("src/placed/contiguous.rs", (tree / "src/placed/contiguous.rs").read_text())
    i = t.s.index("s.inverse.try_program_ranks(")
    j = t.s.index("self.syms = b.syms;", i)
    t.s = t.s[:j] + "tally!(Built);\n                            " + t.s[j:]
    t.put("                            });\n                        }\n                    }\n                }\n            }\n",
          "                            });\n                        }\n                        tally!(NoRanks);\n                    } else {\n                        tally!(FewRows);\n                    }\n                }\n            }\n")
    (tree / "src/placed/contiguous.rs").write_text(t.s)


def make(tree, on=None, marks=False, probe=False):
    """The whole source tree, new, in `tree`."""
    join.base(tree)
    if on:
        join.apply(on, tree)
    joined = tree / "src/joined"
    joined.mkdir()
    join.tables(joined, marks)
    join.lanes(joined, marks)
    one_lane(joined)
    join.dense(joined, marks)
    decoder(tree)
    if marks:
        join.put_marks(tree, True)
    if probe:
        join.put_probe(tree)
    # by the toolchain that the tree pins, so everywhere the same
    subprocess.run(["rustfmt", "--edition", "2021", "--config", "skip_children=true", "src/joined.rs", "src/placed/contiguous.rs",
                    "src/placed/contiguous/pool_tests.rs", *sorted(str(p.relative_to(tree)) for p in joined.glob("*.rs"))], cwd=tree, check=True)


def patches(tmp):
    join.base(tmp / "a")
    make(tmp / "b")
    r = subprocess.run(["git", "diff", "--no-index", "--no-color", "--no-renames", "--no-prefix", "--full-index", "a", "b"], cwd=tmp, stdout=subprocess.PIPE,
                       env={**os.environ, "GIT_CEILING_DIRECTORIES": str(tmp.parent), "GIT_CONFIG_GLOBAL": "/dev/null"})
    assert r.returncode == 1
    out = tmp / "one.patch"
    out.write_bytes(r.stdout)
    # and back: the patch on a new base must give the same tree
    join.base(tmp / "c")
    join.apply(out, tmp / "c")
    want = join.identity(tmp / "b")
    assert join.identity(tmp / "c") == want != join.STOCK
    (HERE / "patches").mkdir(exist_ok=True)
    shutil.copy(out, HERE / "patches/one.patch")
    said = {"base": join.BASE, "stock": join.STOCK, "kernels": join.kernel_digests(),
            "glue": {g: hashlib.sha256((HERE / "src" / g).read_bytes()).hexdigest() for g in GLUE},
            "arms": {"one": {"tree": want, "patch": hashlib.sha256(r.stdout).hexdigest()}}}
    (HERE / "patches/digests.json").write_text(json.dumps(said, indent=1) + "\n")
    print("one", want)


if __name__ == "__main__":
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    a.add_argument("to", nargs="?", type=pathlib.Path)
    a.add_argument("--on", type=pathlib.Path)
    a.add_argument("--marks", action="store_true")
    a.add_argument("--probe", action="store_true")
    a.add_argument("--kernels", type=pathlib.Path, default=join.FROM)
    a.add_argument("--patches", action="store_true")
    a = a.parse_args()
    join.FROM = a.kernels.resolve()
    with tempfile.TemporaryDirectory(prefix="one-") as tmp:
        tmp = pathlib.Path(tmp).resolve()
        if a.patches:
            patches(tmp)
            sys.exit()
        make(tmp / "tree", a.on, a.marks, a.probe)
        to = (a.to or join.ROOT / "target/cfe-join/src-one").resolve()
        join.place(tmp / "tree", to)
        print(to, join.identity(to))
