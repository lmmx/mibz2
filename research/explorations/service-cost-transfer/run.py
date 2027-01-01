#!/usr/bin/env python3
"""The service-cost run (README.md): processor time and wall of ten files, by contract and thread count.

The known files are timed, the fit is made and written down, and only then are the held-out files timed. x4 is timed
again beside those, to show drift. Then stages are sampled on three files. It decides nothing in production."""
import argparse
import csv
import datetime
import io
import json
import os
import shutil
import subprocess
import time
from pathlib import Path

import score
import transfer as T
import measure as shared  # research/cost-map/recalibration (its path is transfer.py's)
import attribute
import model

HERE, ROOT, PLAN = T.HERE, T.ROOT, T.PLAN
DEMAND = json.loads((ROOT / "research/cost-map/demand/frozen.json").read_text())["files"]
CRITICAL = json.loads((ROOT / "research/explorations/critical-path-model/i9/plan.json").read_text())["files"]
FILES = {**shared.PLAN["files"], **CRITICAL, **{k: v | {"chunk": f"prefix/wikidata-20261214/{k}.bin", "out": v["counts"]["out"]} for k, v in DEMAND.items()}, **PLAN["files"]}


def text(work: Path) -> Path:
    """The benchmark's text, from its own generator, eight times over"""
    path = work / "text8.bz2"
    if not (path.is_file() and shared.sha256(path) == FILES["text8"]["sha256"]):
        subprocess.run(["cargo", "build", "-q", "--release", "--example", "ab"], cwd=ROOT, check=True)
        pin = next(x.split('"')[1] for x in (ROOT / "tests/common/mod.rs").read_text().splitlines() if x.startswith("pub const BENCH_TEXT_COMMIT"))
        if subprocess.run(["git", "-C", str(ROOT), "cat-file", "-e", f"{pin}^{{tree}}"], capture_output=True).returncode:
            shared.sh("git", "-C", ROOT, "fetch", "-q", "--depth=1", "--no-tags", "origin", pin)
        (work / "gen").mkdir(exist_ok=True)
        shared.sh(ROOT / "target/release/examples/ab", "gen", work / "gen", "4", cwd=ROOT, stderr=subprocess.DEVNULL)
        one = (work / "gen/text.bz2").read_bytes()
        path.write_bytes(one * PLAN["text"]["copies"])
        if shared.sha256(path) != FILES["text8"]["sha256"]:
            raise SystemExit("VOID: the text is not the file plan.json pins")
    return path


def inputs(work: Path) -> dict[str, Path]:
    shared.PLAN["files"].update({k: v for k, v in FILES.items() if k != "text8"})
    names = (*PLAN["known"], *PLAN["held_out"])
    return shared.corpora(work, names) | {"text8": text(work)}


def per_block(work: Path, files: dict[str, Path]) -> dict[str, list[dict]]:
    prog = work / "counts"
    subprocess.run(["rustc", f"+{shared.TOOLCHAIN}", "-O", "-o", prog, shared.HERE / "counts.rs"], check=True)
    return {f: [{k: int(v) for k, v in r.items()} for r in csv.DictReader(io.StringIO(shared.sh(prog, p)), delimiter="\t")] for f, p in files.items()}


def build(work: Path) -> Path:
    """The release's tree at its tag, with this run's driver among its examples and nothing else changed"""
    tree = work / "release"
    if tree.exists():
        subprocess.run(["git", "-C", str(ROOT), "worktree", "remove", "--force", str(tree)], check=True)
    shared.sh("git", "-C", ROOT, "worktree", "add", "-q", "--detach", tree, PLAN["commit"])
    shutil.copy2(HERE / "driver.rs", tree / "examples/sct_driver.rs")
    env = {k: v for k, v in os.environ.items() if k not in ("RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS", "CARGO_TARGET_DIR")}
    env["RUSTUP_TOOLCHAIN"] = shared.toolchain_of(PLAN["release"])
    if os.environ.get("SCT_CORES"):
        env["RUSTFLAGS"] = "--cfg recal_machine"  # rehearsal off the i9 only
    subprocess.run(["cargo", "build", "-q", "--release", "--example", "sct_driver"], cwd=tree, env=env, check=True)
    if changed := shared.sh("git", "-C", tree, "status", "--porcelain", "--", "src", "Cargo.toml", "build.rs", ".cargo"):
        raise SystemExit(f"VOID: the tree is not the release's: {changed}")
    return tree


class Calls:
    def __init__(self, out: Path, tree: Path, files: dict[str, Path], perf: str):
        self.out, self.files, self.perf, self.hash = out, files, perf, {}
        self.exe = tree / "target/release/examples/sct_driver"
        self.binary = attribute.Binary(self.exe, tree.resolve())

    def command(self, contract, threads, file, calls=None) -> list[str]:
        cores = [os.environ["SCT_CORES"]] if os.environ.get("SCT_CORES") else []
        return [str(self.exe), str(self.files[file]), contract, str(threads), str(calls or PLAN["calls"][str(threads)]), str(FILES[file]["out"]), *cores]

    def read(self, text_: str, file: str) -> list[dict]:
        rows = [json.loads(x) for x in text_.splitlines() if x.startswith("{")]
        want = self.hash.setdefault(file, FILES[file].get("hash") or (rows[0]["hash"] if rows else None))
        if not rows or any(r["hash"] != want for r in rows):
            raise SystemExit(f"VOID: {file}: an output differs")
        return rows

    def timed(self, contract, threads, file, calls=None) -> dict:
        rows = self.read(shared.sh(*self.command(contract, threads, file, calls)), file)
        return {"contract": contract, "threads": threads, "file": file, "ms": [r["ms"] for r in rows], "cpu": [r["cpu"] for r in rows]}

    def stages(self, contract, threads, file, name) -> dict:
        data, events = self.out / "perf.data", shared.PASSES[name]
        text_ = shared.sh(self.perf, "record", "-q", *(x for e in events for x in ("-e", e)), "-F", PLAN["stages"]["hz"], "-k", "CLOCK_MONOTONIC", "--call-graph", shared.STACK,
                          "-o", data, "--", *self.command(contract, threads, file))
        self.read(text_, file)
        self.binary.maps.clear()
        self.binary.libc.clear()
        with subprocess.Popen([self.perf, "script", "-i", str(data), "--ns", "--no-inline", "--show-mmap-events", "--show-lost-events", "-F", "comm,tid,time,period,event,ip"],
                              stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True) as p:
            got = attribute.samples(p.stdout, self.binary, attribute.windows(text_.splitlines()))
        data.unlink()
        if p.returncode or got["user_only"]:
            raise SystemExit("VOID: perf script failed, or sampled user code only")
        sums: dict = {}
        for event, _, _, stage, _, period in ([*k, v] for k, v in got["cells"].items()):
            e = sums.setdefault(model.event_name(event), {})
            e[stage] = e.get(stage, 0.0) + period
        row = {"contract": contract, "threads": threads, "file": file, "pass": name, "samples": got["samples"], "lost": got["lost"]}
        if name == "clock":
            return row | {"stages": {k: v / 1e6 for k, v in next(iter(sums.values())).items()}}
        return row | {"events": sums}


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--work", type=Path, default=ROOT / "target/service-cost")
    ap.add_argument("--rounds", type=int, help="in place of every part's own (rehearsal)")
    ap.add_argument("--perf", default=shutil.which("perf"))
    a = ap.parse_args()
    a.work.mkdir(parents=True, exist_ok=True)
    rehearsal = bool(os.environ.get("SCT_CORES")) or bool(a.rounds)
    if not a.perf or not shared.perf_can(a.perf, "cpu-clock"):
        raise SystemExit("VOID: perf cannot be used here")
    passes = [p for p in PLAN["stages"]["passes"] if all(shared.perf_can(a.perf, e) for e in shared.PASSES[p])]
    if passes != PLAN["stages"]["passes"] and not rehearsal:
        raise SystemExit("VOID: the hardware counters are not all here")
    files = inputs(a.work / "corpora")
    blocks = per_block(a.work, files)
    (a.out / "blocks.json").write_text(json.dumps(blocks) + "\n")
    tree = build(a.work)
    c = Calls(a.out, tree, files, a.perf)
    (a.out / "run.json").write_text(json.dumps({
        "schema": 1, "release": PLAN["release"], "commit": PLAN["commit"], "recipe_commit": shared.sh("git", "-C", ROOT, "rev-parse", "HEAD").strip(), "rehearsal": rehearsal,
        "started": datetime.datetime.now(datetime.UTC).strftime("%Y-%m-%dT%H:%M:%SZ"), "machine": shared.machine(), "binary_sha256": shared.sha256(c.exe), "passes": passes,
        "plan_sha256": shared.sha256(HERE / "plan.json"), "rustc": shared.sh("rustc", f"+{shared.toolchain_of(PLAN['release'])}", "-V").strip()}, indent=1) + "\n")
    out = open(a.out / "rows.jsonl", "w")

    def put(part, round_, row):
        out.write(json.dumps({"part": part, "round": round_, "t": time.monotonic_ns(), **row}) + "\n")
        out.flush()

    turn = lambda jobs, r: (jobs[r % len(jobs):] + jobs[: r % len(jobs)])[:: 1 if r % 2 == 0 else -1]  # noqa: E731
    rounds = lambda part: a.rounds or PLAN["rounds"][part]  # noqa: E731
    for r in range(rounds("time")):
        for f, (k, t) in turn([(f, cell) for cell in T.CELLS for f in PLAN["known"]], r * 11):
            put("time", r, c.timed(k, t, f))
        print(f"known files: round {r + 1}", flush=True)
    predictions = score.predictions([json.loads(x) for x in (a.out / "rows.jsonl").read_text().splitlines()], blocks) | {"written_at_monotonic_ns": time.monotonic_ns()}
    (a.out / "predictions.json").write_text(json.dumps(predictions, indent=1) + "\n")
    print("predictions.json", shared.sha256(a.out / "predictions.json"), flush=True)
    for r in range(rounds("time")):
        for f, (k, t) in turn([(f, cell) for cell in T.CELLS for f in ("x4", *PLAN["held_out"], *PLAN["apart"])], r * 11):
            put("anchor" if f == "x4" else "time", r, c.timed(k, t, f))
        print(f"held-out files: round {r + 1}", flush=True)
    for r in range(rounds("stages")):
        for (k, t), f, p in turn([(cell, f, p) for cell in PLAN["stages"]["cells"] for f in PLAN["stages"]["files"] for p in passes], r * 5):
            put("stages", r, c.stages(k, t, f, p))
        print(f"stages: round {r + 1}", flush=True)
    out.close()
    text_, verdict = score.main(a.out)
    (a.out / "report.txt").write_text(text_)
    (a.out / "outcome.txt").write_text(("REHEARSAL: " if rehearsal else "") + verdict + "\n")
    print(text_)


if __name__ == "__main__":
    main()
