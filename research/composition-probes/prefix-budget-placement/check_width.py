"""Count the workers actually used by #3528 and by the measured call. Untimed."""

import argparse
import hashlib
import os
import subprocess as sp
import tempfile
from pathlib import Path

PIN = "3ef7ed91e23047a18ab7d3eb5953aa18b274faaa"
OUTPUT = {
    1: "3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf",
    4: "02949df2160357245d83e635cb155950ad0d31d2b4b8703d8e2d1be0bd3577bf",
}
DRIVER = """
fn main() {
    use std::io::Write;
    let args: Vec<_> = std::env::args().collect();
    let mut data = std::fs::read(&args[1]).unwrap();
    if args[2] == "4" { data.extend_from_within(..); data.extend_from_within(..); }
    let n:usize=args[3].parse().unwrap();
    let out = parallel::with_machine(parallel::Machine::service_target(), || {
        assert_eq!(parallel::pool_workers_here(n,Kernels::detect()),Some(9));
        if args[4]=="integrated" {
            decode_parallel(&data,n).unwrap()
        } else {
            // The measured route uses the predicate for eligibility only.
            placed::contiguous::budget::attempt_budget(&data,n,placed::contiguous::MAX_OUTPUT).unwrap().0
        }
    });
    assert_eq!(out.len(),209700196*args[2].parse::<usize>().unwrap());
    std::io::stdout().lock().write_all(&out).unwrap();
}
"""


def main(root, data):
    raw = sp.check_output(["git", "archive", PIN, "src", "README.md"])
    sp.run(["tar", "-x", "-C", root], input=raw, check=True)
    source = root / "src/placed/contiguous/budget.rs"
    tail = "    Some((dst, shape.workers))"
    s = source.read_text()
    assert s.count(tail) == 1
    source.write_text(s.replace(tail, '    eprintln!("selected {}", shape.workers);\n' + tail))
    with (root / "src/lib.rs").open("a") as f:
        f.write(DRIVER)
    exe = root / "check"
    sp.run(
        [
            "rustc",
            "--edition=2021",
            "--cfg",
            'feature="out-scratch-flat"',
            "-Copt-level=2",
            "--crate-name",
            "mibz2",
            "src/lib.rs",
            "-o",
            exe,
        ],
        cwd=root,
        check=True,
        env={**os.environ, "CARGO_PKG_VERSION": "0.5.30"},
    )
    assert (
        hashlib.sha256(data.read_bytes()).hexdigest()
        == "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915"
    )
    for copies, sha in OUTPUT.items():
        for width in (10, 20):
            for route, expected in [("integrated", 9), ("measured", 10)]:
                cmd = [exe, data, str(copies), str(width), route]
                with sp.Popen(cmd, stdout=sp.PIPE, stderr=sp.PIPE) as child:
                    actual = hashlib.file_digest(child.stdout, "sha256").hexdigest()
                    diag = child.stderr.read().decode().strip()
                    assert child.wait() == 0, diag
                assert actual == sha and diag == f"selected {expected}", (actual, diag)
                print(copies, width, route, diag, actual, flush=True)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("wiki", type=Path)
    a = p.parse_args()
    if not __debug__:
        p.error("Enable Python assertions.")
    with tempfile.TemporaryDirectory() as d:
        main(Path(d), a.wiki.resolve())
