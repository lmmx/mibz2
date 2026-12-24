"""Summarize the actual optimized instruction paths, retaining text hashes."""
import hashlib
import os
import re
import subprocess
from pathlib import Path

root=Path(__file__).resolve().parents[3]/"target"
for exe,keep in [
 ("powers","powers::Map::square|powers::Map::samples|powers::emit"),
 ("frontier","frontier::Jump<_>::fill|frontier::run"),
 ("jump-direct/target/release/mibz2",r"mibz2::(jump::(run|paid|expand|Jump<_>::(sample|fill|make|write))|placed::contiguous::budget::attempt_budget|open::out_tail_tour::(program::Program::(emit|independent|record)|Arena::chase_pages|spell_program_page|spell_inline_long_avx2)|crc::clmul_update|runs::front_compact)")
]:
    path=root/exe
    print(exe,hashlib.sha256(path.read_bytes()).hexdigest(),os.getenv("RUSTFLAGS","default target"))
    text=subprocess.check_output(["objdump","-dC","--no-show-raw-insn",path],text=True)
    for fn in text.split("\n\n"):
        title=fn.split("\n",1)[0].split(" <",1)[-1].removesuffix(">:")
        if not re.fullmatch(keep,title):
            continue
        ops=re.findall(r"^\s+[0-9a-f]+:\s+(\w+)",fn,re.M)
        targets=sorted(set(re.findall(r"call\s+[0-9a-f]+ <(mibz2::[^\n]+)>",fn)))
        print(title,hashlib.sha256(fn.encode()).hexdigest(),len(ops),"ops",
            "vector",sum(x.startswith("v") for x in ops),"pclmul",sum("pclmul" in x for x in ops),
            "popcnt",ops.count("popcnt"),"shifts",sum(op.startswith(("shr","shl","sal")) for op in ops),
            "calls",",".join(targets)[:500] or "-")
