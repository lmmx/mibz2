#!/bin/sh
# Every fixture through `bwt_search_bench check` (all routes, 1 and 4 workers, count, block list
# and lines against production's per-block decode), and production's whole output against
# libbzip2's. Usage: run_fixtures.sh BENCH FIXTURE_DIR > results/check-fixtures.tsv
set -e
B=$1; F=$2
python3 - "$B" "$F" <<'PY'
import ast, bz2, subprocess, sys, collections
B, F = sys.argv[1], sys.argv[2]
by = collections.OrderedDict()
for line in open(f"{F}/patterns.tsv"):
    name, lit = line.rstrip("\n").split("\t")
    by.setdefault(name, []).append(ast.literal_eval(lit))
header = True
for name, pats in by.items():
    path = f"{F}/{name}.bz2"
    prod = subprocess.run([B, "dump", path], capture_output=True, check=True).stdout
    assert prod == bz2.decompress(open(path, "rb").read()), f"{name}: production differs from libbzip2"
    args = [p.decode("latin1").replace("\n", "\\n") for p in pats]
    r = subprocess.run([B, "check", path] + args, capture_output=True, text=True, encoding="latin1")
    lines = r.stdout.splitlines()
    for l in lines[0 if header else 1:]:
        print(("fixture\t" if l.startswith("pattern\t") else f"{name}\t") + l)
    header = False
    sys.stderr.write(f"{name}: {r.stderr.strip()}\n")
    if r.returncode != 0:
        sys.exit(1)
PY
