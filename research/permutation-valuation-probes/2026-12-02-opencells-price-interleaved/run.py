#!/usr/bin/env python3
"""Driver for the interleaved-binary OpenCells price cell (protocol.md beside this file).

Builds four binaries (baseline/native x uninstrumented/instrumented), checks exactness against
libbzip2, runs the frozen alternating schedule and the memory-boundary processes, and writes
everything under DATA (default: data/ beside this file). Usage:

    python3 run.py WIKIDATA.bz2 [--data DIR] [--rounds 8] [--repeats 3] [--cpu 2]
"""
import argparse
import hashlib
import os
import shutil
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
CORPUS_SHA256 = "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915"
BUILDS = ("baseline", "native")
INSTS = ("uninst", "inst")
# Round r runs SEQ (even r) or reversed(SEQ) (odd r): each build's inst/uninst order alternates.
SEQ = (("baseline", "inst"), ("baseline", "uninst"), ("native", "uninst"), ("native", "inst"))
MEM_ARMS = ("prod_stream_open", "prod_block_open", "prebuilt_top3gram_flat_c32_1lane",
            "online_top3gram_flat_c32_v2")
MEM_ENV = {"MALLOC_MMAP_THRESHOLD_": "65536", "MALLOC_TRIM_THRESHOLD_": "0",
           "MALLOC_TOP_PAD_": "0", "MALLOC_ARENA_MAX": "1"}


def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def utc():
    return time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())


def loadavg():
    return Path("/proc/loadavg").read_text().split()[0]


def sh(cmd, **kw):
    return subprocess.run(cmd, check=True, text=True, capture_output=True, **kw).stdout


def build(data):
    bins = {}
    for b in BUILDS:
        for i in INSTS:
            env = dict(os.environ, CARGO_TARGET_DIR=str(HERE / "target" / f"{b}-{i}"))
            env.pop("RUSTFLAGS", None)
            if b == "native":
                env["RUSTFLAGS"] = "-C target-cpu=native"
            cmd = ["cargo", "build", "--release", "--locked", "--manifest-path",
                   str(HERE / "Cargo.toml")]
            if i == "inst":
                cmd += ["--features", "ideal-construction"]
            subprocess.run(cmd, check=True, env=env)
            src = HERE / "target" / f"{b}-{i}" / "release" / "opencells-price-interleaved"
            dst = data / "bin" / f"{b}_{i}"
            dst.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(src, dst)
            bins[(b, i)] = dst
    with open(data / "binaries.sha256", "w") as f:
        for (b, i), p in sorted(bins.items()):
            f.write(f"{sha256(p)}  {b}_{i}\n")
    return bins


def environment(data, corpus):
    parts = [
        ("utc", utc()),
        ("mibz2_head", sh(["git", "-C", str(ROOT), "rev-parse", "HEAD"]).strip()),
        ("src_status", sh(["git", "-C", str(ROOT), "status", "--porcelain", "--", "src",
                           "Cargo.toml", "Cargo.lock"]).strip() or "clean"),
        ("rustc", sh(["rustc", "-Vv"]).strip()),
        ("uname", sh(["uname", "-a"]).strip()),
        ("nproc", sh(["nproc"]).strip()),
        ("loadavg", Path("/proc/loadavg").read_text().strip()),
        ("thp_enabled", Path("/sys/kernel/mm/transparent_hugepage/enabled").read_text().strip()),
        ("thp_defrag", Path("/sys/kernel/mm/transparent_hugepage/defrag").read_text().strip()),
        ("glibc", sh(["ldd", "--version"]).splitlines()[0]),
        ("corpus_sha256", sha256(corpus)),
        ("lscpu", sh(["lscpu"]).strip()),
    ]
    with open(data / "environment.txt", "w") as f:
        for k, v in parts:
            f.write(f"## {k}\n{v}\n")


def exactness(data, bins, corpus):
    out = data / "exactness"
    tmp = HERE / "target" / "export"
    log = sh([str(bins[("baseline", "inst")]), "export", str(corpus), str(tmp)])
    ref = subprocess.run(["bzip2", "-dc", str(tmp / "heldout116.bz2")], check=True,
                         capture_output=True).stdout
    ours = (tmp / "opencells_decoded.bin").read_bytes()
    res = {
        "export_log": log.strip(),
        "heldout116_bz2_sha256": sha256(tmp / "heldout116.bz2"),
        "opencells_decoded_sha256": hashlib.sha256(ours).hexdigest(),
        "libbzip2_decoded_sha256": hashlib.sha256(ref).hexdigest(),
        "opencells_decoded_bytes": len(ours),
        "libbzip2_decoded_bytes": len(ref),
        "bzip2_version": subprocess.run(["bzip2", "--version"], capture_output=True,
                                        text=True).stderr.splitlines()[0],
    }
    res["pass"] = ours == ref
    out.mkdir(parents=True, exist_ok=True)
    with open(out / "exactness.txt", "w") as f:
        for k, v in res.items():
            f.write(f"{k}\t{v}\n")
    if not res["pass"]:
        sys.exit("EXACTNESS FAIL: OpenCells decode differs from libbzip2; no timing collected")
    print(f"exactness PASS {res['opencells_decoded_bytes']} B {res['opencells_decoded_sha256']}")


def timing(data, bins, corpus, rounds, repeats, cpu):
    raw = data / "raw"
    raw.mkdir(parents=True, exist_ok=True)
    sched = open(data / "schedule.tsv", "w")
    sched.write("round\tposition\tbuild\tinstrumentation\tstart_utc\tend_utc\tloadavg_before\t"
                "loadavg_after\texit\n")
    for r in range(rounds):
        seq = SEQ if r % 2 == 0 else tuple(reversed(SEQ))
        for pos, (b, i) in enumerate(seq):
            tag = f"r{r}_{b}_{i}"
            la0, t0 = loadavg(), utc()
            with open(raw / f"{tag}.log", "w") as lf:
                rc = subprocess.run(
                    ["taskset", "-c", str(cpu), str(bins[(b, i)]), "bench", str(corpus),
                     "--repeats", str(repeats), "--build-label", b, "--raw-tsv",
                     str(raw / f"{tag}.tsv")], stdout=lf, stderr=subprocess.STDOUT).returncode
            sched.write(f"{r}\t{pos}\t{b}\t{i}\t{t0}\t{utc()}\t{la0}\t{loadavg()}\t{rc}\n")
            sched.flush()
            print(f"{tag} exit={rc}", flush=True)
    sched.close()


def memory(data, bins, corpus, cpu):
    out = data / "mem.tsv"
    with open(out, "w") as f:
        for b in BUILDS:
            for arm in MEM_ARMS:
                env = dict(os.environ, **MEM_ENV)
                txt = sh(["taskset", "-c", str(cpu), str(bins[(b, "uninst")]), "mem", str(corpus),
                          arm], env=env)
                for line in txt.splitlines():
                    if line.startswith("mem\t"):
                        f.write(f"{b}\t{line[4:]}\n")
    print(out.read_text())


def manifest(data):
    files = sorted(p for p in data.rglob("*") if p.is_file() and p.name != "MANIFEST.sha256"
                   and "bin" not in p.relative_to(data).parts)
    with open(data / "MANIFEST.sha256", "w") as f:
        for p in files:
            f.write(f"{sha256(p)}  {p.relative_to(data)}\n")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("corpus")
    ap.add_argument("--data", default=str(HERE / "data"))
    ap.add_argument("--rounds", type=int, default=8)
    ap.add_argument("--repeats", type=int, default=3)
    ap.add_argument("--cpu", type=int, default=2)
    a = ap.parse_args()
    corpus = Path(a.corpus).resolve()
    if sha256(corpus) != CORPUS_SHA256:
        sys.exit("corpus digest mismatch")
    data = Path(a.data)
    data.mkdir(parents=True, exist_ok=True)
    bins = build(data)
    environment(data, corpus)
    exactness(data, bins, corpus)
    timing(data, bins, corpus, a.rounds, a.repeats, a.cpu)
    memory(data, bins, corpus, a.cpu)
    manifest(data)


if __name__ == "__main__":
    main()
