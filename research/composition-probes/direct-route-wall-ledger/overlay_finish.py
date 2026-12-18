"""Addendum overlay B: RUSAGE_THREAD around every finish job (event kind 6 carries
(minflt delta, sys us, user us)). Apply after overlay.py and overlay_plan.py."""
import sys
from pathlib import Path
from overlay import edit

tree = Path(sys.argv[1])
c = tree / "src/placed/contiguous.rs"
t = c.read_text()
t = edit(t, "                    let f0 = now();\n",
         "                    let f0 = now();\n                    let r0 = budget::ledger::Usage::thread();\n")
t = edit(t, "                    decoder.events.push((1, n, f0, now()));\n",
         "                    decoder.events.push((1, n, f0, now()));\n"
         "                    let r1 = budget::ledger::Usage::thread().minus(r0);\n"
         "                    decoder.events.push((6, r1.minflt as u32, r1.sys_us as u64, r1.user_us as u64));\n")
c.write_text(t)
