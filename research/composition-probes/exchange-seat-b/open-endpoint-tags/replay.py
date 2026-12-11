"""Replay the pinned production lane walk and a tag-carrying variant in scratch."""

import argparse
import csv
import hashlib
import json
from pathlib import Path
import re
import subprocess
import tarfile
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
SOURCE = "56657ee1b52c45f32913fc98d933fead4e330662"
DATA = "41c03a5b22d630adb171231f5225da348b8055af"
GOLD = ROOT / "research/composition-probes/t121-first-expansion/replay.csv"


def archive(pin, path, destination):
    with subprocess.Popen(["git", "archive", pin, path], cwd=ROOT, stdout=subprocess.PIPE) as git:
        with tarfile.open(fileobj=git.stdout, mode="r|") as stream:
            stream.extractall(destination, filter="data")
        assert git.wait() == 0


def replace(source, old, new):
    assert source.count(old) == 1, old
    return source.replace(old, new)


def instrument(text, carry):
    # Diagnostic builds count source-level edge accesses on the control exits.
    # No instrumentation on a productive edge in the steady-state inner loop.
    if carry:
        text = replace(text, "        if !hit && !self.bad {",
                       '        eprintln!("ENDPOINT RUN {K} {done} {hit}");\n        if !hit && !self.bad {')
        text = replace(text, "                let tag = edges[*row as usize] & TAG;",
                       '                eprintln!("ENDPOINT BUDGET");\n                let tag = edges[*row as usize] & TAG;')
    else:
        text = replace(text, "        self.steps += K * done;",
                       '        eprintln!("ENDPOINT RUN {K} {done} {hit}");\n        self.steps += K * done;')
        text = replace(text, "hit || (0..K).any(|i| edges[j[i] as usize] & TAG != 0)",
                       'hit || (0..K).any(|i| { eprintln!("ENDPOINT BUDGET"); edges[j[i] as usize] & TAG != 0 })')
    text = replace(text, "        while i < lanes.len() {",
                   '        while i < lanes.len() {\n            eprintln!("ENDPOINT CHECK");')
    text = replace(text, "            let edge = self.edges[self.anchors",
                   '            eprintln!("ENDPOINT START");\n            let edge = self.edges[self.anchors')
    text = replace(text, "    let m = edges.len();",
                   '    let m = edges.len();\n    eprintln!("ENDPOINT ROWS {m}");')
    return text


def prepare(directory, carry, profile):
    archive(SOURCE, "src", directory)
    # Expose only the crate's existing unit-test helper for loading raw columns.
    runs = directory / "src/runs.rs"
    text = runs.read_text()
    start = text.index("    pub(crate) fn of_column(")
    end = text.index("\n    }", start) + len("\n    }")
    helper = text[start:end].replace("pub(crate) fn", "pub fn")
    # Per-byte record counts are compiled out of the production Runs structure.
    helper = replace(helper, "                r.per[c as usize] += 1;\n", "")
    runs.write_text(text + "\n#[cfg(not(test))]\nimpl Runs {\n" + helper + "\n}\n")
    if carry:
        subprocess.run(["git", "apply", str(HERE / "carry.patch")], cwd=directory, check=True)
    lanes = directory / "src/open/lanes.rs"
    text = lanes.read_text()
    if not profile:
        text = instrument(text, carry)
    lanes.write_text(text)
    rustc = ["rustc", "--edition=2021", "-C", "opt-level=3"]
    subprocess.run(rustc + ["--crate-name", "mibz2", "--crate-type", "rlib", "src/lib.rs",
                            "-o", "libmibz2.rlib"], cwd=directory, check=True)
    subprocess.run(rustc + [str(HERE / "fixture.rs"), "--extern", "mibz2=libmibz2.rlib",
                            "-o", "fixture"], cwd=directory, check=True)


def replay(directory, column, primary, gold, carry, profile):
    command = [directory / "fixture", column, str(primary), directory]
    output = directory / "profile.out"
    if profile:
        symbols = subprocess.check_output(["nm", "--defined-only", directory / "fixture"], text=True)
        (walk,) = [line.split()[-1] for line in symbols.splitlines()
                   if line.endswith("5mibz24open5lanes4walk")]
        command = ["valgrind", "--tool=callgrind", "--collect-atstart=no",
                   "--demangle=no", "--toggle-collect=" + walk, "--cache-sim=yes",
                   "--dump-instr=yes", "--compress-pos=no", "--compress-strings=no",
                   "--I1=32768,8,64", "--D1=32768,8,64", "--LL=262144,4,64",
                   "--callgrind-out-file=" + str(output)] + command
    run = subprocess.run(command,
                         capture_output=True, text=True, check=True)
    assert run.stdout.split() == [gold["encoded"], gold["decoded"], gold["crc"]]
    for stage in ("encoded", "decoded"):
        data = (directory / (stage + ".bin")).read_bytes()
        assert hashlib.sha256(data).hexdigest() == gold[stage + "_sha256"]
    if profile:
        entries = dict(line.split(": ", 1) for line in output.read_text().splitlines()
                       if line.startswith(("events: ", "summary: ")))
        events = entries["events"].split()
        counters = dict(zip(events, map(int, entries["summary"].split())))
        assert counters["Ir"] > 0
        asm = subprocess.check_output(["objdump", "-d", "-M", "intel", "--disassemble=" + walk,
                                       directory / "fixture"], text=True)
        # The sign test in the stock settlement loop reads edges[lane.j].
        pcs = re.findall(r"^\s*([0-9a-f]+):[^\n]*\bcmp\s+DWORD PTR \[[^\]]+\*4\],0x0$", asm, re.M)
        assert len(pcs) == (0 if carry else 1), pcs
        recheck = dict.fromkeys(events, 0)
        if pcs:
            row, = [line for line in output.read_text().splitlines() if line.startswith("0x" + pcs[0] + " ")]
            recheck.update(zip(events, map(int, row.split()[2:])))
            assert recheck["Ir"] == recheck["Dr"] > 0
        return (tuple(counters[k] for k in ("Ir", "Dr", "Dw", "DLmr", "DLmw"))
                + tuple(recheck[k] for k in ("Dr", "D1mr", "DLmr")))
    lines = [line.split()[1:] for line in run.stderr.splitlines() if line.startswith("ENDPOINT ")]
    (rows,) = [int(line[1]) for line in lines if line[0] == "ROWS"]
    starts = lines.count(["START"])
    assert starts == 16
    calls = [(int(k), int(done), hit == "true") for typ, k, done, hit in
             (line for line in lines if line[0] == "RUN")]
    assert starts + sum(k * done for k, done, _ in calls) == rows
    checks = lines.count(["CHECK"])
    assert checks == sum(k for k, _, _ in calls)
    budget = lines.count(["BUDGET"])
    gathered = sum(k for k, _, hit in calls if hit)
    # Includes setup-free productive reads, start's tag probes, the interrupting
    # gathers, budget probes, and (for stock only) the settlement tag rereads.
    reads = rows + starts + gathered + budget + (0 if carry else checks)
    return rows, calls, checks, budget, reads


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("data", type=Path, nargs="?", help="extracted admitted-bwt directory")
    parser.add_argument("--callgrind", action="store_true", help="profile the uninstrumented lane walk")
    args = parser.parse_args()
    rust = subprocess.check_output(["rustc", "--version"], text=True).strip()
    assert rust.startswith("rustc 1.99.1 "), rust
    print(rust)
    if args.callgrind:
        print("block  variant         Ir         Dr         Dw    DLmr    DLmw   recheck_Dr/D1mr/DLmr")
    else:
        print("block   visits   exits  tag_lanes  budget_old/new   checks   old_reads  new_reads  saved    crc")
    with tempfile.TemporaryDirectory(prefix="open-endpoint-tags-") as temp:
        work = Path(temp)
        if args.data:
            data = args.data.resolve()
        else:
            archive(DATA, "admitted-bwt", work)
            data = work / "admitted-bwt"
        variants = [work / "stock", work / "carry"]
        for index, directory in enumerate(variants):
            directory.mkdir()
            prepare(directory, bool(index), args.callgrind)
        with GOLD.open() as f:
            reference = {int(row["block"]): row for row in csv.DictReader(f)}
        totals = [0] * 9
        profile_totals = [[0] * 8, [0] * 8]
        for block in json.loads((data / "manifest.json").read_text())["blocks"]:
            column = data / block["file"]
            assert hashlib.sha256(column.read_bytes()).hexdigest() == block["sha256"]
            index = block["provenance"]["large_block_index"]
            gold = reference[index]
            old, new = [replay(d, column, block["primary_index"], gold, bool(i), args.callgrind)
                        for i, d in enumerate(variants)]
            if args.callgrind:
                for i, counters in enumerate((old, new)):
                    profile_totals[i] = [a + b for a, b in zip(profile_totals[i], counters)]
                    label = ("stock", "carry")[i]
                    print(f"{index:5} {label:>8}", *counters)
                continue
            assert old[:3] == new[:3]
            rows, calls, checks, budget, reads = old
            gathers = sum(k for k, _, hit in calls if hit)
            values = (rows, len(calls), gathers, budget, new[3], checks, reads, new[4], reads - new[4])
            totals = [a + b for a, b in zip(totals, values)]
            print(f"{index:5} {rows:8} {len(calls):7} {gathers:10} {budget:7}/{new[3]:3} "
                  f"{checks:8} {reads:11} {new[4]:10} {reads - new[4]:6}  {gold['crc']}")
        if args.callgrind:
            print("stock total:", *profile_totals[0])
            print("carry total:", *profile_totals[1])
            print("carry minus stock:", *(b - a for a, b in zip(*profile_totals)))
        else:
            print("totals:", *totals)


if __name__ == "__main__":
    main()
