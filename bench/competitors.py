#!/usr/bin/env python3
"""A released mibz2 beside the other bzip2 decoders on the i9, at every worker count from 1 to 20.

    python3 bench/competitors.py run NAME RELEASE [--threads 1,2] [--rounds N] [--settle S]
    python3 bench/competitors.py validate
    python3 bench/competitors.py readback BUNDLE_DIR --evidence PATH@SHA256

NAME is one of RUNS: an output contract and its corpora, each a queue recipe of its own
(.just/competitors.just), so that release work can go between them. `run` builds, checks every
decoder's bytes, times, checks the result and bundles it. `readback` copies a returned bundle's
record into bench/competitors/, which the Competitor comparison page draws
(docs/scripts/bench_competitors.py).

**Output contracts.** `stream`: every byte read through the decoder's reader (or a program's
pipe) in 4 MiB reads and hashed; the time is `wall`, as in bench-release-scaling. `whole`: the
output in one buffer; the time is `api_s`, as in bench-release-decode-parallel (examples/ab.rs,
`DECODER-whole`).

**Timing contract.** bench-release-scaling's exactly: the release's own `ab` drives, `--spread`
(one CPU on each of T cores up to 10, unpinned above), the held spinner up to 10 threads, and
the pinned family's settle. mibz2 is the release's own build. The others are built from this
checkout's bench/alternatives.

**Worker counts.** A single-threaded decoder runs once a round, at 1 thread. The lbzip2 crate
takes no worker count: it uses the CPUs it may run on, so above 10 it alone is confined to T
CPUs (each core's first, then second siblings), where the others are left unpinned.

**Reuse.** bench-release-scaling already times the lbzip2 program beside mibz2, streaming, on
Wikidata. Where its record for this release has the same CPU, corpus, lbzip2 and timing
contract (`reusable`), those lbzip2 cells are not timed again. mibz2 is, as the other decoders'
same-round reference, and the page uses the earlier cells only if mibz2 agrees between the two.

**The thread sampler.** `ab` stops its 10 ms thread sampler before it reads a program's streaming
`wall` (lbzip2, indexed_bzip2, bz2ng), so that time is up to 10 ms too long; an in-process
decoder's is not. On files that decode in tens of milliseconds that is a large share, always in
mibz2's favour, so the short files stream with no sampler (`AB_SAMPLE_MS=0`). Wikidata keeps it,
as the lbzip2 cells it reuses had it: there it is at most about 2% of lbzip2's time. `api_s` is
marked at the last byte, before the sampler stops.
"""

from __future__ import annotations

import argparse
import datetime
import hashlib
import json
import os
import re
import shutil
import statistics
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SCALING = ROOT / "bench" / "release-scaling"
RECORDS = ROOT / "bench" / "competitors"
CORES = 10
THREADS = tuple(range(1, 21))
# In the page's order. Where each decoder's arm comes from: the release's own `ab`, or
# bench/alternatives' build. Every `-whole` arm but mibz2's needs the latter.
PARALLEL = ("mibz2", "pbz2", "lbzip2", "indexed_bzip2", "fbz", "lbzip2-rs")
SINGLE = ("libbzip2", "libbz2-rs", "bz2ngrs", "bz2ng")
FROM_ALTERNATIVES = {"fbz", "lbzip2-rs", "libbz2-rs", "bz2ngrs"}
BZ2NG = "517948ed836d4c52d68d8e633887aaa21c17ba27"
INDEXED_BZIP2 = "1.7.0"
RUNS = {
    "stream-wikidata": ("stream", ("wikidata",), 10),
    "whole-wikidata": ("whole", ("wikidata",), 10),
    "stream-text-records-random": ("stream", ("text", "records", "random"), 5),
    "whole-text-records-random": ("whole", ("text", "records", "random"), 5),
    "stream-pattern-onebyte-runs": ("stream", ("pattern", "onebyte", "runs"), 5),
    "whole-pattern-onebyte-runs": ("whole", ("pattern", "onebyte", "runs"), 5),
}
# The runs with no thread sampler (above), and the sampler's interval in the others
NO_SAMPLER = {"stream-text-records-random", "stream-pattern-onebyte-runs"}
SAMPLE_MS = 10
MACHINE = "i9-10900K"
KEEP = ("round", "corpus", "threads", "parallel", "cpus", "others_busy", "termination", "wall",
        "cpu", "rss_kb", "read_s", "api_s", "out", "hash")


class Failure(Exception):
    """The run stops, or its record is refused."""


def decoder(label: str) -> str:
    """An arm label's decoder: `fbz-whole@/path/ab` is fbz."""
    return label.split("@", 1)[0].removesuffix("-whole")


def arm(name: str, contract: str, alternatives: str, confined: str) -> str:
    """The arm label for `ab run`."""
    base = f"{name}-whole" if contract == "whole" else name
    if name == "mibz2":
        return base
    if name == "lbzip2-rs":
        return f"{base}@{confined}"
    return f"{base}@{alternatives}" if contract == "whole" or name in FROM_ALTERNATIVES else base


def read_runs(path: Path) -> list[dict]:
    return [json.loads(x) for x in path.read_text().splitlines() if x.strip()]


def reusable(release: str, cpu: str, sha256: str, lbzip2: str, settle: float,
             records: Path = SCALING) -> tuple[str | None, list[int]]:
    """bench-release-scaling's record of this release, and the worker counts at which its lbzip2
    cells stand for this campaign's: same release, CPU, corpus bytes, lbzip2 version, placement,
    held spinner and settle, at least 10 clean rounds of both."""
    for d in sorted(records.glob("*"), reverse=True):
        if not (d / "meta.json").exists():
            continue
        meta = json.loads((d / "meta.json").read_text())
        if (meta["arms"].get("mibz2") != release or meta.get("cpu") != cpu
                or meta["arms"].get("lbzip2") != f"lbzip2 {lbzip2}"
                or meta.get("files", {}).get("wikidata", {}).get("sha256") != sha256):
            continue
        cells: dict[tuple[int, str], set[int]] = {}
        for r in read_runs(d / "runs.jsonl"):
            t = r["threads"]
            placed = r["cpus"] == "all" if t > CORES else len(r["cpus"].split(",")) == t
            held = ("held_spinner" in r) == (t <= CORES)
            same_settle = r.get("gate", {}).get("settle_s") == settle
            if (r["corpus"] == "wikidata" and r["arm"] in ("mibz2", "lbzip2") and placed and held
                    and same_settle and r["termination"] == "success" and not r["err"]):
                cells.setdefault((t, r["arm"]), set()).add(r["round"])
        counts = [t for t in THREADS
                  if min(len(cells.get((t, a), ())) for a in ("mibz2", "lbzip2")) >= 10]
        if counts:
            return d.name, counts
    return None, []


def groups(threads: list[int], reused: list[int]) -> list[tuple[list[int], list[str]]]:
    """`ab run` invocations: (worker counts, decoders). Every count's decoders share its rounds.
    The single-threaded decoders go with 1 thread, since `ab` runs them at an invocation's
    fewest threads."""
    out = []
    for counts, names in (
        ([t for t in threads if t in reused], [d for d in PARALLEL if d != "lbzip2"]),
        ([t for t in threads if t not in reused], list(PARALLEL)),
    ):
        if counts:
            out.append((counts, names + (list(SINGLE) if 1 in counts else [])))
    return out


def problems(runs: list[dict], plan: list[tuple[list[int], list[str]]], corpora: tuple[str, ...],
             rounds: int, contract: str) -> list[str]:
    """Why a run's records are not publishable: a missing, failed or repeated cell, a time the
    contract needs and an arm did not mark, or output bytes that differ between decoders."""
    expected = {(c, 1 if d in SINGLE else t, d, r)
                for counts, names in plan for t in counts for d in names if d not in SINGLE or t == 1
                for c in corpora for r in range(rounds)}
    out, seen = [], set()
    hashes: dict[str, set] = {}
    for r in runs:
        key = (r["corpus"], r["threads"], decoder(r["arm"]), r["round"])
        if key in seen:
            out.append(f"repeated: {key}")
        seen.add(key)
        if r.get("termination") != "success" or r.get("err"):
            out.append(f"failed: {key}: {r.get('termination')} {r.get('err')}")
            continue
        if contract == "whole" and not r.get("api_s"):
            out.append(f"no api_s: {key}")
        hashes.setdefault(r["corpus"], set()).add((r["out"], r["hash"]))
    out += [f"missing: {k}" for k in sorted(expected - seen)]
    out += [f"unplanned: {k}" for k in sorted(seen - expected)]
    out += [f"{c}: {len(h)} different outputs" for c, h in hashes.items() if len(h) != 1]
    return out


def confinement(core_cpus: list[str]) -> dict[int, str]:
    """The T CPUs that the lbzip2 crate may run on at each T above CORES: each core's first
    sibling, then each core's second."""
    siblings = [c.split(",") for c in core_cpus]
    order = [s[i] for i in range(max(map(len, siblings))) for s in siblings if i < len(s)]
    return {t: ",".join(order[:t]) for t in range(CORES + 1, len(order) + 1)}


def confined_script(alternatives: Path, core_cpus: list[str]) -> str:
    """An `ab` whose children above CORES threads may run on exactly T CPUs (`confinement`)."""
    cases = "".join(f'    {t}) exec taskset -c {cpus} "$ab" "$@" ;;\n'
                    for t, cpus in confinement(core_cpus).items())
    return (f'#!/bin/sh\nab="{alternatives}"\nif [ "$1" = child ]; then\n  case "$3" in\n{cases}'
            '  esac\nfi\nexec "$ab" "$@"\n')


# ---- the run --------------------------------------------------------------------------------


def sh(*cmd, **kw) -> str:
    kw.setdefault("cwd", ROOT)
    return subprocess.run([str(c) for c in cmd], check=True, text=True, stdout=subprocess.PIPE, **kw).stdout


def digest(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def tools(work: Path) -> dict[str, str]:
    """bz2-ng's C program and indexed_bzip2, at the versions bench.yml pins, in the environment
    the harness reads."""
    if not shutil.which("lbzip2"):
        raise Failure("lbzip2 is not installed")
    src = work / f"bz2-ng-{BZ2NG}"
    if not (src / "build" / "bzip2").exists():
        shutil.rmtree(src, ignore_errors=True)
        src.mkdir()
        sh("git", "init", "-q", src)
        sh("git", "-C", src, "fetch", "-q", "--depth", "1", "https://github.com/tfenne/bz2-ng", BZ2NG)
        sh("git", "-C", src, "checkout", "-q", "FETCH_HEAD")
        sh("cmake", "-S", src / "c", "-B", src / "build", "-DCMAKE_BUILD_TYPE=Release",
           *(f"-DBZ2NG_BUILD_{x}=OFF" for x in ("SHARED", "TESTS", "BENCH", "FUZZ")))
        sh("cmake", "--build", src / "build", "-j", str(os.cpu_count()), "--target", "bzip2")
    if sh("git", "-C", src, "rev-parse", "HEAD").strip() != BZ2NG:
        raise Failure(f"bz2-ng is not at {BZ2NG}")
    python = work / f"indexed-bzip2-{INDEXED_BZIP2}" / "bin" / "python"
    if not python.exists():
        venv = python.parents[1]
        if shutil.which("uv"):
            sh("uv", "venv", "-q", "--no-project", venv)
            sh("uv", "pip", "install", "-q", "--python", python, f"indexed_bzip2=={INDEXED_BZIP2}")
        else:
            sh(sys.executable, "-m", "venv", venv)
            sh(python, "-m", "pip", "install", "-q", f"indexed_bzip2=={INDEXED_BZIP2}")
    return {**os.environ, "AB_BZ2NG": str(src / "build" / "bzip2"), "AB_PYTHON": str(python)}


def versions(env: dict[str, str]) -> dict[str, str]:
    lock = (ROOT / "bench/alternatives/Cargo.lock").read_text()
    crate = lambda n: re.search(rf'name = "{n}"\nversion = "([^"]+)"', lock)[1]  # noqa: E731
    lbzip2 = re.search(r"\d+(\.\d+)+", sh("lbzip2", "--version", stderr=subprocess.STDOUT))[0]
    indexed = sh(env["AB_PYTHON"], "-c", "import importlib.metadata as m; print(m.version('indexed_bzip2'))")
    return {"pbz2": crate("pbz2"), "lbzip2": lbzip2, "indexed_bzip2": indexed.strip(),
            "fbz": crate("fbz"), "lbzip2-rs": crate("lbzip2"), "libbzip2": "1.0.8",
            "libbz2-rs": crate("libbz2-rs-sys"),
            "bz2ngrs": re.search(r"bz2ngrs\?rev=\w+#(\w{7})", lock)[1], "bz2ng": BZ2NG[:7]}


def corpora_files(names: tuple[str, ...], work: Path, build: Path, ab: Path) -> list[Path]:
    """The Wikidata sample as bench-release-scaling makes it; the rest as CI's benchmark does."""
    files = [work / f"{n}.bz2" for n in names]
    if "wikidata" in names:
        spec = json.loads((ROOT / "bench/wikidata.json").read_text())
        windows = ROOT / spec["windows_dir"]
        if not list(windows.glob("*.bin")):
            sh("git", "fetch", "-q", "origin", "bench-data:refs/remotes/origin/bench-data")
            tar = subprocess.run(["git", "archive", "origin/bench-data", spec["windows_dir"]],
                                 cwd=ROOT, check=True, stdout=subprocess.PIPE).stdout
            subprocess.run(["tar", "-x"], cwd=ROOT, check=True, input=tar)
        sh(sys.executable, "bench/wikidata.py", "fetch", "bench/wikidata.json", spec["windows_dir"])
        sh(sys.executable, "bench/wikidata.py", "build", "bench/wikidata.json", spec["windows_dir"],
           build / "target/release/examples/windows", files[names.index("wikidata")])
    if set(names) - {"wikidata"}:
        said = sh(ab, "gen", work, "4", stderr=subprocess.STDOUT)
        if not said.startswith("text source: pinned"):
            raise Failure("ab gen's text is not the pinned tree")
    return files


def registered_settle() -> float:
    sys.path.insert(0, str(ROOT / "bench"))
    import settle_policy

    return settle_policy.load()["families"]["pinned"]["settle"]


def run(a: argparse.Namespace) -> None:
    """`timed`, its output directory bundled however it ends."""
    work = ROOT / "target" / "competitors"
    work.mkdir(parents=True, exist_ok=True)
    out = work / f"{a.name}-{datetime.datetime.now(datetime.timezone.utc):%Y%m%dT%H%M%SZ}"
    out.mkdir()
    # (the console log: this process's output and every child's)
    tee = subprocess.Popen(["tee", str(out / "console.log")], stdin=subprocess.PIPE)
    os.dup2(tee.stdin.fileno(), 1)
    os.dup2(1, 2)
    try:
        timed(a, work, out)
    except BaseException as e:
        (out / "failure.txt").write_text(f"{type(e).__name__}: {e}\n")
        print(f"FAILED: {type(e).__name__}: {e}", flush=True)
        raise
    finally:
        subprocess.run(["bash", "bench/bundle.sh", str(out)], cwd=ROOT, check=True)


def timed(a: argparse.Namespace, work: Path, out: Path) -> None:
    sys.path.insert(0, str(ROOT / "bench"))
    import release_scaling

    contract, corpora, rounds = RUNS[a.name]
    rounds = a.rounds or rounds
    threads = [int(t) for t in a.threads.split(",")] if a.threads else list(THREADS)
    release = release_scaling.release_label(a.release)
    commit = sh("git", "rev-parse", "--verify", f"{a.release}^{{commit}}").strip()
    print(f"bench-competitors {a.name}: {a.release} ({commit}), {contract}, {', '.join(corpora)}", flush=True)
    build = work / f"build-{a.release}"
    if not build.exists():
        sh("git", "worktree", "add", "-q", "--detach", build, a.release)
    if sh("git", "-C", build, "rev-parse", "HEAD").strip() != commit:
        raise Failure(f"{build} is not at {a.release}")
    sh("cargo", "build", "-q", "--release", "--example", "ab", "--example", "windows", cwd=build)
    sh("cargo", "build", "-q", "--release", "--locked", "--manifest-path", "bench/alternatives/Cargo.toml",
       "--bin", "ab", env={**os.environ, "CARGO_TARGET_DIR": str(work / "alternatives")})
    driver, alternatives = build / "target/release/examples/ab", work / "alternatives/release/ab"
    sample_ms = 0 if a.name in NO_SAMPLER else SAMPLE_MS
    env = {**tools(work), "AB_SAMPLE_MS": str(sample_ms)}
    found = versions(env)
    (out / "env.json").write_text(sh(driver, "env"))
    (out / "lscpu.txt").write_text(sh("lscpu"))
    confined = work / "ab-confined"
    core_cpus = json.loads((out / "env.json").read_text())["core_cpus"]
    confined.write_text(confined_script(alternatives, core_cpus))
    confined.chmod(0o755)
    label = lambda d: arm(d, contract, str(alternatives), str(confined))  # noqa: E731
    files = corpora_files(corpora, work, build, driver)
    machine = release_scaling.machine(out / "lscpu.txt")
    settle = registered_settle() if a.settle is None else a.settle
    source, reused = (reusable(release, machine["cpu"], digest(files[0]), found["lbzip2"], settle)
                      if a.name == "stream-wikidata" else (None, []))
    plan = groups(threads, reused)
    reused = [t for t in threads if t in reused]
    print(f"lbzip2 reused from {source} at {reused}" if reused else "nothing reused", flush=True)

    # Every decoder's bytes on every corpus, before anything is timed for the record
    check = out / "check.jsonl"
    arms = [label(d) for d in PARALLEL + SINGLE]
    sh(driver, "validate", "--arms", ",".join(arms), env=env)
    ab = [driver, "run", check, "--arms", ",".join(arms), "--threads", "1,2", "--rounds", "1"]
    subprocess.run([*ab, "--spread", "--settle", "0", *files], cwd=ROOT, env=env, check=True)
    both = [([1, 2], list(PARALLEL + SINGLE))]
    if bad := problems(read_runs(check), both, corpora, 1, contract):
        raise Failure("the decoders' check failed, nothing timed: " + "; ".join(bad[:10]))

    raw = out / "runs.jsonl"
    for counts, names in plan:
        subprocess.run([driver, "run", raw, "--arms", ",".join(map(label, names)),
                        "--threads", ",".join(map(str, counts)), "--rounds", str(rounds), "--spread",
                        "--hold-cpu", "auto", "--hold-max-threads", str(CORES), "--settle", str(settle),
                        *files], cwd=ROOT, env=env, check=True)
    runs = read_runs(raw)
    bad = problems(runs, plan, corpora, rounds, contract)
    meta = {
        "name": a.name, "contract": contract, "time": "wall" if contract == "stream" else "api_s",
        "date": f"{datetime.datetime.now(datetime.timezone.utc):%Y-%m-%d}", **machine,
        "release": release, "release_commit": commit,
        "harness_commit": sh("git", "rev-parse", "HEAD").strip(), "bench": bench_version(),
        "versions": {"mibz2": release, **found}, "rounds": rounds, "threads": threads,
        "settle_s": settle, "sample_ms": sample_ms,
        # (the rows' own `cpus` say "all" there: `ab` doesn't know that its child is confined)
        "confined": {"lbzip2-rs": {t: c for t, c in confinement(core_cpus).items() if t in threads}},
        "reused": {"record": source, "decoder": "lbzip2", "threads": reused} if reused else None,
        "files": {f.stem: {"bytes": f.stat().st_size, "sha256": digest(f)} for f in files},
        "complete": not bad,
    }
    rec = out / "recorded"
    rec.mkdir()
    (rec / "meta.json").write_text(json.dumps(meta, indent=2) + "\n")
    (rec / "runs.jsonl").write_text("".join(
        json.dumps({"decoder": decoder(r["arm"]), **{k: r[k] for k in KEEP if k in r}}, separators=(",", ":")) + "\n"
        for r in runs))
    for c in corpora:
        for t in threads:
            rates = {d: rate(runs, c, t, d, contract) for d in PARALLEL}
            print(f"{c:<9} {t:>2}  " + "  ".join(f"{d} {v:.2f}" for d, v in rates.items() if v), flush=True)
    print("complete" if not bad else "NOT PUBLISHABLE: " + "; ".join(bad[:20]), flush=True)
    if bad:
        raise Failure(f"{len(bad)} problems in the record")


def bench_version() -> str:
    return re.search(r'^BENCH = "([^"]+)"', (ROOT / "bench/report.py").read_text(), re.M)[1]


def rate(runs: list[dict], corpus: str, threads: int, name: str, contract: str) -> float | None:
    """Median GB/s of output."""
    key = "wall" if contract == "stream" else "api_s"
    xs = [r["out"] / r[key] / 1e9 for r in runs
          if r["corpus"] == corpus and r["threads"] == threads and decoder(r["arm"]) == name]
    return statistics.median(xs) if xs else None


def unregistered(meta: dict) -> list[str]:
    """Why a record is not the registered run: a trial, or another machine's."""
    _, _, rounds = RUNS[meta["name"]]
    want = {"complete": True, "threads": list(THREADS), "rounds": rounds, "settle_s": registered_settle(),
            "sample_ms": 0 if meta["name"] in NO_SAMPLER else SAMPLE_MS}
    out = [f"{k} is {meta.get(k)!r}, not {v!r}" for k, v in want.items() if meta.get(k) != v]
    if MACHINE not in meta.get("cpu", ""):
        out.append(f"the CPU is {meta.get('cpu')!r}, not the {MACHINE}")
    return out


def readback(a: argparse.Namespace) -> None:
    src = a.bundle / "recorded"
    meta = json.loads((src / "meta.json").read_text())
    if bad := unregistered(meta):
        raise Failure("not published: " + "; ".join(bad))
    dst = RECORDS / f"{meta['date']}-{meta['name']}-{meta['release']}"
    if dst.exists():
        raise Failure(f"{dst} is already recorded")
    dst.mkdir(parents=True)
    (dst / "meta.json").write_text(json.dumps({**meta, "evidence": a.evidence}, indent=2) + "\n")
    shutil.copyfile(src / "runs.jsonl", dst / "runs.jsonl")
    print(dst)


def validate(_: argparse.Namespace) -> None:
    """The plan alone: no build, no timing."""
    for name, (contract, corpora, rounds) in RUNS.items():
        cells = sum(len(c) * len([d for d in n if d not in SINGLE]) + (len(SINGLE) if 1 in c else 0)
                    for c, n in groups(list(THREADS), []))
        if cells != len(PARALLEL) * len(THREADS) + len(SINGLE):
            raise Failure(f"{name}: {cells} cells a corpus")
        print(f"{name}: {contract}, {', '.join(corpora)}, {rounds} rounds, at most {cells * len(corpora) * rounds} runs")


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    sub = ap.add_subparsers(required=True)
    r = sub.add_parser("run")
    r.add_argument("name", choices=RUNS)
    r.add_argument("release")
    r.add_argument("--threads", help="fewer worker counts (a trial, never the registered run)")
    r.add_argument("--rounds", type=int)
    r.add_argument("--settle", type=float)
    r.set_defaults(func=run)
    v = sub.add_parser("validate")
    v.set_defaults(func=validate)
    b = sub.add_parser("readback")
    b.add_argument("bundle", type=Path)
    b.add_argument("--evidence", required=True)
    b.set_defaults(func=readback)
    a = ap.parse_args()
    try:
        a.func(a)
    except (Failure, subprocess.CalledProcessError) as e:
        sys.exit(f"bench/competitors.py: {e}")


if __name__ == "__main__":
    main()
