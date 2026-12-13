"""Reuse the sentinel recipe and compile a window-selectable caller in target."""

import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
OLD = HERE.parent / "sentinel-tour-paid"
BASE = HERE.parents[2] / "target" / "sentinel-tour"


def build():
    subprocess.run([sys.executable, "-B", OLD / "build.py"], check=True)
    source = (OLD / "driver.rs").read_text()
    a = source.index("        let mut rdr = match route")
    b = source.index("        let dec =", a)
    source = (
        source[:a]
        + """
        let slots = route.parse::<usize>().unwrap();
        assert!(matches!(slots, 8 | 32));
        let mut rdr = BzReader::parallel_workers(input, 8, slots, k, true);
"""
        + source[b:]
    )
    source = source.replace("args.get(4).map", 'args.get(4).filter(|s| *s != "-").map')
    source = source.replace(
        "    let start_cpu",
        """
    #[cfg(ledger)]
    if args[5] != "-" { mibz2::trace::set_level(2); }
    let start_cpu""",
    )
    source = source.replace(
        "    let hwm = peak();",
        """
    let hwm = peak();
    #[cfg(ledger)]
    if args[5] != "-" {
        use std::io::Write;
        let mut file = std::io::BufWriter::new(fs::File::create_new(&args[5]).unwrap());
        for t in mibz2::trace::take() {
            for m in t.marks {
                writeln!(file, "{} {:?} {} {} {} {}", t.name, m.kind,
                         m.place, m.ns, m.cpu_ns, m.wait_ns).unwrap();
            }
        }
        file.flush().unwrap();
    }""",
    )
    caller = BASE / "credit.rs"
    caller.write_text(source)
    flags = [
        "rustc",
        "--edition=2021",
        "-Copt-level=3",
        "-Ccodegen-units=1",
        "-Cembed-bitcode=yes",
        "-Cdebuginfo=line-tables-only",
    ]
    for name in ("paid", "ledger"):
        lib = BASE / "libpaired.rlib"
        extra = []
        if name == "ledger":
            lib = BASE / "libledger.rlib"
            extra = ["--cfg", "ledger"]
            subprocess.run(
                [
                    *flags,
                    "--crate-type=rlib",
                    "--crate-name=mibz2",
                    "--cfg",
                    'feature="trace"',
                    BASE / "src/lib.rs",
                    "-o",
                    lib,
                ],
                check=True,
            )
        subprocess.run(
            [
                *flags,
                "-Clto=fat",
                "--cfg",
                "overlay",
                *extra,
                "--extern",
                f"mibz2={lib}",
                caller,
                "-o",
                BASE / name,
            ],
            check=True,
        )


if __name__ == "__main__":
    build()
