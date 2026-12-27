#!/usr/bin/env python3
"""usage: asm.py TREE [KERNELS] : the lookup loop of a tree that `make.py` wrote, against the kernel's own one-lane loop (`../lanes/src/lanes.s`):
the same machine code, byte for byte. So what is known of the kernel's loop, its price and its checks, is known of this one."""
import hashlib
import pathlib
import subprocess
import sys
import tempfile

tree = pathlib.Path(sys.argv[1])
kernels = pathlib.Path(sys.argv[2]) if len(sys.argv) > 2 else pathlib.Path(__file__).resolve().parents[1]


def code(text, use, tmp):
    # (by rustc's assembler, as in the crate: GNU's takes PUSH and push for one macro)
    (tmp / "a.s").write_text(text)
    (tmp / "a.rs").write_text(f'#![no_std]\ncore::arch::global_asm!(".set OBJ, 1", include_str!("a.s"), "{use} .Lx, x");\n')
    subprocess.run(["rustc", "--crate-type", "lib", "--emit", "obj", "-C", "codegen-units=1", "-o", tmp / "a.o", tmp / "a.rs"], check=True)
    r = subprocess.run(["objdump", "-r", "-j", ".text", tmp / "a.o"], check=True, stdout=subprocess.PIPE, text=True).stdout
    assert "R_X86_64" not in r, "a relocation in the code"
    for line in subprocess.run(["nm", "-S", tmp / "a.o"], check=True, stdout=subprocess.PIPE, text=True).stdout.splitlines():
        at, *size, _, name = line.split()
        if name == "x_one":
            subprocess.run(["objcopy", "-O", "binary", "-j", ".text", tmp / "a.o", tmp / "a.bin"], check=True)
            return (tmp / "a.bin").read_bytes()[int(at, 16):int(at, 16) + int(size[0], 16)]


with tempfile.TemporaryDirectory() as tmp:
    tmp = pathlib.Path(tmp)
    a = code((kernels / "lanes/src/lanes.s").read_text(), "LANES", tmp)
    b = code((tree / "src/joined/lanes.s").read_text(), "LANE", tmp)
print(f"{len(a)} bytes, {hashlib.sha256(a).hexdigest()[:16]};", "the same" if a == b else f"NOT the same: {len(b)} bytes")
sys.exit(a != b)
