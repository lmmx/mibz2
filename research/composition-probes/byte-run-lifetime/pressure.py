"""Shift from a repetitive member to full-sized text blocks, accounting for scratch."""
import bz2, resource, subprocess as sp, sys, os
from pathlib import Path
work=Path(sys.argv[1]).resolve()
text=(work/'data/text.raw').read_bytes()[:7937675]
literal=b'abcdef'*149900
(work/'pressure.raw').write_bytes(literal+text*2)
(work/'pressure.bz2').write_bytes(bz2.compress(literal)+bz2.compress(text)*2)
def setup():
    os.sched_setaffinity(0,[4])
    resource.setrlimit(resource.RLIMIT_CORE,(0,0))
    if cap:
        resource.setrlimit(resource.RLIMIT_AS,(cap << 20,cap << 20))
for variant in sys.argv[2:]:
    dep=work/variant/'target/release/deps'
    exe=work/(variant+'.pressure')
    flags=[] if variant.startswith('base') else ['--cfg','reuse']
    sp.run(['rustc','--edition','2021','-O','-L',str(dep),'--extern','mibz2='+str(dep/'libmibz2.rlib'),*flags,'pressure.rs','-o',exe],check=True)
    for cap in [0,*range(48,73)]:
        p=sp.run([exe],cwd=work,capture_output=True,preexec_fn=setup,text=True)
        print(variant,cap,p.returncode,(p.stdout+p.stderr).strip(),flush=True)
        if not cap: p.check_returncode()
