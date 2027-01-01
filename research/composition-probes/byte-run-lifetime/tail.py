"""No timings. Deliberately allow process failures, never core dumps."""
import bz2, resource, subprocess as sp, sys, os
from pathlib import Path
work=Path(sys.argv[1]).resolve()
raw=b'\xff'*250+bytes(i%251 for i in range(700000))+(b'\xfc'*4+b'\xfd'*4)*30
(work/'tail.raw').write_bytes(raw)
(work/'tail.bz2').write_bytes(bz2.compress(raw,9))
def setup():
    os.sched_setaffinity(0,[4])
    resource.setrlimit(resource.RLIMIT_CORE,(0,0))
    if cap:
        resource.setrlimit(resource.RLIMIT_AS,(cap << 20,cap << 20))
for variant in sys.argv[2:]:
    reader=variant.startswith('reader')
    dep=work/variant.replace('reader','base')/'target/release/deps'
    exe=work/(variant+'.tail')
    flags=[] if variant.startswith(('base','reader')) else ['--cfg','reuse']
    sp.run(['rustc','--edition','2021','-O','-L',str(dep),'--extern','mibz2='+str(dep/'libmibz2.rlib'),*flags,'tail.rs','-o',exe],check=True)
    for mode in (['reader'] if reader else ['base'] if not flags else ['S','F'] if variant.startswith(('reuse','T')) else ['S']):
        for cap in [0,64]:
            p=sp.run([exe,mode],cwd=work,capture_output=True,preexec_fn=setup,text=True)
            print(variant,mode,cap,p.returncode,(p.stdout+p.stderr).strip(),flush=True)
            if not cap: p.check_returncode()
