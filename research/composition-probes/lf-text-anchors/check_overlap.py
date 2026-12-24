"""Machine-code check for direct and indexed consumers in each paired build."""
import hashlib
import subprocess
import re
from pathlib import Path
for m in ("normal","pop"):
    p=Path("../../../target/overlap-"+m)
    text=subprocess.check_output(["objdump","-dC","--no-show-raw-insn",p],text=True)
    print(m,hashlib.sha256(p.read_bytes()).hexdigest())
    probes=[]
    for fn in text.split("\n\n"):
        title=fn.partition("\n")[0]
        if not re.search(r" <frontier::overlap::Tape<_>::(sample|chain|expand)>:",title):continue
        count=fn.count("popcnt")
        if "sample" in title:probes.append(count)
        print(title,hashlib.sha256(fn.encode()).hexdigest(),len(fn.splitlines()),"popcnt",count,
              "software mask",fn.count("55555555"))
    assert len(probes)==4 and sum(x>0 for x in probes)==(2 if m=="pop" else 0)
