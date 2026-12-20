"""Run independent executable counts before charging the large blocks."""
import csv
import hashlib
from pathlib import Path
import random
import subprocess as sp
import sys

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
from census import ROOT, LEAN, SHA256, cases  # noqa: E402


def inputs():
    yield from cases()
    rng = random.Random(0x778A)
    for _ in range(240):
        xs = [b for b in rng.sample(range(10), 8) for _ in range(rng.randrange(1, 25))]
        yield 16, rng.randrange(len(xs)), *xs


def main(stack, out):
    assert sp.check_output(["rustc", "-V"], text=True).startswith("rustc 1.99.1 ")
    exe = stack.parent / "count-intervals"
    sp.run(["rustc", "-Dwarnings", "--edition=2021", "-O", str(HERE / "count.rs"),
            "--extern", f"mibz2={stack}/target/release/libmibz2.rlib", "-o", str(exe)], check=True)
    src = stack.parent / "intervals.txt"
    xs = [" ".join(map(str, case)) for case in inputs()]
    src.write_text("\n".join(xs) + "\n")
    spec = sp.check_output(["lake", "env", "lean", "--run", str(HERE / "Verify.lean"), str(src)],
                           text=True, cwd=LEAN).splitlines()
    actual = sp.check_output([str(exe), "small"], text=True, input=src.read_text()).splitlines()
    assert len(spec) == len(xs) == len(actual)
    for case, a, b in zip(xs, spec, actual):
        assert len(a.split()) == 91 and a == b, (case, a, b)
    print(f"{len(xs)} small cases, 7 thresholds, 13 fields each. Rust matches Lean.", flush=True)
    assert hashlib.sha256((ROOT / "corpora/wikidata.bz2").read_bytes()).hexdigest() == SHA256
    data = sp.check_output([str(exe), "corpus"], text=True, cwd=ROOT)
    rows = list(csv.DictReader(data.splitlines(), delimiter="\t"))
    assert len(rows) == 233 * 7
    out.mkdir(exist_ok=True)
    (out / "counts.tsv").write_text(data)
    for k in (2, 3, 4, 6, 8, 12, 16):
        matches = [r for r in rows if int(r["k"]) == k]
        assert len(set(r["block"] for r in matches)) == len(matches) == 233
        total = {name: sum(int(r[name]) for r in matches) for name in matches[0]}
        assert total["m"] == 26_567_581
        print(k, *(f'{kind} {total[kind + "_rows"]} rows / {total[kind + "_groups"]} groups'
                   for kind in ("eligible", "h", "whole", "pieces")))


if __name__ == "__main__":
    main(Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve())
