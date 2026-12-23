"""Use the exact distance and tile builders from the two preceding probes."""

import importlib.util
import subprocess as sp
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BASE = "a206616f69a716ac055a99a61214fd660d80010a"
D = "a1405d9c0828d858d85877c8ba040ed77d635ea8"
PD = "research/composition-probes/dated-mtf"
T = HERE.parent / "tiled-lf16"


def git(*args):
    return sp.check_output(["git", *args], cwd=ROOT)


def replace(s, old, new, n=1):
    assert s.count(old) == n, old
    return s.replace(old, new)


def program(s):
    s = replace(
        s,
        "use super::{ErrorKind, MAX_RUN_WEIGHT};",
        "use crate::ErrorKind; const MAX_RUN_WEIGHT:u32=2*1024*1024;",
    )
    a = s.index("/// # Safety\n/// AVX2 and BMI2 must be available.")
    direct = s[a:]
    direct = replace(
        direct, "pub(super) unsafe fn fill(", "pub(super) unsafe fn direct("
    )
    direct = (
        direct[: direct.index("    ll:")]
        + """    words:&mut [u16],
    sink:&mut super::Sink<'_>,
) -> Result<usize, ErrorKind> {
"""
        + direct[direct.index("    let (mut q, mut data)") :]
    )
    direct = (
        direct[: direct.index("    let result =")]
        + direct[direct.index("        for at in pos256") :]
    )
    direct = direct[: direct.index("    })();")] + "}\n"
    direct = replace(
        direct,
        "counts[q.head as usize] += run;\n                    out[n..next].fill(std::mem::MaybeUninit::new(q.head));",
        "sink.copies(n,next,q.head,words)?;",
    )
    for spaces in (20, 16):
        lead = " " * spaces
        direct = replace(
            direct,
            "if n >= max {\n"
            + lead
            + "    return Err(ErrorKind::BlockTooLong);\n"
            + lead
            + "}\n"
            + lead
            + "// SAFETY:",
            "// SAFETY:",
        )
        direct = replace(
            direct,
            "counts[c as usize] += 1;\n" + lead + "out[n].write(c);",
            "sink.put(n,c,words)?;",
        )
    return s + "\n" + direct


def cursor(s):
    q = s[: s.index("/// # Safety\n/// AVX2 and BMI2 must be available.")]
    q = q.replace(
        "use super::{ErrorKind, MAX_RUN_WEIGHT};",
        "use crate::ErrorKind; const MAX_RUN_WEIGHT:u32=2*1024*1024;",
    )
    q = replace(q, "[u8; 2048]", "[u16; 2048]", 2)
    q = replace(q, "head: u8,", "head: u16,")
    q = replace(q, "fn new(a: &[u8; 256])", "fn new()")
    q = replace(q, "head: a[0],", "head: 0,")
    q = replace(q, "a[256 - j]", "((256 - j) as u16)<<7")
    q = replace(q, "rank: u8) -> u8", "rank: u8) -> u16")
    return q + (HERE / "cursor.rs").read_text()


def groups(s):
    c = cursor(s)
    a = c.index("                // SAFETY: caller supplies the ISA and s>=2.")
    b = c.index("                span = tail;", a) + len("                span = tail;")
    c = replace(c, "while let Some((&s, tail))", "while let Some((&s, _ail))")
    c = (
        c[:a]
        + """                let len=span.len().min(64-(q.next&63)).min(end-n);
                // SAFETY: emit requires both target features.
                let count=unsafe{ group(&mut q,&mut data,&mut table,&span[..len],&mut words[n..n+len]) };
                debug_assert!(count>0);
                n+=count;
                span=&span[count..];"""
        + c[b:]
    )
    return c + (HERE / "groups.rs").read_text()


def build(dest, mode):
    dest = dest.resolve()
    assert dest.is_relative_to(ROOT / "target")
    dest.mkdir(parents=True)
    spec = importlib.util.spec_from_file_location("tiles", T / "stage.py")
    tile = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(tile)
    for ref in (D, tile.BASE, tile.LF):
        git("diff", "--quiet", ref, BASE, "--", "src")
    git("diff", "--quiet", BASE, "--", str(T.relative_to(ROOT)))
    sp.run(
        ["tar", "-x"],
        input=git("archive", BASE, "src", "Cargo.toml", "README.md"),
        cwd=dest,
        check=True,
    )
    src = dest / "src"
    t = src / "bwt"
    t.mkdir(exist_ok=True)
    with (src / "bwt.rs").open("a") as f:
        f.write(
            "\nmod stop {\n"
            + tile.get("stop.rs").replace(
                "pub(super) fn ramp_walk", "pub(crate) fn ramp_walk"
            )
            + "\n}\npub(crate) use stop::ramp_walk;\npub(crate) mod pages;\n"
        )
    dates = git("show", D + ":" + PD + "/split.rs").decode()
    s = tile.kernel(True) + tile.local("construct.rs")
    dated = program(dates)
    if mode in ("cursor", "groups"):
        s += (
            "\nmod carry {\n"
            + (groups(dates) if mode == "groups" else cursor(dates))
            + "\n}\n"
        )
        dated = dated[
            : dated.rindex("/// # Safety\n/// AVX2 and BMI2 must be available.")
        ]
    elif mode == "origin":
        s += (HERE / "origin.rs").read_text()
    else:
        raise ValueError(mode)
    s += (
        "\nmod dated {\n"
        + dated
        + "\n}\npub(crate) unsafe fn column(b:&crate::block::CompactSymbols,ll:&mut Vec<u8>,cnt:&mut [u32;256])->Result<usize,crate::ErrorKind>{ unsafe {dated::fill(&b.seq_to_unseq,b.max_len,&b.syms.bytes,&b.syms.pos256,ll,cnt)} }\n"
    )
    (t / "pages.rs").write_text(s)
    prefix = tile.get("driver.rs").split("#[inline(never)]")[0]
    clock = (src / "trace.rs").read_text()
    prefix += (
        "\nconst UNREAD:u64=u64::MAX;\n"
        + clock[
            clock.index("pub fn thread_cpu_ns()") : clock.index(
                "/// A thread's `schedstat`"
            )
        ]
    )
    with (src / "lib.rs").open("a") as f:
        f.write("\n" + prefix + (HERE / "driver.rs").read_text())
    sp.run(
        [
            "rustc",
            "--edition=2021",
            "-Copt-level=3",
            "-Ccodegen-units=1",
            "-Ctarget-cpu=haswell",
            "-Cllvm-args=-x86-branches-within-32B-boundaries",
            "--cfg",
            'feature="out-scratch-flat"',
            "--crate-name",
            "mibz2",
            "src/lib.rs",
            "-o",
            "probe",
        ],
        cwd=dest,
        check=True,
    )


if __name__ == "__main__":
    build(Path(sys.argv[1]), sys.argv[2] if len(sys.argv) > 2 else "origin")
