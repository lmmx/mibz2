"""Build separate allocation, retained-at-idle, guard, exact and VM probes."""
from pathlib import Path
import shutil
import subprocess
import sys

here = Path(__file__).resolve().parent
cfe = here.parent / "compressed-front-end"
work = Path(sys.argv[1]).resolve()
for name in sys.argv[2:]:
    tree = work / name
    root = work / "probe" / name
    code = root / "src/bin"
    code.mkdir(parents=True, exist_ok=True)
    src = root / "tree"
    if src.exists():
        raise SystemExit(f"use a fresh probe directory for {name}")
    shutil.copytree(tree, src, ignore=shutil.ignore_patterns("target"))
    def edit(p, old, new):
        s = p.read_text()
        assert s.count(old) == 1, (p, old)
        p.write_text(s.replace(old, new))
    # Same split point as fused/memory/build.sh. A second optional hook
    # samples allocations when a single worker has returned its last buffer.
    p = src / "src/placed/contiguous.rs"
    edit(p, "pub use budget::decode_direct_within;", """pub use budget::{decode_direct_within, REFUSED};
pub static IDLE: std::sync::OnceLock<fn()> = std::sync::OnceLock::new();""")
    end = "if st.failed || st.need != 0 || i == st.pending.len() {"
    edit(p, end, end + """
                if !st.failed && st.need == 0 {
                    if let Some(f) = IDLE.get() { f(); }
                }""")
    p = src / "src/placed/contiguous/budget.rs"
    anchor = "None => {\n            crate::decode_parallel_shaped(data, threads, crate::whole::Shape::for_input(data.len()))"
    edit(p, anchor, anchor.replace("crate::", "if let Some(f) = REFUSED.get() { f(); }\n            crate::", 1))
    edit(p, "/// Benchmarks: the direct contiguous attempt wherever this runs", """pub static REFUSED: std::sync::OnceLock<fn()> = std::sync::OnceLock::new();
/// Benchmarks: the direct contiguous attempt wherever this runs""")
    p = code / "split.rs"
    shutil.copy(cfe / "fused/memory/split.rs", p)
    edit(p, "fn main() {", """static END: AtomicUsize = AtomicUsize::new(0);
fn idle() { END.store(NOW.load(SeqCst), SeqCst); }
fn main() {
    if std::env::var_os("RETAINED").is_some() {
        mibz2::placed::contiguous::IDLE.set(idle).unwrap();
    }""")
    edit(p, "let before = NOW.load(SeqCst);", """let before = NOW.load(SeqCst);
                END.store(0, SeqCst);""")
    edit(p, 'format!("{m}/-/-")', '''if std::env::var_os("RETAINED").is_some() {
                    format!("{m}/idle/{}", END.load(SeqCst).checked_sub(before).unwrap())
                } else { format!("{m}/-/-") }''')
    shutil.copy(cfe / "fused/tests/guard.rs", code)
    shutil.copy(cfe / "join/tests/compare/main.rs", code / "compare.rs")
    shutil.copy(cfe / "join/meter/rust/meter_bytes.rs", code / "bytes.rs")
    (root / "Cargo.toml").write_text('''[package]
name = "probes"
version = "0.0.0"
edition = "2021"
[dependencies]
mibz2 = { path = "tree" }
[workspace]
[lints.rust]
unexpected_cfgs = "allow"
''')
    subprocess.run(["cargo", "build", "--offline", "--release"], cwd=root, check=True)
    dest = work / "bin"
    dest.mkdir(exist_ok=True)
    for b in ("split", "guard", "compare", "bytes"):
        shutil.copy(root / "target/release" / b, dest / f"{b}-{name}")
