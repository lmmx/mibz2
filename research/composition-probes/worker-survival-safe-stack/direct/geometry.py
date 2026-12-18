"""Stock-only oracle and pinned training/holdout split."""
import csv
import hashlib
import json
import os
from pathlib import Path
import subprocess as sp
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PIN = "36f630fede3cc69cb7c5995becd1f69a59a372b8"
TMP = ROOT / "target" / "wide"
FIELDS = "n m bits literal wide gt64 bytes stock records longest a1 a2 a4 a8".split()


def stage(dst):
    dst.mkdir(parents=True, exist_ok=True)
    raw = sp.check_output(["git", "archive", PIN, "src", "README.md", "Cargo.toml", "Cargo.lock",
                           "examples", "tests", "benches"], cwd=ROOT)
    sp.run(["tar", "-x", "-C", dst], input=raw, check=True)


def split(src):
    spec = json.loads((ROOT / "bench/wikidata.json").read_text())
    stream = src.read_bytes()
    assert hashlib.sha256(stream).hexdigest() == spec["corpus_sha256"]
    cut = sum(w["stream_bytes"] for w in spec["windows"][:4])
    (TMP / "train.bz2").write_bytes(stream[:cut])
    (TMP / "held.bz2").write_bytes(stream[cut:])


def run(src, out_path):
    dest = TMP / "geometry"
    stage(dest)
    split(src)
    path = dest / "src/open.rs"
    marker = "    fn walk(&mut self, n: usize, m: usize, mark: u32, bits: u32, out: &mut Vec<u8>) {"
    code = path.read_text()
    assert code.count(marker) == 1
    path.write_text(code.replace(marker, marker + "\n" + (HERE / "geometry.rs").read_text()))
    with (dest / "src/lib.rs").open("a") as output:
        output.write("""
fn main() {
    let bz = std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
    let raw = parallel::with_machine(parallel::Machine::service_target(), ||
        decode_parallel_direct(&bz, 10)).unwrap();
    assert_eq!(raw.1, 10);
    std::io::Write::write_all(&mut std::io::stdout().lock(), &raw.0).unwrap();
}
""")
    sp.run(["rustc", "--edition=2021", "-Copt-level=2", "--cfg", 'feature="out-scratch-flat"',
            "--crate-name", "mibz2", "src/lib.rs", "-o", "geometry"],
           cwd=dest, env={**os.environ, "CARGO_PKG_VERSION": "0.5.31"}, check=True)
    r = sp.run([dest / "geometry", TMP / "train.bz2"], capture_output=True)
    if r.returncode:
        raise RuntimeError(r.stderr.decode()[-2048:])
    import bz2
    assert r.stdout == bz2.decompress((TMP / "train.bz2").read_bytes())
    rows = [list(map(int, s.split()[1:])) for s in r.stderr.decode().splitlines()
            if s.startswith("geo\t")]
    assert rows
    with out_path.open("x") as out:
        w = csv.writer(out, delimiter="\t", lineterminator="\n")
        w.writerow(FIELDS)
        w.writerows(sorted(rows))


def score(in_path):
    with in_path.open() as f:
        rows = [dict(zip(FIELDS, map(int, row))) for row in list(csv.reader(f, delimiter="\t"))[1:]]
    total = {k: sum(r[k] for r in rows) for k in FIELDS}
    print(len(rows), total)
    for g in (1, 2, 4, 8):
        key = f"a{g}"
        def fits(r):
            return (r["longest"] <= 65535 and r[key] + 64 <= 131072 and
                    256 + r[key] // g <= min(65535, (2**32-1) >> r["bits"]))
        print(g, sum(map(fits, rows)), "aligned + pad", total[key] + 64 * len(rows),
              "ratio", (total[key] + 64 * len(rows)) / total["stock"],
              "peak", max(r[key] for r in rows)+64)


if __name__ == "__main__":
    target = HERE / "raw/geometry.tsv"
    if len(sys.argv) >= 2:
        target = Path(sys.argv[2]) if len(sys.argv) == 3 else TMP / "geometry.tsv"
        run(Path(sys.argv[1]), target)
    score(target)
