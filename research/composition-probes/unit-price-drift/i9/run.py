#!/usr/bin/env python3
"""Build, run and score (README.md). `validate` does one short pass and checks the plumbing."""
import hashlib, json, math, os, subprocess, sys, tempfile
from pathlib import Path

BASE = "0164e72d0a7fc7e0924d649e4dd2917b80239f30"
CAND = "a087c615bde7cd496a8efa7178c9b2ca6aa9c256"
HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
T95 = {2: 12.706, 3: 4.303, 24: 2.069}


def sh(*a, **k):
    return subprocess.run(a, check=True, **k)


def build(tmp, build_flags):
    exes = {}
    for name, sha in (("base", BASE), ("cand", CAND)):
        if subprocess.run(["git", "cat-file", "-e", f"{sha}^{{commit}}"], cwd=ROOT, capture_output=True).returncode:
            sh("git", "fetch", "-q", "--depth", "1", "origin", sha, cwd=ROOT)
        src = tmp / name
        src.mkdir(exist_ok=True)
        tar = sh("git", "archive", sha, cwd=ROOT, stdout=subprocess.PIPE).stdout
        sh("tar", "-x", "-C", str(src), input=tar)
        (src / "examples/fresh.rs").write_text((HERE / "fresh.rs").read_text())
        for flavour, flags in build_flags.items():
            target = tmp / f"t-{name}-{flavour}"
            sh("cargo", "build", "--release", "--locked", "--example", "fresh", "--example", "cut",
               "--example", "windows",
               "--target-dir", str(target), cwd=src, env={**os.environ, "RUSTFLAGS": flags})
            exes[name, flavour] = target / "release/examples/fresh"
    return exes


def corpora(tmp, cut, quick):
    sys.path.insert(0, str(ROOT / "bench"))
    import wikidata_distinct as wd
    spec = json.loads((ROOT / "bench/wikidata-distinct.json").read_text())
    chunks = tmp / "chunks"
    chunks.mkdir(exist_ok=True)
    wd.fetch(spec, chunks)
    prefix = tmp / "prefix.bin"
    with open(prefix, "wb") as f:
        for c in spec["chunks"][:3]:
            f.write((chunks / f"{c['name']}.bin").read_bytes())
    out = {"distinct": tmp / "distinct.bz2"}
    sh(str(cut), str(prefix), str(out["distinct"]), "60" if quick else "1200")
    out["text"] = ROOT / "research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2"
    pins = {"text": "ef63d4698aefd577c00dd38396ddfcf7673e4f96835c69aafb953d785ae6d3ed"}
    if not quick:
        import wikidata as w
        spec = json.loads((ROOT / "bench/wikidata.json").read_text())
        dirs = subprocess.run(["git", "archive", "refs/remotes/origin/bench-data", "windows/wikidata-20261019"],
                              cwd=ROOT, stdout=subprocess.PIPE, check=True).stdout
        sh("tar", "-x", "-C", str(tmp), input=dirs)
        w.build(spec, tmp / "windows/wikidata-20261019", str(cut.with_name("windows")), tmp / "x1.bz2")
        out["x4"] = tmp / "x4.bz2"
        out["x4"].write_bytes((tmp / "x1.bz2").read_bytes() * 4)
        pins["x4"] = "0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e"
        pins["distinct"] = "7a5e6d1c2143485d3de8810d039f4a227cbb5828b423bb8731f38f4fe0427ba2"
    for name, want in pins.items():
        if hashlib.sha256(out[name].read_bytes()).hexdigest() != want:
            sys.exit(f"VOID: {name} is not its pinned corpus")
    return out


def interval(x):
    n, m = len(x), sum(x) / len(x)
    s = math.sqrt(sum((v - m) ** 2 for v in x) / (n - 1))
    h = T95[n] * s / math.sqrt(n)
    return [math.exp(m), math.exp(m - h), math.exp(m + h)]


def race(exes, path, threads, rounds):
    ps = [subprocess.Popen([str(e), str(path), str(threads)], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
          for e in exes]

    def call(p):
        p.stdin.write("go\n")
        p.stdin.flush()
        line = p.stdout.readline().split()
        if len(line) != 3:
            sys.exit(f"VOID: a decode failed on {path}")
        return line
    first = [call(p) for p in ps]
    if len({tuple(f[1:]) for f in first}) != 1:
        sys.exit(f"VOID: outputs differ on {path}")
    ms = [[] for _ in ps]
    for r in range(rounds):
        order = [(q + r) % 3 for q in range(3)]
        for q in order if r % 6 < 3 else order[::-1]:
            ms[q].append(float(call(ps[q])[0]))
    for p in ps:
        p.stdin.close()
        p.wait()
    ratio = lambda a: interval([math.log(x / y) for x, y in zip(ms[a], ms[0])])
    return {"ms": ms, "median_base": sorted(ms[0])[rounds // 2], "cand": ratio(1), "noise": ratio(2)}


def verdict(cells):
    for c, x in cells.items():
        if x["noise"][1] > 1.01 or x["noise"][2] < 0.99:
            return f"VOID: identical builds differ on {c}"
    if any(x["cand"][1] > 1 for x in cells.values()):
        return "SLOWER"
    return "GAIN" if cells["distinct"]["cand"][2] < 0.985 else "NO GAIN"


def main():
    quick = sys.argv[1:] == ["validate"]
    cell = lambda c, n=(1, 0.99, 1.01): {"cand": c, "noise": list(n)}
    ok = {"x4": cell([1, 0.99, 1.01]), "text": cell([1, 0.99, 1.01])}
    assert verdict({"distinct": cell([0.96, 0.95, 0.97]), **ok}) == "GAIN"
    assert verdict({"distinct": cell([0.98, 0.97, 0.99]), **ok}) == "NO GAIN"
    assert verdict({"distinct": cell([0.96, 0.95, 0.97]), **ok, "text": cell([1.02, 1.01, 1.03])}) == "SLOWER"
    assert verdict({"distinct": cell([0.96, 0.95, 0.97], (0.9, 0.88, 0.92)), **ok}).startswith("VOID")
    flavours = {"default": ""} if quick else {
        "default": "", "jcc32": "-C llvm-args=-x86-branches-within-32B-boundaries"}
    out = ROOT / "target/admission-rows-i9"
    out.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=out) as t:
        tmp = Path(t)
        exes = build(tmp, flavours)
        files = corpora(tmp, exes["base", "default"].with_name("cut"), quick)
        result = {}
        for f in flavours:
            b, c = exes["base", f], exes["cand", f]
            result[f] = {n: race((b, c, b), p, 4 if quick else 10, 3 if quick else 24) for n, p in files.items()}
            for n, x in result[f].items():
                print(f, n, f"base {x['median_base']:.1f} ms",
                      *("%s %.4f [%.4f, %.4f]" % (k, *x[k]) for k in ("cand", "noise")), flush=True)
        (out / "result.json").write_text(json.dumps({"base": BASE, "candidate": CAND, "cells": result}))
        print("VALIDATED" if quick else "VERDICT: " + verdict(result["default"]))


main()
