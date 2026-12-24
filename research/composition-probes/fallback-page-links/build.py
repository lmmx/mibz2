"""Build disposable trees only. Usage from repo root: build.py scratch arm [rev]."""
import shutil
import subprocess
import sys
from pathlib import Path

here = Path(__file__).resolve().parent
scratch, arm = Path(sys.argv[1]).resolve(), sys.argv[2]
pin = sys.argv[3] if len(sys.argv) > 3 else "371555799c7d587f57388020af37941104d6e313"
dest = scratch / ("copy-" + arm)
dest.mkdir(parents=True, exist_ok=True)
subprocess.run(["tar", "xf", "-", "-C", dest], input=subprocess.check_output(
    ["git", "archive", pin, "Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "src", "examples", "tests", "benches", "README.md"]), check=True)
shutil.copy(here / "drive.rs", dest / "examples/laps.rs")
bwt = dest / "src/bwt.rs"
fn = bwt.read_text()
begin = "        if !crate::runs::fill(r, n, &mut self.tt, k) {"
end = "        walk_back_room_with_kernels(&mut self.tt, orig_ptr, out, &mut self.seg, k);"
assert fn.count("\n" + begin) == fn.count("\n" + end) == 1
if arm == "oracle":
    fn = fn.replace(begin, "        let now = std::time::Instant::now();\n" + begin, 1)
    fn = fn.replace(end, """        let c = now.elapsed().as_nanos();
        let start = std::time::Instant::now();
""" + end + """
        let e = start.elapsed().as_nanos();
        let start = std::time::Instant::now();
        let mut supplied = Vec::with_capacity(n);
        supplied.extend_from_slice(std::hint::black_box(out));
        std::hint::black_box(&supplied);
        let copy = start.elapsed().as_nanos();
        let mut freq = [0usize; 256];
        for &v in r.records() { freq[(v >> 8) as usize] += (v & 255) as usize; }
        let size = freq.iter().map(|f| f.next_multiple_of(256)).sum::<usize>();
        eprintln!("B {n} {} {orig_ptr} {size} {c} {e} {copy}",r.records().len());
        if r.records().len()*64 < n && std::env::var_os("DUMP_LF").is_some() {
            use std::io::Write;
            let mut f=std::fs::OpenOptions::new().append(true).create(true).open(std::env::var("DUMP_LF").unwrap()).unwrap();
            f.write_all(&(n as u32).to_le_bytes()).unwrap();
            f.write_all(&orig_ptr.to_le_bytes()).unwrap();
            for &v in &self.tt.0 { f.write_all(&v.to_le_bytes()).unwrap(); }
        }""".replace("let mut f=std::fs", "let f=std::fs").replace("f.write_all(&(n", "let mut f=std::io::BufWriter::new(f); f.write_all(&(n"), 1)
elif arm != "base":
    raise ValueError(arm)
bwt.write_text(fn)
subprocess.run(["cargo", "build", "--locked", "--release", "--example", "laps", "--target-dir", scratch / "build"], cwd=dest, check=True)
shutil.copy(scratch / "build/release/examples/laps", scratch / arm)
