"""Test one and four bounded-reader lanes without modifying the archived reference."""

from pathlib import Path
import csv
from hashlib import sha256
import subprocess
import sys

here = Path(__file__).resolve().parent
base = here.parent


def generate():
    src = (base / "pair_transport/followup/weave.cpp").read_text()

    def add(token, new):
        nonlocal src
        assert src.count(token) == 1, token
        src = src.replace(token, new)

    add("string decode(", (here / "reader.inc").read_text() + "\nstring decode(")
    add(
        "    Packed product(",
        """    lanes_check(records,edge,q.arena,root/2,m,answer);
    Packed product(""",
    )
    add("if(!tiny) print_stats(name,m);", "(void)tiny; (void)name;")
    add("else if(argc==3)", "else if(argc==4)")
    add(
        "probe(argv[1],l,stoi(argv[2]),false);",
        "block_id=stoi(argv[3]);probe(argv[1],l,stoi(argv[2]),false);",
    )
    add(
        "    } else if(argc==4)",
        """        cout<<cases<<" depth cases, "<<off_cycle<<" with off-cycle segments.\\n";
    } else if(argc==4)""",
    )
    return src[: src.index('        cout<<"file,depth')] + src[src.index("        block_id=stoi") :]


def main():
    columns = Path(sys.argv[1]).resolve()
    work = Path(sys.argv[2]).resolve()
    work.mkdir(exist_ok=True, parents=True)
    source = work / "reader.cpp"
    source.write_text(generate())
    binary = work / "reader"
    options = (
        ["-O3"]
        if "--san" not in sys.argv
        else ["-O1", "-g", "-fsanitize=address,undefined", "-fno-sanitize-recover=all"]
    )
    subprocess.run(["g++", "-std=c++17", *options, str(source), "-o", str(binary)], check=True)
    subprocess.run([binary, "--self-test"], check=True)
    with (work / "reader.csv").open("w") as out:
        print(
            "block,depth,K,A,visits,parts,children,ranges,batches,full_batches,starts,"
            "aborted_reads,hit_reads,longest,layers,max_height,internal_roots,"
            "flat_layers,distinct_roots,flat_bytes,flat_joins,period",
            file=out,
            flush=True,
        )
        for r in csv.DictReader((base / "input.csv").read_text().splitlines()):
            path = columns / ("block-" + r["block"] + ".L")
            assert sha256(path.read_bytes()).hexdigest() == r["L_sha256"]
            subprocess.run([binary, path, r["primary"], r["block"]], stdout=out, check=True)
    rows = list(csv.DictReader((work / "reader.csv").read_text().splitlines()))
    assert len(rows) == 48
    old = {
        (r["file"], r["depth"]): r
        for r in csv.DictReader(
            (base / "pair_transport/followup/blocks.csv").read_text().splitlines()
        )
    }
    for r in rows:
        b = old["block-" + r["block"] + ".L", r["depth"]]
        assert b["visits"] == r["visits"] and b["residual"] == r["parts"] and b["n"] == r["period"]
    print("All 48 real-column runs verified.")


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Use Python without -O")
    main()
