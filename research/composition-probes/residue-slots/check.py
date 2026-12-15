"""Exercise each changed owned decoder with the prior differential, including overflows."""

import subprocess as sp
import sys
import tempfile
from pathlib import Path

from stage import PREV, ROOT, P, build

for form in ("wide", "packed"):
    dest = Path(sys.argv[1]).resolve() / form
    build(dest, "order", form)
    with tempfile.TemporaryDirectory(dir=ROOT / "target") as tmp:
        for name in ("check.py", "differential.rs"):
            code = sp.check_output(["git", "show", f"{PREV}:{P}/{name}"], cwd=ROOT)
            if name == "differential.rs" and "--add-seams" in sys.argv:
                # Keep the original coverage assertion and all original cases.
                extra = Path(__file__).with_name("seams.rs").read_text()
                tag = b"    for i in 0..2400 {"
                assert code.count(tag) == 1
                code = code.replace(
                    tag, extra.replace("NARROW", str(form == "packed").lower()).encode() + tag
                )
            (Path(tmp) / name).write_bytes(code)
        print(form, flush=True)
        sp.run([sys.executable, "-B", "check.py", dest], cwd=tmp, check=True)
