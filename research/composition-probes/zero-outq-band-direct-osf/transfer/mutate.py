"""Corrupt written values without violating memory preconditions."""

import os
import shutil
import subprocess

from build import TARGET, change, stage

dst = TARGET / "sensitivity"
shutil.copytree(stage("audit"), dst, dirs_exist_ok=True)
path = dst / "src/open/uninit_out.rs"
change(path, "slot.write(x as u8);",
       'slot.write((x as u8) ^ u8::from(x == 0xab && std::env::var_os("BAD_FLAT").is_some()));')
change(path, "let iota: [u16; 16] =",
       'let lo = lo ^ u16::from(std::env::var_os("BAD_QUEUE").is_some());\n'
       '    let iota: [u16; 16] =')
change(path, "let b = std::ptr::read_unaligned(s.add(len - 16).cast::<[u8; 16]>());",
       'let mut b = std::ptr::read_unaligned(s.add(len - 16).cast::<[u8; 16]>());\n'
       '                b[15] ^= u8::from(std::env::var_os("BAD_LONG").is_some());')
# Keep the unmutated column differential in audit. Only these three
# witnesses are intended to detect the three bad writes above.
change(dst / "src/open/audit.rs", "    random_columns();", "")
subprocess.run(["rustc", "--edition=2021", "--cfg", 'feature="out-scratch-flat"',
                "-Copt-level=1", "-Ccodegen-units=1", "src/lib.rs", "-o", "bad"],
               cwd=dst, check=True)
for i, which in enumerate(["BAD_FLAT", "BAD_QUEUE", "BAD_LONG", "BASE"]):
    r = subprocess.run([dst / "bad"], env={**os.environ, which: "1"},
                       capture_output=True, text=True)
    assert r.stdout.splitlines() == ["flat ok", "queue ok", "walk ok"][:i]
    if which == "BASE":
        r.check_returncode()
        print("BASE intact")
    else:
        assert r.returncode == 101
        assert "assertion" in r.stderr and "src/open/audit.rs:" in r.stderr
        note = r.stderr.split("src/open/audit.rs:", 1)[1].splitlines()[0]
        print(which, "detected at audit.rs line", note)
