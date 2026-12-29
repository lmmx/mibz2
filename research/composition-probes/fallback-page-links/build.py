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
subprocess.run(
    ["tar", "xf", "-", "-C", dest],
    input=subprocess.check_output(
        [
            "git",
            "archive",
            pin,
            "Cargo.toml",
            "Cargo.lock",
            "rust-toolchain.toml",
            "src",
            "examples",
            "tests",
            "benches",
            "README.md",
        ]
    ),
    check=True,
)
driver = (here / "drive.rs").read_text()
if "--pressure" in sys.argv[4:]:
    driver = driver.replace("a[2].parse()", "a[2].trim_start_matches('w').parse()")
    driver = driver.replace(
        "} else {\n        mibz2::BzReader::parallel(",
        """} else if a[2].starts_with('w') {
        mibz2::BzReader::parallel_workers(
            std::io::Cursor::new(input), workers, 4 * workers, mibz2::Kernels::detect(), true
        )
    } else {
        mibz2::BzReader::parallel(""",
    )
    assert "BzReader::parallel_workers(" in driver
(dest / "examples/laps.rs").write_text(driver)
shutil.copy(here / "errors.rs", dest / "examples/laps_errors.rs")
bwt = dest / "src/bwt.rs"
fn = bwt.read_text()
begin = "        if !crate::runs::fill(r, n, &mut self.tt, k) {"
end = "        walk_back_room_with_kernels(&mut self.tt, orig_ptr, out, &mut self.seg, k);"
assert fn.count("\n" + begin) == fn.count("\n" + end) == 1
if arm == "oracle":
    fn = fn.replace(begin, "        let now = std::time::Instant::now();\n" + begin, 1)
    fn = fn.replace(
        end,
        """        let c = now.elapsed().as_nanos();
        let start = std::time::Instant::now();
"""
        + end
        + """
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
        }""".replace("let mut f=std::fs", "let f=std::fs").replace(
            "f.write_all(&(n", "let mut f=std::io::BufWriter::new(f); f.write_all(&(n"
        ),
        1,
    )
elif arm in (
    "guarded",
    "laps-count",
    "paired",
    "paired-clock",
    "six",
    "six-clock",
    "cursor",
    "cursor-clock",
    "staged",
    "staged-clock",
):
    runs = dest / "src/runs.rs"
    runs.write_text(
        runs.read_text().replace(
            "impl Runs {",
            """impl Runs {
    pub(crate) fn checked_counts(&self,n:usize)->Option<&[u32;256]>{
        (self.trusted && self.len==n).then_some(&self.counts)
    }
""",
            1,
        )
    )
    if arm.startswith(("paired", "six", "cursor", "staged")):
        src = (here / "paired.rs").read_text()
        if arm.startswith(("six", "cursor", "staged")):
            i = src.index("        let mut f = 0;")
            j = src.index("        Self {", i)
            src = (
                src[:i]
                + "        fill(&mut t,records,&mut next,&ends,&gaps);\n"
                + src[j:]
                + (here / (arm.split("-")[0] + ".rs")).read_text()
            )
        if arm.startswith("cursor"):
            edits = [
                ("; 4096]", "; 10240]"),
                ("(count + 255) & !255", "(count + 511) & !511"),
                ("next[c] >> 8", "next[c]*5 >> 9"),
                ("phys >> 8", "phys*5 >> 9"),
                ("tab.first[(r >> 8)", "tab.first[(r*5 >> 9)"),
                ("init[i] = load(&tab.t, r);", "init[i] = load(&tab.t, r)*5;"),
                ("let q = load(t, r);", "let q = read_nibbles(t, r);"),
                ("tile[h][j] = first[(r >> 8)", "tile[h][j] = first[(r >> 9)"),
                ("rows[h] = q;", "rows[h] = q*5;"),
                ("load(t, rows[i])", "read_nibbles(t, rows[i])"),
            ]
            for old, new in edits:
                assert old in src
                src = src.replace(old, new)
        if arm.endswith("-clock"):
            src = src.replace(
                "let mut tab = Table::build",
                "let start=std::time::Instant::now();let mut tab=Table::build",
            ).replace(
                "walk(&mut tab, n, p, s, out, k)",
                """let c=start.elapsed().as_nanos();
    let now=std::time::Instant::now();
    walk(&mut tab,n,p,s,out,k);
    let e=now.elapsed().as_nanos();
    eprintln!("P {n} {} {p} {} {c} {e}",rec.len(),tab.t.len());""",
            )
        (dest / "src/bwt_paired.rs").write_text(src)
        fn += '\n#[path="bwt_paired.rs"] mod paired;\n'
        fn = fn.replace(
            begin,
            """        if (65536..=900000).contains(&n) && (orig_ptr as usize)<n && r.records().len()*64>=n {
            if let Some(counts)=r.checked_counts(n){
                paired::invert(r.records(),counts,n,orig_ptr,&mut self.seg,out,k);
                return true
            }
        }
"""
            + begin,
            1,
        )
    else:
        shutil.copy(here / "laps.rs", dest / "src/bwt_laps.rs")
        fn += '\n#[path="bwt_laps.rs"] mod laps;\n'
        fn = fn.replace(
            begin,
            """        if (65536..=900000).contains(&n) && (orig_ptr as usize)<n && r.records().len()*64<n {
            if let Some(counts)=r.checked_counts(n){
                let ok = laps::invert(r.records(),counts,n,orig_ptr,out);
                CLOCK
                if ok {return true}
            }
        }
""".replace("CLOCK", 'eprintln!("L {n} {ok}");' if arm.endswith("-count") else "")
            + begin,
            1,
        )
elif arm != "base":
    raise ValueError(arm)
bwt.write_text(fn)
subprocess.run(
    [
        "cargo",
        "build",
        "--locked",
        "--release",
        "--example",
        "laps",
        "--example",
        "laps_errors",
        "--target-dir",
        scratch / "build",
    ],
    cwd=dest,
    check=True,
)
shutil.copy(scratch / "build/release/examples/laps", scratch / arm)
shutil.copy(scratch / "build/release/examples/laps_errors", scratch / (arm + "-errors"))
