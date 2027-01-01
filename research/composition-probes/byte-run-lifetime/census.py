"""Additional instrumentation in an isolated copy of meterD, after training."""
from pathlib import Path
import subprocess as sp,sys,os
root=Path(sys.argv[1]).resolve()/'meterD'
src=root/'src/open.rs'
meter=root/'src/meter.rs'
before=src.read_text()
orig=meter.read_text()
key='out.resize(n + INLINE, 0);'
assert before.count(key)==4
try:
    src.write_text(before.replace(key,'crate::meter::timed(16, (n+INLINE).saturating_sub(out.len()), || out.resize(n+INLINE,0));'))
    meter.write_text(orig.replace('16]', '17]').replace('"empty",','"empty", "scratch",'))
    sp.run(['cargo','build','--locked','--release','--example','measure'],check=True,cwd=root,env=dict(os.environ,RUSTFLAGS=''))
    for name in ['wiki','text','random','r4','r20','r255','giant']:
        data=root.parent/'data'/name
        print('#',name,flush=True)
        sp.run(['taskset','-c','2',root/'target/release/examples/measure',data.with_suffix('.bz2'),'micro',str(data.with_suffix('.raw').stat().st_size),'3'],check=True)
finally:
    src.write_text(before)
    meter.write_text(orig)
