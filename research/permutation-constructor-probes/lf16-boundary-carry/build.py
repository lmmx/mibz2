"""From the repo root build an isolated, pinned decoder and return a pair of drivers."""

import runpy
import shutil
import subprocess as sp
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
OLD = ROOT / "research/composition-probes/tiled-lf16"
BASE = "371555799c7d587f57388020af37941104d6e313"
HARNESS = (
    "f59ba1cd8f469e4831de0a7a4b8edf6bff66d4d1:research/composition-probes/fallback-page-links/"
)


def git(*args):
    """Retrieve a pinned source or fail."""
    return sp.check_output(["git", *args], cwd=ROOT)


def harness(file):
    """Read the pressure experiment's pinned caller."""
    return git("show", HARNESS + file).decode()


def once(text, old, new):
    """Fail if the integration point changed or is ambiguous."""
    if text.count(old) != 1:
        raise ValueError(old)
    return text.replace(old, new)


def previous():
    """Same program with the second paid patch, including the generic checks."""
    git("diff", "--quiet", BASE, "--", str(OLD))
    stage = runpy.run_path(OLD / "stage.py")
    old = sp.run(
        ["patch", "-s", "--fuzz=0", "-o", "-", str(OLD / "construct.rs")],
        text=True,
        input=(OLD / "fast.patch").read_text(),
        check=True,
        capture_output=True,
    )
    return stage["kernel"](True) + old.stdout


def drivers(dest):
    """Release reader, same options and output checks as the pressure experiment."""
    drive = once(harness("drive.rs"), "a[2].parse()", "a[2].trim_start_matches('w').parse()")
    drive = once(
        drive,
        "} else {\n        mibz2::BzReader::parallel(",
        """} else if a[2].starts_with('w') {
        mibz2::BzReader::parallel_workers(
            std::io::Cursor::new(input), workers, 4 * workers, mibz2::Kernels::detect(), true
        )
    } else {
        mibz2::BzReader::parallel(""",
    )
    (dest / "examples/links.rs").write_text(drive)
    (dest / "examples/links_errors.rs").write_text(harness("errors.rs"))


def edit(dest, kind, mode):
    """Insert the matched builder, reader and optional measurements."""
    if kind == "base" and mode == "":
        return
    src = dest / "src"
    runs = src / "runs.rs"
    with runs.open("a") as f:
        f.write("""
impl Runs {
    pub(crate) fn checked_counts(&self,n:usize) -> Option<&[u32;256]> {
        (self.trusted && self.len == n).then_some(&self.counts)
    }
}
""")
    bwt = src / "bwt.rs"
    s = bwt.read_text()
    if mode == "clock":
        # Reuse the release trace clock verbatim, as in #3513. Avoid enabling
        # other instrumentation or a new foreign-function interface.
        trace = (src / "trace.rs").read_text()
        s += "\nconst UNREAD:u64 = u64::MAX;\n"
        s += trace[
            trace.index("pub fn thread_cpu_ns()") : trace.index("/// A thread's `schedstat`")
        ]
    if kind != "base":
        s += "\nmod pages;\n"
        s = once(s, "pub struct Segmented {", "pub struct Segmented {\n    pages: pages::Pages,")
        (src / "bwt").mkdir(exist_ok=True)
        code = previous()
        if kind in ("carry", "cuts"):
            code += (HERE / (kind + ".rs")).read_text()
        elif kind != "dynamic":
            raise ValueError(kind)
        (src / "bwt/pages.rs").write_text(code)
    body = """        if !crate::runs::fill(r, n, &mut self.tt, k) {
            return false;
        }
        walk_back_room_with_kernels(&mut self.tt, orig_ptr, out, &mut self.seg, k);"""
    header = """        if (131072..=900000).contains(&n) && (orig_ptr as usize)<n {
            if let Some(_counts)=r.checked_counts(n) {
"""
    make = """                assert!(self.pages.construct(n, _counts, pages::Input::Runs(r.records())));
"""
    walk = "                pages::paged_walk(&mut self.pages, orig_ptr, out, &mut self.seg);\n"
    if kind in ("carry", "cuts"):
        make = f"                assert!(self.pages.{kind}::<false>(n,_counts,r.records()));\n"
    extra = "0"
    if kind == "base":
        make = "                assert!(crate::runs::fill(r,n,&mut self.tt,k));\n"
        walk = "                walk_back_room_with_kernels(&mut self.tt,orig_ptr,out,&mut self.seg,k);\n"
    else:
        extra = "2*self.pages.words.capacity() + 4*self.pages.base.capacity()"
    tail = "                return true;\n            }\n        }\n"
    if mode == "clock":
        header = (
            """        let t0 = (thread_cpu_ns(), std::time::Instant::now());
"""
            + header
        )
        make += "                let t1 = (thread_cpu_ns(), std::time::Instant::now());\n"
        walk += """                let t2 = (thread_cpu_ns(), std::time::Instant::now());
                assert!(t2.0 < UNREAD);
                let z=&self.seg;
                let seg=z.bufs.iter().map(|b| b.capacity()).sum::<usize>()+
                    z.bufs.capacity()*std::mem::size_of::<Vec<u8>>() +
                    z.starts.capacity()*4 + z.bitmap.capacity()*8 +
                    z.next.capacity()*std::mem::size_of::<usize>();
                eprintln!("B {n} {} {orig_ptr} {} {} {} {} {} {} {seg} {}",
                    r.records().len(),t1.0-t0.0,t2.0-t1.0,
                    t1.1.duration_since(t0.1).as_nanos(),t2.1.duration_since(t1.1).as_nanos(),
                    4*self.tt.0.capacity(),EXTRA_BYTES,out.capacity());
""".replace("EXTRA_BYTES", extra)
    elif mode == "check":
        assert kind != "base"
        make += """                assert!(crate::runs::fill(r,n,&mut self.tt,k));
                assert!(self.pages.matches(&self.tt.0));
                let mut expected = Vec::new();
                walk_back(&self.tt, orig_ptr, &mut expected);
"""
        walk += """                assert!(self.pages.matches(&self.tt.0));
                assert!(*out == expected && out.len() == n);
                eprintln!("OK {n} {} {orig_ptr}",r.records().len());
"""
    else:
        assert mode == ""
    bwt.write_text(once(s, body, header + make + walk + tail + body))


def build(folder, arm):
    """Only archive the necessary files. Keep all products outside the checkout."""
    scratch = Path(folder).resolve()
    assert not scratch.is_relative_to(ROOT) and not ROOT.is_relative_to(scratch)
    dest = scratch / ("copy-" + arm)
    dest.mkdir(parents=True)
    sp.run(
        ["tar", "xf", "-", "-C", dest],
        input=git(
            "archive",
            BASE,
            "Cargo.toml",
            "Cargo.lock",
            "rust-toolchain.toml",
            "src",
            "examples",
            "tests",
            "benches",
            "README.md",
        ),
        check=True,
    )
    drivers(dest)
    kind, _, mode = arm.partition("-")
    edit(dest, kind, mode)
    sp.run(
        [
            "cargo",
            "build",
            "--locked",
            "--release",
            "--example",
            "links",
            "--example",
            "links_errors",
            "--target-dir",
            scratch / "build",
        ],
        cwd=dest,
        check=True,
    )
    examples = scratch / "build/release/examples"
    shutil.copy(examples / "links", scratch / arm)
    shutil.copy(examples / "links_errors", scratch / (arm + "-errors"))


if __name__ == "__main__":
    build(*sys.argv[1:])
