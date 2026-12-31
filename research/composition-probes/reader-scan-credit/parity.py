"""Keep machine-code checks for the actual binaries, without storing the binaries."""
import collections
import hashlib
import re
import subprocess
import sys
from pathlib import Path

for name in sys.argv[1:]:
    binary = Path(name)
    print(name, hashlib.sha256(binary.read_bytes()).hexdigest())
    symbols = subprocess.check_output(['nm', '-SC', name], text=True).splitlines()
    for pattern,required in [('::block::decode_runs_bmi2::<.*::SymBuf>$', ('shlx','shrx')),
                             ('::magic_avx2::find_blocks_avx2_stride2$', ('ymm',))]:
        hits = [s for s in symbols if re.search(pattern,s)]
        assert len(hits)==1,hits
        addr, size, _, label = hits[0].split(maxsplit=3)
        print(label,addr,size)
        code = subprocess.check_output(['objdump','-d','-C','--no-show-raw-insn',
                    '--start-address=0x'+addr, '--stop-address='+hex(int(addr,16)+int(size,16)),name],text=True)
        lines = [l.strip() for l in code.splitlines() if re.match(r'^\s*[0-9a-f]+:\s+',l)]
        ops = collections.Counter(l.split()[1] for l in lines)
        print('instructions',len(lines),'opcode digest',hashlib.sha256(
              ' '.join(l.split()[1] for l in lines).encode()).hexdigest())
        for op in required:
            examples = [s for s in lines if op in s]
            assert examples,op
            print(op,len(examples),*examples[:2])
        print('branches',sum(n for k,n in ops.items() if k.startswith('j')))
