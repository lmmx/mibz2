#!/usr/bin/env python3
"""Count dynamic non-padding x86-64 instructions in the sealed kernel only.

GCC 14.2 on Linux x86-64 with AVX2 and BMI2. No tracing of outside
processes, timers, hardware counters or special privileges. The counter
and the separate verifier are outside the measured instruction stream.
"""

from pathlib import Path
import re
import subprocess as sp
import sys
import tempfile

if not __debug__:
    raise SystemExit("Assertions required")
here = Path(__file__).resolve().parent
inc = here.parents[1] / "bwt_surface_and_output_cuts/grammar"
flags = "-std=c++17 -O3 -Wall -Wextra -Werror -march=skylake -mno-red-zone -fno-stack-protector -fno-exceptions -fno-asynchronous-unwind-tables -fno-unwind-tables -fno-tree-loop-distribute-patterns -fno-jump-tables -fno-reorder-blocks-and-partition -fno-pie -fno-align-loops -fno-align-functions -fno-align-jumps -fno-align-labels".split()


def rewrite(source, single=False, instrument=True):
    result, block = [], []
    instructions = 0
    group = entry = None
    groups = ["change", "publish", "jump", "flush", "spill", "feed", "consume"]

    def flush():
        nonlocal instructions
        if not block:
            return
        instructions += len(block)
        if instrument:
            # No red zone. Preserve flags and all general registers.
            result.extend(("\tpushfq", f"\taddq ${len(block)}, ir_count(%rip)"))
            if group is not None:
                result.append(f"\taddq ${len(block)}, ir_extra+{16 * group}(%rip)")
            result.append("\tpopfq")
        result.extend(block)
        block.clear()

    for line in source.splitlines():
        s = line.strip()
        if not s or s.endswith(":") or s.startswith("."):
            flush()
            if s.startswith(".type") and "@function" in s:
                entry = s.split()[1].rstrip(",") + ":"
                group = next(
                    (j for j, g in enumerate(groups) if str(len(g)) + g + "E" in entry), None
                )
            if not s.startswith(".p2align"):
                result.append(line)
            if s == entry and group is not None and instrument:
                result.extend(("\tpushfq", f"\tincq ir_extra+{16 * group + 8}(%rip)", "\tpopfq"))
            continue
        op = s.split()[0]
        assert re.fullmatch("[a-z0-9]+", op) and ";" not in s, s
        assert not op.startswith(("rep", "loop", "sys", "int", "iret", "xbegin")), s
        block.append(line)
        if single or op.startswith(("j", "ret", "call")):
            flush()
    flush()
    return "\n".join(result) + "\n", instructions


def build(tmp, name, source, **kwargs):
    asm, count = rewrite(source, **kwargs)
    path = tmp / (name + ".s")
    obj = path.with_suffix(".o")
    path.write_text(asm)
    sp.run(["gcc", "-c", path, "-o", obj], check=True)
    undef = sp.check_output(["nm", "-u", obj], text=True).split()
    extra = ["U", "ir_extra"] if ", ir_extra+" in asm else []
    assert undef == ([] if name == "plain" else ["U", "ir_count"] + extra), undef
    dis = sp.check_output(["objdump", "-d", "--no-show-raw-insn", obj], text=True)
    lines = [s for s in dis.splitlines() if re.match(r"^\s*[0-9a-f]+:\s+", s)]
    assert len(lines) == count + 3 * asm.count("\tpushfq") + asm.count(", ir_extra+"), (
        len(lines),
        count,
    )
    exe = tmp / name
    sp.run(["g++", "-no-pie", tmp / "driver.o", obj, "-o", exe], check=True)
    return exe


def run(tmp, inputs):
    sp.run(["g++", *flags, "-S", here / "kernel.cpp", "-o", tmp / "kernel.s"], check=True)
    sp.run(
        [
            "g++",
            "-O3",
            "-std=c++17",
            "-Wall",
            "-Wextra",
            "-Werror",
            "-I",
            inc,
            "-c",
            here / "driver.cpp",
            "-o",
            tmp / "driver.o",
        ],
        check=True,
    )
    source = (tmp / "kernel.s").read_text()
    plain = build(tmp, "plain", source, instrument=False)
    block = build(tmp, "block", source)
    single = build(tmp, "single", source, single=True)
    a = sp.check_output([plain, inputs[0]])
    b = sp.check_output([block, inputs[0]])
    c = sp.check_output([single, inputs[0]])
    assert b == c
    assert [s.split(b",")[:7] for s in a.splitlines()] == [
        s.split(b",")[:7] for s in b.splitlines()
    ]
    print("First window matched per instruction and per block", file=sys.stderr)
    if len(inputs) == 1:
        sys.stdout.buffer.write(b)
    else:
        sp.run([block, *inputs], check=True)


if __name__ == "__main__":
    if sys.argv[1:2] == ["--inline"]:
        flags.append("-DINLINE_POLICY")
        del sys.argv[1]
    if len(sys.argv) < 2:
        raise SystemExit("usage: python3 count.py [--inline] windows/wikidata-20261019/w*.bin")
    with tempfile.TemporaryDirectory() as temp:
        run(Path(temp), sys.argv[1:])
