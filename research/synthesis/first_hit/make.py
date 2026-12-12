# Adapt the published private scanner in a disposable copy. Exact pin only.
from pathlib import Path
import sys
src, out, ref = map(Path, sys.argv[1:])
import subprocess
subprocess.run([sys.executable,src/'tile_build.py', ref, out],check=True)
p=out/'source'/'block.rs'
s=p.read_text()
old='    syms.push(v as u16);\n    syms.push((v>>16)as u16);'
assert s.count(old)==1
p.write_text(s.replace(old,'    unsafe { syms.set_len(v as u32 as usize); }'))
