#!/usr/bin/env bash
# Supplementary local fault images only, outside the two lab pins. Run from validate.sh.
set -euo pipefail
root=${1:?path with fetched sources and readers}
p=$(dirname "$0")
reader=research/composition-probes/scanner-local-finish/reader.rs
for arm in issuer worker; do
    d=$root/fault-$arm
    mkdir "$d"
    cp -R "$root/$arm/src" "$d/"
    # 1024 cannot fit in the 16 x 64 bit mask. The checked API returns false before
    # a syscall for that role. Send the unaltered chosen CPU to the other role.
    python3 - "$d/src/parallel.rs" <<'PY'
from pathlib import Path
import sys
src=Path(sys.argv[1])
s=src.read_text()
original="    pin::set_scanner_cpu(Some(cpu));"
assert s.count(original)==1
s=s.replace(original,'''    let deny = if issuer { "issuer" } else { "worker" };
    let cpu = if std::env::var("TEST_DENY").as_deref()==Ok(deny) { 1024 } else { cpu };
'''+original)
src.write_text(s)
PY
    rustc --edition=2021 -O --crate-type=rlib --crate-name=mibz2 --cfg 'feature="scan-oracle"' "$d/src/lib.rs" -o "$d/libfault.rlib"
    rustc --edition=2021 -O --extern "mibz2=$d/libfault.rlib" "$reader" -o "$d/read"
done
python3 -B - "$root" "$p" <<'PY'
from io import BytesIO
from pathlib import Path
import bz2,os,runpy,struct,subprocess,sys
base=Path(sys.argv[1])
field=runpy.run_path(str(Path(sys.argv[2])/'placement.py'))['field']
plain=bytes(range(256))*600
data=bz2.compress(plain)
packet=base/"packet"
packet.write_bytes(struct.pack("<I",len(data))+data)
for arm in ("issuer","worker"):
    for n in (6,7):
        for role in ("pass","issuer","worker"):
            reader=base/("fault-"+arm)/"read"
            raw=subprocess.check_output([reader,packet,str(n)],env=dict(os.environ,TEST_DENY=role),timeout=30)
            r=BytesIO(raw)
            status,output=field(r),field(r)
            assert not r.read()
            if role=="pass":
                assert status==f"Ok({len(plain)})".encode() and output==plain
            else:
                want=b"worker=true, issuer=false" if role=="issuer" else b"worker=false, issuer=true"
                assert status.startswith(b'Err(') and want in status and not output,(arm,n,role,status)
            print("fault image",arm,n,role,len(output))
PY
