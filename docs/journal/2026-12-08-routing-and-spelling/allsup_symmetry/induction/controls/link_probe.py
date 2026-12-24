"""From the repository root. Needs completed ../open/measure.py output files."""

from pathlib import Path
import csv, hashlib, re, shutil, subprocess as sp, sys

from variants import changes
import os

for key in ("RUSTFLAGS", "CARGO_TARGET_DIR", "CARGO_ENCODED_RUSTFLAGS", "FORCED"):
    os.environ.pop(key, None)
base = Path(sys.argv[1]).resolve()
w = Path(sys.argv[2]).resolve()
f = Path("src/open/endpoint.rs")
s = (base / f).read_text()
blocks = list(
    csv.DictReader(
        Path("docs/journal/2026-12-08-routing-and-spelling/allsup_symmetry/input.csv").open()
    )
)
p = w / "build"
assert base != p
if not p.exists():
    p.mkdir(parents=True)
    for folder in ("benches", "examples", "src", "tests"):
        shutil.copytree(base / folder, p / folder)
    for path in ("Cargo.toml", "Cargo.lock", "README.md", "rust-toolchain.toml"):
        shutil.copyfile(base / path, p / path)
assert sp.check_output(["rustc", "-V"], cwd=p, text=True).startswith("rustc 1.99.1 ")
edits = changes(s)
out = csv.writer(sys.stdout, lineterminator="\n")
out.writerow("arm block Ir Dr Dw D1mr D1mw DLmr DLmw build_Ir".split())
for arm, t in edits.items():
    if "--only" in sys.argv and arm != sys.argv[sys.argv.index("--only") + 1]:
        continue
    archive = w / arm
    if "--cached" not in sys.argv:
        (p / f).write_text(t)
        sp.run(
            ["cargo", "build", "--release", "--locked", "--example", "price_open"],
            cwd=p,
            check=True,
        )
        shutil.copy2(p / "target/release/examples/price_open", archive)
    binary = w / "active"
    shutil.copy2(archive, binary)
    for row in blocks:
        b = row["block"]
        profile = w / "active.out"
        output = w / "active.raw"
        cmd = [
            "valgrind",
            "--tool=callgrind",
            "--cache-sim=yes",
            "--D1=32768,8,64",
            "--LL=262144,4,64",
            "--toggle-collect=*price_open_build*",
            "--callgrind-out-file=" + str(profile),
            str(binary),
            str(base / f"{b}.records"),
            row["n"],
            row["primary"],
            str(output),
        ]
        with (w / "active.log").open("w") as log:
            sp.run(cmd, check=True, stdout=log, stderr=sp.STDOUT)
        assert hashlib.sha256(output.read_bytes()).hexdigest() == row["before_RLE1_sha256"]
        data = profile.read_text()
        names = dict(re.findall(r"^c?fn=\((\d+)\) (.+)$", data, re.M))
        arcs = re.findall(r"^cfn=\((\d+)\).*\ncalls=\d+ .*\n\S+ (.+)$", data, re.M)
        vs = [list(map(int, vals.split())) for key, vals in arcs if "induced_with" in names[key]]
        assert len(vs) == 1
        build = int(re.search(r"^totals: (\d+)", data, re.M)[1])
        out.writerow((arm, b, *(vs[0][i] for i in (0, 1, 2, 4, 5, 7, 8)), build))
        sys.stdout.flush()
