"""Count real route entries in a separate untimed copy of the combined reader."""

import argparse
import subprocess as sp
from pathlib import Path

from build import build

STATS = """
static ACCESSES: [std::sync::atomic::AtomicUsize; 10] =
    [const {std::sync::atomic::AtomicUsize::new(0)}; 10];
fn contact(k:usize, n:usize) {
    ACCESSES[k*2].fetch_add(1,std::sync::atomic::Ordering::Relaxed);
    ACCESSES[k*2+1].fetch_add(n,std::sync::atomic::Ordering::Relaxed);
}
fn main(){
    use std::io::Read;
    let args:Vec<_>=std::env::args().collect();
    let mut r=BzReader::parallel(std::fs::File::open(&args[1]).unwrap(),
        args[2].parse().unwrap());
    let mut buf=vec![0u8;4*1024*1024];
    let mut n=0usize;
    loop {
        let k=r.read(&mut buf).unwrap();
        if k==0 {break;}
        std::hint::black_box(&buf[..k]);
        n+=k;
    }
    print!("{}", n);
    for stat in &ACCESSES {
        print!(" {}",stat.load(std::sync::atomic::Ordering::Relaxed));
    }
    println!();
}
"""


def once(f, key, value):
    s = f.read_text()
    if s.count(key) != 1:
        raise ValueError(key)
    f.write_text(s.replace(key, value))


def trace(base, inputs):
    build(base, "dates-lf")
    crate = (base / "dates-lf").resolve()
    src = crate / "src"
    key = 'if dates::prefer(bytes) && std::is_x86_feature_detected!("bmi2") {'
    once(
        src / "mtf.rs",
        key,
        "crate::contact(0, bytes.len()); " + key + " crate::contact(1,bytes.len());",
    )
    key = "if !(MIN_SEGMENTED..=900_000).contains(&n) {"
    f = src / "bwt/stop.rs"
    once(f, key, "crate::contact(2,n); " + key)
    key = "    walk(tt, p, out, s);"
    once(f, key, "crate::contact(3,n); " + key)
    key = "if ran.is_some() {"
    once(src / "open.rs", key, key + " crate::contact(4,n);")
    with (src / "lib.rs").open("a") as dest:
        dest.write(STATS)
    sp.run(
        [
            "rustc",
            "--edition",
            "2021",
            "--crate-name",
            "mibz2",
            "--cfg",
            'feature="out-scratch-flat"',
            "-O",
            "-Ccodegen-units=1",
            "src/lib.rs",
            "-o",
            "trace",
        ],
        cwd=crate,
        check=True,
    )
    print(
        "file threads output mtf symbols dates symbols fallback rows ramp rows open rows"
    )
    for name in ("wiki", "text", "random", "records"):
        for t in (1, 4):
            line = sp.check_output([crate / "trace", inputs / name, str(t)], text=True)
            print(name, t, line.strip())


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("base", type=Path)
    p.add_argument("inputs", type=Path)
    a = p.parse_args()
    trace(a.base, a.inputs)
