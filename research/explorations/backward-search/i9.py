"""The backward-search prototype's i9 run (claim backward-search; DESIGN.md's frozen kill rule).

    python3 research/explorations/backward-search/i9.py OUT

Builds `bwt_search_bench` at this commit in the default and the 32-byte-aligned builds, makes
Wikidata x4 and text x4 (the corpus by SHA-256 from the bench-data branch, text from
`examples/ab gen`), checks exactness on one copy of each, then times every arm ABAB-interleaved
at 10 and 4 workers (count and lines; absent, selective and dense; QUERIES.md), seven reps.

Verdict (frozen in DESIGN.md before any code): KILL if, in either build, the selective query's
minimum wall time on Wikidata x4 at 10 workers is more than 0.5 of the strongest baseline's
(decode_parallel + memmem, or the shipped in-memory parallel reader searched as it lends blocks;
same answer, same worker count). Otherwise PASS. Every other cell is reported regardless.
"""
import hashlib
import json
import os
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
OUT = Path(sys.argv[1])
REPS = 7
QUERIES = {
    "wikidata-x4": ["Douglas Adams", "Berlin", '"P31"'],
    "text-x4": ["Douglas Adams", "mathematically", "let "],
}
SELECTIVE = ("wikidata-x4", "Berlin")


def sh(*a, **k):
    print("+", " ".join(map(str, a)), flush=True)
    return subprocess.run(a, check=True, cwd=ROOT, **k)


def sha(p: Path) -> str:
    return hashlib.sha256(p.read_bytes()).hexdigest()


def corpora(tmp: Path) -> dict:
    spec = json.loads((ROOT / "bench/wikidata.json").read_text())
    sample = ROOT / "corpora/wikidata-sample.bz2"
    if not sample.exists() or sha(sample) != spec["corpus_sha256"]:
        win = tmp / "windows"
        win.mkdir()
        sh("git", "fetch", "--no-tags", "origin", "bench-data")
        for w in spec["windows"]:
            (win / f"{w['name']}.bin").write_bytes(
                subprocess.check_output(["git", "show", f"FETCH_HEAD:{spec['windows_dir']}/{w['name']}.bin"], cwd=ROOT)
            )
        sh("cargo", "build", "--release", "--example", "windows")
        sample = tmp / "wikidata.bz2"
        sh("python3", "bench/wikidata.py", "build", "bench/wikidata.json", str(win), "target/release/examples/windows", str(sample))
    assert sha(sample) == spec["corpus_sha256"], "unexpected Wikidata input"
    sh("cargo", "build", "--release", "--example", "ab")
    gen = tmp / "gen"
    sh("target/release/examples/ab", "gen", str(gen), "16")
    files = {"wikidata": sample, "text": gen / "text.bz2"}
    for name in ("wikidata", "text"):
        x4 = tmp / f"{name}-x4.bz2"
        with x4.open("wb") as d:
            for _ in range(4):
                d.write(files[name].read_bytes())
        files[f"{name}-x4"] = x4
    (OUT / "inputs.txt").write_text("".join(f"{k} {sha(v)}\n" for k, v in files.items()))
    return files


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    tmp = OUT / "tmp"
    tmp.mkdir()
    sh("git", "rev-parse", "HEAD", stdout=(OUT / "pin.txt").open("w"))
    bins = {}
    for build, env in (("default", {}), ("jcc", {"CARGO_TARGET_DIR": "target/jcc", "RUSTFLAGS": "-C llvm-args=-x86-branches-within-32B-boundaries"})):
        sh("cargo", "build", "--release", "--features", "bwt-search", "--example", "bwt_search_bench", env={**os.environ, **env})
        bins[build] = str(ROOT / env.get("CARGO_TARGET_DIR", "target") / "release/examples/bwt_search_bench")
    files = corpora(tmp)
    for name in ("wikidata", "text"):
        q = QUERIES[f"{name}-x4"]
        with (OUT / f"check-{name}.tsv").open("w") as f:
            sh(bins["default"], "check", str(files[name]), *q, stdout=f)
    rows = []
    for w in (10, 4):
        for build, b in bins.items():
            for ans in ("count", "lines"):
                for corpus, q in QUERIES.items():
                    path = OUT / f"{corpus}-{build}-w{w}-{ans}.tsv"
                    with path.open("w") as f:
                        sh(b, "time", str(files[corpus]), str(REPS), str(w), ans, *q, stdout=f)
                    for line in path.read_text().splitlines()[1:]:
                        p, ww, a, rep, arm, ms = line.split("\t")[:6]
                        rows.append(dict(corpus=corpus, build=build, w=int(ww), answer=a, pattern=p, arm=arm, ms=float(ms)))
    (OUT / "rows.json").write_text(json.dumps(rows))
    cells, verdict = [], "PASS"
    keys = sorted({(r["corpus"], r["build"], r["w"], r["answer"], r["pattern"]) for r in rows})
    for k in keys:
        rs = [r for r in rows if (r["corpus"], r["build"], r["w"], r["answer"], r["pattern"]) == k]
        best = lambda arm: min(r["ms"] for r in rs if r["arm"] == arm)
        base = min(best("baseline"), best("stream"))
        ratio = best("parallel") / base
        cells.append(f"{k[0]}\t{k[1]}\tw{k[2]}\t{k[3]}\t{k[4]}\tbase {base:.1f}\tsearch {best('parallel'):.1f}\tratio {ratio:.3f}")
        if (k[0], k[4]) == SELECTIVE and k[2] == 10 and ratio > 0.5:
            verdict = "KILL"
    (OUT / "cells.txt").write_text("\n".join(cells) + "\n")
    (OUT / "outcome.txt").write_text(f"{verdict}: selective {SELECTIVE[1]!r} on Wikidata x4 at 10 workers, both builds, against 0.5 of the strongest baseline\n")
    shutil.rmtree(tmp)
    print((OUT / "outcome.txt").read_text())


if __name__ == "__main__":
    main()
