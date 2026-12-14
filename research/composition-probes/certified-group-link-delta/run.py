"""Use the original horizon scalar and grouping checks, adding observation hooks."""
import argparse
from pathlib import Path
import subprocess
import sys
import tempfile

here = Path(__file__).resolve().parent
horizon = here.parents[2] / "docs/journal/2026-12-08-routing-and-spelling/allsup_symmetry/horizon"
parser = argparse.ArgumentParser()
parser.add_argument("windows", type=Path)
parser.add_argument("--six", action="store_true")
args = parser.parse_args()

def once(text, old, new):
    assert text.count(old) == 1, old
    return text.replace(old, new)

with tempfile.TemporaryDirectory() as tmp:
    work = Path(tmp)
    sweep = (horizon / "suffix.hpp").read_text()
    sweep = once(sweep, "struct Row", '#include "trace.hpp"\nstruct Row')
    sweep = once(sweep, "    Info h;", "    Info h; Trace trace(initial,tails);")
    sweep = once(sweep, "        h.extras+=", "        trace.group(k,h.steps,rules);\n        h.extras+=")
    sweep = once(sweep, "++h.part;", "++h.part; ++trace.total[k>1].residual;")
    sweep = once(sweep, "    return h;", "    trace.finish(final,ft,rules.size(),current_block);\n    return h;")
    (work / "suffix.hpp").write_text("static int current_block;\n"+sweep)
    (work / "trace.hpp").symlink_to(here / "trace.hpp")
    driver = (horizon / "run.py").read_text()
    driver = once(driver, "here=Path(__file__).resolve().parent", f"here=Path({str(horizon)!r})")
    driver = once(driver, "'-I',here", f"'-I',{str(work)!r}")
    driver = once(driver, "auto initial=nd;", "current_block=block; auto initial=nd;")
    driver = once(driver, "if(report)cout", "if(false)cout")
    columns = (horizon / "columns.inc").read_text()
    header = "block,multi,phase,groups,cuts,x,ties,residual,raw,per_cut,publish,overwritten,dead,restored"
    columns = once(columns, next(s for s in columns.splitlines() if 'cout<<"block,crc' in s), f'    cout<<"{header}\\n";')
    select = 'block==0 || block==2 || block==85 || block==143 || block==207 || block==210'
    columns = once(columns, "for(int limit:{0,8,16,24,32})test(c,limit,block,true);",
                   ("if("+select+") " if args.six else "")+"test(c,16,block,true);")
    driver = once(driver, "(here/'columns.inc').read_text()", repr(columns))
    script = work / "run.py"
    script.write_text(driver)
    subprocess.run([sys.executable, script, args.windows.resolve()], check=True)
