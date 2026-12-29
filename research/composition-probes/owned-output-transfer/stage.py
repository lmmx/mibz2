"""Stage pinned sources outside the checkout. No root edits."""

import argparse
import shutil
import subprocess as sp
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
PIN = "cb1d3f1beb1ce35c269798c526f4488a40e6f488"
C = "src/placed/contiguous.rs"
B = "src/placed/contiguous/budget.rs"
P = "src/open/out_tail_tour/program.rs"


def edit(file, old, new):
    """Replace a unique source fragment or fail on drift."""
    f = work / file
    s = f.read_text()
    if s.count(old) != 1:
        raise ValueError((file, old, s.count(old)))
    f.write_text(s.replace(old, new))


def trace():
    """Instrument logical movement and construction in the isolated tree."""
    extra = {"envelope": ", shape.nominal", "coverage": ", shape.suggested"}.get(
        next((v for v in parts if v in ("coverage", "envelope")), None), ""
    )
    edit(
        B,
        "let mut dst = first(shape.capacity.min(limit)" + extra + ")?;",
        """let born=std::time::Instant::now();
    let mut dst = first(shape.capacity.min(limit)NOMINAL)?;
    let mut construct=born.elapsed().as_nanos();
    let initial=dst.len(); let mut epochs=1usize;""".replace("NOMINAL", extra),
    )
    growth = "grow_toward(&mut dst, at, want, grown.max(want).min(limit), &mut extend)?;"
    edit(
        B,
        growth,
        "let tick=std::time::Instant::now(); epochs+=1; "
        + growth
        + " construct+=tick.elapsed().as_nanos();",
    )
    edit(
        B,
        "dst.shrink_to_fit();",
        """let shrink=std::time::Instant::now();
    dst.shrink_to_fit();
    let shrink_ns=shrink.elapsed().as_nanos();
    eprintln!("dst {initial} {epochs} {construct} {shrink_ns}");""",
    )
    edit(
        B,
        "fresh[..at].copy_from_slice(&dst[..at]);",
        """crate::meter(1,at);
            fresh[..at].copy_from_slice(&dst[..at]);""",
    )
    edit(
        B,
        "super::grow(dst, n)",
        """crate::meter(2,n-dst.len());
    super::grow(dst, n)""",
    )
    edit(
        P,
        "scratch.resize(bytes, 0);",
        """crate::meter(0, bytes-scratch.len());
            scratch.resize(bytes, 0);""",
    )
    edit(
        C,
        "mem::swap(&mut buf.pre, &mut s.ll);",
        """crate::meter(3,n);
                crate::meter(4,buf.pre.len().saturating_sub(n));
                mem::swap(&mut buf.pre, &mut s.ll);""",
    )
    edit(
        C,
        "let plan = decoder.plan(data, bits[i], levels[i], &mut buf, k)?;",
        """let old=buf.pre.len();
                    let tick=std::time::Instant::now();
                    let plan = decoder.plan(data, bits[i], levels[i], &mut buf, k)?;
                    crate::meter(5,tick.elapsed().as_nanos() as usize);
                    if plan.len<=65536 {crate::meter(6,plan.len);crate::meter(7,old.saturating_sub(buf.pre.len()));}
                    if buf.program.as_ref().is_some_and(|p|p.len>0){crate::meter(8,plan.len);}""",
    )
    with (work / "src/lib.rs").open("a") as f:
        f.write("""
use std::sync::atomic::AtomicU64 as Counter;
static COUNTS:[Counter;12]=[const {Counter::new(0)};12];
fn meter(i:usize,n:usize){COUNTS[i].fetch_add(n as u64,std::sync::atomic::Ordering::Relaxed);}
pub fn counts(){eprintln!("counts {:?}",COUNTS.each_ref().map(|c|c.load(std::sync::atomic::Ordering::Relaxed)));}
""")
    edit("examples/transfer.rs", "let after = usage();", "let after = usage(); mibz2::counts();")


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    p.add_argument("work", type=Path)
    p.add_argument("arm", help="base, patch stem, or tape+growth")
    p.add_argument("--perf", action="store_true")
    p.add_argument("--trace", action="store_true")
    a = p.parse_args()
    parts = [] if a.arm == "base" else a.arm.split("+")
    if set(parts) - {p.stem for p in (HERE / "patches").glob("*.patch")}:
        p.error("unknown patch")
    work = a.work.resolve()
    work.mkdir(parents=True)
    paths = [
        "src",
        "Cargo.toml",
        "Cargo.lock",
        "README.md",
        "examples",
        "tests",
        "benches",
        "rust-toolchain.toml",
    ]
    data = sp.check_output(["git", "archive", PIN, *paths], cwd=ROOT)
    sp.run(["tar", "x", "-C", work], input=data, check=True)
    shutil.copy(HERE / "probe.rs", work / "examples/transfer.rs")
    with (work / "src/lib.rs").open("a") as f:
        f.write("""
pub fn forced(d:&[u8],n:usize)->Option<(Vec<u8>,usize)>{
 placed::contiguous::budget::attempt_budget(d,n,placed::contiguous::MAX_OUTPUT)
}
pub fn admitted(d:&[u8],n:usize)->Option<(Vec<u8>,usize)>{decode_parallel_direct(d,n)}
""")
    shutil.copy(HERE / "audit.rs", work / "examples/transfer_audit.rs")
    for part in parts:
        patch = HERE / "patches" / (part + ".patch")
        sp.run(["patch", "-s", "--fuzz=0", "--batch", "-p1", "-i", patch], cwd=work, check=True)
    if a.perf:
        if a.trace:
            p.error("do not instrument physical timings")
        f = "examples/transfer.rs"
        edit(f, "fn main() {", (HERE / "gate.rs").read_text() + "\nfn main() {")
        edit(
            f,
            "let before = usage();",
            'let mut gate = Gate::new(); let before = usage(); gate.command("enable");',
        )
        edit(f, "let after = usage();", 'gate.command("disable"); let after = usage();')
    if a.trace:
        trace()
        if "prefix" in parts:
            edit(C, "buf.used = Some(count);", "crate::meter(9,count); buf.used = Some(count);")
        if a.arm.startswith("inline") or "ring" in parts:
            edit(
                C,
                "let old=buf.pre.len();",
                "crate::meter(10,2*mem::size_of::<Option<Packet>>()); let old=buf.pre.len();".replace(
                    "Option<Packet>",
                    "Option<(usize, Packet)>" if "ring" in parts else "Option<Packet>",
                ),
            )
            edit(
                C,
                "let mut bytes = [0; SHORT_JOB];",
                "crate::meter(9, plan.len); crate::meter(11,SHORT_JOB); let mut bytes = [0; SHORT_JOB];",
            )
