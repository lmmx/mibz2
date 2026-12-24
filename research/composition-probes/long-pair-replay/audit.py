"""Keep disassembly of the two executed program loops and the common AVX2 spelling body."""

import hashlib
import pathlib
import re
import subprocess

exe = pathlib.Path("target/paid-pair/target/release/mibz2")
print("SHA-256", hashlib.sha256(exe.read_bytes()).hexdigest())
print(subprocess.check_output(["rustc", "-Vv"], text=True))
code = subprocess.check_output(["objdump", "-d", "-C", "--no-show-raw-insn", exe], text=True)
for function in ("Program>::emit", "Program>::replay", "spell_program_page", "spell_inline_long_avx2", "crc::clmul_update"):
    group = next(
        body for body in code.split("\n\n")
        if re.search(r"^[0-9a-f]+ <.*" + re.escape(function) + r"(::h[0-9a-f]+)?>:", body)
    )
    print(group)
