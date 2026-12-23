"""Run the preflight and the two balanced builds. No result selection."""
import argparse
import contextlib
import csv
from hashlib import sha256
import io
import json
from pathlib import Path
import subprocess

import disassemble
import forecast as f

BUILDS = ("default", "jcc32")
REQUIRE = disassemble.require
TARGET = f.ROOT / "target/flat-pair-price"


def profile(doc):
    rows = list(csv.DictReader(io.StringIO(doc), delimiter="\t"))
    REQUIRE(tuple(r["arm"] for r in rows) == f.ARMS, "treatments")
    for r in rows:
        for name, value in dict(blocks=233, strips=755021, steps=2668970, bands=827858,
                                rows=26567581, pre_rle=209697662, output=209691304).items():
            REQUIRE(int(r[name]) == value, (r["arm"], name))
        arm = r["arm"]
        if arm.startswith(("P", "H")):
            counts = f.census(int(arm[1:]))
            for key, expected in {
                "entries": counts["deferred"], "max_entries": counts["peak_table"] // 8,
                "seal_copies": counts["seal_copies"], "seal_bytes": counts["seal_bytes"],
                "tape_with_headers": counts["payload"] + counts["headers"],
                "peak_tape_table": counts["peak_total"],
            }.items():
                REQUIRE(int(r[key]) == expected, (arm, key))
        elif arm.startswith("N"):
            REQUIRE(all(int(r[k]) > 0 for k in ("entries", "dag_roots", "dag_leaves")), arm)
        elif arm != "ship":
            REQUIRE(int(r["tape_with_headers"]) == 32908226, arm)


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def binary(build):
    return TARGET / build / "release/pair_price"


def run(build, corpus, mode):
    return subprocess.check_output(["taskset", "-c", str(f.CPU), binary(build), corpus, mode])


def write(path, data):
    with path.open("xb") as out:
        out.write(data)


def machine(build):
    buf = io.StringIO()
    with contextlib.redirect_stdout(buf):
        disassemble.report(TARGET, build)
    return buf.getvalue().encode()


def preflight(corpus, folder):
    folder.mkdir(exist_ok=True, parents=True)
    pin = {"rustc": disassemble.output("rustc", "-vV").splitlines(),
           "cpu": f.CPU, "forecast_sha256": digest(f.HERE / "forecast.json"),
           "input_sha256": digest(corpus), "artifacts": {}}
    REQUIRE(pin["rustc"][0].startswith("rustc 1.99.1 "), pin["rustc"])
    pin["model"] = next(line.split(":", 1)[1].strip()
                        for line in Path("/proc/cpuinfo").read_text().splitlines()
                        if line.startswith("model name"))
    verified = None
    for build in BUILDS:
        target = digest(binary(build))
        code = machine(build)
        witness = run(build, corpus, "verify")
        profile(witness.decode())
        REQUIRE(verified is None or verified == witness, "D/J counts")
        REQUIRE(target == digest(binary(build)), "changed during preflight")
        verified = witness
        write(folder / f"{build}.asm.txt", code)
        pin["artifacts"][build] = target
        print(build, target, "verified", flush=True)
    write(folder / "verified.tsv", verified)
    write(folder / "lock.json", (json.dumps(pin, indent=2) + "\n").encode())


def measure(corpus, folder):
    lock = json.loads((folder / "lock.json").read_text())
    REQUIRE(lock["cpu"] == f.CPU and lock["input_sha256"] == digest(corpus), "host or input")
    REQUIRE(lock["forecast_sha256"] == digest(f.HERE / "forecast.json"), "forecast")
    profile((folder / "verified.tsv").read_text())
    for build in BUILDS:
        REQUIRE(not (folder / f"{build}.tsv").exists(), "keep every round")
        REQUIRE(lock["artifacts"][build] == digest(binary(build)), "binary differs")
        REQUIRE(machine(build) == (folder / f"{build}.asm.txt").read_bytes(), "different disassembly")
    for build in BUILDS:
        # The executable verifies all 233 blocks again before the warmups.
        with (folder / f"{build}.tsv").open("xb") as out:
            subprocess.run(["taskset", "-c", str(f.CPU), binary(build), corpus, "measure"],
                           stdout=out, check=True)
        REQUIRE(lock["artifacts"][build] == digest(binary(build)), "changed during scoring")
        print(build, "complete", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("mode", choices=["preflight", "measure"])
    parser.add_argument("corpus", type=Path)
    parser.add_argument("folder", type=Path)
    args = parser.parse_args()
    REQUIRE(f.forecast() == json.loads((f.HERE / "forecast.json").read_text()), "forecast drift")
    REQUIRE(f.forecast()["corpus_sha256"] == digest(args.corpus), "wrong corpus")
    (preflight if args.mode == "preflight" else measure)(args.corpus, args.folder)
