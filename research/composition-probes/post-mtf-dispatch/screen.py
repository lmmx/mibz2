"""Stage and time copies of the actual one-worker recycled decoder. Run from repo root."""
from __future__ import annotations

import argparse
import bz2
import collections
import concurrent.futures
import gzip
import hashlib
import json
import os
from pathlib import Path
import random
import shutil
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
PIN = "d22f44bb18ea848585a7be6b99039d8076167fc2"
V5 = ROOT / "bench/cooperative/bench-factorial-v5-i9.json"
FILES = {Path(k).stem: (ROOT / k, v) for k, v in json.loads(V5.read_text())["measure"]["files"].items()}
BLOCKS = dict(wikidata=431, text=8, runs=1, pattern=6, records=3, random=3)
COMMON = ["par-fused", "worker-kernel-stack", "atlas-magic-avx2"]
FLAGS = dict(R="retained-ranks", B="atlas-elim-bm8", S="atlas-settle-v6",
             P="elim-pair33", F="atlas-fused-seal-wire", X="spell-xmm8",
             L="spell-literal-prefix", V="atlas-elim-v6c")
OPEN = ["".join(c for i, c in enumerate("RBSP") if bits & (1 << i)) or "base"
        for bits in range(16)] + ["RBS" + c for c in "FXLV"]
OTHER = dict(seg="crate::bwt::Segmented", cells="crate::bwt::Cells",
             lazy="crate::bwt::LazyCells", w12="crate::bwt::W12LazyCells",
             plain="probe::Other<0>", staged="probe::Other<1>",
             clean="probe::Other<2>", plain_staged="probe::Other<3>")
ARMS = OPEN + list(OTHER)
BUILDS = {"default": "", "jcc32": "-C llvm-args=-x86-branches-within-32B-boundaries"}
ROUNDS = 12
SEED = 3853


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def change(text, old, new):
    if text.count(old) != 1:
        raise ValueError(f"expected one source cut for {old!r}")
    return text.replace(old, new)


def stage(dest, arm):
    # No changes below the parent kernels or to the upstream scanner.
    with subprocess.Popen(["git", "archive", PIN, "Cargo.toml", "Cargo.lock", "README.md",
                           "rust-toolchain.toml", "src", "examples", "tests", "benches"],
                          cwd=ROOT, stdout=subprocess.PIPE) as git:
        subprocess.run(["tar", "-x", "-C", dest], stdin=git.stdout, check=True)
        assert git.wait() == 0
    src = dest / "src"
    parent = src / "pooled/par_fused.rs"
    text = parent.read_text()
    if arm in OTHER:
        text = change(text, "use crate::bwt::OpenCells;", f"type OpenCells = {OTHER[arm]};")
    text = change(text, "        let bytes = decode_owned(&mut b, k, &mut dec.scratch, |n, s| {",
                  """        let on_records = crate::runs::takes_runs_compact(&b);
        let alpha = b.eob - 1;
        let mut clock = None;
        let bytes = decode_owned(&mut b, k, &mut dec.scratch, |n, s| {
            let shape = probe::Shape {bit, n, syms: s.bytes.len(), alpha,
                records: on_records.then_some(0)};
            clock = Some((shape, std::time::Instant::now()));""")
    text = change(text, "        if dec.syms.bytes.capacity() == 0 {",
                  """        if let (Some((shape, start)), Ok(v)) = (clock, &bytes) {
            let ns = start.elapsed().as_nanos();
            probe::record(shape, &dec.scratch, v.len(), ns);
        }
        if dec.syms.bytes.capacity() == 0 {""")
    parent.write_text(text + '\n#[path = "probe.rs"]\npub mod probe;\n')
    shutil.copyfile(HERE / "probe.rs", src / "pooled/probe.rs")
    if arm == "census":
        # In a separate trace-only executable observe actual Finished/Inverted/retry.
        lib = src / "lib.rs"
        text = lib.read_text()
        start = text.index("let settled_crc = match s.inverse.invert_and_unrle_runs(",
                           text.index("pub(crate) fn decode_owned<"))
        end = text.index('#[cfg(feature = "ideal-rle1")]', start)
        match = text[start:end]
        for i, result in enumerate(["FinishedCrc(computed) => Some(computed),",
                                    "Inverted => None,", "NotHandled => {"], 1):
            before, after = result.split(" => ")
            body = after[0:-1] if i < 3 else ""
            finish = "}," if i < 3 else ""
            match = change(match, result, before + " => { crate::pooled::par_fused::probe::RESULT.set("
                           + str(i) + "); " + body + finish)
        lib.write_text(text[:start] + match + text[end:])
    (src / "bin").mkdir(exist_ok=True)
    (src / "bin/block_screen.rs").write_text("fn main() { mibz2::pooled::par_fused::probe::main() }\n")


def build(work, layout, arm):
    dest = work / layout / arm
    dest.mkdir(parents=True, exist_ok=True)
    flags = "RBS" if arm in OTHER or arm == "census" else "" if arm == "base" else arm
    features = COMMON + [FLAGS[c] for c in flags] + (["trace"] if arm == "census" else [])
    key = dict(parent=PIN, screen=sha(HERE / "screen.py"), probe=sha(HERE / "probe.rs"),
               features=features, rustflags=BUILDS[layout], compiler=subprocess.check_output(
                   ["rustc", "-V"], cwd=ROOT, text=True).strip())
    assert key["compiler"] == "rustc 1.99.1 (58cf8f9c3 2026-10-13)"
    exe = dest / "block_screen"
    manifest = dest / "build.json"
    if exe.exists() and manifest.exists() and json.loads(manifest.read_text()) == dict(key, exe=sha(exe)):
        return
    with tempfile.TemporaryDirectory(dir=dest) as td:
        copy = Path(td)
        stage(copy, arm)
        env = {**os.environ, "RUSTFLAGS": BUILDS[layout], "CARGO_TARGET_DIR": str(copy / "target")}
        env.pop("CARGO_ENCODED_RUSTFLAGS", None)
        with (dest / "build.log").open("w") as log:
            subprocess.run(["cargo", "build", "--release", "--locked", "--bin", "block_screen",
                            "--features", ",".join(features)], cwd=copy, env=env, check=True,
                           stdout=log, stderr=subprocess.STDOUT)
        shutil.copy2(copy / "target/release/block_screen", exe)
    manifest.write_text(json.dumps(dict(key, exe=sha(exe)), indent=2) + "\n")
    print("built", layout, arm, flush=True)


def inputs(work):
    ref = work / "reference"
    ref.mkdir(parents=True, exist_ok=True)
    for name, (path, digest) in FILES.items():
        assert sha(path) == digest
        with bz2.open(path) as source, (ref / name).open("wb") as out:
            shutil.copyfileobj(source, out)
    return [str(ref), *(str(p) for p, _ in FILES.values())]


def ask(proc, op):
    proc.stdin.write(op + "\n")
    proc.stdin.flush()
    rows = []
    for line in proc.stdout:
        if line.strip() == "done":
            return rows
        rows.append(line.strip())
    raise RuntimeError(f"{proc.args[0]} {op} failed, exit={proc.wait()}")


def order(arms):
    rng = random.Random(SEED)
    for _ in range(ROUNDS // 2):
        pair = list(arms)
        rng.shuffle(pair)
        yield pair
        yield list(reversed(pair))


def measure(work, layouts, arms, cpu, result):
    if cpu not in os.sched_getaffinity(0):
        raise ValueError(f"CPU {cpu} not allowed")
    os.sched_setaffinity(0, {cpu})
    args = inputs(work)
    result.mkdir(parents=True)
    with (result / "inputs.json").open("w") as out:
        json.dump(dict(cpu=cpu, files={n: d for n, (_, d) in FILES.items()},
                       reference={n: sha(Path(args[0]) / n) for n in FILES},
                       lscpu=subprocess.check_output(["lscpu"], text=True).splitlines()[:22],
                       parent=PIN, seed=SEED, rounds=ROUNDS, layouts=layouts, arms=arms),
                  out, indent=2)
    builds = {}
    for layout in layouts:
        children = {}
        try:
            for arm in ["census", *arms]:
                home = work / layout / arm
                exe = home / "block_screen"
                manifest = json.loads((home / "build.json").read_text())
                assert manifest["exe"] == sha(exe)
                assert manifest["probe"] == sha(HERE / "probe.rs")
                assert manifest["screen"] == sha(HERE / "screen.py")
                builds[f"{layout}/{arm}"] = manifest
                proc = subprocess.Popen([str(exe), *args], text=True,
                                        stdin=subprocess.PIPE, stdout=subprocess.PIPE)
                children[arm] = proc
                rows = ask(proc, "check")
                assert collections.Counter(x.split()[0] for x in rows) == BLOCKS
                if arm == "census":
                    (result / f"{layout}.tsv").write_text(
                        "file\tid\tbit\tgroup\tn\tsyms\talpha\tr\tbytes\troute\tthin\tthin_ns\n"
                        + "\n".join(rows) + "\n")
                    identities = [x.split()[:9] for x in rows]
                else:
                    assert [x.split()[:9] for x in rows] == identities
                print("exact", layout, arm, flush=True)
            costs = ask(children["RBS"], "cost")
            (result / f"{layout}-cost.tsv").write_text(
                "file\tpair\tblocks\tdirect_ns\tbranch_ns\n" + "\n".join(costs) + "\n")
            with gzip.open(result / f"{layout}-raw.tsv.gz", "xt") as out:
                out.write("round\tslot\tarm\tfile\tid\tbit\tns\n")
                for rn, schedule in enumerate(order(arms)):
                    for slot, arm in enumerate(schedule):
                        rows = ask(children[arm], "sweep")
                        assert [x.split()[:3] for x in rows] == [x[:3] for x in identities]
                        out.writelines(f"{rn}\t{slot}\t{arm}\t{row}\n" for row in rows)
                    out.flush()
                    print(layout, rn, "complete", flush=True)
        finally:
            for proc in children.values():
                proc.stdin.close()
                proc.wait()
    (result / "builds.json").write_text(json.dumps(builds, indent=2) + "\n")


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("action", choices=["build", "measure"])
    ap.add_argument("work", type=Path)
    ap.add_argument("--cpu", type=int, default=1)
    ap.add_argument("--jobs", type=int, default=3)
    ap.add_argument("--layouts", nargs="+", choices=BUILDS, default=list(BUILDS))
    ap.add_argument("--arms", nargs="+", choices=ARMS, default=ARMS)
    ap.add_argument("--result", type=Path, default=HERE / "screen")
    opts = ap.parse_args()
    if opts.action == "build":
        with concurrent.futures.ThreadPoolExecutor(opts.jobs) as pool:
            jobs = [pool.submit(build, opts.work.resolve(), layout, arm)
                    for layout in opts.layouts for arm in ["census", *opts.arms]]
            for job in jobs:
                job.result()
    else:
        measure(opts.work.resolve(), opts.layouts, opts.arms, opts.cpu, opts.result)
